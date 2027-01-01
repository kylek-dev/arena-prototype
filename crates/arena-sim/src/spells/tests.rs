use super::*;

#[test]
fn arena_spell_ids_round_trip_and_define_valid_kit() {
    assert_eq!(SpellId::all().len(), SpellId::count());
    for (idx, &spell_id) in SpellId::all().iter().enumerate() {
        assert_eq!(spell_id.index(), idx);
        assert_eq!(SpellId::from_index(idx), Some(spell_id));
        assert_eq!(SpellId::from_key(spell_id.key()), Some(spell_id));
        assert_eq!(SpellId::named(spell_id.key()), spell_id);
        let def = spell_id.definition();
        assert_eq!(def.id, spell_id);
        // The class whose file defines it.
        assert_eq!(
            def.class,
            CombatData::embedded()
                .owner(spell_id)
                .map(|class| Class::from_id(&class.id).unwrap())
        );
        // A passive ability is held by a threshold, never cast
        // (ADR 0108).
        // So is one holding a class's procs (ADR 0114) or a counter (ADR
        // 0231).
        let passive = def.class.is_some_and(|class| {
            class_kit(class)
                .thresholds
                .iter()
                .any(|held| held.spell == spell_id)
                || class_kit(class)
                    .procs
                    .iter()
                    .any(|&(spell, _)| spell == spell_id)
                || class_kit(class).levels.contains(&spell_id)
        });
        // And what a stance shows while it is off, or a buff other abilities
        // give (`ApplyAura`, ADR 0231).
        let given = SpellId::all().iter().any(|&other| {
            let other = other.spell();
            let procs = other.leaves().into_iter().cloned();
            other
                .renew
                .iter()
                .flat_map(|renew| renew.effects.clone())
                .chain(procs)
                .any(|effect| match effect {
                    SpellEffect::ApplyAura { spell, .. } => spell == spell_id,
                    SpellEffect::Stance { rest } => rest == Some(spell_id),
                    _ => false,
                })
        });
        if def.spell_type == SpellType::Passive && given {
            continue;
        }
        assert_eq!(
            def.spell_type,
            if passive {
                SpellType::Passive
            } else {
                SpellType::Active
            }
        );
        // A `Self` ability with an `Always` relay reaches its companion
        // within its range (ADR 0111).
        let companion_range = def
            .relay
            .is_some_and(|relay| relay.mode == crate::data::RelayMode::Always);
        assert_eq!(
            def.range > 0,
            def.target != SpellTarget::SelfTarget || (companion_range && def.range > 0)
        );
        // Only a zone may do nothing as it lands (ADR 0102).
        assert!(
            !def.effects.is_empty() || def.area.as_ref().is_some_and(|area| area.zone.is_some())
        );
    }
    assert_eq!(SpellId::from_index(SpellId::count()), None);
    assert_eq!(SpellId::from_key("no_such_spell"), None);
    assert_eq!(
        class_kit(Class::DEFAULT).attack,
        Some(Attack::Spell(SpellId::attack()))
    );

    let passive = Spell::passive(
        SpellId::attack(),
        "Haste Passive",
        Class::DEFAULT,
        vec![SpellEffect::ModifyGcd {
            multiplier_percentage: 50,
        }],
    );
    assert_eq!(passive.spell_type, SpellType::Passive);
    assert_eq!(passive.target, SpellTarget::NoTarget);
    assert_eq!(passive.gcd, GcdType::OffGcd);
}

#[test]
#[should_panic(expected = "defines no ability `no_such_spell`")]
fn naming_a_spell_the_data_lacks_panics() {
    SpellId::named("no_such_spell");
}
