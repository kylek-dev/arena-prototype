import protocolSource from "../../crates/arena-protocol/src/lib.rs?raw";
import protocolVersions from "../../crates/arena-protocol/src/versions.rs?raw";
import { describe, expect, it } from "vitest";
import {
  backoffMs,
  encodeHello,
  encodeRestyle,
  encodeSetClass,
  encodeSetLook,
  encodeSetStats,
  ERROR_CODES,
  isCosmetics,
  isFinalError,
  isWelcome,
  matchMessage,
  PROTOCOL_VERSION,
  serverError,
  parseJoinFragment,
  parseStatus,
  parseTicket,
  type MatchTicket,
} from "../../web/src/domain/network";
import {
  createLink,
  installJoinLinks,
  ownsLiveLook,
  takeJoinFragment,
  type LinkDeps,
} from "../../web/src/runtime/network";
import { STAT_RULES } from "../../web/src/generated/spells.js";

const NOW = 1_800_000_000_000;
const ticket: MatchTicket = {
  server: "ws://127.0.0.1:8080/play",
  ticket: "ab01",
  expires: NOW / 1000 + 3600,
};
const status = (patch: object) => ({
  phase: "playing",
  error: null,
  seat: 1,
  mapDiffers: false,
  rttMs: 80,
  inputMs: 120,
  delayMs: 100,
  snapshots: 10,
  underruns: 0,
  hashMismatches: 0,
  predictedTicks: 3,
  corrections: 0,
  lastCorrectionMm: null,
  queued: 1.1,
  queuedMin: 1,
  pace: 1.004,
  skippedInputs: 0,
  stepsPerSecond: 29,
  sentPerSecond: 29,
  tickRate: 27.5,
  ...patch,
});

class FakeSocket {
  binaryType = "blob";
  readyState = 0;
  sent: Uint8Array[] = [];
  closed = false;
  onopen: (() => void) | null = null;
  onclose: (() => void) | null = null;
  onerror: (() => void) | null = null;
  onmessage: ((event: { data: unknown }) => void) | null = null;
  constructor(readonly url: string) {}
  send(data: Uint8Array) {
    this.sent.push(data);
  }
  close() {
    this.closed = true;
  }
  open() {
    this.readyState = 1;
    this.onopen?.();
  }
  drop() {
    this.readyState = 3;
    this.onclose?.();
  }
  receive(bytes: number[]) {
    this.onmessage?.({ data: new Uint8Array(bytes).buffer });
  }
}

function memory() {
  const values = new Map<string, string>();
  return {
    values,
    getItem: (key: string) => values.get(key) ?? null,
    setItem: (key: string, value: string) => void values.set(key, value),
    removeItem: (key: string) => void values.delete(key),
  };
}

function harness() {
  const sockets: FakeSocket[] = [];
  const timers: { run: () => void; ms: number; id: number }[] = [];
  let now = NOW;
  const tab = memory();
  const device = memory();
  const deps: LinkDeps = {
    createSocket: (url) => {
      const socket = new FakeSocket(url);
      sockets.push(socket);
      return socket;
    },
    now: () => now,
    setTimer: (run, ms) => {
      const id = timers.length + 1;
      timers.push({ run, ms, id });
      return id;
    },
    clearTimer: (id) => {
      const index = timers.findIndex((timer) => timer.id === id);
      if (index >= 0) timers.splice(index, 1);
    },
    tab,
    device,
  };
  const link = createLink(deps);
  const fire = () => {
    const timer = timers.shift();
    if (!timer) throw new Error("no timer pending");
    now += timer.ms;
    timer.run();
    return timer.ms;
  };
  return {
    link,
    sockets,
    timers,
    tab,
    device,
    fire,
    advance: (ms: number) => (now += ms),
    latest: () => sockets[sockets.length - 1],
  };
}

