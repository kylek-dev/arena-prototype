//! What is kept from other players: cooldowns, held casts, hidden units.

use super::*;

/// A 1v1 where both fighters have a kit spell and their attack cooling
/// down and a buffered cast (ADR 0109).
fn cooling_arena() -> Arena {
    let arena = colosseum(1);
    let mut fighters = arena.fighters().to_vec();
    for (index, fighter) in fighters.iter_mut().enumerate() {
        fighter.cooldowns[SpellId::named("quell").index()] = 200 + index as u32;
        fighter.cooldowns[SpellId::attack().index()] = 20 + index as u32;
        fighter.gcd_remaining = 10;
        fighter.buffered_cast = Some(BufferedCast {
            spell: SpellId::named("mend"),
            target: Some(index),
            point: None,
            turn: 0,
        });
    }
    Arena::restore(arena.layout().clone(), 7, fighters, None).unwrap()
}

#[test]
fn only_the_owner_is_sent_its_kit_cooldowns_and_buffered_cast() {
    let arena = cooling_arena();
    let quell = SpellId::named("quell").index();
    let attack = SpellId::attack().index();
    let full = Snapshot::capture(&arena, 0, Vec::new(), &[true, true]);
    // Two fighters in full is never sent: decoding refuses it.
    assert_eq!(
        ServerMessage::decode(&ServerMessage::Snapshot(full.clone()).encode()),
        Err(DecodeError::OverLimit)
    );
    for seat in 0..2 {
        let view = full.clone().view(Some(seat));
        let other = 1 - seat;
        let own = &view.fighters[seat];
        assert_eq!(own.cooldowns[quell], 200 + seat as u32);
        assert_eq!(own.cooldowns[attack], 20 + seat as u32);
        assert!(own.buffered_cast.is_some());
        assert!(!own.is_concealed());
        // The other fighter: its attack's cooldown (the cast clip's cue)
        // and nothing else of its kit, and no buffered cast.
        let theirs = &view.fighters[other];
        assert!(theirs.is_concealed());
        assert_eq!(theirs.cooldowns[quell], 0);
        assert_eq!(theirs.cooldowns[attack], 20 + other as u32);
        assert_eq!(theirs.buffered_cast, None);
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        assert_eq!(
            ServerMessage::decode(&frame),
            Ok(ServerMessage::Snapshot(view.clone()))
        );
        // Every seat gets the same hash, which each can check from what it
        // was sent; it leaves out what only owners see.
        assert_eq!(view.hash, full.hash);
        assert_eq!(view.shared_hash(), view.hash);
        assert_eq!(view.hash, shared_state_hash(&arena));
        assert_ne!(view.hash, arena.state_hash());
    }
    // A spectator: every fighter concealed, and the same hash.
    let watching = full.clone().view(None);
    assert!(watching.fighters.iter().all(FighterState::is_concealed));
    assert_eq!(watching.shared_hash(), full.hash);
    // A concealed view is smaller than the full state.
    assert!(
        ServerMessage::Snapshot(watching).encode().len()
            < ServerMessage::Snapshot(full).encode().len()
    );
}

