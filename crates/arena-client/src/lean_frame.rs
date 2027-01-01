//! Bevy's frame without the work it does again for the same answer
//! ([ADR 0233](../../../docs/decisions/0233-a-leaner-frame.md)). In the browser
//! every call into WebGPU costs the page's only thread, and each of these was
//! made anew every frame, or for every mesh drawn:
//!
//! - **What a mesh is drawn with.** Bevy's [`SetMeshBindGroup`] asks the device
//!   for all its limits at every draw, thirty calls into the browser, to learn
//!   whether skins lie in storage buffers. [`SetMesh`] is the same command for
//!   a device where they do, and asks once.
//! - **The meshes' bind groups.** Bevy makes all of them again each frame.
//!   They hold only buffers, so [`recall`] keeps them while the buffers are
//!   the same; skins swap two buffers in turn, hence two sets.
//! - **Skins nobody wears.** Bevy uploads its list of joints up to the longest
//!   it has ever been. [`forget_old_skins`] ends it after the last one in use.
//!
//! The picture is the same to the bit. Presentation only.
use bevy::{
    core_pipeline::{
        core_3d::{AlphaMask3d, Opaque3d, Transparent3d},
        prepass::{AlphaMask3dPrepass, Opaque3dPrepass},
    },
    ecs::{
        schedule::ScheduleCleanupPolicy,
        system::{SystemParamItem, lifetimeless::SRes},
    },
    mesh::skinning::SkinnedMesh,
    pbr::{
        DrawDepthOnlyPrepass, DrawMaterial, DrawMesh, DrawPrepass, MeshBindGroups,
        MeshInputUniform, MeshMorphBindGroupKey, MeshUniform, MorphUniforms, RenderMeshInstances,
        SetMaterialBindGroup, SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup,
        SetPrepassEmptyMaterialBindGroup, SetPrepassViewBindGroup, SetPrepassViewEmptyBindGroup,
        Shadow, SkinUniforms, extract_skins, prepare_mesh_bind_groups, skins_use_uniform_buffers,
    },
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        batching::gpu_preprocessing::BatchedInstanceBuffers,
        mesh::{
            MeshMetadataFallbackBuffer,
            allocator::{MeshAllocator, MeshSlabId},
        },
        render_phase::{
            DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommand, RenderCommandResult,
            RenderCommandState, SetItemPipeline, TrackedRenderPass,
        },
        render_resource::BufferId,
        renderer::RenderDevice,
    },
};
use std::any::TypeId;

pub(crate) struct LeanFramePlugin;

impl Plugin for LeanFramePlugin {
    fn build(&self, app: &mut App) {
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, forget_old_skins.after(extract_skins));
        }
    }

    // Once the device is there, and Bevy's own plugins have added what this
    // puts something else in the place of.
    fn finish(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let Some(device) = render.world().get_resource::<RenderDevice>() else {
            return;
        };
        // WebGL2: another way of binding skins and another set of buffers.
        if skins_use_uniform_buffers(&device.limits()) {
            return;
        }
        let world = render.world_mut();
        draw_with::<Opaque3d, DrawMaterial, DrawSurface>(world);
        draw_with::<AlphaMask3d, DrawMaterial, DrawSurface>(world);
        draw_with::<Transparent3d, DrawMaterial, DrawSurface>(world);
        draw_with::<Opaque3dPrepass, DrawPrepass, DrawDepth>(world);
        draw_with::<Opaque3dPrepass, DrawDepthOnlyPrepass, DrawDepthOnly>(world);
        draw_with::<AlphaMask3dPrepass, DrawPrepass, DrawDepth>(world);
        draw_with::<Shadow, DrawPrepass, DrawDepth>(world);
        draw_with::<Shadow, DrawDepthOnlyPrepass, DrawDepthOnly>(world);

        let removed = render.remove_systems_in_set(
            Render,
            prepare_mesh_bind_groups,
            ScheduleCleanupPolicy::RemoveSystemsOnly,
        );
        if !matches!(removed, Ok(1)) {
            warn!("Bevy's mesh bind groups are made elsewhere now: {removed:?}");
            return;
        }
        render.init_resource::<Kept<MeshBindGroups>>().add_systems(
            Render,
            (recall, prepare_mesh_bind_groups.run_if(not_recalled))
                .chain()
                .in_set(RenderSystems::PrepareBindGroups),
        );
    }
}