describe("network match identity", () => {
  it("accepts only websocket servers, hex tickets and real expiry times", () => {
    expect(parseTicket(ticket)).toEqual(ticket);
    expect(parseTicket({ ...ticket, ticket: "AB01" })?.ticket).toBe("ab01");
    // The widest ticket, with a display name, title and every glow worn.
    expect(parseTicket({ ...ticket, ticket: "ab".repeat(1280) })).not.toBeNull();
    for (const bad of [
      null,
      { ...ticket, server: "http://example.test/play" },
      { ...ticket, server: "not a url" },
      { ...ticket, ticket: "abc" },
      { ...ticket, ticket: "zz" },
      { ...ticket, ticket: "" },
      // Past arena-protocol's MAX_TICKET (1280 bytes, protocol 51).
      { ...ticket, ticket: "ab".repeat(1281) },
      { ...ticket, expires: 1.5 },
      { ...ticket, expires: "soon" },
    ])
      expect(parseTicket(bad)).toBeNull();
  });

  it("reads development join links from the fragment only", () => {
    const hash = `#server=${encodeURIComponent(ticket.server)}&ticket=ab01&expires=${ticket.expires}`;
    expect(parseJoinFragment(hash)).toEqual(ticket);
    expect(parseJoinFragment("")).toBeNull();
    expect(parseJoinFragment("#debug=1")).toBeNull();
    expect(parseJoinFragment("#server=ws%3A%2F%2Fx%2Fplay&ticket=ab01&expires=x")).toBeNull();
  });

  it("backs off from half a second to eight and knows which errors are final", () => {
    expect([0, 1, 2, 3, 4, 5, 9].map(backoffMs)).toEqual([500, 1000, 2000, 4000, 8000, 8000, 8000]);
    for (const error of ["MatchOver", "BadTicket", "VersionMismatch", "MatchFull"])
      expect(isFinalError(error)).toBe(true);
    for (const error of ["ServerShutdown", "RateLimited", "Malformed", "HelloTimeout", null])
      expect(isFinalError(error)).toBe(false);
  });

  it("validates Rust's status reports", () => {
    expect(parseStatus(status({}))).toEqual(status({}));
    expect(
      parseStatus(status({ phase: "closed", error: "MatchOver", rttMs: null })),
    ).not.toBeNull();
    // A hub world's player sits past its eight practice posts: its status,
    // and with it the latency, is read (the user's report of 2026-12-16).
    expect(parseStatus(status({ seat: 8, rttMs: 12.5 }))?.rttMs).toBe(12.5);
    expect(parseStatus(status({ seat: 63 }))).not.toBeNull();
    for (const bad of [
      null,
      status({ phase: "lost" }),
      status({ seat: 64 }),
      status({ seat: -1 }),
      status({ seat: 1.5 }),
      status({ rttMs: Number.NaN }),
      status({ underruns: -1 }),
      status({ mapDiffers: "no" }),
      status({ predictedTicks: 1.5 }),
      status({ lastCorrectionMm: -1 }),
      status({ pace: 3 }),
      status({ queued: "one" }),
      status({ queuedMin: 0.5 }),
      status({ skippedInputs: -2 }),
    ])
      expect(parseStatus(bad)).toBeNull();
  });

  it("includes the last match outcome on MatchOver banners without affecting other endings", () => {
    const ended = { phase: "ended" as const, attempt: 0, ended: "MatchOver", status: null };
    expect(matchMessage(ended, false, null, null)).toEqual({
      text: "The match is over.",
      tone: "info",
      action: { kind: "dismiss", label: "Dismiss" },
    });
    expect(matchMessage(ended, false, null, "time_limit_draw")).toEqual({
      text: "Draw · Time's up · The match is over.",
      tone: "warning",
      action: { kind: "dismiss", label: "Dismiss" },
    });
    expect(matchMessage(ended, false, null, "won")).toEqual({
      text: "Victory · The match is over.",
      tone: "info",
      action: { kind: "dismiss", label: "Dismiss" },
    });
    expect(matchMessage({ ...ended, ended: "Replaced" }, true, null, "time_limit_draw")).toEqual({
      text: "You are playing in another tab.",
      tone: "info",
      action: { kind: "rejoin", label: "Play here" },
    });
    expect(
      matchMessage({ ...ended, ended: "Replaced", spectator: true }, true, null, null),
    ).toEqual({
      text: "You are spectating in another tab.",
      tone: "info",
      action: { kind: "rejoin", label: "Watch here" },
    });
    expect(
      matchMessage({ ...ended, ended: "MatchFull", spectator: true }, false, null, null),
    ).toEqual({
      text: "Spectator slots are full.",
      tone: "info",
      action: { kind: "dismiss", label: "Dismiss" },
    });
  });
});

