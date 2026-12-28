//! The files of `assets/data/visuals/` read as one (ADR 0213): their texts
//! stand one after the other, each under a line with its path
//! ([`join::MARK`]), and what is wrong is told with the file and the line
//! it stands in.
use serde::de::DeserializeOwned;
use toml::{Table, Value};

use super::registry::PATH;

pub(crate) mod join;

/// One file of the joined text.
#[derive(Clone, Copy)]
pub(crate) struct Part<'a> {
    pub path: &'a str,
    pub text: &'a str,
    /// Where `text` begins in the whole.
    at: usize,
}

/// The files `text` is made of; one without marks is a single file.
pub(crate) fn parts(text: &str) -> Vec<Part<'_>> {
    let mut parts = vec![Part {
        path: PATH,
        text: "",
        at: 0,
    }];
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let end = at + line.len();
        if let Some(path) = line.strip_prefix(join::MARK) {
            parts.push(Part {
                path: path.trim_end(),
                text: "",
                at: end,
            });
        } else if let Some(part) = parts.last_mut() {
            part.text = &text[part.at..end];
        }
        at = end;
    }
    for part in &mut parts {
        // The one `joined` put after it.
        part.text = part.text.strip_suffix('\n').unwrap_or(part.text);
    }
    parts.retain(|part| !part.text.is_empty());
    parts
}

/// Reads the joined `text`, or says what is wrong and in which file.
pub(crate) fn parse<T: DeserializeOwned>(text: &str) -> Result<T, String> {
    for part in parts(text) {
        // It would go into the last table of the file before.
        if let Some((line, first)) = lines(part.text).find(|(_, line)| !blank(line))
            && !first.starts_with('[')
        {
            return Err(format!(
                "{}:{line}: `{first}` stands in no table; a file starts with a `[table]`",
                part.path
            ));
        }
    }
    toml::from_str(text).map_err(|error| explain(text, &error))
}

/// `error`, one the checks of the registry tell as "`PATH`: `a.b.c` ...",
/// with the file and the line of what it is about, where that is written.
pub(crate) fn place(text: &str, error: String) -> String {
    let Some(said) = error
        .strip_prefix(PATH)
        .and_then(|said| said.strip_prefix(": "))
    else {
        return error;
    };
    let about: Vec<&str> = said
        .split('`')
        .nth(1)
        .unwrap_or_default()
        .split('.')
        .map(|key| key.split('[').next().unwrap_or_default())
        .collect();
    parts(text)
        .iter()
        .find_map(|part| {
            Some(format!(
                "{}:{}: {said}",
                part.path,
                find(part.text, &about)?
            ))
        })
        .unwrap_or(error)
}

fn explain(text: &str, error: &toml::de::Error) -> String {
    let parts = parts(text);
    // One left open is only noticed in the file after it, so each alone.
    let mut tables = Vec::new();
    for part in &parts {
        match toml::from_str::<Table>(part.text) {
            Ok(table) => tables.push((part, table)),
            Err(error) => return told(part, error.span().map(|span| span.start), &error),
        }
    }
    for (k, (part, table)) in tables.iter().enumerate() {
        for (before, other) in &tables[..k] {
            let mut path = Vec::new();
            if clash((before.text, other), (part.text, table), &mut path) {
                let line = |part: &Part| find(part.text, &path).unwrap_or(1);
                return format!(
                    "{}:{}: `{}` is already in {}:{}",
                    part.path,
                    line(part),
                    path.join("."),
                    before.path,
                    line(before)
                );
            }
        }
    }
    let at = error.span().map(|span| span.start);
    let part = parts
        .iter()
        .rev()
        .find(|part| at.is_some_and(|at| part.at <= at));
    match part {
        Some(part) => told(part, at.map(|at| at - part.at), error),
        None => format!("{PATH}: {}", error.message()),
    }
}

/// `error` at byte `at` of `part`, with the line that stands there.
fn told(part: &Part, at: Option<usize>, error: &toml::de::Error) -> String {
    let at = at.unwrap_or(0).min(part.text.len());
    let line = part.text.as_bytes()[..at]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count();
    let stands = part.text.lines().nth(line).unwrap_or_default();
    format!(
        "{}:{}: {}\n{stands}",
        part.path,
        line + 1,
        error.message().trim_end()
    )
}