/// Bevy's three ways to draw a mesh, each with [`SetMesh`] in it.
type DrawSurface = (
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    SetMesh,
    SetMaterialBindGroup<3>,
    DrawMesh,
);
type DrawDepth = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    SetMesh,
    SetMaterialBindGroup<3>,
    DrawMesh,
);
type DrawDepthOnly = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    SetMesh,
    SetPrepassEmptyMaterialBindGroup<3>,
    DrawMesh,
);

/// Draws with `Ours` whatever phase `P` is asked to draw with `Theirs`:
/// materials look their command up by its type as they load.
fn draw_with<P: PhaseItem, Theirs: 'static, Ours>(world: &mut World)
where
    Ours: RenderCommand<P, Param: bevy::ecs::system::ReadOnlySystemParam> + Send + Sync + 'static,
{
    let command = RenderCommandState::<P, Ours>::new(world);
    if let Some(functions) = world.get_resource::<DrawFunctions<P>>() {
        functions.write().add_with::<Theirs, _>(command);
    }
}

/// Bevy's `SetMeshBindGroup<2>` on a device whose skins and morph targets lie
/// in storage buffers, without lightmaps, which this game has none of.
struct SetMesh;

impl<P: PhaseItem> RenderCommand<P> for SetMesh {
    type Param = (
        SRes<MeshBindGroups>,
        SRes<RenderMeshInstances>,
        SRes<SkinUniforms>,
        SRes<MeshAllocator>,
        SRes<MeshMetadataFallbackBuffer>,
    );
    type ViewQuery = Has<bevy::core_pipeline::prepass::MotionVectorPrepass>;
    type ItemQuery = ();

    #[inline]
    fn render<'w>(
        item: &P,
        moving: bool,
        _: Option<()>,
        (groups, instances, skins, allocator, fallback): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let entity = item.main_entity();
        let Some(mesh) = instances.into_inner().mesh_asset_id(entity) else {
            return RenderCommandResult::Success;
        };
        let slabs = allocator.into_inner().mesh_slabs(&mesh);
        let metadata = slabs
            .as_ref()
            .and_then(|slabs| slabs.metadata_slab_id)
            .unwrap_or(fallback.slab_id);
        let morph = match slabs.and_then(|slabs| slabs.morph_target_slab_id) {
            Some(targets) => MeshMorphBindGroupKey::Storage((metadata, targets)),
            None => MeshMorphBindGroupKey::NoMorphTargets,
        };
        let skinned = skins.skin_byte_offset(entity).is_some();
        let groups = match groups.into_inner() {
            MeshBindGroups::CpuPreprocessing(groups) => Some(groups),
            MeshBindGroups::GpuPreprocessing(phases) => phases.get(&TypeId::of::<P>()),
        };
        let Some(groups) = groups else {
            return RenderCommandResult::Success;
        };
        let Some(group) = groups.get(metadata, None, skinned, morph, moving) else {
            return RenderCommandResult::Failure("a mesh without its bind group");
        };
        match item.extra_index() {
            PhaseItemExtraIndex::DynamicOffset(offset) => pass.set_bind_group(2, group, &[offset]),
            _ => pass.set_bind_group(2, group, &[]),
        }
        RenderCommandResult::Success
    }
}

/// Every buffer the meshes' bind groups hold, in the order Bevy walks them.
#[derive(Default, PartialEq, Eq)]
struct Held {
    phases: Vec<(TypeId, Option<BufferId>)>,
    slabs: Vec<(MeshSlabId, Option<BufferId>)>,
    others: [Option<BufferId>; 5],
}

/// The bind groups of this frame's buffers and of the ones before.
#[derive(Resource)]
struct Kept<G: Send + Sync + 'static> {
    now: Held,
    before: Held,
    groups: G,
    recalled: bool,
}