describe("protocol corners the runtime speaks itself", () => {
  it("encodes Hello exactly as arena-protocol's golden frame", () => {
    // arena-protocol: Hello { protocol: 61, ticket: [0xab, 0xcd], appearance: None }
    expect([...encodeHello("abcd")]).toEqual([0, 61, 2, 0xab, 0xcd, 0, 0, 0]);
    // Hello.class (ADR 0128): Some, then the class's wire index.
    expect([...encodeHello("abcd", null, undefined, 1)]).toEqual([
      0, 61, 2, 0xab, 0xcd, 0, 1, 1, 0,
    ]);
    expect([...encodeHello("abcd", null, undefined, 256)]).toEqual([0, 61, 2, 0xab, 0xcd, 0, 0, 0]);
    expect(PROTOCOL_VERSION).toBe(61);
    // The Rust constant and this one move together: a bump on one side
    // alone sent every page to offline practice (2026-12-21).
    expect(protocolVersions).toContain(`pub const PROTOCOL_VERSION: u16 = ${PROTOCOL_VERSION};`);
    // Lengths and versions past 127 use more varint bytes.
    const long = encodeHello("00".repeat(300), 300);
    expect([...long.slice(0, 5)]).toEqual([0, 0xac, 0x02, 0xac, 0x02]);
    expect(long.length).toBe(5 + 300 + 3);
    expect(long[long.length - 1]).toBe(0);

    // Golden frame with WireAppearance matching arena-protocol::tests::the_wire_layout_is_pinned.
    const withLook = encodeHello("abcd", {
      version: 1,
      ancestry: "elf",
      body: "male",
      skinTone: "fair",
      hairColor: "black",
      facialHairColor: "grey",
      browColor: "ash",
      eyes: "blue",
      build: 0.5,
      muscle: 100,
      groups: { hair: "Hair_Long" },
      variants: { Ranger: "green" },
    });
    const ascii = (s: string) => Array.from(s, (ch) => ch.charCodeAt(0));
    expect([...withLook]).toEqual([
      0,
      61,
      2,
      0xab,
      0xcd,
      1,
      3,
      ...ascii("elf"),
      4,
      ...ascii("male"),
      4,
      ...ascii("fair"),
      5,
      ...ascii("black"),
      4,
      ...ascii("grey"),
      3,
      ...ascii("ash"),
      4,
      ...ascii("blue"),
      50,
      100,
      1,
      4,
      ...ascii("hair"),
      9,
      ...ascii("Hair_Long"),
      1,
      6,
      ...ascii("Ranger"),
      5,
      ...ascii("green"),
      0,
      0,
    ]);

    // Malformed identifiers in appearance safely omit appearance rather than sending invalid wire frames.
    expect([
      ...encodeHello("abcd", {
        version: 1,
        ancestry: "../secret",
        body: "male",
        skinTone: "fair",
        hairColor: "black",
        facialHairColor: "black",
        browColor: "black",
        eyes: "blue",
        build: 0,
        muscle: 100,
        groups: {},
        variants: {},
      }),
    ]).toEqual([0, 61, 2, 0xab, 0xcd, 0, 0, 0]);
  });

  it("encodes stat points in Hello and as SetStats (protocol 56, ADR 0165)", () => {
    const build = { castSpeed: 5, crit: 20, defense: 1, ruin: 3 };
    // After the class: an option, then cast speed, crit, defense and Ruin.
    expect([...encodeHello("abcd", null, undefined, 1, build)]).toEqual([
      0, 61, 2, 0xab, 0xcd, 0, 1, 1, 1, 5, 20, 1, 3,
    ]);
    expect([...encodeHello("abcd", null, undefined, null, build)].slice(-6)).toEqual([
      0, 1, 5, 20, 1, 3,
    ]);
    expect([...(encodeSetStats(build) ?? [])]).toEqual([6, 5, 20, 1, 3]);
    // The server refuses a build over the budget as a malformed frame, so
    // none is ever written.
    for (const bad of [
      { ...build, crit: STAT_RULES.points },
      { ...build, crit: -1 },
      { ...build, crit: 1.5 },
    ]) {
      expect(encodeSetStats(bad)).toBeNull();
      expect([...encodeHello("abcd", null, undefined, null, bad)].at(-1)).toBe(0);
    }
  });

  it("encodes Restyle as arena-protocol's golden frame (protocol 51)", () => {
    // ClientMessage::Restyle { ticket }: variant 5, then the ticket's bytes.
    expect([...(encodeRestyle("abcd") ?? [])]).toEqual([5, 2, 0xab, 0xcd]);
    const widest = encodeRestyle("00".repeat(1280));
    expect([...(widest ?? []).slice(0, 3)]).toEqual([5, 0x80, 0x0a]);
    for (const bad of ["", "abc", "zz", "00".repeat(1281)]) expect(encodeRestyle(bad)).toBeNull();
    // The limits move with arena-protocol's.
    expect(protocolSource).toContain("pub const MAX_TICKET: usize = 1280;");
    expect(protocolSource).toContain("pub const MAX_CLIENT_FRAME: usize = 2048;");
  });

  it("keeps the newest Cosmetics relay like the other per-seat relays", () => {
    // ServerMessage::Cosmetics is variant 12 (protocol 51).
    expect(isCosmetics(new Uint8Array([12, 2]))).toBe(true);
    expect(isCosmetics(new Uint8Array([6, 2]))).toBe(false);
    expect(isCosmetics(new Uint8Array([]))).toBe(false);
  });

  it("encodes SetClass as arena-protocol's golden frame (ADR 0128)", () => {
    // ClientMessage::SetClass { class }: variant 3, the class's wire index.
    expect([...(encodeSetClass(1) ?? [])]).toEqual([3, 1]);
    expect([...(encodeSetClass(0) ?? [])]).toEqual([3, 0]);
    for (const bad of [-1, 1.5, 256, Number.NaN]) expect(encodeSetClass(bad)).toBeNull();
  });

  it("encodes SetLook as arena-protocol's golden frame (protocol 46)", () => {
    // ClientMessage::SetLook { appearance }: variant 4, then the look's
    // bytes exactly as in Hello (after its Some, before its class).
    const look = {
      version: 1 as const,
      ancestry: "elf",
      body: "male",
      skinTone: "fair",
      hairColor: "black",
      facialHairColor: "grey",
      browColor: "ash",
      eyes: "blue",
      build: 0.5,
      muscle: 100,
      groups: { hair: "Hair_Long" },
      variants: { Ranger: "green" },
    };
    const hello = encodeHello("abcd", look);
    expect([...(encodeSetLook(look) ?? [])]).toEqual([4, ...hello.slice(6, -2)]);
    // A look that does not encode is never sent.
    expect(encodeSetLook({ ...look, body: "../secret" })).toBeNull();
  });

  it("reads Error frames with arena-protocol's code order and nothing else", () => {
    expect(ERROR_CODES.map((_, index) => serverError(new Uint8Array([3, index])))).toEqual([
      "VersionMismatch",
      "BadTicket",
      "MatchFull",
      "MatchOver",
      "RateLimited",
      "Malformed",
      "HelloTimeout",
      "ServerShutdown",
      "Replaced",
      "ClassNotOffered",
    ]);
    expect(serverError(new Uint8Array([3, 99]))).toBeNull();
    expect(serverError(new Uint8Array([1, 3]))).toBeNull();
    expect(serverError(new Uint8Array([3, 3, 0]))).toBeNull();
    expect(isWelcome(new Uint8Array([0, 1]))).toBe(true);
    expect(isWelcome(new Uint8Array([1, 0]))).toBe(false);
  });
});

