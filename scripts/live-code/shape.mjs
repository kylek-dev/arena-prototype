// What a change of Rust source means for the game that runs (ADR 0216).
// Changed functions can be swapped while it runs; a type whose layout changed
// cannot: what lies in memory was made by the old one. This reads the items of
// a file without understanding Rust any deeper, and errs on the careful side.

/** The words of a Rust source with their lines; comments are left out. */
export function tokens(text) {
  const found = [];
  let line = 1;
  let at = 0;
  const take = (end) => {
    const word = text.slice(at, end);
    found.push({ word, line });
    for (const c of word) if (c === "\n") line++;
    at = end;
  };
  while (at < text.length) {
    const c = text[at];
    if (c === "\n") line++;
    if (/\s/.test(c)) at++;
    else if (text.startsWith("//", at)) {
      const end = text.indexOf("\n", at);
      at = end < 0 ? text.length : end;
    } else if (text.startsWith("/*", at)) {
      let deep = 0;
      do {
        if (text.startsWith("/*", at)) (deep++, (at += 2));
        else if (text.startsWith("*/", at)) (deep--, (at += 2));
        else if (text[at++] === "\n") line++;
      } while (deep > 0 && at < text.length);
    } else {
      const rest = text.slice(at, at + 40);
      const raw = /^(?:b|c)?r(#*)"/.exec(rest);
      if (raw) {
        const end = text.indexOf(`"${raw[1]}`, at + raw[0].length);
        take(end < 0 ? text.length : end + 1 + raw[1].length);
      } else if (/^[bc]?"/.test(rest)) {
        let end = text.indexOf('"', at) + 1;
        while (end < text.length && text[end] !== '"') end += text[end] === "\\" ? 2 : 1;
        take(Math.min(end + 1, text.length));
      } else {
        // A character, a lifetime, a name, a number, or a single sign.
        const word =
          /^b?'(?:\\(?:u\{[^}]*\}|x..|.)|[^\\'\u{10000}-\u{10ffff}]|[\u{10000}-\u{10ffff}])'/u.exec(rest) ??
          /^'\w+/.exec(rest) ??
          /^(?:r#)?[\p{L}_][\p{L}\p{N}_]*/u.exec(text.slice(at, at + 200)) ??
          /^\d[\w]*(?:\.\d[\w]*)?/.exec(rest) ??
          /^(?:->|=>|::)/.exec(rest) ?? [c];
        take(at + word[0].length);
      }
    }
  }
  return found;
}

const OPEN = { "(": ")", "[": "]", "{": "}" };
const said = (words) => words.map(({ word }) => word).join(" ");

/** The index after the bracket that closes the one at `at`. */
function closed(words, at) {
  let deep = 0;
  for (; at < words.length; at++) {
    if (OPEN[words[at].word]) deep++;
    else if (")]}".includes(words[at].word) && --deep === 0) return at + 1;
  }
  return at;
}

/** Where the first of `ends` stands outside any bracket. */
function next(words, at, ends) {
  while (at < words.length && !ends.includes(words[at].word)) {
    at = OPEN[words[at].word] ? closed(words, at) : at + 1;
  }
  return at;
}

const KINDS = ["struct", "enum", "union", "type", "static", "const", "fn", "trait", "impl", "mod", "use", "macro_rules", "thread_local"];
const BEFORE = ["pub", "unsafe", "async", "extern", "default", "auto", "safe"];
const ASKS_THE_WORLD =
  /\b(?:Res|ResMut|Query|Single|Populated|Commands|Local|MessageReader|MessageWriter|MessageMutator|World|DeferredWorld|NonSend|NonSendMut|ParamSet|On|RemovedComponents|Gizmos)\b/;

