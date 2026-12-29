// The compiler's errors out of what dx prints (ADR 0216).

/** `text` without colours. */
// biome-ignore lint/suspicious/noControlCharactersInRegex: that is what they are
export const plain = (text) => text.replace(/\u001b\[[\d;]*m/g, "");

/** The errors in dx's lines of JSON: [{file, line, message}], first first. */
export function faults(lines) {
  const found = [];
  const diagnostic = (one) => {
    if (one?.level !== "error" || !one.spans) return;
    const span = one.spans.find((each) => each.is_primary) ?? one.spans[0];
    // "aborting due to 2 previous errors" has no place.
    if (!span) return;
    const note = span.label ? ` (${span.label})` : "";
    found.push({ file: span.file_name, line: span.line_start, message: `${one.message}${note}` });
  };
  for (const line of lines) {
    let entry;
    try {
      entry = JSON.parse(line);
    } catch {
      continue;
    }
    // A library's come whole in the message, the program's own one by one.
    for (const part of String(entry.message ?? "").split("\n")) {
      const text = part.trim();
      if (!text.startsWith("{")) continue;
      try {
        diagnostic(JSON.parse(text));
      } catch {
        // Not one of the compiler's.
      }
    }
    try {
      diagnostic(JSON.parse(entry.json ?? "null")?.RustcOutput?.message);
    } catch {
      // Nor this.
    }
  }
  const seen = new Set();
  return found.filter((one) => {
    const key = JSON.stringify(one);
    return !seen.has(key) && seen.add(key);
  });
}