#[test]
fn world_deltas_stay_lossless_when_whose_view_changes() {
    let (mut arena, players) = {
        let mut arena = Arena::hub();
        let players: Vec<usize> = (0..4).map(|_| arena.join().unwrap()).collect();
        (arena, players)
    };
    arena.advance(&[]);
    let mut fighters = arena.fighters().to_vec();
    for &slot in &players {
        fighters[slot].cooldowns[SpellId::named("quell").index()] = 90 + slot as u32;
        fighters[slot].cooldowns[SpellId::attack().index()] = 9;
    }
    let base_arena = Arena::restore_hub(
        arena.tick(),
        arena.slots().to_vec(),
        fighters,
        arena.next_id(),
    )
    .unwrap();
    let mut next_arena = base_arena.clone();
    next_arena.advance(&[]);
    let capture = |arena: &Arena| Snapshot::capture(arena, 0, Vec::new(), &[true; 64]);
    let (base, next) = (capture(&base_arena), capture(&next_arena));
    // The same viewer (cooldowns counting down), a different one (another
    // fighter now in full), and from or to a spectator's view.
    let pairs = [
        (Some(players[0]), Some(players[0])),
        (Some(players[0]), Some(players[1])),
        (None, Some(players[2])),
        (Some(players[3]), None),
    ];
    for (from, to) in pairs {
        let prev = base.clone().view(from);
        let curr = next.clone().view(to);
        let (delta, _) = delta::SnapshotDelta::from_pair(&prev, &curr).expect("a delta");
        let rebuilt = delta::SnapshotDelta::apply(&prev, &delta.encode()).expect("applies");
        assert_eq!(rebuilt, curr, "{from:?} -> {to:?}");
        assert_eq!(rebuilt.shared_hash(), rebuilt.hash);
    }
}

#[test]
fn what_areas_do_to_a_hidden_unit_is_not_sent_to_those_it_hides_from() {
    let (_, mut snapshot) = stealth_snapshot();
    let nova = WireSpell::named("test_nova");
    let bolt = WireSpell::named("rift_bolt");
    assert!(SpellId::named("test_nova").spell().area.is_some());
    assert!(SpellId::named("rift_bolt").spell().area.is_none());
    let hit = |actor, target, source| WireEvent::Hit {
        actor,
        target,
        damage: 100,
        source,
        critical: false,
    };
    let dropped = [
        hit(1, 0, WireSource::Spell(nova)),
        hit(1, 0, WireSource::Periodic(nova)),
        WireEvent::AuraApplied {
            actor: 1,
            target: 0,
            spell: nova,
            effect: 0,
            duration_ticks: 30,
        },
        WireEvent::ControlApplied {
            actor: 1,
            target: 0,
            spell: nova,
            control: WireControl::Root,
            duration_ticks: 30,
        },
        WireEvent::Immune {
            actor: 1,
            target: 0,
            source: WireSource::Spell(nova),
        },
    ];
    let kept = [
        // Its own area on a unit it can be seen hitting, and blows that
        // are not an area's.
        hit(0, 1, WireSource::Spell(nova)),
        hit(1, 0, WireSource::Spell(bolt)),
        hit(1, 0, WireSource::Periodic(bolt)),
        hit(3, 0, WireSource::AutoAttack),
    ];
    snapshot.events = dropped
        .iter()
        .chain(&kept)
        .map(|&event| TickEvent { tick: 1, event })
        .collect();
    for event in &dropped {
        assert!(event.reveals(1), "{event:?}");
    }
    for event in &kept {
        assert!(!event.reveals(1), "{event:?}");
    }
    let sent = |viewer| -> Vec<WireEvent> {
        snapshot
            .clone()
            .view(viewer)
            .events
            .iter()
            .map(|item| item.event)
            .collect()
    };
    assert_eq!(sent(Some(1)), kept.to_vec());
    // Its teammate, the enemy within its radius and spectators get all.
    for viewer in [Some(0), Some(2), Some(3), None] {
        assert_eq!(sent(viewer).len(), dropped.len() + kept.len(), "{viewer:?}");
    }
}

