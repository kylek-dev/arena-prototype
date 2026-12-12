// What the player just earned (ADR 0090) and how their rank moved (ADR
// 0089), shown in game as they arrive: a notice at the top of the screen
// for each, and a marker on the Inventory button until a new item is seen.

import type { RankStanding } from "../domain/ranked";
import type { QueueId } from "../domain/matchmaking";
import type { Drop, Reward } from "../domain/rewards";
import { createStore } from "./store";

export type ProgressNotice = { id: number; preview: boolean } & (
  | { kind: "reward"; reward: Reward }
  | {
      kind: "rating";
      queue: QueueId;
      standing: "won" | "lost" | "draw";
      before: RankStanding;
      after: RankStanding;
    }
  | { kind: "party_drop"; from: string; drop: Drop }
);
type NewNotice = ProgressNotice extends infer N
  ? N extends ProgressNotice
    ? Omit<N, "id">
    : never
  : never;

/** At most this many notices show at once; the oldest goes first. */
export const MAX_NOTICES = 3;

export const progressNotices = createStore<ProgressNotice[]>([]);
/** A drop arrived that the Inventory window has not shown yet. */
export const inventoryUnseen = createStore(false);

let next = 1;

export function addNotice(notice: NewNotice) {
  const shown = [...progressNotices.get(), { ...notice, id: next++ } as ProgressNotice];
  progressNotices.set(shown.slice(-MAX_NOTICES));
}

export function dismissNotice(id: number) {
  progressNotices.set(progressNotices.get().filter((notice) => notice.id !== id));
}
