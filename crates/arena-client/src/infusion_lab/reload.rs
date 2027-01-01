//! Edited looks, shaders and textures, shown as they are saved and without
//! a build. What is wrong with one is told to the page, and the last one
//! that worked stays. The game's own page has the same in a development
//! session (`live`, ADR 0210).
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use arena_sim::data::CombatData;
use bevy::ecs::world::World;
use bevy::prelude::*;
use bevy::render::{
    Render, RenderApp, RenderSystems,
    error_handler::{RenderErrorHandler, RenderErrorPolicy},
    render_resource::{CachedPipelineState, PipelineCache, PipelineDescriptor},
};
use bevy::shader::{Shader, ShaderCacheError};

use super::page::{self, Message};
use crate::{
    Practice,
    held_weapon::HeldWeapon,
    spell_vfx::{
        fx_data::EmitterFile,
        glows::GlowFile,
        registry::{PATH, Registry, WeaponLook},
    },
    textures,
    weapon_glow::coat::{AIRS, CARVED, COILS, KINDS},
};

#[cfg(feature = "live-data")]
use crate::live::Taken;

/// Changed files not yet taken in.
#[derive(Resource, Default)]
pub(crate) struct Inbox(pub Vec<Message>);

/// A shader taken edits of: where its source is, where the engine
/// reads it, and as it was built in.
struct Source {
    path: String,
    embedded: &'static str,
    built: &'static str,
}

impl Source {
    fn new(embedded: &'static str, built: &'static str) -> Self {
        Self {
            path: embedded.replace("embedded://arena_client", "crates/arena-client/src"),
            embedded,
            built,
        }
    }
}

/// The lab's: what draws an infusion.
static SHADERS: LazyLock<Vec<Source>> = LazyLock::new(|| {
    let both = [
        (
            "embedded://arena_client/weapon_glow.wesl",
            include_str!("../weapon_glow.wesl"),
        ),
        (
            "embedded://arena_client/spell_vfx/fx.wesl",
            include_str!("../spell_vfx/fx.wesl"),
        ),
    ];
    let coats = KINDS.iter().flat_map(|kind| &kind.texts);
    let coats = coats.chain(
        [COILS, AIRS, CARVED]
            .into_iter()
            .flatten()
            .map(|(_, text)| text),
    );
    both.into_iter()
        .chain(coats.map(|text| (text.embedded, text.built)))
        .map(|(embedded, built)| Source::new(embedded, built))
        .collect()
});

/// The game's besides those. Not here, so in need of a build: the libraries
/// others import (`weapon_glow/{light,carving}.wesl`) and
/// `character_light.wesl` and `lamp_light.wesl`, which are written into Bevy's own.
#[cfg(any(test, feature = "live-data"))]
static GAMES: LazyLock<Vec<Source>> = LazyLock::new(|| {
    macro_rules! shaders {
        ($($file:literal)+) => {
            vec![$(Source::new(
                concat!("embedded://arena_client/", $file),
                include_str!(concat!("../", $file)),
            )),+]
        };
    }
    shaders!(
        "arena_scene/flood.wesl" "arena_scene/rain.wesl" "outline.wesl" "peaks.wesl"
        "proving/ink.wesl" "rift.wesl" "shade.wesl" "shafts.wesl" "spell_vfx/skin.wesl"
        "fire.wesl" "station_glow.wesl" "vapour.wesl" "water.wesl"
    )
});

/// Seconds a new shader has to show no fault before it is the one gone back
/// to: a WebGPU driver tells its faults some frames later.
const TRIAL: f32 = 1.0;
/// Seconds after a refusal in which faults may still be of what was refused.
const QUIET: f32 = 0.5;
/// Frames before its pipelines can be asked about: the render world runs one
/// behind.
const FRAMES: u32 = 4;

/// One shader's last version that worked, and the one being tried.
struct Kept {
    source: &'static Source,
    handle: Handle<Shader>,
    good: String,
    trial: Option<Trial>,
    /// The last one refused, until another is saved, and why.
    refused: Option<(String, String)>,
}

struct Trial {
    /// What the renderer said of it.
    fault: Option<String>,
    text: String,
    frames: u32,
    seconds: f32,
    told: bool,
}