/** What a file declares: name to {kind, text, line}. */
export function shape(text) {
  const items = new Map();
  const words = tokens(text);
  const put = (name, kind, part, line, more = {}) => {
    let key = `${kind} ${name}`;
    // Two of one name: in different `cfg`s, or impls alike but for their bounds.
    while (items.has(key)) key += "'";
    items.set(key, { name, kind, text: said(part), line, ...more });
  };
  /** Declarations inside a function are declarations all the same. */
  const inside = (body, where) => {
    for (let k = 0; k < body.length; k++) {
      const { word } = body[k];
      const named = /^[\p{L}_]/u.test(body[k + 1]?.word ?? "");
      if (["struct", "enum", "union"].includes(word) && named) {
        const end = next(body, k, ["{", ";"]);
        const stop = body[end]?.word === "{" ? closed(body, end) : end + 1;
        put(`${where}::${body[k + 1].word}`, "layout", body.slice(k, stop), body[k].line);
        k = stop - 1;
      }
    }
  };
  const read = (from, to, where) => {
    let at = from;
    while (at < to) {
      const start = at;
      let test = false;
      while (words[at]?.word === "#") {
        const open = words[at + 1]?.word === "!" ? at + 2 : at + 1;
        const end = closed(words, open);
        test ||= /^\[ (?:cfg \( test|test\b)/.test(said(words.slice(open, end)));
        at = end;
      }
      const head = at;
      while (BEFORE.includes(words[at]?.word) || (words[at]?.word === "const" && ["fn", "unsafe", "async", "extern"].includes(words[at + 1]?.word))) {
        at++;
        if (words[at]?.word === "(") at = closed(words, at);
        else if (words[at]?.word.startsWith('"')) at++;
      }
      const kind = words[at]?.word;
      const { line } = words[at] ?? words[start] ?? { line: 0 };
      if (!KINDS.includes(kind)) {
        // `extern "C" { .. }`, a macro's call, or what this does not know.
        const end = Math.min(next(words, at, [";", "{"]), to);
        at = words[end]?.word === "{" ? closed(words, end) : end + 1;
        if (at > start && !test) put(`${where}line`, "other", words.slice(start, Math.min(at, to)), line);
        at = Math.max(at, start + 1);
        continue;
      }
      const name = where + (words[at + 1]?.word ?? "");
      if (kind === "fn" || kind === "mod" || kind === "trait" || kind === "impl" || kind === "struct" || kind === "enum" || kind === "union") {
        const open = next(words, at, ["{", ";"]);
        const block = words[open]?.word === "{";
        const end = Math.min(block ? closed(words, open) : open + 1, to);
        if (!test) {
          if (kind === "fn") {
            const [head_, body] = [words.slice(head, open), words.slice(open, end)];
            const params = said(head_);
            const app = /& (?:'\w+ )?mut (?:\w+ :: )*(?:App|SubApp)\b/.test(params);
            put(name, "fn", words.slice(start, end), line, {
              // The names of parameters may change, and so may the rest of a
              // plain function: its callers are compiled anew with it.
              system: ASKS_THE_WORLD.test(params)
                ? params.replace(/(?:\bmut )?\b\w+ :(?! :)/g, ":").replace(/^.*?\bfn /, "")
                : undefined,
              start: app || undefined,
              body: said(body),
            });
            inside(body, name);
          } else if (kind === "impl" || kind === "trait" || kind === "mod") {
            const header = kind === "impl" ? said(words.slice(at, open)) : `${kind} ${words[at + 1]?.word}`;
            if (block) read(open + 1, end - 1, `${where}${header}::`);
            if (kind === "trait") {
              // The order and types of its functions make a `dyn`'s table.
              const heads = [...items].filter(([, item]) => item.name.startsWith(`${where}${header}::`) && item.kind === "fn");
              put(name, "layout", [{ word: heads.map(([, item]) => item.text.slice(0, item.text.length - item.body.length)).join("\n") }], line);
            }
          } else put(name, "layout", words.slice(start, end), line);
        }
        at = end;
        continue;
      }
      const end = kind === "macro_rules" || kind === "thread_local" ? closed(words, next(words, at, ["{", "("])) : next(words, at, [";"]) + 1;
      const part = words.slice(start, Math.min(end, to));
      if (!test) {
        if (kind === "macro_rules") {
          const body = said(part);
          put(where + (words[at + 2]?.word ?? ""), /\b(?:struct|enum|union|static)\b/.test(body) ? "layout" : "other", part, line);
        } else if (kind === "thread_local") put(`${where}thread_local`, "static", part, line);
        else if (kind === "use") put(`${where}use`, "use", part, line);
        else {
          const mut = words[at + 1]?.word === "mut" ? 2 : 1;
          put(where + (words[at + mut]?.word ?? ""), kind === "type" ? "layout" : kind, part, line);
        }
      }
      at = end;
    }
  };
  read(0, words.length, "");
  // What runs once, as the game starts.
  const starting = new Set();
  for (const { text: all } of items.values()) {
    for (const [, list] of all.matchAll(/add_systems \( (?:Pre|Post)?Startup ,([^;]*)/g)) {
      for (const [name] of list.matchAll(/\b[a-z_]\w*\b(?= [,)]| \.)/g)) starting.add(name);
    }
  }
  for (const item of items.values()) {
    if (item.kind === "fn" && starting.has(item.name)) item.start = true;
  }
  return items;
}

const NAMES = /\b[\p{L}_][\p{L}\p{N}_]*\b/gu;

/** Why the running game cannot take the step from the files `old` to `now`
 * (path to shape): [{file, line, what, why}], empty when it can. */
export function reasons(old, now) {
  const found = [];
  const changed = [];
  for (const file of new Set([...old.keys(), ...now.keys()])) {
    const [before, after] = [old.get(file) ?? new Map(), now.get(file) ?? new Map()];
    if (before === after) continue;
    for (const [key, item] of after) {
      const was = before.get(key);
      if (was?.text !== item.text) changed.push({ file, was, item });
    }
  }
  // Numbers a type's size hangs on, through other numbers too.
  const sizes = new Set();
  const constants = [];
  for (const items of now.values()) {
    for (const { kind, name, text } of items.values()) {
      if (kind === "layout") for (const [word] of text.matchAll(NAMES)) sizes.add(word);
      if (kind === "const") constants.push([name.split("::").at(-1), text]);
    }
  }
  for (let grew = true; grew; ) {
    grew = false;
    for (const [name, text] of constants) {
      if (!sizes.has(name)) continue;
      for (const [word] of text.matchAll(NAMES)) if (!sizes.has(word)) grew = Boolean(sizes.add(word));
    }
  }
  // A static is none of them: each patch brings its own, at its first value.
  for (const { file, was, item } of changed) {
    // Nothing in memory is of a type or a function that is new.
    if (!was) continue;
    const say = (what, why) => found.push({ file, line: item.line, what, why });
    const name = item.name.split("::").at(-1);
    if (item.kind === "layout") say(name, "its shape in memory changed");
    else if (item.kind === "const" && sizes.has(name)) say(name, "a type's size may hang on it");
    else if (item.kind === "fn" && (item.system ?? "") !== (was.system ?? "")) say(name, "it asks for other data than when it was registered");
    else if (item.kind === "fn" && item.start) say(name, "it runs only as the game starts");
  }
  return found;
}
