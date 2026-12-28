/** Has `tell` told what is wrong with each shader: WebGPU says it only when
 * asked. */
export function hearShaderFaults(tell: (fault: string) => void) {
  const heard = new Set<string>();
  const device = typeof GPUDevice === "undefined" ? undefined : GPUDevice.prototype;
  if (device) {
    const make = device.createShaderModule;
    device.createShaderModule = function (from) {
      const module = make.call(this, from);
      module.getCompilationInfo().then(({ messages }) => {
        for (const { type, message, lineNum } of messages) {
          const text = `${message}\n${from.code.split("\n")[lineNum - 1]?.trim() ?? ""}`;
          if (type !== "error" || heard.has(text)) continue;
          heard.add(text);
          setTimeout(() => heard.delete(text), 1000);
          tell(text);
        }
      });
      return module;
    };
  }
}
