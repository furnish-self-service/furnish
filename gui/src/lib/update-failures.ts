// When to tell the person that collections haven't updated for a while: they may only ever see the
// tray icon. Collections keep the time of their first failure since the last successful update (see
// `failingSince`), so this works across restarts.

/** Updates failing for less than this stay silent, like being offline for an evening. */
export const LASTING_MS = 24 * 60 * 60_000;
/** At start and after sleep the network can take a moment: warn once a second check, this much
 *  later, failed too. */
export const CONFIRM_MS = 10 * 60_000;

interface Failing {
  name: string;
  failingSince: number | null;
}
/** The failures the person was told about: `failingSince` by collection. */
export type Told = Record<string, number>;

export const isTold = (c: Failing, told: Told) => c.failingSince !== null && told[c.name] === c.failingSince;

/**
 * What to do after an update check. `suspectedAt`: when an earlier check found lasting failures
 * that weren't confirmed yet. `tell`: the collections to notify about now; `recheck`: look again
 * after CONFIRM_MS.
 */
export function assess<C extends Failing>(collections: C[], told: Told, suspectedAt: number | null, now: number): { tell: C[]; suspectedAt: number | null; recheck: boolean } {
  const lasting = collections.filter((c) => c.failingSince !== null && now - c.failingSince >= LASTING_MS && !isTold(c, told));
  if (!lasting.length) return { tell: [], suspectedAt: null, recheck: false };
  const waited = suspectedAt === null ? null : now - suspectedAt;
  // Much later than planned: the computer slept in between, so this is a first check again.
  if (waited === null || waited < 0 || waited > 2 * CONFIRM_MS) return { tell: [], suspectedAt: now, recheck: true };
  if (waited < CONFIRM_MS) return { tell: [], suspectedAt, recheck: true };
  return { tell: lasting, suspectedAt: null, recheck: false };
}

/** The signed-out address one of these collections comes from, if any: signing in there helps. */
export const signInFor = <E extends { origin: string; signedIn: boolean | null }>(collections: { url: string }[], endpoints: E[]) =>
  endpoints.find((e) => e.signedIn === false && collections.some((c) => c.url.startsWith(`${e.origin}/`)));
