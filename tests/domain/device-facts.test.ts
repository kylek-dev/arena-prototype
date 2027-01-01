import { expect, it } from "vitest";
import { rememberDeviceFacts } from "../../web/src/bridge/device-facts";

/** As the browser has them: getters on a prototype, counted. */
function fakeDevice() {
  const asked = { limits: 0, one: 0, features: 0 };
  class Limits {
    get maxBindGroups() {
      asked.one++;
      return 4;
    }
  }
  Object.defineProperty(Limits.prototype, "maxBindGroups", { enumerable: true });
  class Device {
    constructor(private readonly names: string[]) {}
    get limits() {
      asked.limits++;
      return new Limits();
    }
    get features() {
      asked.features++;
      return new Set(this.names);
    }
  }
  return { Device, asked };
}

it("asks the browser for a device's facts once", () => {
  const { Device, asked } = fakeDevice();
  rememberDeviceFacts(Device);
  const device = new Device(["depth-clip-control"]);
  for (let draw = 0; draw < 100; draw++) {
    expect(device.limits.maxBindGroups).toBe(4);
    expect(device.features.has("depth-clip-control")).toBe(true);
    expect(device.features.has("shader-f16")).toBe(false);
  }
  expect(asked).toEqual({ limits: 1, one: 1, features: 1 });
});

it("keeps two devices apart", () => {
  const { Device } = fakeDevice();
  rememberDeviceFacts(Device);
  const first = new Device(["a"]);
  const second = new Device(["b"]);
  expect(first.features.has("a")).toBe(true);
  expect(second.features.has("a")).toBe(false);
  expect(second.features.has("b")).toBe(true);
});

it("does nothing in a browser without WebGPU", () => {
  expect(() => rememberDeviceFacts(undefined)).not.toThrow();
});