impl Default for Kept<MeshBindGroups> {
    fn default() -> Self {
        Self {
            now: Held::default(),
            before: Held::default(),
            groups: MeshBindGroups::GpuPreprocessing(default()),
            recalled: false,
        }
    }
}

impl<G: Send + Sync> Kept<G> {
    /// Has `groups` hold what was made of these buffers; `false` if that is
    /// yet to be made.
    fn turn_to(&mut self, held: Held, groups: &mut G) -> bool {
        if held == self.now {
            return true;
        }
        // The ones of the frame before last, or nothing of use.
        std::mem::swap(groups, &mut self.groups);
        std::mem::swap(&mut self.now, &mut self.before);
        let known = held == self.now;
        self.now = held;
        known
    }
}

fn not_recalled(kept: Res<Kept<MeshBindGroups>>) -> bool {
    !kept.recalled
}

/// Puts back the bind groups made of this frame's buffers, if there are any;
/// else Bevy makes them.
fn recall(
    mut kept: ResMut<Kept<MeshBindGroups>>,
    groups: Option<ResMut<MeshBindGroups>>,
    instances: Option<Res<BatchedInstanceBuffers<MeshUniform, MeshInputUniform>>>,
    skins: Res<SkinUniforms>,
    morphs: Res<MorphUniforms>,
    allocator: Res<MeshAllocator>,
) {
    let kept = &mut *kept;
    kept.recalled = false;
    let (Some(mut groups), Some(instances)) = (groups, instances) else {
        return;
    };
    let held = Held {
        phases: instances
            .phase_instance_buffers
            .iter()
            .map(|(phase, buffers)| (*phase, buffers.data_buffer.buffer().map(|b| b.id())))
            .collect(),
        slabs: allocator
            .metadata_slabs()
            .chain(allocator.morph_target_slabs())
            .map(|slab| (slab, allocator.buffer_for_slab(slab).map(|b| b.id())))
            .collect(),
        others: [
            Some(skins.current_buffer.id()),
            Some(skins.prev_buffer.id()),
            morphs.current_buffer.buffer().map(|b| b.id()),
            morphs.prev_buffer.buffer().map(|b| b.id()),
            morphs
                .descriptors_buffer
                .as_ref()
                .and_then(|buffer| buffer.buffer())
                .map(|b| b.id()),
        ],
    };
    kept.recalled = kept.turn_to(held, &mut groups);
}

/// Ends Bevy's list of joints after the last skin in use: it only ever grows,
/// and is uploaded whole.
fn forget_old_skins(
    mut uniforms: ResMut<SkinUniforms>,
    skinned: Extract<Query<(Entity, &SkinnedMesh)>>,
) {
    let end = skinned
        .iter()
        .filter_map(|(entity, skin)| {
            let start = uniforms.skin_byte_offset(entity.into())?.byte_offset as usize;
            Some(start / size_of::<Mat4>() + skin.joints.len())
        })
        .max()
        .unwrap_or(0);
    uniforms.current_staging_buffer.truncate(end);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_buffers_in_turn_need_their_bind_groups_made_once() {
        let (even, odd, grown) = (BufferId::new(), BufferId::new(), BufferId::new());
        let held = |skins| Held {
            others: [Some(skins), None, None, None, None],
            ..default()
        };
        let mut kept = Kept {
            now: Held::default(),
            before: Held::default(),
            groups: "none",
            recalled: false,
        };
        let mut groups = "none";
        assert!(!kept.turn_to(held(even), &mut groups));
        groups = "even";
        assert!(!kept.turn_to(held(odd), &mut groups));
        groups = "odd";
        for _ in 0..3 {
            assert!(kept.turn_to(held(even), &mut groups));
            assert_eq!(groups, "even");
            assert!(kept.turn_to(held(odd), &mut groups));
            assert_eq!(groups, "odd");
        }
        // A buffer that grew is another buffer: made anew, and the old let go.
        assert!(!kept.turn_to(held(grown), &mut groups));
        groups = "grown";
        assert!(kept.turn_to(held(odd), &mut groups));
        assert!(!kept.turn_to(held(even), &mut groups), "two are kept");
    }
}
