// When the page needs an arena map (ADR 0201): one is loaded only for a
// match, for practice, or behind the character maker, and freed for the hub
// and the launcher. Pure, so it is unit tested.

import type { HubState } from "./hub";
import type { LinkState } from "./network";

type Link = Pick<LinkState, "phase" | "world" | "status"> | null;

const active = (link: Link): link is NonNullable<Link> =>
  !!link && link.phase !== "idle" && link.phase !== "ended";

/** Whether the page shows (or is about to show) an arena. */
export function arenaWanted(page: {
  hub: HubState["status"];
  link: Link;
  /** The launcher page is up. */
  prematch: boolean;
  customizing: boolean;
}): boolean {
  if (active(page.link)) return !page.link.world;
  if (page.hub !== "out") return false;
  return !page.prematch || page.customizing;
}

/** Whether the scene behind is not that arena yet, so a loading screen
 * covers it: until the server has named the match's map and seated the
 * player, and until the map is loaded. A connection lost later is the
 * reconnect banner's to show, not this. */
export function arenaCovered(
  wanted: boolean,
  link: Link,
  map: { ready: boolean } | undefined,
): boolean {
  if (!wanted) return false;
  if (active(link) && (link.status?.seat ?? null) === null && !link.status?.spectator) return true;
  return map?.ready === false;
}