/// What becomes of a shader on trial.
#[derive(Debug, PartialEq)]
enum Verdict {
    Wait,
    /// It draws: tell the page, once.
    Works,
    /// Drew long enough to be gone back to.
    Keep,
    Refuse(String),
}

/// What is known of `trial` this frame: `waiting` while a pipeline of it is
/// still being made, and its first `fault`.
fn judge(trial: &Trial, waiting: bool, fault: Option<String>) -> Verdict {
    match fault {
        Some(fault) if trial.frames >= FRAMES => Verdict::Refuse(fault),
        _ if trial.frames < FRAMES || waiting => Verdict::Wait,
        _ if trial.seconds >= TRIAL => Verdict::Keep,
        _ if !trial.told => Verdict::Works,
        _ => Verdict::Wait,
    }
}

#[derive(Resource)]
struct Shaders(Vec<Kept>);

/// What the render world last saw of each shader's pipelines.
#[derive(Resource, Clone, Default)]
struct Seen(Arc<Mutex<Vec<Pipelines>>>);

#[derive(Clone, Debug, Default)]
struct Pipelines {
    id: Option<AssetId<Shader>>,
    waiting: bool,
    fault: Option<String>,
}

/// A fault the graphics driver told on its own time.
#[derive(Resource, Default)]
struct Fault(Option<String>);

/// For which app.
pub(crate) enum ReloadPlugin {
    Lab,
    /// The game, in a development session.
    #[cfg(feature = "live-data")]
    Game,
}

impl ReloadPlugin {
    fn shaders(&self) -> Vec<&'static Source> {
        match self {
            Self::Lab => SHADERS.iter().collect(),
            #[cfg(feature = "live-data")]
            Self::Game => SHADERS.iter().chain(GAMES.iter()).collect(),
        }
    }
}

impl Plugin for ReloadPlugin {
    fn build(&self, app: &mut App) {
        let seen = Seen::default();
        #[cfg(feature = "live-data")]
        if matches!(self, Self::Game) {
            app.add_systems(PreUpdate, crate::live::read.before(take));
        }
        let shaders = self.shaders();
        let find = move |mut commands: Commands, server: Res<AssetServer>, seen: Res<Seen>| {
            commands.insert_resource(find(&shaders, &server, &seen));
        };
        app.init_resource::<Inbox>()
            .init_resource::<Looks>()
            .init_resource::<Fault>()
            .insert_resource(seen.clone())
            // A broken shader must not end the lab, as it would the game.
            .insert_resource(RenderErrorHandler(outlive))
            .add_systems(Startup, find)
            .add_systems(PreUpdate, (take.after(page::read), settle).chain())
            .add_systems(
                PostUpdate,
                textures::hold_changed_infusions
                    .after(bevy::asset::AssetEventSystems)
                    .after(textures::hold_until_prepared),
            );
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .insert_resource(seen)
                .add_systems(Render, watch.in_set(RenderSystems::Cleanup));
        }
    }
}

fn outlive(
    error: &bevy::render::error_handler::RenderError,
    main: &mut World,
    _: &mut World,
) -> RenderErrorPolicy {
    main.resource_mut::<Fault>().0 = Some(error.description.clone());
    RenderErrorPolicy::Ignore
}