/// Whether two files define the same table or key; `path` is then where.
fn clash<'a>(a: (&str, &'a Table), b: (&str, &'a Table), path: &mut Vec<&'a str>) -> bool {
    for (key, there) in b.1 {
        let Some(here) = a.1.get(key) else {
            continue;
        };
        path.push(key);
        let found = match (here, there) {
            (Value::Table(here), Value::Table(there)) => {
                let (one, two) = (headed(a.0, path), headed(b.0, path));
                // Each may write tables within it, but only one the table.
                matches!((one, two), (Headed::Not, _) | (_, Headed::Not))
                    || one == Headed::Itself && two == Headed::Itself
                    || clash((a.0, here), (b.0, there), path)
            }
            _ => true,
        };
        if found {
            return true;
        }
        path.pop();
    }
    false
}

#[derive(Clone, Copy, PartialEq)]
enum Headed {
    /// It has a heading of its own.
    Itself,
    /// Only tables within it have.
    Within,
    /// It is written as a value.
    Not,
}

fn headed(text: &str, path: &[&str]) -> Headed {
    let path = path.join(".");
    let mut found = Headed::Not;
    for (_, line) in lines(text) {
        match heading(line).and_then(|heading| heading.strip_prefix(path.as_str())) {
            Some("") => return Headed::Itself,
            Some(rest) if rest.starts_with('.') => found = Headed::Within,
            _ => {}
        }
    }
    found
}

/// The line in `text` of the key `path` names, or of the nearest thing
/// above it that is written on a line of its own; `None` without its table.
fn find(text: &str, path: &[&str]) -> Option<usize> {
    (1..=path.len()).rev().find_map(|depth| {
        let table = path[..depth].join(".");
        let mut section = lines(text).skip_while(|(_, line)| heading(line) != Some(&table));
        let (head, _) = section.next()?;
        let key = path.get(depth).and_then(|key| {
            section
                .take_while(|(_, line)| heading(line).is_none())
                .find(|(_, line)| {
                    line.strip_prefix(key)
                        .is_some_and(|rest| rest.trim_start().starts_with('='))
                })
        });
        Some(key.map_or(head, |(line, _)| line))
    })
}

fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().map(|(k, line)| (k + 1, line))
}

fn blank(line: &str) -> bool {
    let line = line.trim_start();
    line.is_empty() || line.starts_with('#')
}

