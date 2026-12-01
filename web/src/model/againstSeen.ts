// Whether, and where, a worked-out stock was held against the parts of the 3D models. Kept apart from the 3D view so that the
// address (state/route.ts) can ask it without hanging on components. Nothing here touches the window.

/** The part of a worked-out stock that says whether it was held against a part. */
export interface Checkable {
  snapshots?: { against?: ArrayLike<number>; againstKinds?: ArrayLike<number> }[];
}

/**
 * Whether some point of the list has a difference to colour. A part that is said to be checked without any snapshot carrying
 * the numbers (an older core, a mismatch) is not enough: there would be nothing to see.
 */
export function hasAgainst(result: Checkable | null | undefined): boolean {
  return result?.snapshots?.some((s) => s.against !== undefined && s.against.length > 0) ?? false;
}

/** The difference at one point of the list, as the 3D view is given it: undefined for a point that has none (the fresh stock too, or an older core). */
export function againstAt<T extends Float32Array | Uint8Array>(
  result: { snapshots?: { against?: Float32Array; againstKinds?: T }[] } | null | undefined,
  at: number,
): { difference: Float32Array; kinds: T | undefined } | undefined {
  const snapshot = result?.snapshots?.[at];
  if (!snapshot?.against || snapshot.against.length === 0) return undefined;
  return { difference: snapshot.against, kinds: snapshot.againstKinds };
}