fn find(sources: &[&'static Source], server: &AssetServer, seen: &Seen) -> Shaders {
    let kept: Vec<Kept> = sources
        .iter()
        .map(|&source| Kept {
            source,
            handle: server.load(source.embedded),
            good: source.built.to_owned(),
            trial: None,
            refused: None,
        })
        .collect();
    let mut seen = seen.0.lock().unwrap_or_else(PoisonError::into_inner);
    seen.resize_with(kept.len(), Pipelines::default);
    for (seen, kept) in seen.iter_mut().zip(&kept) {
        seen.id = Some(kept.handle.id());
    }
    Shaders(kept)
}

/// Notes how the pipelines of the lab's shaders are doing.
fn watch(seen: Res<Seen>, cache: Res<PipelineCache>) {
    let mut seen = seen.0.lock().unwrap_or_else(PoisonError::into_inner);
    for shader in seen.iter_mut() {
        shader.waiting = false;
        shader.fault = None;
    }
    for pipeline in cache.pipelines() {
        let PipelineDescriptor::RenderPipelineDescriptor(descriptor) = &pipeline.descriptor else {
            continue;
        };
        let vertex = descriptor.vertex.shader.id();
        let fragment = descriptor.fragment.as_ref().map(|f| f.shader.id());
        let Some(shader) = seen.iter_mut().find(|shader| {
            shader.id == Some(vertex) || (shader.id.is_some() && shader.id == fragment)
        }) else {
            continue;
        };
        match &pipeline.state {
            CachedPipelineState::Ok(_) => {}
            CachedPipelineState::Err(
                ShaderCacheError::ShaderNotLoaded(_)
                | ShaderCacheError::ShaderImportNotYetAvailable,
            )
            | CachedPipelineState::Queued
            | CachedPipelineState::Creating(_) => shader.waiting = true,
            CachedPipelineState::Err(error) => {
                shader.fault.get_or_insert_with(|| error.to_string());
            }
        }
    }
}

/// The looks in use as text, and their emitters once a single infusion was
/// tried with them.
#[derive(Resource)]
pub(super) struct Looks {
    text: String,
    emitters: Option<BTreeMap<String, EmitterFile>>,
}

impl Default for Looks {
    fn default() -> Self {
        Self {
            text: Registry::first_text().to_owned(),
            emitters: None,
        }
    }
}

impl Looks {
    /// The registry `text` makes of the one in use, or everything wrong
    /// with it; `None` when nothing changed. Where only infusions, what they
    /// shed and weapons did, only those are read: the whole file takes about a
    /// second in a browser.
    fn read(&mut self, text: &str) -> Result<Option<Registry>, Vec<String>> {
        if text == self.text {
            return Ok(None);
        }
        let registry = if let Some(edits) = edited(&self.text, text) {
            // Read alone, it cannot say in which file and line it is wrong.
            self.apply(&edits).map_err(|errors| {
                let whole = Registry::parse(text, CombatData::embedded());
                whole.err().unwrap_or(errors)
            })?
        } else {
            let registry = Registry::parse(text, CombatData::embedded())?;
            self.emitters = None;
            registry
        };
        text.clone_into(&mut self.text);
        Ok(Some(registry))
    }

    /// The registry in use with `edits` made; the emitters are as they were
    /// if anything is wrong.
    fn apply(&mut self, edits: &[Edit]) -> Result<Registry, Vec<String>> {
        fn read<T: serde::de::DeserializeOwned>(edit: &Edit) -> Result<T, Vec<String>> {
            toml::from_str(edit.body)
                .map_err(|error| vec![format!("{PATH}, in `{}.{}`: {error}", edit.table, edit.id)])
        }
        let mut made = Registry::embedded().clone();
        let (weapons, edits): (Vec<&Edit>, Vec<&Edit>) =
            edits.iter().partition(|edit| edit.table == "weapons");
        for edit in weapons {
            made = made.with_weapon(edit.id, read::<WeaponLook>(edit)?)?;
        }
        if edits.is_empty() {
            return Ok(made);
        }
        let emitters = match &mut self.emitters {
            Some(emitters) => emitters,
            none => none.insert(emitters(&self.text)?),
        };
        let mut glows: Vec<(&str, GlowFile)> = Vec::new();
        let mut shed: Vec<(&str, EmitterFile)> = Vec::new();
        for edit in edits {
            if edit.table == "glows" {
                glows.push((edit.id, read(edit)?));
            } else {
                shed.push((edit.id, read(edit)?));
            }
        }
        let ids: Vec<&str> = shed.iter().map(|(id, _)| *id).collect();
        let mut before = Vec::new();
        for (id, emitter) in shed {
            before.extend(emitters.insert(id.to_owned(), emitter).map(|was| (id, was)));
        }
        let mut made = if ids.is_empty() {
            Ok(made)
        } else {
            made.with_emitters(&ids, emitters)
        };
        for (id, glow) in glows {
            made = made.and_then(|registry| registry.with_glow(id, glow, emitters));
        }
        if made.is_err() {
            for (id, was) in before {
                emitters.insert(id.to_owned(), was);
            }
        }
        made
    }
}

/// The emitters of a visuals file, as written.
fn emitters(text: &str) -> Result<BTreeMap<String, EmitterFile>, Vec<String>> {
    #[derive(serde::Deserialize)]
    struct Emitters {
        #[serde(default)]
        emitters: BTreeMap<String, EmitterFile>,
    }
    toml::from_str(text)
        .map(|file: Emitters| file.emitters)
        .map_err(|error| vec![format!("{PATH}: {error}")])
}

/// A section of a visuals file that differs from the one before.
#[derive(Debug, PartialEq)]
struct Edit<'a> {
    /// `glows`, `emitters` or `weapons`.
    table: &'a str,
    id: &'a str,
    /// What stands under its heading.
    body: &'a str,
}

