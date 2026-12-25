// The sounds of what happens without a control (ADR 0197): the queue, invites,
// whispers, rewards, the forge, what is worn, a dragged spell, and the screens
// that are not one of ui/'s windows. This only watches the stores.
import type { QueueState } from "../domain/matchmaking";
import type { Drop, Reward } from "../domain/rewards";
import type { UiSound } from "../domain/ui-sounds";
import { customizerVisible } from "../state/appearance";
import { config } from "../state/config";
import { forgeState } from "../state/inventory";
import { type ProgressNotice, progressNotices } from "../state/progress";
import { customLobbyVisible, draggingSpell, scoreboardVisible } from "../state/session";
import type { Queue } from "./matchmaking";
import { playUi } from "./ui-sounds";

type Store<T> = { get(): T; subscribe(listener: () => void): () => void };

/** Notices of what the player did themselves. */
const OWN_DOING = new Set(["cancelled", "declined"]);

/** The sound of the queue going from one state to the next. A connection that
 * opens tells what already was: that is not news. */
export function queueSound(before: QueueState, after: QueueState): UiSound | null {
  if (after.phase === "ready" && before.phase !== "ready") return "match_found";
  if (before.connection !== "online" || after.connection !== "online") return null;
  if (after.phase === "queued" && before.phase === "idle") return "queue_joined";
  const told = after.phase === "idle" && after.notice !== before.notice ? after.notice : null;
  const refused = (told && !OWN_DOING.has(told)) || after.inviteError !== before.inviteError;
  return refused && (told || after.inviteError) ? "denied" : null;
}

/** One key for each invite and challenge waiting for an answer. */
export const inviteKeys = (state: Pick<QueueState, "invites" | "challenges">) => [
  ...state.invites.map((invite) => `invite ${invite.from} ${invite.code}`),
  ...state.challenges.map((challenge) => `challenge ${challenge.from}`),
];

/** A drop that is more than part of the reward. */
function dropSound(drop: Drop | null): UiSound | null {
  switch (drop?.rarity) {
    case "rare":
      return "item_rare";
    case "epic":
      return "item_epic";
    case "legendary":
      return "item_legendary";
    default:
      return null;
  }
}

/** What a match paid, by the best thing in it. */
export function rewardSound(reward: Reward): UiSound {
  const drop = dropSound(reward.drop);
  const levelled = reward.after.level > reward.before.level;
  if (levelled && (drop === null || drop === "item_rare")) return "level_up";
  return drop ?? "reward";
}

/** A notice's sound. A rating is silent: it falls as often as it rises. */
export function noticeSound(notice: ProgressNotice): UiSound | null {
  if (notice.kind === "party_drop") return dropSound(notice.drop);
  return notice.kind === "reward" ? rewardSound(notice.reward) : null;
}

/** Calls `changed` with a store's value before and after each change. */
function watch<T>(store: Store<T>, changed: (before: T, after: T) => void) {
  let before = store.get();
  return store.subscribe(() => {
    const last = before;
    before = store.get();
    changed(last, before);
  });
}

export function installUiSoundEvents(queue: Pick<Queue, "state" | "chat">) {
  let barsInHand = config().bars;
  const stops = [
    watch(queue.state, (before, after) => {
      const sound = queueSound(before, after);
      if (sound) playUi(sound);
      // Under the scoreboard the match's pay has no notice of its own.
      if (after.rewarded && after.rewarded !== before.rewarded) playUi(rewardSound(after.rewarded));
      const known = new Set(inviteKeys(before));
      if (inviteKeys(after).some((key) => !known.has(key))) playUi("invite");
    }),
    watch(queue.chat, (before, after) => {
      const last = before.messages.at(-1)?.id ?? Number.NEGATIVE_INFINITY;
      // `to` is set on the player's own.
      if (after.messages.some((m) => m.id > last && m.channel === "whisper" && !m.to))
        playUi("whisper");
    }),
    watch(progressNotices, (before, after) => {
      const last = before.at(-1)?.id ?? 0;
      for (const notice of after) {
        const sound = notice.id > last ? noticeSound(notice) : null;
        if (sound) playUi(sound);
      }
    }),
    watch(forgeState, (before, after) => {
      if (after.error && after.error !== before.error) playUi("denied");
      else if (after.made && after.made !== before.made) playUi("forge");
      // Done without a word: something was worn or taken off.
      else if (before.busy && !after.busy && !after.error && !after.made) playUi("equip");
    }),
    watch(draggingSpell, (_, dragging) => {
      if (dragging) {
        barsInHand = config().bars;
        playUi("pick_up");
      } else if (config().bars !== barsInHand) playUi("put_down");
    }),
    ...[customLobbyVisible, scoreboardVisible, customizerVisible].map((shown) =>
      watch(shown, (_, open) => playUi(open ? "window_open" : "window_close")),
    ),
  ];
  return () => {
    for (const stop of stops) stop();
  };
}
