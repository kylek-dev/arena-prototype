//! Checks of icon and visual ids.

use super::*;

/// Whether `id` is a valid icon id (ADR 0120): 1 to [`MAX_ICON_ID_CHARS`]
/// lowercase ASCII letters and digits in words joined by single hyphens,
/// starting with a letter, so it names a file on every system.
pub fn is_icon_id(id: &str) -> bool {
    id.len() <= MAX_ICON_ID_CHARS
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.split('-').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

/// Whether `id` is a valid spell visual id (ADR 0122): an icon id's form
/// ([`is_icon_id`]), at most [`MAX_VFX_ID_CHARS`].
pub fn is_vfx_id(id: &str) -> bool {
    id.len() <= MAX_VFX_ID_CHARS && is_icon_id(id)
}

/// Checks the icon ids of the data (ADR 0120): an ability's, a passive's,
/// a weapon attack's and a class emblem's, each well formed and one
/// thing's alone, and present on every ability and passive of a playable
/// roster class and every shared ability, which players see on their bars
/// and in the class guide. The test classes' abilities and passives may go
/// without (a text symbol stands in); an emblem is optional.
pub(super) fn validate_icons(
    classes: &[(&str, ClassData)],
    (combat_path, shared): (&str, &[AbilityData]),
    errors: &mut Vec<String>,
) {
    // Every icon the data names (ADR 0120): where it is, the field that
    // names it, its id and whether it is required. Abilities, passives and
    // emblems are checked here; a weapon attack's icon is checked for its
    // form with the attack (`check_attack`) and only joins the uniqueness
    // check here.
    struct Named<'a> {
        at: String,
        field: &'static str,
        icon: Option<&'a str>,
        required: bool,
    }
    let mut named: Vec<Named<'_>> = Vec::new();
    for (path, class) in classes {
        let required = class.playable && Class::from_id(&class.id).is_some_and(Class::on_roster);
        for ability in &class.abilities {
            named.push(Named {
                at: format!("{path}: class `{}` ability `{}`", class.id, ability.id),
                field: "icon_id",
                icon: ability.icon_id.as_deref(),
                // A passive's hidden ability (`passive = true`) may name
                // none: it shows its passive's icon.
                required: required && !ability.passive,
            });
        }
        for passive in &class.passives {
            named.push(Named {
                at: format!("{path}: class `{}` passive `{}`", class.id, passive.id),
                field: "icon_id",
                icon: passive.icon_id.as_deref(),
                required,
            });
        }
        if let Some(attack) = &class.attack
            && attack.weapon
            && let Some(icon) = attack.icon_id.as_deref()
            && is_icon_id(icon)
        {
            named.push(Named {
                at: format!("{path}: class `{}` weapon attack", class.id),
                field: "attack.icon_id",
                icon: Some(icon),
                required: false,
            });
        }
        named.push(Named {
            at: format!("{path}: class `{}` emblem", class.id),
            field: "emblem",
            icon: class.emblem.as_deref(),
            required: false,
        });
    }
    for ability in shared {
        named.push(Named {
            at: format!("{combat_path}: shared ability `{}`", ability.id),
            field: "icon_id",
            icon: ability.icon_id.as_deref(),
            required: true,
        });
    }
    let mut seen: BTreeMap<&str, String> = BTreeMap::new();
    for Named {
        at,
        field,
        icon,
        required,
    } in named
    {
        let Some(icon) = icon else {
            if required {
                errors.push(format!(
                    "{at}: `{field}` is missing (every ability and passive of a playable roster class, and every shared ability, names its painted icon)"
                ));
            }
            continue;
        };
        if !is_icon_id(icon) {
            errors.push(format!(
                "{at}: `{field}` `{icon}` must be lowercase letters and digits in words joined by single hyphens, starting with a letter, at most {MAX_ICON_ID_CHARS} characters"
            ));
            continue;
        }
        if let Some(other) = seen.get(icon) {
            errors.push(format!(
                "{at}: `{field}` `{icon}` is already the icon of {other}"
            ));
            continue;
        }
        seen.insert(icon, at);
    }
    // A toggle's icon (ADR 0146) is one the data already paints: no new
    // art enters the icon pipeline through it.
    let abilities = classes
        .iter()
        .flat_map(|(path, class)| class.abilities.iter().map(move |ability| (*path, ability)))
        .chain(shared.iter().map(|ability| (combat_path, ability)));
    for (path, ability) in abilities {
        if let Some(icon) = ability.toggle.as_ref().and_then(|t| t.icon_id.as_deref())
            && is_icon_id(icon)
            && !seen.contains_key(icon)
        {
            errors.push(format!(
                "{path}: ability `{}`: `toggle.icon_id` `{icon}` is not an icon the data paints",
                ability.id
            ));
        }
    }
}