#[test]
fn a_stealthed_enemy_beyond_detection_is_sent_hidden_and_the_hash_holds() {
    let (_, snapshot) = stealth_snapshot();
    assert_eq!(snapshot.hidden_from(1), 1);
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        let hidden = view.fighters[0].hidden;
        // Only the far enemy is blind to it; its teammate, the enemy
        // within its radius and spectators see it.
        assert_eq!(hidden, viewer == Some(1), "{viewer:?}");
        if hidden {
            let fighter = &view.fighters[0];
            assert!(fighter.is_hidden_form());
            assert_eq!((fighter.x, fighter.z, fighter.facing), (0, 0, 0));
            assert!(fighter.auras.0.is_empty());
            assert_eq!(fighter.health, snapshot.fighters[0].health);
            assert!(
                view.events.iter().all(|item| !item.event.reveals(1)),
                "{:?}",
                view.events
            );
        }
        // Every recipient checks the same hash from what it was sent.
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded, view);
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
        // The once-a-tick encoding gives each seat the same frame.
        for shared in [Some(&snapshot.events[..]), None] {
            let body = EncodedSnapshotBody::new(
                snapshot.tick,
                snapshot.hash,
                snapshot.result,
                &snapshot.fighters,
                snapshot.scoreboard.as_deref(),
                snapshot.roster.as_ref(),
                shared,
            );
            assert_eq!(
                body.encode_for_seat(viewer, 0, 0, &snapshot.events),
                frame,
                "{viewer:?}"
            );
        }
    }
    // A hidden fighter not in its hidden form is refused.
    let mut forged = snapshot.clone().view(Some(1));
    forged.fighters[0].x = 5;
    let frame = ServerMessage::Snapshot(forged).encode();
    assert!(ServerMessage::decode(&frame).is_err());
    let mut forged = snapshot.view(Some(2));
    forged.fighters[0].hidden = true;
    let frame = ServerMessage::Snapshot(forged).encode();
    assert!(ServerMessage::decode(&frame).is_err());
}

#[test]
fn a_tether_to_a_hidden_unit_is_not_sent_to_those_it_hides_from() {
    // The stealthed fighter 0's bond on its teammate 2, and 2's own link
    // on 0 (ADR 0113).
    let layout = arena_map::colosseum().layout;
    let (arena, _) = stealth_snapshot();
    let mut fighters = arena.fighters().to_vec();
    let link = |spell: &str, caster| arena_sim::auras::Aura {
        spell: SpellId::named(spell),
        effect: 0,
        caster,
        remaining_ticks: 90,
        amount: 0,
    };
    fighters[2].auras.apply(link("test_kinbond", 0));
    fighters[0].auras.apply(link("test_shade_pact", 2));
    let arena = Arena::restore(layout, arena.tick(), fighters, None).unwrap();
    let snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true; 4]);
    let links = |view: &Snapshot, unit: usize| {
        view.fighters[unit]
            .auras
            .0
            .iter()
            .filter(|aura| arena_sim::links::link_of(aura).is_some())
            .count()
    };
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        // The far enemy sees no tether from the hidden unit; the rest see
        // both.
        let blind = viewer == Some(1);
        assert_eq!(links(&view, 2), usize::from(!blind), "{viewer:?}");
        assert_eq!(links(&view, 0), usize::from(!blind), "{viewer:?}");
        let frame = ServerMessage::Snapshot(view.clone()).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
    }
    // A move naming the hidden unit is kept from those it hides from.
    let moved = WireEvent::Transferred {
        actor: 1,
        from: 2,
        to: 0,
        amount: 100,
        kind: WireTransfer::Redirected,
        link: Some(WireSpell::named("test_kinbond")),
    };
    assert!(moved.reveals(1));
    assert!(!moved.reveals(1 << 3));
    // So is a jump to or from it (ADR 0116).
    let jumped = WireEvent::Spread {
        actor: 1,
        from: 2,
        to: 0,
        spell: WireSpell::named("test_fever"),
    };
    assert!(jumped.reveals(1));
    assert!(jumped.reveals(1 << 2));
    assert!(!jumped.reveals(1 << 3));
    // So is a link the hidden unit cast landing, refreshing or ending; its
    // other auras' events and another's links are not.
    let kinbond = WireSpell::named("test_kinbond");
    let landed = |actor, spell| WireEvent::AuraApplied {
        actor,
        target: 2,
        spell,
        effect: 0,
        duration_ticks: 90,
    };
    let ended = |actor, reason| WireEvent::AuraRemoved {
        actor,
        target: 2,
        spell: kinbond,
        effect: 0,
        reason,
    };
    assert!(landed(0, kinbond).reveals(1));
    assert!(ended(0, WireAuraRemoval::Broken).reveals(1));
    assert!(ended(0, WireAuraRemoval::Cancelled).reveals(1));
    assert!(!landed(2, kinbond).reveals(1));
    assert!(!landed(0, WireSpell::named("test_ward")).reveals(1));
    assert!(!landed(0, kinbond).reveals(1 << 3));
}

