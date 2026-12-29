// Smaller WebAssembly for the page (ADR 0216): without the sections only the
// linker reads. A patch asks the game for as much memory as its file is long.

function* sections(bytes) {
  let at = 8;
  while (at < bytes.length) {
    const start = at;
    const kind = bytes[at++];
    let [size, shift] = [0, 0];
    for (let more = true; more; shift += 7) {
      const byte = bytes[at++];
      size += (byte & 127) * 2 ** shift;
      more = byte > 127;
    }
    const body = at;
    at += size;
    yield { kind, start, body, end: at };
  }
}

function number(bytes, at) {
  let [value, shift] = [0, 0];
  for (let more = true; more; shift += 7) {
    const byte = bytes[at++];
    value += (byte & 127) * 2 ** shift;
    more = byte > 127;
  }
  return [value, at];
}

const named = (bytes, { body }) => {
  const [length, at] = number(bytes, body);
  return [bytes.subarray(at, at + length).toString("latin1"), at + length];
};

/** `bytes` without its custom sections but for those of `keep`. */
export function slim(bytes, keep = ["name"]) {
  const parts = [bytes.subarray(0, 8)];
  let memory = 0;
  for (const section of sections(bytes)) {
    if (section.kind === 0) {
      const [name, at] = named(bytes, section);
      // What a side module needs of memory, zeros included: its first part.
      if (name === "dylink.0" && bytes[at] === 1) memory = number(bytes, number(bytes, at + 1)[1])[0];
      if (!keep.includes(name)) continue;
    }
    parts.push(bytes.subarray(section.start, section.end));
  }
  const made = Buffer.concat(parts);
  if (made.length >= memory) return made;
  // `subsecond` takes the file's length for the memory it needs: pad it.
  const size = memory - made.length;
  const pad = Buffer.alloc(size + 7);
  pad[0] = 0;
  for (let k = 0, left = size + 1; k < 5; k++, left = Math.floor(left / 128)) pad[k + 1] = (left & 127) | (k < 4 ? 128 : 0);
  return Buffer.concat([made, pad]);
}

/** Every function of a patch that can be called by address: its name to its
 * place among the patch's own. Names two functions share are left out. */
export function functions(bytes) {
  const slots = [];
  const names = new Map();
  for (const section of sections(bytes)) {
    if (section.kind === 9) {
      let [count, at] = number(bytes, section.body);
      for (; count > 0; count--) {
        // The one kind a patch has: from the start of its own part of the table.
        if (bytes[at] !== 0) throw new Error(`an element segment of kind ${bytes[at]}`);
        let first = 0;
        if (bytes[at + 1] === 0x41) [first, at] = number(bytes, at + 2);
        else [, at] = number(bytes, at + 2);
        let length;
        [length, at] = number(bytes, at + 1);
        for (let k = 0; k < length; k++) [slots[first + k], at] = number(bytes, at);
      }
    } else if (section.kind === 0) {
      let [name, at] = named(bytes, section);
      if (name !== "name") continue;
      while (at < section.end) {
        const kind = bytes[at];
        let size;
        [size, at] = number(bytes, at + 1);
        const end = at + size;
        if (kind === 1) {
          let count;
          [count, at] = number(bytes, at);
          for (; count > 0; count--) {
            let [index, length] = [0, 0];
            [index, at] = number(bytes, at);
            [length, at] = number(bytes, at);
            names.set(index, bytes.subarray(at, at + length).toString("latin1"));
            at += length;
          }
        }
        at = end;
      }
    }
  }
  const found = new Map();
  const twice = new Set();
  slots.forEach((index, slot) => {
    const name = names.get(index);
    if (name === undefined) return;
    if (found.has(name)) twice.add(name);
    else found.set(name, slot);
  });
  for (const name of twice) found.delete(name);
  return found;
}
