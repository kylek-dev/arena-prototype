import { inMatch as inMatchOf } from "../domain/network";
// The slash-command registry (planning/issues/chat.md): every command the
// chat box knows, what it does, and its help line (`domain/commands.ts`
// builds `/help` from this list). Panels open as their launcher and menu buttons do;
// admin commands call the door's admin routes, which check the role again.

import {
  findCommand,
  helpLine,
  helpText,
  parseSlash,
  unknownCommandText,
  type CommandInfo,
} from "../domain/commands";
import { isHandle } from "../domain/handles";
import { isQueueMode, queueBlocked, queueId, type QueueMode } from "../domain/matchmaking";
import type { Queue } from "./matchmaking";
import { diagnosticsVisible } from "./diagnostics";
import { customizerVisible } from "../state/appearance";
import { accountService } from "../state/account";
import { settingsReturn } from "../state/layout-return";
import { mapEditorVisible } from "../state/map-editor";
import { networkLink } from "../state/network";
import {
  characterWindowVisible,
  friendsWindowVisible,
  inventoryWindowVisible,
  openPlay,
} from "../state/windows";
import { previewMessages } from "../domain/progress-preview";
import { togglePerformanceDisplay } from "../features/performance/PerformanceDisplay";
import { reopenPostMatchScoreboard } from "../state/scoreboard";
import { customLobbyVisible, engine, selectedLayout, setMode, setPanel } from "../state/session";

/** What a command can reach. Tests pass their own. */
export type CommandContext = {
  queue: Queue;
  admin: boolean;
  /** In a network match (seated or watching). */
  inMatch: boolean;
  spectating: boolean;
  /** A system line in the chat box. */
  say(text: string): void;
  fetch(url: string, init?: RequestInit): Promise<Pick<Response, "ok" | "status" | "json">>;
};
export type ChatCommand = CommandInfo & { run(args: string, ctx: CommandContext): void };

const handleArg = (args: string) => {
  const [first = "", ...rest] = args.split(/\s+/);
  return { handle: isHandle(first) ? first : null, rest: rest.join(" ") };
};

/** Calls an admin route; the door answers 401/403 to anyone but an admin. */
async function admin(ctx: CommandContext, path: string, body: object, done: string) {
  try {
    const answer = await ctx.fetch(`/api/admin/${path}`, {
      method: "POST",
      credentials: "same-origin",
      headers: { "content-type": "application/json" },
      body: JSON.stringify(body),
    });
    if (answer.ok) {
      ctx.say(done);
      return;
    }
    // The door's own `{"error"}` when it sent one; a plain-text 403 is an
    // origin it does not allow, and a bare 404 means no admin tools here.
    let code: unknown = null;
    try {
      code = ((await answer.json()) as { error?: unknown } | null)?.error ?? null;
    } catch {
      code = null;
    }
    if (code === "no_such_player") ctx.say("No player has that name.");
    else if (code === "not_admin" || code === "not_logged_in")
      ctx.say("Only admins can use that command.");
    else if (answer.status === 403)
      ctx.say("Open the game from its own address to use admin commands.");
    else if (answer.status === 404) ctx.say("Admin commands are not available on this server.");
    else ctx.say("Something went wrong. Try again in a moment.");
  } catch {
    ctx.say("The server could not be reached.");
  }
}

const outsideMatch = (ctx: CommandContext, what: string, open: () => void) => {
  if (ctx.inMatch) ctx.say(`${what} is not available during a match.`);
  else open();
};

