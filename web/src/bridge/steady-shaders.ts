/**
 * The engine's shader linker writes the same declarations in another order on
 * every visit (its sets of names go by memory address). To the browser each
 * text is then a new shader, so nothing it or the graphics driver kept from
 * the last visit ever fits, and all of them are compiled again (ADR 0234).
 *
 * WGSL gives no meaning to the order of a module's declarations. Here each
 * module is put into one fixed order before the browser sees it.
 *
 * Call before the engine starts. Without WebGPU there is nothing to do.
 */
export function steadyShaders(
  device: { prototype: object } | undefined = (globalThis as { GPUDevice?: { prototype: object } })
    .GPUDevice,
): void {
  const prototype = device?.prototype as
    | { createShaderModule?: (descriptor: { code: string }) => unknown }
    | undefined;
  const create = prototype?.createShaderModule;
  if (!prototype || !create) return;
  prototype.createShaderModule = function (descriptor) {
    return create.call(this, { ...descriptor, code: inFixedOrder(descriptor.code) });
  };
}

/** Directives have to stay in front of everything else. */
const DIRECTIVE = /^(?:enable|requires|diagnostic)\b/;

/**
 * The module with its declarations sorted by their text. One with comments
 * or anything else this does not read comes back as it was: the linker
 * leaves none, and a wrong cut would break the shader.
 */
export function inFixedOrder(code: string): string {
  if (code.includes("//") || code.includes("/*")) return code;
  const directives: string[] = [];
  const declarations: string[] = [];
  let depth = 0;
  let start = 0;
  const cut = (end: number) => {
    const text = code.slice(start, end).trim();
    start = end;
    if (text && text !== ";") (DIRECTIVE.test(text) ? directives : declarations).push(text);
  };
  for (let at = 0; at < code.length; at++) {
    switch (code.charCodeAt(at)) {
      case 0x7b: // {
      case 0x28: // (
      case 0x5b: // [
        depth++;
        break;
      case 0x29: // )
      case 0x5d: // ]
        depth--;
        break;
      case 0x7d: // }
        if (--depth === 0) cut(at + 1);
        break;
      case 0x3b: // ;
        if (depth === 0) cut(at + 1);
        break;
    }
    if (depth < 0) return code;
  }
  if (depth !== 0 || code.slice(start).trim()) return code;
  return [...directives, ...declarations.sort()].join("\n");
}