/// The sections that hold all that differs between two visuals files, where
/// those are infusions, what they shed (`gw-`) and weapons, and nothing else.
fn edited<'a>(old: &str, new: &'a str) -> Option<Vec<Edit<'a>>> {
    let (mut old, mut new) = (old.split("\n["), new.split("\n["));
    let mut edits = Vec::new();
    loop {
        let (was, is) = match (old.next(), new.next()) {
            (None, None) => return Some(edits),
            (Some(was), Some(is)) => (was, is),
            _ => return None,
        };
        if was == is {
            continue;
        }
        let (heading, body) = is.split_once('\n')?;
        if was.split_once('\n')?.0 != heading {
            return None;
        }
        let (table, id) = heading.trim_end().strip_suffix(']')?.split_once('.')?;
        let ours =
            matches!(table, "glows" | "weapons") || table == "emitters" && id.starts_with("gw-");
        // A table within one is read with the whole file.
        if !ours || id.contains('.') {
            return None;
        }
        edits.push(Edit { table, id, body });
    }
}

/// Takes in what changed.
#[allow(clippy::too_many_arguments)]
fn take(
    mut commands: Commands,
    mut inbox: ResMut<Inbox>,
    server: Res<AssetServer>,
    mut practice: ResMut<Practice>,
    mut shaders: ResMut<Shaders>,
    mut sources: ResMut<Assets<Shader>>,
    mut stage: Option<ResMut<super::Stage>>,
    held: Query<Entity, With<HeldWeapon>>,
    mut looks: ResMut<Looks>,
) {
    // The engine's own shaders come in after it starts, and would take the
    // place of an edited one put there before.
    let (early, ready): (Vec<_>, Vec<_>) = inbox.0.drain(..).partition(|message| {
        let Message::Source { path, .. } = message else {
            return false;
        };
        let mut kept = shaders.0.iter();
        kept.find(|kept| kept.source.path == *path)
            .is_some_and(|kept| !server.is_loaded(kept.handle.id()))
    });
    inbox.0 = early;
    // A weapon gone from its hand is put there again, dressed anew.
    let mut redress = || match &mut stage {
        Some(stage) => stage.built = None,
        None => {
            for weapon in &held {
                commands.entity(weapon).try_despawn();
            }
        }
    };
    for message in ready {
        match message {
            Message::Source { path, text } if path == PATH => match looks.read(&text) {
                Ok(None) => report(&path, &[]),
                Ok(Some(registry)) => {
                    // What is dressed by the old one's halo or light, and
                    // by its numbers, is dressed anew.
                    if differs(Registry::embedded(), &registry) {
                        redress();
                    }
                    // What flies names its emitter by number, and only a
                    // whole file read anew can number them otherwise.
                    if looks.emitters.is_none()
                        && registry.emitters() != Registry::embedded().emitters()
                    {
                        practice.vfx.fx.clear();
                    }
                    Registry::replace(registry);
                    report(&path, &[]);
                }
                Err(errors) => report(&path, &errors),
            },
            Message::Source { path, text } => {
                let mut all = shaders.0.iter_mut();
                let Some(kept) = all.find(|kept| kept.source.path == path) else {
                    #[cfg(feature = "live-data")]
                    match crate::live::take(&path, &text) {
                        Some(Ok(taken)) => {
                            if taken == Taken::Weapons {
                                redress();
                            }
                            let reload = taken == Taken::OnReload;
                            page::tell(&serde_json::json!({
                                "source": path, "errors": [], "reload": reload,
                            }));
                            continue;
                        }
                        Some(Err(error)) => {
                            report(&path, &[error]);
                            continue;
                        }
                        None => {}
                    }
                    report(&path, &["This file needs a build.".to_owned()]);
                    continue;
                };
                if kept.trial.is_none() && kept.good == text {
                    kept.refused = None;
                    report(&path, &[]);
                    continue;
                }
                // One save may be told twice.
                if kept.refused.as_ref().is_some_and(|(bad, _)| *bad == text)
                    || kept.trial.as_ref().is_some_and(|trial| trial.text == text)
                {
                    if let Some((_, error)) = &kept.refused {
                        report(&path, std::slice::from_ref(error));
                    }
                    continue;
                }
                kept.refused = None;
                put(&mut sources, kept, &text);
                kept.trial = Some(Trial {
                    text,
                    frames: 0,
                    seconds: 0.0,
                    told: false,
                    fault: None,
                });
            }
            Message::Asset(path) => {
                server.reload(&path);
                report(&path, &[]);
            }
            Message::Set(_) => {}
        }
    }
}