export const CHAT_COMMANDS: readonly ChatCommand[] = [
  {
    name: "help",
    usage: "[command]",
    description: "List commands, or explain one.",
    run(args, ctx) {
      if (args) {
        const command = findCommand(CHAT_COMMANDS, args.replace(/^\//, ""), ctx.admin);
        ctx.say(command ? helpLine(command) : unknownCommandText(args.replace(/^\//, "")));
        return;
      }
      for (const line of helpText(CHAT_COMMANDS, ctx.admin)) ctx.say(line);
    },
  },
  {
    name: "menu",
    description: "Open the game menu.",
    run: () => setPanel("menu"),
  },
  {
    name: "settings",
    aliases: ["options"],
    description: "Open settings.",
    run: () => setPanel("settings"),
  },
  {
    name: "keybinds",
    aliases: ["binds"],
    description: "Open keybindings.",
    run() {
      settingsReturn.set("bindings");
      setPanel("settings");
    },
  },
  {
    name: "spellbook",
    aliases: ["spells"],
    description: "Open Spells.",
    run(_, ctx) {
      if (ctx.spectating) ctx.say("Not available while spectating.");
      else setPanel("spellbook");
    },
  },
  {
    name: "layout",
    description: "Edit the layout.",
    run(_, ctx) {
      if (ctx.spectating) ctx.say("Not available while spectating.");
      else {
        selectedLayout.set(null);
        setMode("layout");
      }
    },
  },
  {
    name: "quickbind",
    description: "Set keys by pointing at action slots.",
    run(_, ctx) {
      if (ctx.spectating) ctx.say("Not available while spectating.");
      else setMode("quick");
    },
  },
  {
    name: "queue",
    aliases: ["play"],
    usage: "[ranked] [1v1|2v2|3v3]",
    description: "Join a queue.",
    run(args, ctx) {
      const words = args.toLowerCase().split(/\s+/).filter(Boolean);
      const ranked = words[0] === "ranked";
      const mode = (ranked ? words.slice(1) : words).join(" ");
      if (!words.length) openPlay("queue");
      else if (!isQueueMode(mode)) ctx.say("Usage: /queue [ranked] 1v1, 2v2 or 3v3.");
      else if (ctx.inMatch) ctx.say("Leave your match first.");
      else {
        // The same checks as Play online's queue buttons (the door refuses
        // ranked to guests, in words).
        const state = ctx.queue.state.get();
        const queue = queueId(mode as QueueMode, ranked);
        const blocked = queueBlocked(state, queue);
        if (blocked) ctx.say(blocked);
        else if (state.phase !== "idle") ctx.say("You are already in a queue.");
        else ctx.queue.queue(queue);
      }
    },
  },
  {
    name: "practice",
    description: "Open practice.",
    run: () => openPlay("practice"),
  },
  {
    name: "host",
    description: "Host a custom match.",
    run: () => openPlay("host"),
  },
  {
    name: "lobby",
    description: "Open your custom lobby.",
    run(_, ctx) {
      if (!ctx.queue.state.get().lobby) ctx.say("You are not in a custom lobby.");
      else
        outsideMatch(ctx, "The custom lobby", () => {
          setPanel(null);
          customizerVisible.set(false);
          customLobbyVisible.set(true);
        });
    },
  },
  {
    name: "friends",
    description: "Open Friends.",
    run: () => friendsWindowVisible.set(true),
  },
  {
    name: "inventory",
    aliases: ["inv"],
    description: "Open Inventory.",
    run: () => inventoryWindowVisible.set(true),
  },
  {
    name: "character",
    aliases: ["char"],
    description: "Open Character.",
    run: () => characterWindowVisible.set(true),
  },
  {
    name: "preview",
    usage: "<loot|rank|party|all> [option]",
    description: "Show sample notices. Nothing is saved.",
    admin: true,
    run(args, ctx) {
      const shown = previewMessages(args);
      if ("error" in shown) ctx.say(shown.error);
      else for (const message of shown.messages) ctx.queue.preview(JSON.stringify(message));
    },
  },
  {
    name: "scoreboard",
    description: "Show the last match's scoreboard again.",
    run(_, ctx) {
      if (!reopenPostMatchScoreboard()) ctx.say("No finished match yet.");
    },
  },
  {
    name: "fps",
    aliases: ["latency", "ping"],
    description: "Show or hide FPS and latency.",
    run: () => togglePerformanceDisplay(),
  },
  {
    name: "diagnostics",
    description: "Show or hide diagnostics.",
    admin: true,
    run: () => diagnosticsVisible.set(!diagnosticsVisible.get()),
  },
  {
    name: "mapeditor",
    description: "Open the map editor.",
    admin: true,
    run() {
      setPanel(null);
      mapEditorVisible.set(true);
    },
  },
  {
    name: "whisper",
    aliases: ["w"],
    usage: "<Name#0000> <message>",
    description: "Whisper to a friend.",
    run(args, ctx) {
      const { handle, rest } = handleArg(args);
      if (!handle || !rest) ctx.say("Usage: /w Name#0000 followed by your message.");
      else ctx.queue.whisper(handle, rest);
    },
  },
  {
    name: "reply",
    aliases: ["r"],
    usage: "<message>",
    description: "Reply to the last whisper.",
    run(args, ctx) {
      const to = ctx.queue.chat.get().whisperTo;
      if (!to || !isHandle(to)) ctx.say("No whispers yet.");
      else if (!args) ctx.say("Usage: /r followed by your reply.");
      else ctx.queue.whisper(to, args);
    },
  },
  {
    name: "ignore",
    usage: "<Name#0000>",
    description: "Hide a player's messages.",
    run(args, ctx) {
      const { handle } = handleArg(args);
      if (!handle) ctx.say("Usage: /ignore Name#0000.");
      else ctx.queue.ignore(handle, true);
    },
  },
  {
    name: "unignore",
    usage: "<Name#0000>",
    description: "Show a player's messages again.",
    run(args, ctx) {
      const { handle } = handleArg(args);
      if (!handle) ctx.say("Usage: /unignore Name#0000.");
      else ctx.queue.ignore(handle, false);
    },
  },
  {
    name: "clear",
    description: "Clear the chat.",
    run: (_, ctx) => ctx.queue.clearChat(),
  },
  {
    name: "mute",
    usage: "<Name#0000> [minutes]",
    description: "Stop a player's chat (up to a week; 60 minutes by default).",
    admin: true,
    run(args, ctx) {
      const { handle, rest } = handleArg(args);
      const minutes = rest ? Number(rest) : 60;
      if (!handle || !Number.isInteger(minutes) || minutes < 1 || minutes > 10_080)
        ctx.say("Usage: /mute Name#0000 followed by 1 to 10080 minutes.");
      else
        void admin(ctx, "mute", { handle, minutes }, `${handle} is muted for ${minutes} minutes.`);
    },
  },
  {
    name: "unmute",
    usage: "<Name#0000>",
    description: "Let a muted player chat again.",
    admin: true,
    run(args, ctx) {
      const { handle } = handleArg(args);
      if (!handle) ctx.say("Usage: /unmute Name#0000.");
      else void admin(ctx, "mute", { handle, minutes: 0 }, `${handle} is no longer muted.`);
    },
  },
  {
    name: "clearname",
    usage: "<Name#0000>",
    description: "Remove a player's name; they pick a new one.",
    admin: true,
    run(args, ctx) {
      const { handle } = handleArg(args);
      if (!handle) ctx.say("Usage: /clearname Name#0000.");
      else void admin(ctx, "handles/clear", { handle }, `The name ${handle} has been cleared.`);
    },
  },
];

/** Runs `text` if it is a command; `false` when it is chat to send. */
export function runSlash(text: string, ctx: CommandContext): boolean {
  const typed = parseSlash(text);
  if (!typed) return false;
  // A bare `/` is nothing to run (and nothing to send).
  if (!typed.name) {
    if (typed.args) ctx.say("Type a command after the slash, like /help.");
    return true;
  }
  const command = findCommand(CHAT_COMMANDS, typed.name, ctx.admin);
  if (command) command.run(typed.args, ctx);
  else ctx.say(unknownCommandText(typed.name));
  return true;
}

/** The page's context: the live queue, account and match. */
export function pageCommandContext(queue: Queue): CommandContext {
  // As the game menu decides them.
  const link = networkLink.get()?.state.get();
  const snapshot = engine.get();
  return {
    queue,
    admin: !!accountService.get()?.state.get().me?.admin,
    inMatch: link ? inMatchOf(link) : false,
    spectating: !!link?.status?.spectator || !!snapshot?.spectating,
    say: (text) => queue.system(text),
    fetch: (url, init) => fetch(new URL(url, window.location.origin), init),
  };
}
