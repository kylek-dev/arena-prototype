import type { SyncStatus } from "../runtime/preference-sync";
import { createStore } from "./store";
/** How the profiles stand to the account's (ADR 0205). */
export const preferenceSyncStatus = createStore<SyncStatus>("off");