#[test]
fn a_death_never_lists_an_aura_its_recipient_could_not_see() {
    // ADR 0123: the stealthed fighter 0's bond on its teammate 2 when 2
    // falls (2 itself in plain sight) is a tether to a hidden unit; the far enemy 1 is not sent it,
    // as it was never sent the bond itself. Its other auras and every
    // other recipient's list stay whole.
    let (_, mut snapshot) = stealth_snapshot();
    assert_eq!(snapshot.hidden_from(1), 1);
    let cleared = |actor, spell| WireEvent::AuraCleared {
        actor,
        target: 2,
        spell: WireSpell::named(spell),
        effect: 0,
        remaining_ticks: 60,
    };
    let bond = cleared(0, "test_kinbond");
    let others = [cleared(0, "test_ward"), cleared(3, "blight")];
    assert!(bond.is_valid(&[Class::DEFAULT; 4]));
    assert!(bond.reveals(1));
    assert!(!bond.reveals(1 << 3));
    snapshot.events = std::iter::once(WireEvent::Died {
        actor: 2,
        killer: Some(3),
        source: Some(WireSource::Spell(WireSpell::named("pulse"))),
    })
    .chain([bond])
    .chain(others)
    .map(|event| TickEvent { tick: 1, event })
    .collect();
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        let sent: Vec<WireEvent> = view.events.iter().map(|item| item.event).collect();
        assert_eq!(sent.contains(&bond), viewer != Some(1), "{viewer:?}");
        assert!(
            others.iter().all(|event| sent.contains(event)),
            "{viewer:?}"
        );
        // What the seat is encoded is what it decodes.
        let body = EncodedSnapshotBody::new(
            snapshot.tick,
            snapshot.hash,
            snapshot.result,
            &snapshot.fighters,
            snapshot.scoreboard.as_deref(),
            snapshot.roster.as_ref(),
            Some(&snapshot.events[..]),
        );
        let Ok(ServerMessage::Snapshot(decoded)) =
            ServerMessage::decode(&body.encode_for_seat(viewer, 0, 0, &snapshot.events))
        else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.events, view.events, "{viewer:?}");
    }
    // An aura effect its spell does not leave is refused.
    let forged = WireEvent::AuraCleared {
        actor: 0,
        target: 1,
        spell: WireSpell::named("pulse"),
        effect: 0,
        remaining_ticks: 1,
    };
    assert!(!forged.is_valid(&[Class::DEFAULT; 2]));
    let past = WireEvent::AuraCleared {
        actor: 0,
        target: 2,
        spell: WireSpell::named("blight"),
        effect: 0,
        remaining_ticks: 1,
    };
    assert!(!past.is_valid(&[Class::DEFAULT; 2]));
}