fn put(sources: &mut Assets<Shader>, kept: &Kept, text: &str) {
    let shader = Shader::from_wesl(text.to_owned(), kept.source.embedded);
    if let Err(error) = sources.insert(kept.handle.id(), shader) {
        warn!("{}: {error}", kept.source.path);
    }
}

/// Whether a weapon dressed by `old` must be dressed again for `new`: an
/// infusion came or went, or gained or lost its air, its coat or its light,
/// or a weapon its carving.
fn differs(old: &Registry, new: &Registry) -> bool {
    let shape = |registry: &Registry| -> Vec<(String, bool, bool, Option<f32>)> {
        registry
            .glows()
            .iter()
            .map(|glow| {
                // A light's place and range are set when it is hung.
                let light = glow.light.map(|light| light.at * 100.0 + light.range);
                (glow.id.clone(), glow.halo > 0.0, glow.coat.is_some(), light)
            })
            .collect()
    };
    shape(old) != shape(new) || !old.carves_as(new)
}

/// Follows the shaders on trial: kept, or the last good one put back.
fn settle(
    time: Res<Time<Real>>,
    seen: Res<Seen>,
    mut fault: ResMut<Fault>,
    mut shaders: ResMut<Shaders>,
    mut sources: ResMut<Assets<Shader>>,
    mut quiet: Local<f32>,
) {
    *quiet -= time.delta_secs();
    let seen = seen
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let told = fault.0.take();
    let mut heard = false;
    for (k, kept) in shaders.0.iter_mut().enumerate() {
        let Some(trial) = &mut kept.trial else {
            continue;
        };
        // What comes in now may still be of the one refused before it.
        if *quiet > 0.0 {
            continue;
        }
        trial.frames += 1;
        trial.seconds += time.delta_secs();
        // One told before the trial can be judged is not told again.
        if trial.fault.is_none() {
            trial.fault.clone_from(&told);
        }
        let found = seen[k].fault.clone().or_else(|| trial.fault.clone());
        heard |= told.is_some();
        match judge(trial, seen[k].waiting, found) {
            Verdict::Wait => {}
            Verdict::Works => {
                trial.told = true;
                report(&kept.source.path, &[]);
            }
            Verdict::Keep => {
                kept.good = std::mem::take(&mut trial.text);
                kept.trial = None;
            }
            Verdict::Refuse(error) => {
                let bad = kept.trial.take().map(|trial| trial.text);
                kept.refused = bad.map(|bad| (bad, error.clone()));
                // What it drew meanwhile still comes in as faults.
                *quiet = QUIET;
                let good = kept.good.clone();
                put(&mut sources, kept, &good);
                report(&kept.source.path, &[error]);
            }
        }
    }
    if let Some(told) = told.filter(|_| !heard && *quiet <= 0.0) {
        page::tell(&serde_json::json!({ "error": told }));
    }
}

