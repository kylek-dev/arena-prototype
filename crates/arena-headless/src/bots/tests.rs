
use super::*;
use arena_sim::auras::{Aura, Auras};

mod choosing;
mod conditions;
mod files;

/// The shipped files with one replaced or added.
fn with(file: Source<'_>) -> Result<BotData, Vec<String>> {
    let mut sources: Vec<Source<'_>> = BOT_FILES
        .iter()
        .copied()
        .filter(|shipped| shipped.path != file.path)
        .collect();
    sources.push(file);
    BotData::from_sources(&sources)
}

fn errors_of(text: &str) -> Vec<String> {
    with(Source {
        path: "assets/data/bots/gladiator.toml",
        text,
    })
    .expect_err("refused")
}

fn assert_refused(text: &str, needle: &str) {
    let errors = errors_of(text);
    assert!(
        errors.iter().any(|error| error.contains(needle)),
        "no `{needle}` in {errors:#?}"
    );
}

fn gladiator(x: i32, z: i32) -> Combatant {
    Combatant::of_class(Class::Gladiator, Position { x, z }, 0)
}

fn list(text: &str) -> Vec<Rule> {
    let data = with(Source {
        path: "assets/data/bots/gladiator.toml",
        text: &format!("class = \"gladiator\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .unwrap();
    data.rules_for(Class::Gladiator).to_vec()
}

fn view(fighters: &[Combatant], target: Option<usize>) -> View<'_> {
    View {
        actor: 0,
        tick: 1,
        fighters,
        target,
        lost_control_ticks: None,
        sight: None,
    }
}

fn cast(spell: &str, target: usize) -> Option<CastAction> {
    Some(CastAction::Cast {
        spell: SpellId::named(spell),
        target: Some(target),
    })
}

fn necromancer_list(text: &str) -> Vec<Rule> {
    let data = with(Source {
        path: "assets/data/bots/necromancer.toml",
        text: &format!("class = \"necromancer\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .unwrap();
    data.rules_for(Class::Necromancer).to_vec()
}

fn nightblade(x: i32, z: i32) -> Combatant {
    Combatant::of_class(Class::Nightblade, Position { x, z }, 0)
}

fn nightblade_list(text: &str) -> Vec<Rule> {
    let data = with(Source {
        path: "assets/data/bots/nightblade.toml",
        text: &format!("class = \"nightblade\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .unwrap();
    data.rules_for(Class::Nightblade).to_vec()
}

/// `spell`'s first aura effect that `wanted` accepts, borne by a unit
/// from caster 0.
fn aura_of(spell: &str, wanted: &dyn Fn(AuraEffect) -> bool) -> Aura {
    let spell = SpellId::named(spell);
    let effect = (0..8)
        .find(|&effect| {
            arena_sim::auras::aura_spec(spell, effect).is_some_and(|spec| wanted(spec.effect))
        })
        .unwrap();
    Aura {
        spell,
        effect,
        caster: 0,
        remaining_ticks: 90,
        amount: 90,
    }
}

fn wildkeeper(x: i32, z: i32) -> Combatant {
    Combatant::of_class(Class::Wildkeeper, Position { x, z }, 0)
}

fn hound_at(x: i32, z: i32, order: arena_sim::summons::Order) -> Combatant {
    let kind = SummonId::named("rootbound_hound").unwrap();
    let mut hound = Combatant::summoned(kind, 0, Class::Wildkeeper, (Position { x, z }, 0), 0);
    let unit = hound.unit.as_mut().unwrap();
    unit.order = order;
    unit.order_until = u64::MAX;
    hound
}

fn wildkeeper_list(text: &str) -> Vec<Rule> {
    let data = with(Source {
        path: "assets/data/bots/wildkeeper.toml",
        text: &format!("class = \"wildkeeper\"\nsearch_arrive_mm = 500\n{text}"),
    })
    .unwrap();
    data.rules_for(Class::Wildkeeper).to_vec()
}