#[test]
fn a_stealthed_fallen_lists_its_cleared_auras_only_to_those_who_saw_it() {
    // ADR 0123: the sim marks each cleared aura with the enemies the fallen
    // was hidden from; they are not sent it, its teammates, the fallen,
    // a near enemy and spectators are.
    let cleared = |concealed_from| ArenaEvent::AuraCleared {
        actor: 2,
        target: 0,
        spell: SpellId::named("blight"),
        effect: 0,
        remaining_ticks: 60,
        concealed_from,
    };
    let wire = WireEvent::AuraCleared {
        actor: 2,
        target: 0,
        spell: WireSpell::named("blight"),
        effect: 0,
        remaining_ticks: 60,
    };
    let hidden = cleared(0b1010);
    for recipient in 0..4 {
        let sent = WireEvent::for_recipient(&hidden, recipient);
        assert_eq!(
            sent,
            (recipient % 2 == 0).then_some(wire),
            "recipient {recipient}"
        );
        assert_eq!(WireEvent::for_recipient(&cleared(0), recipient), Some(wire));
    }
    assert_eq!(WireEvent::for_spectator(&hidden), Some(wire));
    // The world server then encodes per seat rather than one shared list.
    assert!(differs_by_recipient(&[hidden]));
    assert!(!differs_by_recipient(&[cleared(0)]));
    assert!(differs_by_recipient(&[ArenaEvent::Rejected {
        actor: 0,
        reason: arena_sim::arena::Rejection::InvalidTarget,
    }]));
}

#[test]
fn deltas_follow_a_unit_into_and_out_of_hiding() {
    let layout = arena_map::colosseum().layout;
    let (arena, stealthed) = stealth_snapshot();
    // Before: nobody stealthed. After: enemy 1 walks within the radius.
    let mut before = arena.fighters().to_vec();
    before[0].auras = arena_sim::auras::Auras::EMPTY;
    let plain = Arena::restore(layout.clone(), arena.tick(), before, None).unwrap();
    let plain = Snapshot::capture(&plain, 0, Vec::new(), &[true; 4]);
    let mut after = arena.fighters().to_vec();
    after[1].position = Position {
        x: after[0].position.x + 2_000,
        z: after[0].position.z,
    };
    let near = Arena::restore(layout, arena.tick(), after, None).unwrap();
    let near = Snapshot::capture(&near, 0, Vec::new(), &[true; 4]);
    let views = [
        plain.view(Some(1)),
        stealthed.view(Some(1)),
        near.view(Some(1)),
    ];
    assert!(!views[0].fighters[0].hidden);
    assert!(views[1].fighters[0].hidden);
    assert!(!views[2].fighters[0].hidden);
    for pair in views.windows(2) {
        let (delta, _) = delta::SnapshotDelta::from_pair(&pair[0], &pair[1]).expect("a delta");
        assert_ne!(delta.fighters[0].mask & delta::MASK_HIDDEN_FLIP, 0);
        let rebuilt = delta::SnapshotDelta::apply(&pair[0], &delta.encode()).expect("applies");
        assert_eq!(rebuilt, pair[1]);
        assert_eq!(rebuilt.shared_hash(), rebuilt.hash);
    }
}

/// A hidden fighter keeps its build (ADR 0168), as it keeps its class, so
/// every recipient still checks the one shared hash.
#[test]
fn a_hidden_fighters_build_is_sent_and_the_hash_holds() {
    let stats = StatPoints {
        cast_speed: 1,
        crit: 2,
        defense: 3,
        ruin: 0,
    };
    let (arena, _) = stealth_snapshot();
    let mut fighters = arena.fighters().to_vec();
    fighters[0].stats = stats;
    let mut snapshot = Snapshot::capture(&arena, 0, Vec::new(), &[true; 4]);
    snapshot.fighters[0].stats = WireStats(stats);
    snapshot.hash = snapshot.shared_hash();
    assert_eq!(
        snapshot.hash,
        shared_hash(arena.tick(), &fighters, None, None)
    );
    for viewer in [Some(0), Some(1), Some(2), Some(3), None] {
        let view = snapshot.clone().view(viewer);
        assert_eq!(view.fighters[0].hidden, viewer == Some(1));
        assert_eq!(view.fighters[0].stats.0, stats, "{viewer:?}");
        let frame = ServerMessage::Snapshot(view).encode();
        let Ok(ServerMessage::Snapshot(decoded)) = ServerMessage::decode(&frame) else {
            panic!("{viewer:?} decodes");
        };
        assert_eq!(decoded.shared_hash(), snapshot.hash, "{viewer:?}");
    }
}