describe("network link", () => {
  it("tells a hub world the chosen class in Hello and on each change, never a match", () => {
    const sockets: FakeSocket[] = [];
    let chosen: number | null = 1;
    const link = createLink({
      createSocket: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
      now: () => NOW,
      setTimer: () => 0,
      clearTimer: () => {},
      tab: memory(),
      device: memory(),
      playClass: () => chosen,
    });
    link.join({ ...ticket, world: true });
    sockets[0].open();
    expect(sockets[0].sent).toEqual([encodeHello("ab01", null, undefined, 1)]);
    chosen = 0;
    link.classChanged();
    expect(sockets[0].sent.at(-1)).toEqual(new Uint8Array([3, 0]));
    // No class known: nothing is sent.
    chosen = null;
    link.classChanged();
    expect(sockets[0].sent).toHaveLength(2);

    // A match plays the class its ticket names: it is never told.
    chosen = 1;
    link.join(ticket);
    sockets[1].open();
    link.classChanged();
    expect(sockets[1].sent).toEqual([encodeHello("ab01")]);
  });

  it("tells a hub world the stat points in Hello, after each class and on each change, never a match", () => {
    const sockets: FakeSocket[] = [];
    let chosen = 1;
    let build = { castSpeed: 30, crit: 0, defense: 0, ruin: 0 };
    const link = createLink({
      createSocket: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
      now: () => NOW,
      setTimer: () => 0,
      clearTimer: () => {},
      tab: memory(),
      device: memory(),
      playClass: () => chosen,
      stats: () => build,
    });
    link.join({ ...ticket, world: true });
    // Nothing goes out before the socket opens.
    link.statsChanged();
    sockets[0].open();
    expect(sockets[0].sent).toEqual([encodeHello("ab01", null, undefined, 1, build)]);
    build = { castSpeed: 0, crit: 10, defense: 15, ruin: 5 };
    link.statsChanged();
    expect(sockets[0].sent.slice(1)).toEqual([new Uint8Array([6, 0, 10, 15, 5])]);
    // The class first, then the points it plays with.
    chosen = 0;
    build = { castSpeed: 1, crit: 2, defense: 3, ruin: 4 };
    link.classChanged();
    expect(sockets[0].sent.slice(2)).toEqual([
      new Uint8Array([3, 0]),
      new Uint8Array([6, 1, 2, 3, 4]),
    ]);

    // A match plays what its ticket names: it is never told.
    link.join(ticket);
    sockets[1].open();
    link.classChanged();
    link.statsChanged();
    expect(sockets[1].sent).toEqual([encodeHello("ab01")]);
  });

  it("hands a hub world the door's restyle ticket at once and greets it with that ticket after (ADR 0151)", () => {
    const sockets: FakeSocket[] = [];
    const timers: (() => void)[] = [];
    const link = createLink({
      createSocket: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
      now: () => NOW,
      setTimer: (run) => timers.push(run),
      clearTimer: () => {},
      tab: memory(),
      device: memory(),
    });
    link.join({ ...ticket, world: true });
    sockets[0].open();
    link.restyle("cd02");
    expect(sockets[0].sent.at(-1)).toEqual(encodeRestyle("cd02"));
    // Nonsense is never sent.
    link.restyle("zz");
    expect(sockets[0].sent).toHaveLength(2);
    // A reconnect presents the newest ticket.
    sockets[0].drop();
    timers.shift()?.();
    sockets[1].open();
    expect(sockets[1].sent).toEqual([encodeHello("cd02")]);
    // A match keeps what it locked at join.
    link.join(ticket);
    sockets[2].open();
    link.restyle("ef03");
    expect(sockets[2].sent).toEqual([encodeHello("ab01")]);
  });

  it("tells a hub world each look change and greets it with the current look, never a match", () => {
    const sockets: FakeSocket[] = [];
    const timers: (() => void)[] = [];
    const base = {
      version: 1 as const,
      ancestry: "human",
      body: "male",
      skinTone: "fair",
      hairColor: "black",
      facialHairColor: "black",
      browColor: "black",
      eyes: "brown",
      build: 0.5,
      muscle: 100,
      groups: { hair: "Short" },
      variants: {},
    };
    let look = base;
    const link = createLink({
      createSocket: (url) => {
        const socket = new FakeSocket(url);
        sockets.push(socket);
        return socket;
      },
      now: () => NOW,
      setTimer: (run) => timers.push(run),
      clearTimer: () => {},
      tab: memory(),
      device: memory(),
      appearance: () => look,
    });
    link.join({ ...ticket, world: true });
    expect(ownsLiveLook(link.state.get())).toBe(true);
    sockets[0].open();
    expect(sockets[0].sent).toEqual([encodeHello("ab01", base)]);
    // The same look again is not sent; a new one is, as SetLook.
    link.lookChanged();
    expect(sockets[0].sent).toHaveLength(1);
    const female = { ...base, body: "female" };
    look = female;
    link.lookChanged();
    expect(sockets[0].sent.at(-1)).toEqual(encodeSetLook(female));
    link.lookChanged();
    expect(sockets[0].sent).toHaveLength(2);
    // A reconnect greets the world with the look as it is now.
    const red = { ...female, hairColor: "red", facialHairColor: "red" };
    look = red;
    sockets[0].drop();
    timers.shift()?.();
    sockets[1].open();
    expect(sockets[1].sent).toEqual([encodeHello("ab01", red)]);
    link.lookChanged();
    expect(sockets[1].sent).toHaveLength(1);

    // A match keeps the look locked at join: never told of a change.
    link.join(ticket);
    expect(ownsLiveLook(link.state.get())).toBe(false);
    sockets[2].open();
    look = base;
    link.lookChanged();
    expect(sockets[2].sent).toEqual([encodeHello("ab01", red)]);
    // Nor is a watcher of a world.
    link.join({ ...ticket, world: true, spectator: true });
    expect(ownsLiveLook(link.state.get())).toBe(false);
    sockets[3].open();
    look = female;
    link.lookChanged();
    expect(sockets[3].sent).toEqual([encodeHello("ab01")]);
    link.leave();
    expect(ownsLiveLook(link.state.get())).toBe(false);
  });

  it("greets each socket itself and hands the engine its frames by generation", () => {
    const { link, latest } = harness();
    expect(link.read()).toEqual([]);
    link.join(ticket);
    expect(latest().url).toBe(ticket.server);
    expect(latest().binaryType).toBe("arraybuffer");
    // Connecting: generation 0 tells the engine there is no socket yet.
    expect(link.read()).toEqual([0]);
    latest().open();
    // The runtime sends Hello at once, even if the engine is paused.
    expect(latest().sent).toEqual([encodeHello("ab01")]);
    latest().receive([1, 2]);
    latest().receive([3]);
    expect(link.read()).toEqual([1, new Uint8Array([1, 2]), new Uint8Array([3])]);
    expect(link.read()).toEqual([1]);
    link.send(new Uint8Array([9]));
    expect(latest().sent.at(-1)).toEqual(new Uint8Array([9]));
    expect(link.state.get().phase).toBe("open");
  });

  it("locks the saved character appearance on join and sends it in Hello across reconnects", () => {
    const looks: {
      current: {
        version: 1;
        ancestry: string;
        body: string;
        skinTone: string;
        hairColor: string;
        facialHairColor: string;
        browColor: string;
        eyes: string;
        build: number;
        muscle: number;
        groups: Record<string, string>;
        variants: Record<string, string>;
      };
    } = {
      current: {
        version: 1,
        ancestry: "elf",
        body: "male",
        skinTone: "fair",
        hairColor: "black",
        facialHairColor: "black",
        browColor: "black",
        eyes: "blue",
        build: 0.5,
        muscle: 100,
        groups: { hair: "Hair_Long" },
        variants: { Ranger: "green" },
      },
    };
    const sockets: FakeSocket[] = [];
    const timers: { run: () => void; ms: number; id: number }[] = [];
    const link = createLink({
      createSocket: (url) => {
        const s = new FakeSocket(url);
        sockets.push(s);
        return s;
      },
      now: () => NOW,
      setTimer: (run, ms) => {
        const id = timers.length + 1;
        timers.push({ run, ms, id });
        return id;
      },
      clearTimer: () => {},
      tab: memory(),
      device: memory(),
      appearance: () => looks.current,
    });
    const initialLook = looks.current;
    link.join(ticket);
    sockets[0].open();
    expect(sockets[0].sent).toEqual([encodeHello("ab01", initialLook)]);
    // Changing the local appearance mid-match does not alter the locked look sent on reconnect.
    looks.current = { ...initialLook, body: "female", hairColor: "auburn" };
    sockets[0].drop();
    timers.shift()?.run();
    sockets[1].open();
    expect(sockets[1].sent).toEqual([encodeHello("ab01", initialLook)]);
  });

  it("reconnects with backoff until a socket opens, then joins as a new generation", () => {
    const { link, latest, fire, sockets } = harness();
    link.join(ticket);
    latest().open();
    latest().receive([1, 7]);
    latest().drop();
    expect(link.state.get()).toMatchObject({ phase: "reconnecting", attempt: 1 });
    // The closed socket's last frames are still delivered under its generation.
    expect(link.read()).toEqual([1, new Uint8Array([1, 7])]);
    // Sends while disconnected are dropped, not queued.
    link.send(new Uint8Array([1]));
    expect(fire()).toBe(500);
    latest().drop();
    expect(fire()).toBe(1000);
    latest().drop();
    expect(fire()).toBe(2000);
    latest().open();
    expect(link.state.get()).toMatchObject({ phase: "open", attempt: 0 });
    expect(link.read()).toEqual([2]);
    expect(sockets.length).toBe(4);
    // Only the opened sockets were greeted; nothing else was sent.
    expect(sockets.map((socket) => socket.sent.length)).toEqual([1, 0, 0, 1]);
  });

  it("stops on a final server error even while the engine is paused", () => {
    const { link, latest, timers, tab, device } = harness();
    link.join(ticket);
    expect(tab.values.size).toBe(1);
    expect(device.values.size).toBe(1);
    latest().open();
    // The server says MatchOver and closes; no engine read happens.
    latest().receive([3, 3]);
    latest().drop();
    expect(timers.length).toBe(0);
    expect(link.state.get()).toMatchObject({ phase: "ended", ended: "MatchOver" });
    expect(link.read()).toEqual([]);
    expect(tab.values.size + device.values.size).toBe(0);
    // A retryable error keeps trying.
    const other = harness();
    other.link.join(ticket);
    other.latest().open();
    other.latest().receive([3, 7]);
    other.latest().drop();
    expect(other.link.state.get().phase).toBe("reconnecting");
    // The engine's report of a final error also ends the link.
    other.link.onStatus(status({ phase: "closed", error: "BadTicket" }));
    expect(other.link.state.get()).toMatchObject({ phase: "ended", ended: "BadTicket" });
    // Malformed reports are ignored.
    const third = harness();
    third.link.join(ticket);
    third.link.onStatus({ phase: "closed", error: 5 });
    expect(third.link.state.get().phase).toBe("connecting");
  });

  it("gives a seat up to a newer tab without forgetting it, so it can be taken back", () => {
    const { link, latest, timers, device } = harness();
    link.join(ticket);
    latest().open();
    latest().receive([3, 8]);
    latest().drop();
    expect(timers.length).toBe(0);
    expect(link.state.get()).toMatchObject({ phase: "ended", ended: "Replaced" });
    expect(link.resumable()).toBeNull();
    expect(device.values.size).toBe(1);
    expect(link.remembered()).toEqual(ticket);
  });

  it("keeps the Welcome when a background tab's backlog overflows", () => {
    const { link, latest } = harness();
    link.join(ticket);
    latest().open();
    latest().receive([0, 1, 1]);
    latest().receive([4, 2, 0, 0]);
    latest().receive([4, 2, 1, 1]); // Replaces older queued Appearances.
    for (let index = 0; index < 600; index += 1) latest().receive([1, index & 0xff]);
    const [generation, ...frames] = link.read() as [number, ...Uint8Array[]];
    expect(generation).toBe(1);
    expect(frames).toHaveLength(512);
    expect([...frames[0]]).toEqual([0, 1, 1]);
    expect([...frames[1]]).toEqual([4, 2, 1, 1]);
    expect([...frames[2]]).toEqual([1, 90]);
    expect([...frames[511]]).toEqual([1, 599 & 0xff]);
  });

  it("keeps the spent free casts a rejoin is told of once when the backlog overflows", () => {
    const { link, latest } = harness();
    link.join(ticket);
    latest().open();
    latest().receive([0, 1, 1]);
    latest().receive([11, 1, 5, 2, 30]);
    for (let index = 0; index < 600; index += 1) latest().receive([1, index & 0xff]);
    const [, ...frames] = link.read() as [number, ...Uint8Array[]];
    expect(frames).toHaveLength(512);
    expect([...frames[1]]).toEqual([11, 1, 5, 2, 30]);
  });

  it("keeps who has loaded the map, only the newest word", () => {
    const { link, latest } = harness();
    link.join(ticket);
    latest().open();
    latest().receive([0, 1, 1]);
    latest().receive([13, 2, 0, 0, 9]);
    latest().receive([13, 2, 1, 0, 5]);
    for (let index = 0; index < 600; index += 1) latest().receive([1, index & 0xff]);
    const [, ...frames] = link.read() as [number, ...Uint8Array[]];
    expect(frames.filter((frame) => frame[0] === 13).map((frame) => [...frame])).toEqual([
      [13, 2, 1, 0, 5],
    ]);
    const loading = (value: unknown) =>
      parseStatus({ ...status({ phase: "waiting" }), loading: value });
    expect(loading({ loaded: [true, false], ms: 900 })?.loading?.loaded).toEqual([true, false]);
    expect(loading(null)).not.toBeNull();
    expect(loading({ loaded: [1], ms: 900 })).toBeNull();
    expect(loading({ loaded: [true], ms: -1 })).toBeNull();
  });

  it("stops retrying when the ticket expires", () => {
    const { link, latest, fire, advance } = harness();
    link.join(ticket);
    latest().drop();
    advance(3600 * 1000);
    fire();
    expect(link.state.get()).toMatchObject({ phase: "ended", ended: "expired" });
  });

  it("joins a link pasted into an open tab and removes it from the address bar", () => {
    const { link, latest } = harness();
    const stop = installJoinLinks(link);
    window.location.hash = `server=${encodeURIComponent(ticket.server)}&ticket=ab01&expires=${ticket.expires}`;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    expect(link.state.get().phase).toBe("connecting");
    expect(latest().url).toBe(ticket.server);
    expect(window.location.hash).toBe("");
    stop();
    window.location.hash = `server=${encodeURIComponent(ticket.server)}&ticket=cd02&expires=${ticket.expires}`;
    window.dispatchEvent(new HashChangeEvent("hashchange"));
    expect(link.resumable()?.ticket).toBe("ab01");
    expect(takeJoinFragment()?.ticket).toBe("cd02");
    expect(window.location.hash).toBe("");
  });

  it("remembers the match per tab for reloads and per device for an offered rejoin", () => {
    const first = harness();
    first.link.join(ticket);
    const reloaded = harness();
    for (const [key, value] of first.tab.values) reloaded.tab.setItem(key, value);
    for (const [key, value] of first.device.values) reloaded.device.setItem(key, value);
    expect(reloaded.link.resumable()).toEqual(ticket);
    expect(reloaded.link.remembered()).toEqual(ticket);
    // Leaving on purpose forgets this tab's seat but still offers a rejoin.
    first.link.leave();
    expect(first.link.resumable()).toBeNull();
    expect(first.link.remembered()).toEqual(ticket);
    expect(first.link.state.get().phase).toBe("idle");
    // Corrupt or expired storage is ignored.
    const corrupt = harness();
    corrupt.tab.setItem("arena.match", "{not json");
    corrupt.device.setItem("arena.lastMatch", JSON.stringify({ ...ticket, expires: 1 }));
    expect(corrupt.link.resumable()).toBeNull();
    expect(corrupt.link.remembered()).toBeNull();
    // Teardown closes the socket but keeps the tab's seat for the reload.
    const torn = harness();
    torn.link.join(ticket);
    torn.link.dispose();
    expect(torn.latest().closed).toBe(true);
    expect(torn.link.resumable()).toEqual(ticket);
    expect(torn.link.read()).toEqual([]);
  });
});