/// `a.b` of the line `[a.b]`.
fn heading(line: &str) -> Option<&str> {
    let (name, rest) = line.strip_prefix('[')?.split_once(']')?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    (blank(rest) && !name.is_empty() && name.chars().all(plain)).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spell_vfx::registry::{EMBEDDED, Registry};
    use arena_sim::data::CombatData;

    fn whole(parts: &[(&str, &str)]) -> String {
        parts
            .iter()
            .map(|(path, text)| format!("{}{path}\n{text}\n", join::MARK))
            .collect()
    }

    fn refused(parts: &[(&str, &str)]) -> String {
        parse::<Table>(&whole(parts)).unwrap_err()
    }

    /// The shipped files with `text` put in the place of `from` in one.
    fn edited(from: &str, to: &str) -> Vec<String> {
        assert_eq!(EMBEDDED.matches(from).count(), 1, "{from}");
        Registry::parse(&EMBEDDED.replacen(from, to, 1), CombatData::embedded()).unwrap_err()
    }

    /// The line of `part` that starts with `line`.
    fn line(path: &str, line: &str) -> String {
        let parts = parts(EMBEDDED);
        let part = parts.iter().find(|part| part.path.ends_with(path)).unwrap();
        let (k, _) = lines(part.text)
            .find(|(_, text)| text.starts_with(line))
            .unwrap();
        format!("{}:{k}: ", part.path)
    }

    #[test]
    fn every_file_of_the_folder_is_built_in() {
        let root = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        assert_eq!(EMBEDDED, join::joined(&root.join(PATH), PATH).unwrap());
        assert!(parts(EMBEDDED).len() > 40);
        for part in parts(EMBEDDED) {
            assert_eq!(
                part.text,
                std::fs::read_to_string(root.join(part.path)).unwrap()
            );
        }
    }

    #[test]
    fn a_table_or_key_in_two_files_is_refused_naming_both() {
        for (a, b, error) in [
            (
                "[x.a]\nk = 1",
                "# c\n[x.a]\nl = 1",
                "b:2: `x.a` is already in a:1",
            ),
            ("[x]\nk = 1", "[x]\nk = 1", "b:1: `x` is already in a:1"),
            (
                "[x]\nl = 1\na = { k = 1 }",
                "[x.a]\nl = 1",
                "b:1: `x.a` is already in a:3",
            ),
            ("[x.a]\nk = 1", "[x]\na = 2", "b:2: `x.a` is already in a:1"),
        ] {
            assert_eq!(refused(&[("a", a), ("b", b)]), error);
        }
        // What stands between them is not named.
        let apart = [("a", "[x]\nk = 1"), ("b", "[y]"), ("c", "[x]")];
        assert_eq!(refused(&apart), "c:1: `x` is already in a:1");
        // A table's own tables may stand in other files.
        let shared = [("a", "[x]\nk = 1"), ("b", "[x.a]\nk = 1"), ("c", "[x.b]")];
        assert!(parse::<Table>(&whole(&shared)).is_ok());
        // The same in the shipped files.
        let errors = edited("[fx.vein-hook]", "[fx.rift-bolt]");
        let first = line("bloodbinder/damage.toml", "[fx.vein-hook]");
        let second = line("riftcaller/damage.toml", "[fx.rift-bolt]");
        assert_eq!(
            errors,
            [format!(
                "{second}`fx.rift-bolt` is already in {}",
                first.trim_end_matches(": ")
            )]
        );
    }

    #[test]
    fn a_broken_file_is_named_with_its_line() {
        let good = "[x]\nk = 1";
        let broken = refused(&[("a", good), ("b", "[y]\n\nk = = 1"), ("c", "[z]")]);
        assert!(broken.starts_with("b:3: "), "{broken}");
        // Left open: only the next file's first line is wrong to a parser.
        let open = refused(&[("a", good), ("b", "[y]\nk = [1,"), ("c", "[z]")]);
        assert!(open.starts_with("b:"), "{open}");
        // Its key would go into the table before.
        let loose = refused(&[("a", good), ("b", "# c\nl = 1\n[y]")]);
        assert!(
            loose.starts_with("b:2: `l = 1` stands in no table"),
            "{loose}"
        );
    }

    #[test]
    fn what_the_checks_refuse_is_named_with_its_file_and_line() {
        // No such field, a wrong value, and a name nothing has.
        let fangs = "[fx.twinfang-cut]\n";
        let errors = edited(fangs, &format!("{fangs}rolle = 1\n"));
        let at = line("nightblade/blades.toml", "[fx.twinfang-cut]");
        let next = |at: &str| {
            let (path, line) = at.trim_end_matches(": ").rsplit_once(':').unwrap();
            format!("{path}:{}: ", line.parse::<usize>().unwrap() + 1)
        };
        assert!(errors[0].starts_with(&next(&at)), "{errors:?}");
        let errors = edited("swing = \"gladiator-arc\"", "swing = \"no-look\"");
        let at = line("visuals/weapons.toml", "swing = \"gladiator-arc\"");
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with(&format!("{at}`classes.gladiator.swing`"))),
            "{errors:?}"
        );
        let errors = edited("[emitters.gw-snow-well]", "[emitters.gw-snow-wel]");
        let at = line("infusions/rime-whisper.toml", "shed = ");
        assert!(errors.iter().any(|e| e.starts_with(&at)), "{errors:?}");
        // One about nothing that is written keeps the folder's name.
        let error = format!("{PATH}: no glow `glow-none`");
        assert_eq!(place(EMBEDDED, error.clone()), error);
    }
}
