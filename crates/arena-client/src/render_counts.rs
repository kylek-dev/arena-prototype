//! What the renderer drew last frame, pass by pass, for the debug overlay:
//! how many meshes each pass holds and how many draw calls they take. A
//! frame's CPU cost on the web grows with draw calls (each one crosses into
//! the browser's WebGPU), most of all in the shadow pass, which draws every
//! caster once per cascade it falls in.
//!
//! The render world counts its phases after they are queued and hands the
//! numbers to the main world through shared atomics, so `publish` reads
//! last frame's counts without touching the render world.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use bevy::{
    core_pipeline::{
        core_3d::{AlphaMask3d, Opaque3d, Transparent3d},
        prepass::Opaque3dPrepass,
    },
    pbr::Shadow,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_phase::{
            BinnedPhaseItem, BinnedRenderPhase, ViewBinnedRenderPhases, ViewSortedRenderPhases,
        },
    },
};

/// One pass's count: the meshes queued in it and the draw calls they take
/// (instances of one mesh with one material share a draw).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pass {
    /// Views of this pass with anything in them (a cascade, a camera).
    pub views: u32,
    pub meshes: u32,
    pub draws: u32,
}

impl Pass {
    fn add(&mut self, other: Pass) {
        self.views += other.views;
        self.meshes += other.meshes;
        self.draws += other.draws;
    }
}

/// Last frame's counts: the main pass's opaque and alpha-masked meshes, the
/// depth prepass, the key light's shadow cascades and the transparent pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Counts {
    pub opaque: Pass,
    pub prepass: Pass,
    pub shadow: Pass,
    pub transparent: Pass,
}

const PASSES: usize = 4;

/// Shared between the worlds: three numbers per pass.
#[derive(Resource, Clone, Default)]
pub(crate) struct DrawCounts(Arc<[AtomicU32; PASSES * 3]>);

impl DrawCounts {
    pub(crate) fn get(&self) -> Counts {
        let pass = |index: usize| Pass {
            views: self.0[index * 3].load(Ordering::Relaxed),
            meshes: self.0[index * 3 + 1].load(Ordering::Relaxed),
            draws: self.0[index * 3 + 2].load(Ordering::Relaxed),
        };
        Counts {
            opaque: pass(0),
            prepass: pass(1),
            shadow: pass(2),
            transparent: pass(3),
        }
    }

    fn set(&self, counts: Counts) {
        for (index, pass) in [
            counts.opaque,
            counts.prepass,
            counts.shadow,
            counts.transparent,
        ]
        .into_iter()
        .enumerate()
        {
            self.0[index * 3].store(pass.views, Ordering::Relaxed);
            self.0[index * 3 + 1].store(pass.meshes, Ordering::Relaxed);
            self.0[index * 3 + 2].store(pass.draws, Ordering::Relaxed);
        }
    }

    /// The counts as the debug overlay's JSON object.
    pub(crate) fn json(&self) -> String {
        let counts = self.get();
        let pass = |pass: Pass| {
            format!(
                r#"{{"views":{},"meshes":{},"draws":{}}}"#,
                pass.views, pass.meshes, pass.draws
            )
        };
        format!(
            r#"{{"opaque":{},"prepass":{},"shadow":{},"transparent":{}}}"#,
            pass(counts.opaque),
            pass(counts.prepass),
            pass(counts.shadow),
            pass(counts.transparent),
        )
    }
}

pub(crate) struct RenderCountsPlugin;

impl Plugin for RenderCountsPlugin {
    fn build(&self, app: &mut App) {
        let counts = DrawCounts::default();
        app.insert_resource(counts.clone());
        // Without a renderer (tests, headless) the counts stay zero.
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .insert_resource(counts)
            .add_systems(Render, count.in_set(RenderSystems::PhaseSort));
    }
}

/// One binned phase's meshes and draws. Each batchable bin is one mesh
/// with one material, drawn in one call however many instances share it;
/// each unbatchable mesh is a call of its own; a multidrawable batch set is
/// one call.
fn binned<I: BinnedPhaseItem>(phase: &BinnedRenderPhase<I>) -> Pass {
    let mut pass = Pass::default();
    for bin in phase.batchable_meshes.values() {
        pass.meshes += bin.entities().len() as u32;
        pass.draws += 1;
    }
    for unbatchable in phase.unbatchable_meshes.values() {
        let count = unbatchable.entities.len() as u32;
        pass.meshes += count;
        pass.draws += count;
    }
    pass.draws += phase.multidrawable_meshes.len() as u32;
    pass.views = u32::from(pass.draws > 0);
    pass
}

fn all<I: BinnedPhaseItem>(phases: Option<&ViewBinnedRenderPhases<I>>) -> Pass {
    let mut pass = Pass::default();
    for phase in phases.into_iter().flat_map(|phases| phases.0.values()) {
        pass.add(binned(phase));
    }
    pass
}

fn count(
    counts: Res<DrawCounts>,
    opaque: Option<Res<ViewBinnedRenderPhases<Opaque3d>>>,
    masked: Option<Res<ViewBinnedRenderPhases<AlphaMask3d>>>,
    prepass: Option<Res<ViewBinnedRenderPhases<Opaque3dPrepass>>>,
    shadow: Option<Res<ViewBinnedRenderPhases<Shadow>>>,
    transparent: Option<Res<ViewSortedRenderPhases<Transparent3d>>>,
) {
    let mut main = all(opaque.as_deref());
    let masked = all(masked.as_deref());
    main.meshes += masked.meshes;
    main.draws += masked.draws;
    let mut sorted = Pass::default();
    for phase in transparent.iter().flat_map(|phases| phases.0.values()) {
        let items = phase.items.len() as u32;
        sorted.meshes += items;
        sorted.draws += items;
        sorted.views += u32::from(items > 0);
    }
    counts.set(Counts {
        opaque: main,
        prepass: all(prepass.as_deref()),
        shadow: all(shadow.as_deref()),
        transparent: sorted,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_cross_between_the_worlds_and_read_as_json() {
        let shared = DrawCounts::default();
        let render_side = shared.clone();
        render_side.set(Counts {
            opaque: Pass {
                views: 1,
                meshes: 400,
                draws: 350,
            },
            prepass: Pass {
                views: 1,
                meshes: 390,
                draws: 340,
            },
            shadow: Pass {
                views: 4,
                meshes: 900,
                draws: 800,
            },
            transparent: Pass {
                views: 1,
                meshes: 3,
                draws: 3,
            },
        });
        assert_eq!(shared.get().shadow.draws, 800);
        assert_eq!(
            shared.json(),
            concat!(
                r#"{"opaque":{"views":1,"meshes":400,"draws":350},"#,
                r#""prepass":{"views":1,"meshes":390,"draws":340},"#,
                r#""shadow":{"views":4,"meshes":900,"draws":800},"#,
                r#""transparent":{"views":1,"meshes":3,"draws":3}}"#
            )
        );
    }

    #[test]
    fn an_app_without_a_renderer_still_has_zero_counts() {
        let mut app = App::new();
        app.add_plugins(RenderCountsPlugin);
        let counts = app.world().resource::<DrawCounts>().get();
        assert_eq!(counts, Counts::default());
    }
}