/// Tells the page that the file at `path` is shown, or what is wrong with it.
fn report(path: &str, errors: &[String]) {
    page::tell(&serde_json::json!({ "source": path, "errors": errors }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::registry::EMBEDDED;

    fn trial(frames: u32, seconds: f32, told: bool) -> Trial {
        Trial {
            text: String::new(),
            frames,
            seconds,
            told,
            fault: None,
        }
    }

    #[test]
    fn a_shader_is_kept_only_after_a_while_without_a_fault() {
        let fault = || Some("no".to_owned());
        // What the render world says at first is of the shader before.
        assert_eq!(judge(&trial(1, 0.1, false), false, fault()), Verdict::Wait);
        assert_eq!(judge(&trial(1, 0.1, false), false, None), Verdict::Wait);
        assert_eq!(judge(&trial(9, 0.1, false), true, None), Verdict::Wait);
        assert_eq!(judge(&trial(9, 0.1, false), false, None), Verdict::Works);
        assert_eq!(judge(&trial(9, 0.1, true), false, None), Verdict::Wait);
        assert_eq!(judge(&trial(99, 1.1, true), false, None), Verdict::Keep);
        // A late fault still counts.
        assert_eq!(
            judge(&trial(60, 0.9, true), false, fault()),
            Verdict::Refuse("no".to_owned())
        );
    }

    /// One left out tells every development page that it needs a build.
    #[test]
    fn every_shader_is_taken_live_or_named_as_in_need_of_a_build() {
        const BUILT_IN: [&str; 4] = [
            "character_light.wesl",
            "lamp_light.wesl",
            "weapon_glow/carving.wesl",
            "weapon_glow/light.wesl",
        ];
        let sources = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let (mut folders, mut left_out) = (vec![sources.clone()], Vec::new());
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|kind| kind == "wesl") {
                    let name = path.strip_prefix(&sources).unwrap();
                    let name = name.to_str().unwrap().replace('\\', "/");
                    let known = |source: &Source| source.path.ends_with(&format!("/src/{name}"));
                    if !BUILT_IN.contains(&name.as_str())
                        && !SHADERS.iter().chain(GAMES.iter()).any(known)
                    {
                        left_out.push(name);
                    }
                }
            }
        }
        assert_eq!(left_out, Vec::<String>::new());
    }

    #[test]
    fn a_bad_visuals_file_leaves_the_last_good_one() {
        let text = EMBEDDED;
        let mut looks = Looks::default();
        let before = Registry::embedded().glows().to_vec();
        let bad = text.replacen("halo = ", "halo = 9", 1);
        assert_ne!(bad, text);
        assert!(!looks.read(&bad).unwrap_err().is_empty());
        assert!(!looks.read("not toml at all").unwrap_err().is_empty());
        assert!(
            looks.read(text).unwrap().is_none(),
            "the good one's text is kept"
        );
        assert_eq!(Registry::embedded().glows(), before);
        // An edited number is read, and nothing has to be dressed again.
        let head = text.find("[glows.glow-crimson-oath]").unwrap();
        let at = head + text[head..].find("\nbody = ").unwrap() + 8;
        let end = at + text[at..].find('\n').unwrap();
        let text = format!("{}1.25{}", &text[..at], &text[end..]);
        let edited = looks.read(&text).unwrap().unwrap();
        let blood = edited.glow_named("glow-crimson-oath").unwrap();
        assert_eq!(edited.glows()[usize::from(blood)].body, 1.25);
        assert!(!differs(Registry::embedded(), &edited));
    }

    #[test]
    fn one_infusion_read_alone_is_as_the_whole_file_has_it() {
        let body = "[a]\nx = 1\n[glows.glow-b]\nbody = 2.0\n\n# c\n[emitters.sc-a]\ny = 1\n[emitters.gw-c]\nrate = 3.0\n";
        let edit = |from: &str, to: &str| body.replacen(from, to, 1);
        let new = edit("2.0", "2.5\nrim = 1.0");
        let one = |table, id, body| Edit { table, id, body };
        assert_eq!(
            edited(body, &new),
            Some(vec![one("glows", "glow-b", "body = 2.5\nrim = 1.0\n\n# c")])
        );
        let both = new.replace("rate = 3.0", "rate = 4.0");
        let both = edited(body, &both).unwrap();
        assert_eq!(both.len(), 2);
        assert_eq!(both[1], one("emitters", "gw-c", "rate = 4.0\n"));
        for other in [
            edit("x = 1", "x = 2"),
            edit("glow-b", "glow-d"),
            edit("body = 2.0", "body = 1.0\n[glows.new]\nbody = 1.0"),
            edit("[emitters.gw-c]\n", ""),
            edit("x = 1", "x = 2").replace("3.0", "4.0"),
            edit("y = 1", "y = 2"),
            String::new(),
        ] {
            assert_eq!(edited(body, &other), None, "{other}");
        }
        // Every infusion of the shipped file, its first number edited.
        for id in Registry::embedded().glows().iter().map(|glow| &glow.id) {
            let at = EMBEDDED.find(&format!("[glows.{id}]")).unwrap();
            let k = at + EMBEDDED[at..].find("\nbody = ").unwrap();
            let text = format!("{}\nbody = 1.5 #{}", &EMBEDDED[..k], &EMBEDDED[k + 8..]);
            let alone = Looks::default().read(&text).unwrap().unwrap();
            let glow = usize::from(alone.glow_named(id).unwrap());
            assert_eq!(alone.glows()[glow].body, 1.5);
            // But for that number, as the file has them: its emitters too.
            let mut glows = alone.glows().to_vec();
            glows[glow].body = Registry::embedded().glows()[glow].body;
            assert_eq!(glows, Registry::embedded().glows());
        }
    }

    #[test]
    fn a_weapon_read_alone_is_as_the_whole_file_has_it() {
        let from =
            "carved = true\nback = { tilt = 30.0, lean = -14.0, grip = [0.142, 0.113, -0.087] }";
        assert_eq!(EMBEDDED.matches(from).count(), 1);
        let with = |section: &str| EMBEDDED.replacen(from, section, 1);
        let hammer = "weapons/sunwarden-hammer.glb";
        let mut looks = Looks::default();
        for section in [
            "carved = true\nback = { tilt = 30.0, lean = -14.0, grip = [0.142, 0.28, -0.087] }",
            "carved = false",
            "swing = { core = \"night-12\", glow = \"night-10\" }",
        ] {
            let text = with(section);
            let whole = Registry::parse(&text, CombatData::embedded()).unwrap();
            assert_eq!(edited(EMBEDDED, &text).unwrap().len(), 1);
            let alone = Looks::default().read(&text).unwrap().unwrap();
            assert_eq!(alone.back_pose(hammer), whole.back_pose(hammer));
            assert_eq!(alone.weapon_tints(), whole.weapon_tints());
            assert!(alone.carves_as(&whole));
            assert_eq!(
                differs(Registry::embedded(), &alone),
                !section.starts_with("carved = true"),
                "only a weapon that gains or loses its carving is dressed anew"
            );
        }
        let raised = with(
            "carved = true\nback = { tilt = 30.0, lean = -14.0, grip = [0.142, 0.28, -0.087] }",
        );
        let raised = looks.read(&raised).unwrap().unwrap();
        assert_eq!(raised.back_pose(hammer).unwrap().grip[1], 0.28);
        assert!(!differs(Registry::embedded(), &raised), "it moves as it is");
        // Out of range, and no such key.
        for bad in [
            "back = { tilt = 22.0, lean = 12.0, grip = [0.12, 9.0, -0.09] }",
            "bak = 1",
        ] {
            assert!(!looks.read(&with(bad)).unwrap_err().is_empty());
        }
    }

    #[test]
    fn edited_smoke_read_alone_is_as_the_whole_file_has_it() {
        let head = EMBEDDED.find("[emitters.gw-thunder-well]").unwrap();
        let at = head + EMBEDDED[head..].find("\nrate = ").unwrap() + 8;
        let end = at + EMBEDDED[at..].find('\n').unwrap();
        let with = |rate: &str| format!("{}{rate}{}", &EMBEDDED[..at], &EMBEDDED[end..]);
        let mut looks = Looks::default();
        let alone = looks.read(&with("3.25")).unwrap().unwrap();
        let whole = Registry::parse(&with("3.25"), CombatData::embedded()).unwrap();
        assert!(alone.emitters() == whole.emitters());
        assert!(alone.emitters() != Registry::embedded().emitters());
        assert_eq!(alone.glows(), whole.glows());
        // A bad one is refused, and the last good one stays.
        let errors = looks.read(&with("-1.0")).unwrap_err();
        let file = "assets/data/visuals/infusions/thunder-vein.toml:";
        assert!(errors.iter().all(|e| e.starts_with(file)), "{errors:?}");
        assert_eq!(looks.emitters.unwrap()["gw-thunder-well"].rate, 3.25);
    }

    #[test]
    fn the_shaders_are_where_the_lab_says() {
        for source in SHADERS.iter().chain(GAMES.iter()) {
            let name = source.path.trim_start_matches("crates/arena-client/src/");
            assert_eq!(source.embedded, format!("embedded://arena_client/{name}"));
            assert!(!source.built.is_empty());
        }
    }
}
