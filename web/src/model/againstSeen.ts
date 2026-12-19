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

/**
 * The difference of the face underneath at one point of the list, in the frame of the side up, as the 3D view is given it: undefined
 * before the first turn (the core gives it empty) and for a core that lacks it. The snapshot's type does not name it yet, so it is
 * read through a structure of its own.
 */
export function againstBelowAt(
  result: { snapshots?: object[] } | null | undefined,
  at: number,
): { difference: Float32Array; kinds: Uint8Array | undefined } | undefined {
  const snapshot = result?.snapshots?.[at] as { againstBelow?: Float32Array; againstBelowKinds?: Uint8Array } | undefined;
  if (!snapshot?.againstBelow || snapshot.againstBelow.length === 0) return undefined;
  return { difference: snapshot.againstBelow, kinds: snapshot.againstBelowKinds };
}

/**
 * The map the words under the pointer are read from: after a turn (`turned`: the underside as the side up sees it is given), the side
 * up's looked at from above and the face underneath's looked at from below. A list with no turn has one map, read from either side.
 */
export function mapFor<T>(look: "above" | "below", above: T | null, below: T | null, turned = true): T | null {
  return turned && look === "below" ? below : above;
}
