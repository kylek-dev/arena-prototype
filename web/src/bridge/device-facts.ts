/**
 * What a graphics device can do never changes, but the engine asks again for
 * every mesh it draws: thirty limits, each a call into the browser, hundreds
 * of times a frame (ADR 0233). Here each device answers once; afterwards the
 * engine reads a plain object and a plain set.
 *
 * Call before the engine starts. Without WebGPU there is nothing to do.
 */
export function rememberDeviceFacts(
  device: { prototype: object } | undefined = (globalThis as { GPUDevice?: { prototype: object } })
    .GPUDevice,
): void {
  if (!device) return;
  remember(device.prototype, "limits", (limits: object) => {
    const plain: Record<string, unknown> = {};
    // The browser keeps them as getters on the prototype; `for…in` finds them.
    for (const name in limits) plain[name] = (limits as Record<string, unknown>)[name];
    return plain;
  });
  remember(device.prototype, "features", (features: Iterable<string>) => new Set(features));
}

function remember<T>(prototype: object, name: string, copy: (answer: T) => unknown): void {
  const asked = Object.getOwnPropertyDescriptor(prototype, name);
  const get = asked?.get;
  if (!get || !asked.configurable) return;
  const answers = new WeakMap<object, unknown>();
  Object.defineProperty(prototype, name, {
    ...asked,
    get(this: object) {
      let answer = answers.get(this);
      if (answer === undefined) {
        answer = copy(get.call(this));
        answers.set(this, answer);
      }
      return answer;
    },
  });
}
