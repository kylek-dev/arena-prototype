//! Class guides in general; each class's own is in its file.

use super::*;

/// The class guide (ADR 0124): a playable class's guide is complete, every
/// part within its length, and the fixture's guide reaches the data whole.
#[test]
fn a_class_guide_is_complete_and_short() {
    let data = fixture();
    let guide = &data.classes()[PD].guide;
    assert_eq!(guide.role, "A synthetic role.");
    assert_eq!(guide.burst, "A synthetic burst window.");
    assert_eq!(guide.counterplay, ["A synthetic counter"]);
    assert!(!guide.checked);
    let long_text = format!("opener = \"{}\"", "a".repeat(MAX_GUIDE_TEXT_CHARS + 1));
    let at_most = format!("opener = \"{}\"", "a".repeat(MAX_GUIDE_TEXT_CHARS));
    let long_point = format!(
        "strengths = [\"{}\"]",
        "a".repeat(MAX_GUIDE_POINT_CHARS + 1)
    );
    let too_many = format!(
        "weaknesses = [{}]",
        ["\"a\""; MAX_GUIDE_POINTS + 1].join(", ")
    );
    let cases: [(&str, &str, &[&str]); 9] = [
        // Every part of a playable class's guide is there.
        (
            "role = \"A synthetic role.\"\n",
            "",
            &["class `plaguedoctor`", "`guide.role` is empty"],
        ),
        (
            "reset = \"A synthetic reset.\"",
            "reset = \"\"",
            &["`guide.reset` is empty"],
        ),
        (
            "counterplay = [\"A synthetic counter\"]",
            "counterplay = []",
            &["`guide.counterplay` is empty"],
        ),
        // Short enough for the screen.
        (
            "opener = \"A synthetic opener.\"",
            &long_text,
            &["`guide.opener` is longer than 240 characters"],
        ),
        (
            "strengths = [\"A synthetic strength\"]",
            &long_point,
            &["`guide.strengths` has a point longer than 100 characters"],
        ),
        (
            "weaknesses = [\"A synthetic weakness\"]",
            &too_many,
            &["`guide.weaknesses` lists 5, at most 4 are allowed"],
        ),
        (
            "strengths = [\"A synthetic strength\"]",
            "strengths = [\"A synthetic strength\", \" \"]",
            &["`guide.strengths` has an empty point"],
        ),
        // No stray parts or tables.
        (
            "reset = \"A synthetic reset.\"",
            "reset = \"A synthetic reset.\"\nmidgame = \"x\"",
            &["unknown field `midgame`"],
        ),
        ("[guide]\n", "[notes]\n", &["unknown field `notes`"]),
    ];
    for (from, to, parts) in cases {
        assert_error(&with_class(PD, from, to), parts);
    }
    // The longest text loads.
    let mut texts = FIXTURE_CLASSES.map(str::to_owned);
    texts[PD] = edit(&texts[PD], "opener = \"A synthetic opener.\"", &at_most);
    load(FIXTURE_COMBAT, [&texts[PD], &texts[TEST]]).expect("240 characters are allowed");
}

/// A class whose kit is not built yet (`playable = false`) may leave its
/// guide for Phase 3 to fill, but cannot say it was checked against a kit.
#[test]
fn an_unbuilt_class_guide_may_wait_but_is_never_checked() {
    let data = load_with_extra(&class_with_abilities(1)).expect("a partial guide loads");
    let riftcaller = data.classes().last().expect("the extra class");
    assert_eq!(riftcaller.guide.role, "synthetic");
    assert!(riftcaller.guide.opener.is_empty());
    let checked = class_with_abilities(1).replacen(
        "[guide]\nrole = \"synthetic\"\n",
        "[guide]\nrole = \"synthetic\"\nchecked = true\n",
        1,
    );
    assert_error(
        &load_with_extra(&checked).expect_err("checked without a kit"),
        &["class `riftcaller`", "`guide.checked`"],
    );
}

/// Every shipped roster class has its guide written from its class file
/// (ADR 0124: authored ahead of the kits, so Phase 3 checks rather than
/// writes it), and only the test classes and the kits whose step f checked
/// their guide (the Gladiator and the Nightblade, 2026-12-13; the
/// Sunwarden, the Necromancer, the Riftcaller and the PlagueDoctor,
/// 2026-12-14) say it was checked.
#[test]
fn every_shipped_class_has_a_complete_guide() {
    let data = CombatData::embedded();
    for class in data.classes() {
        let guide = &class.guide;
        for (name, text) in guide.texts() {
            assert!(!text.trim().is_empty(), "{}: guide.{name}", class.id);
        }
        for (name, points) in guide.lists() {
            assert!(!points.is_empty(), "{}: guide.{name}", class.id);
        }
        let checked = class.id == "test"
            || class.fixture
            || class.id == "gladiator"
            || class.id == "nightblade"
            || class.id == "sunwarden"
            || class.id == "necromancer"
            || class.id == "riftcaller"
            || class.id == "plaguedoctor"
            || class.id == "bloodbinder"
            || class.id == "tidesinger"
            || class.id == "wildkeeper";
        assert_eq!(guide.checked, checked, "{}: guide.checked", class.id);
    }
}
