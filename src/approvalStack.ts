// v0.9.5.3: pure state rules for stacked approval (Allow / Deny) cards. No React in here, so the
// rules can be checked directly (see approvalStack.test.mjs).

/** A waiting card is denied by Sidekix after 30 seconds. */
export const APPROVAL_TIMEOUT_MS = 30_000;
/** Two or more waiting cards collapse into one compact card. */
export const COLLAPSE_AT = 2;

export type StackView = "none" | "single" | "collapsed" | "expanded";

export function stackView(count: number, expanded: boolean): StackView {
  if (count <= 0) return "none";
  if (count < COLLAPSE_AT) return "single";
  return expanded ? "expanded" : "collapsed";
}

/** Whole seconds left before a card asked at `askedAt` times out (0 once it has). */
export function secondsLeft(askedAt: number, now: number, timeoutMs = APPROVAL_TIMEOUT_MS): number {
  return Math.max(0, Math.ceil((askedAt + timeoutMs - now) / 1000));
}

/** Seconds left on the card that runs out first. */
export function soonestLeft(askedAts: number[], now: number): number {
  if (askedAts.length === 0) return 0;
  return Math.min(...askedAts.map((at) => secondsLeft(at, now)));
}

/** Cards whose 30 seconds ran out; the backend already denied them, so the UI drops them. */
export function withoutExpired<T extends { askedAt: number }>(asks: T[], now: number): T[] {
  return asks.filter((ask) => now < ask.askedAt + APPROVAL_TIMEOUT_MS);
}

export function pendingLabel(count: number): string {
  return `${count} pending approval${count === 1 ? "" : "s"}`;
}
