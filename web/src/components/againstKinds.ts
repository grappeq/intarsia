// Which colours of the difference from the part are in what the stock's 3D view shows, for its key, and whether the key may say that
// nothing is cut into the part. Free of the window. The rules are those the picture is coloured by (`kindOfDifference`): the key and
// the picture cannot disagree.

import type { PartChecked } from "../core/types";
import { kindOfDifference, type AgainstKind, type AgainstMap } from "./against";

/** The maps of the difference a view draws. */
export type ShownMaps =
  /** A bar turned on the 4th axis, drawn round: a cell that is cut into is a fault, whatever made it (`roundPaint`). */
  | { round: { against: ArrayLike<number>; columns: number; rows: number } }
  /** The stock as seen from above, as it is coloured, and after a turn the face underneath (`needsBelow`: the view draws one). */
  | { top: AgainstMap | null; below: AgainstMap | null; needsBelow: boolean };

export interface KindsShown {
  present: Set<AgainstKind>;
  /**
   * "Cut into the part: none" may be said: every map there is to show was looked through whole, nothing was left unchecked, and no cut
   * into a part is in any, nor one made as drawn: that takes of the part too, though it is no fault.
   */
  none: boolean;
}

/**
 * `everyCutChecked`: what the maps were made from held every cut against every part (`checkedWhole`). Without that word nothing is
 * said to be none.
 */
export function kindsShown(maps: ShownMaps, everyCutChecked: boolean): KindsShown {
  const present = new Set<AgainstKind>();
  // Whether any cell was held against a part at all.
  let compared = false;
  const look = (diff: ArrayLike<number>, bits?: ArrayLike<number>) => {
    for (let k = 0; k < diff.length; k++) {
      if (!Number.isNaN(diff[k])) compared = true;
      const kind = kindOfDifference(diff[k], bits ? bits[k] : 0);
      if (kind) present.add(kind);
    }
  };
  let whole: boolean;
  if ("round" in maps) {
    const { against, columns, rows } = maps.round;
    look(against);
    whole = against.length > 0 && against.length === columns * rows;
  } else {
    for (const map of [maps.top, maps.below]) if (map) look(map.diff, map.bits);
    whole = maps.top !== null && (!maps.needsBelow || maps.below !== null);
  }
  return { present, none: whole && compared && everyCutChecked && !present.has("fault") && !present.has("drawn") };
}

/**
 * Whether the worked-out stock's difference holds all there is to say of cuts into the parts: every part checked and
 * with something to compare, no side or step left unchecked, and no cut into a part reported anywhere in the list, as drawn or not, since
 * one made on an edge is not on the maps seen from above.
 */
export function checkedWhole(models: readonly PartChecked[] | undefined): boolean {
  if (!models || models.length === 0) return false;
  return models.every(
    (part) =>
      part.unchecked === null &&
      part.cells > 0 &&
      !part.notCheckedOn?.length &&
      !part.notCheckedRoundSteps?.length &&
      !part.tied &&
      !part.faced &&
      !part.drawn &&
      !part.tiedRound &&
      !part.drawnRound &&
      !part.sides?.some((side) => side.notChecked || side.tied || side.faced || side.drawn),
  );
}
