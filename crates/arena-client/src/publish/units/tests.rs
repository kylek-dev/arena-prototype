use arena_sim::TICKS_PER_SECOND;
use arena_sim::arena::ActiveCastState;
use arena_sim::spells::SpellId;
use bevy::prelude::*;

use crate::publish::units::{write_auras_json, write_cast_target_json, write_dr_json};

/// The arena frames' diminishing-returns row (the user's request of
/// 2026-12-21): a stun that lands puts stun at half with its reset time
/// running; stuns until immune publish 0; the reset clears it.
#[test]
fn diminished_kinds_are_published_until_they_reset() {
    use arena_sim::diminishing::{Diminishing, DrKind};
    let rules = arena_sim::data::CombatData::embedded().rules();
    let steps = &rules.diminishing_returns.steps_percent;
    let mut dr = Diminishing::EMPTY;
    let mut json = String::new();
    write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
    assert_eq!(json, "[]");
    assert!(
        dr.apply(DrKind::Stun, 60, rules).is_some(),
        "the stun lands"
    );
    json.clear();
    write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
    let window = dr.entry(DrKind::Stun).ticks_left;
    assert!(window > 0);
    let ms = (f64::from(window) * 1000.0 / TICKS_PER_SECOND as f64).round() as u64;
    assert!(ms > 0);
    assert_eq!(steps[1], 50, "the second stun lasts half");
    assert_eq!(
        json,
        format!(r#"[{{"category":"stun","next":50,"ms":{ms},"windowMs":{ms}}}]"#)
    );
    // A root alongside, published in kind order after the stun.
    assert!(dr.apply(DrKind::Root, 60, rules).is_some());
    json.clear();
    write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
    assert!(json.starts_with(r#"[{"category":"stun""#), "{json}");
    assert!(json.contains(r#"{"category":"root","next":50,"#), "{json}");
    // Stun until immune: the last step publishes 0.
    while dr.apply(DrKind::Stun, 60, rules).is_some() {}
    json.clear();
    write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
    assert!(json.contains(r#"{"category":"stun","next":0,"#), "{json}");
    // The windows run out: nothing left to show.
    for _ in 0..=window {
        dr.decay();
    }
    json.clear();
    write_dr_json(&mut json, &dr, TICKS_PER_SECOND as f64);
    assert_eq!(json, "[]");
}

/// The reset time follows the measured server rate, as cooldowns do.
#[test]
fn diminishing_reset_time_follows_the_page_rate() {
    use arena_sim::diminishing::{Diminishing, DrKind};
    let rules = arena_sim::data::CombatData::embedded().rules();
    let mut dr = Diminishing::EMPTY;
    dr.apply(DrKind::Fear, 60, rules).unwrap();
    let window = dr.entry(DrKind::Fear).ticks_left;
    let mut json = String::new();
    write_dr_json(&mut json, &dr, 15.0);
    let ms = (f64::from(window) * 1000.0 / 15.0).round() as u64;
    assert!(
        json.contains(&format!(r#""ms":{ms},"windowMs":{ms}}}"#)),
        "{json}"
    );
}

/// The cast bar names who a cast is aimed at: the aimed actor, -1 for
/// no cast or one with no unit target.
#[test]
fn a_cast_publishes_its_target() {
    let cast = |target| ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target,
        point: None,
        remaining_ticks: 10,
        total_ticks: 30,
    };
    let mut json = String::new();
    write_cast_target_json(&mut json, Some(cast(Some(0))));
    assert_eq!(json, r#","castTarget":0"#);
    json.clear();
    write_cast_target_json(&mut json, Some(cast(Some(4))));
    assert_eq!(json, r#","castTarget":4"#);
    json.clear();
    write_cast_target_json(&mut json, Some(cast(None)));
    assert_eq!(json, r#","castTarget":-1"#);
    json.clear();
    write_cast_target_json(&mut json, None);
    assert_eq!(json, r#","castTarget":-1"#);
}

/// The cast bar shows a cast no interrupt stops as such, for as long as the
/// immunity lasts.
#[test]
fn a_cast_no_interrupt_stops_is_published_as_guarded() {
    use crate::publish::units::write_active_cast_json;
    use arena_sim::auras::{Aura, Auras};
    let mut fighter = arena_sim::arena::Arena::seated(
        arena_map::colosseum().layout,
        &[arena_sim::classes::Class::Necromancer; 2],
    )
    .unwrap()
    .fighters()[0]
        .clone();
    let json = |fighter: &arena_sim::arena::Combatant| {
        let mut json = String::new();
        write_active_cast_json(&mut json, fighter);
        json
    };
    let held = |aura: &Aura| Auras::from_list(&[*aura]).unwrap();
    let sealed = SpellId::named("sealed_phylactery");
    let immune = (0..sealed.spell().leaves().len())
        .map(|effect| Aura {
            spell: sealed,
            effect: effect as u8,
            caster: 0,
            remaining_ticks: 40,
            amount: 0,
        })
        .find(|aura| held(aura).immunity().refuses_interrupts())
        .unwrap();
    fighter.auras = held(&immune);
    assert_eq!(json(&fighter), "null");
    fighter.active_cast = Some(ActiveCastState {
        spell: SpellId::named("rift_bolt"),
        target: None,
        point: None,
        remaining_ticks: 10,
        total_ticks: 30,
    });
    assert_eq!(
        json(&fighter),
        r#"{"spell":"rift_bolt","remainingTicks":10,"totalTicks":30,"guarded":true}"#
    );
    fighter.auras = Auras::default();
    assert_eq!(
        json(&fighter),
        r#"{"spell":"rift_bolt","remainingTicks":10,"totalTicks":30}"#
    );
}

#[test]
fn auras_are_published_with_their_kind_polarity_timer_and_caster() {
    use arena_sim::auras::{Aura, Auras};
    let auras = Auras::from_list(&[
        Aura {
            spell: SpellId::named("clout"),
            effect: 0,
            caster: 1,
            remaining_ticks: 40,
            amount: 0,
        },
        Aura {
            spell: SpellId::named("quicken"),
            effect: 0,
            caster: 0,
            remaining_ticks: 3,
            amount: 0,
        },
        Aura {
            spell: SpellId::named("test_ward"),
            effect: 0,
            caster: 0,
            remaining_ticks: 200,
            amount: 4_500,
        },
    ])
    .unwrap();
    let mut json = String::new();
    write_auras_json(&mut json, &auras, &["Player".into(), String::new()]);
    assert_eq!(
        json,
        concat!(
            r#"[{"spell":"clout","kind":"control","control":"stun","debuff":true,"#,
            r#""remainingTicks":40,"durationTicks":60,"amount":0,"caster":null,"#,
            // Its dispel type from the data (ADR 0105): a physical stun.
            r#""dispel":"None"},"#,
            r#"{"spell":"quicken","kind":"movement","control":null,"debuff":false,"#,
            r#""remainingTicks":3,"durationTicks":180,"amount":0,"caster":"Player","#,
            r#""dispel":"Magic"},"#,
            // A shield says what it still holds (ADR 0103).
            r#"{"spell":"test_ward","kind":"shield","control":null,"debuff":false,"#,
            r#""remainingTicks":200,"durationTicks":240,"amount":4500,"caster":"Player","#,
            r#""dispel":"Magic"}]"#
        )
    );
    json.clear();
    write_auras_json(&mut json, &Auras::EMPTY, &[]);
    assert_eq!(json, "[]");
    // A bond lasting until broken is untimed (ADR 0113); a timed link
    // is not.
    let link = |spell: &str| Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster: 0,
        remaining_ticks: 90,
        amount: 0,
    };
    let auras = Auras::from_list(&[link("test_kinbond"), link("test_shade_pact")]).unwrap();
    json.clear();
    write_auras_json(&mut json, &auras, &["Player".into()]);
    assert_eq!(json.matches(r#""kind":"link""#).count(), 2, "{json}");
    assert_eq!(json.matches(r#""untimed":true"#).count(), 1, "{json}");
    assert!(json.contains(r#""spell":"test_kinbond""#), "{json}");
    let bond_end = json.find("test_shade_pact").unwrap();
    assert!(json[..bond_end].contains(r#""untimed":true"#), "{json}");
}

/// The auras the rules keep with an `amount` or time the page refuses
/// (`isValidAura`: an amount only on a shield, time left within the
/// duration) publish within its contract. The page's own test
/// (`tests/domain/aura-contract.test.ts`) validates the same fixture.
#[test]
fn auras_publish_within_the_page_contract() {
    use arena_sim::auras::{Aura, Auras, GRACE_MARK};
    let aura = |spell: &str, caster: usize, remaining_ticks: u32, amount: u32| Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster,
        remaining_ticks,
        amount,
    };
    let auras = Auras::from_list(&[
        // Hollow Rend spent Dread (or came from ambush): the rules keep
        // its pulse in `amount` (ADR 0108, ADR 0112).
        aura("hollow_rend", 0, 300, 3_000),
        // A leashed link counts the ticks its ends are apart (ADR 0113).
        aura("test_kinbond", 1, 90, 30),
        // A fear or root breaking past a threshold marks its grace
        // (ADR 0118); this root, held through a pull (ADR 0106), has
        // more left than its 1 s duration.
        // (Its root is its second effect, after the pull.)
        Aura {
            effect: 1,
            ..aura("test_haul", 0, 40, GRACE_MARK | 25)
        },
        // Hiltfall at 100 Dread: 3 s stepped up to 5 s (ADR 0108).
        aura("hiltfall", 0, 150, 0),
        // A shield still says what it holds (ADR 0103).
        aura("test_ward", 1, 200, 4_500),
        // Counters say their level and, where one takes more than one
        // point, how many they have toward the next (ADR 0231).
        aura("test_temper", 1, 0, 3),
        aura("test_gloam", 1, 500, 7),
        aura("test_gloam", 0, 500, 4),
    ])
    .unwrap();
    assert!(auras.is_valid(2), "auras the rules can hold");
    let mut json = String::new();
    write_auras_json(&mut json, &auras, &["Player".into(), "Opponent1".into()]);
    let written: serde_json::Value = serde_json::from_str(&json).unwrap();
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../tests/domain/fixtures/aura-contract.json"
    ))
    .unwrap();
    assert_eq!(written, fixture, "{json}");
}

/// One of a Necromancer's two stances always shows (ADR 0231): Boneplate
/// while it bears no Coldstare; other classes show neither.
#[test]
fn a_stance_always_shows() {
    use arena_sim::arena::Arena;
    use arena_sim::auras::{Aura, Auras};
    use arena_sim::classes::Class;
    use arena_sim::spells::SpellId;
    let arena = Arena::seated(
        arena_map::colosseum().layout,
        &[Class::Necromancer, Class::Gladiator],
    )
    .unwrap();
    let shown = |fighter: &arena_sim::arena::Combatant| {
        let mut json = String::new();
        super::write_fighter_auras_json(&mut json, fighter, 0, &["Player".into()]);
        json
    };
    let mut necromancer = arena.fighters()[0].clone();
    assert_eq!(
        shown(&necromancer),
        concat!(
            r#"[{"spell":"boneplate","kind":"modifier","control":null,"debuff":false,"#,
            r#""remainingTicks":1,"durationTicks":1,"amount":0,"caster":"Player","#,
            r#""dispel":"None","untimed":true}]"#
        )
    );
    necromancer.auras = Auras::from_list(&[Aura {
        spell: SpellId::named("coldstare"),
        effect: 0,
        caster: 0,
        remaining_ticks: arena_sim::links::UNTIL_BROKEN_TICKS,
        amount: 0,
    }])
    .unwrap();
    let json = shown(&necromancer);
    assert!(
        json.contains("coldstare") && !json.contains("boneplate"),
        "{json}"
    );
    assert_eq!(shown(&arena.fighters()[1]), "[]");
}
