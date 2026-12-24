// The parts as the 3D look shows them. Free of the window, so that it can be
// tested.

import { stanceOf, type Stance } from "./stance";

/** A part to be shown: its triangles as it stands, nine numbers each, with the part at the stock's corner on its bottom, and where it lies. */
export interface Shown {
  /** The placed model it is of, so that a click on it in 3D can name the part. */
  id: number;
  triangles: Float32Array;
  /** Where the corner of its box lies, and how far it is lifted off the stock's bottom, mm. */
  at: [number, number, number];
  /** How it stands and is turned, as a key: another and the triangles are another part's. */
  of?: string;
}

type P3 = [number, number, number];

/** What is known of a part's triangles as it stands, as the keeping of them has it: they, or why they are not there. */
type KnownMesh = { outlines: Float32Array } | { missing: true } | { failed: string } | undefined;

/**
 * The parts that can be shown, each with where it lies, and how many are still being worked out. `meshOf` gives what is known of
 * a part's triangles, for the part at the stock's corner on its bottom. One whose model is not kept or not read is in neither.
 */
export function shownOf(models: readonly ({ id: number; at: readonly [number, number]; lift?: number; turn?: number } & Partial<Stance>)[], meshOf: (id: number) => KnownMesh): { parts: Shown[]; reading: number } {
  const parts: Shown[] = [];
  let reading = 0;
  for (const model of models) {
    const known = meshOf(model.id);
    if (!known) reading++;
    else if ("outlines" in known) parts.push({ id: model.id, triangles: known.outlines, at: [model.at[0], model.at[1], model.lift ?? 0], ...(model.up ? { of: `${stanceOf(model as Stance)}|${model.turn ?? 0}` } : {}) });
  }
  return { parts, reading };
}

/** What a scene of parts is made of: it is made anew only when this changes. A part is told by how it stands and is turned, and its triangles by how many they are and their first and last numbers: two tilts can share those. */
export function shownKey(parts: readonly Shown[]): string {
  return parts.map((part) => `${part.id}#${part.of ?? ""}#${part.triangles.length}:${part.triangles[0]}:${part.triangles[part.triangles.length - 1]}:${part.at.join(",")}`).join("|");
}

/**
 * The box round the stock and every part shown, in the stock's millimetres with z up from the stock's bottom: its lowest and its
 * highest corner. A part that reaches out of the stock makes it larger, so that all of the part is in view.
 */
export function partsBox(stock: readonly [number, number, number], parts: readonly Pick<Shown, "triangles" | "at">[]): [P3, P3] {
  const low: P3 = [0, 0, 0];
  const high: P3 = [stock[0], stock[1], stock[2]];
  for (const { triangles, at } of parts) {
    for (let i = 0; i + 2 < triangles.length; i += 3) {
      for (let axis = 0; axis < 3; axis++) {
        const value = triangles[i + axis] + at[axis];
        if (value < low[axis]) low[axis] = value;
        if (value > high[axis]) high[axis] = value;
      }
    }
  }
  return [low, high];
}

/**
 * How far from the middle of a box the camera stands to have all of the box in view, whichever way it is looked at: the box is
 * `spans` along x, y and z, the camera sees `fov` degrees from top to bottom, and the view is `aspect` times as wide as high.
 */
export function viewDistance(spans: readonly [number, number, number], fov: number, aspect: number): number {
  const radius = Math.hypot(...spans) / 2;
  const vertical = ((fov * Math.PI) / 180) / 2;
  const horizontal = Math.atan(Math.tan(vertical) * (aspect > 0 ? aspect : 1));
  // The ball round the box, inside the narrower of the two angles, with a little air.
  return (radius / Math.sin(Math.min(vertical, horizontal))) * 1.1;
}

/** What is said under the 3D look of the parts that are not in it, or nothing. Short: why is beside each part in the panel. */
export function shownNote(total: number, shown: number, reading: number): string {
  const lacking = total - shown - reading;
  if (lacking > 0) return lacking === total ? (total === 1 ? "The part cannot be shown." : "No part can be shown.") : `${lacking} of ${total} parts cannot be shown.`;
  return reading > 0 && shown === 0 ? "Reading…" : "";
}

/**
 * The list of parts a 3D view goes on showing, from the one it showed and the parts that can be shown now. While a part is being
 * worked out, as after a turn, what was shown stays, so that a part does not blink out and in; with nothing shown yet, what there
 * is is shown at once. The list is the same list for as long as nothing of it changes, so that a view is not made anew for nothing.
 */
export function keptShown(kept: { parts: Shown[]; key: string }, now: Shown[], reading: number): { parts: Shown[]; key: string } {
  if (reading > 0 && kept.parts.length > 0) return kept;
  const key = shownKey(now);
  return key === kept.key ? kept : { parts: now, key };
}
