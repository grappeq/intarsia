// The pieces of one floor: a part's flat area split by height is kept by the core as levels of its own, the key of each the
// whole area's key followed by `/p@x,y`. Free of the window and the core, so that it can be tested.

import type { Design, Step } from "../core/types";
import { pickedLevel, pickedKeys, stepsWithLevelsCarried, type Level, type Picked } from "./levels";
import { tieOf } from "./tie";

/** What the core puts between a whole area's key and a piece's place in the key of a piece. */
const PIECE = "/p@";

/** The key the whole area had, of a level's key: the key itself for a level that is not a piece. */
export function floorKey(key: string): string {
  const at = key.indexOf(PIECE);
  return at < 0 ? key : key.slice(0, at);
}

/** Whether a level's key is of a piece of a floor that is split. */
export const isPiece = (key: string): boolean => key.includes(PIECE);

/** The keys of the levels of an outline that are pieces of the floor `key` is of, in the order given; `key` alone for a level that is not split. */
export function piecesOfFloor(all: readonly string[], key: string): string[] {
  if (!isPiece(key)) return [key];
  const floor = floorKey(key);
  return all.filter((other) => isPiece(other) && floorKey(other) === floor);
}

/**
 * What a plain click on a level of an outline whose levels are `all` picks, `picked` being what is picked now: that level alone,
 * and where it already is the only thing picked and is a piece of a split floor, every piece of its floor instead. A level that is
 * not a piece is picked as `pickedLevel` picks it.
 */
export function pickedFloorClick(picked: Picked, all: readonly string[], level: Level): Picked {
  const alone = picked.ids.length === 1 && picked.ids[0] === level.shape && pickedKeys(picked, level.shape, all).join("\n") === level.key;
  const pieces = alone ? piecesOfFloor(all, level.key) : [level.key];
  let next = pickedLevel(picked, all, level, "only");
  for (const key of pieces) next = pickedLevel(next, all, { shape: level.shape, key }, "add");
  return next;
}

/**
 * The steps with each pick of a floor that was whole, `K`, and that a part's outlines no longer have, carried to the pieces they now
 * have of it (keys that start with `K/p@`, in the outline's order), with what was typed and recorded for `K` on each. By keys alone,
 * for the outlines of part `modelId` in `design`, once its shapes are written anew. A key still there, a piece's whose floor is whole
 * again, and a key with no pieces stay as they are. The same steps where nothing is carried.
 */
export function stepsWithFloorsSplit(steps: Step[], design: Design, modelId: number): Step[] {
  const keys = new Map<number, Map<string, string[]>>();
  for (const step of steps) {
    const tie = step.task ? tieOf(step) : undefined;
    if (!tie) continue;
    const named: [string, string[]][] = [];
    for (const [id, picked] of Object.entries(tie.levels ?? {})) named.push([id, picked]);
    for (const by of [tie.levelCuts, tie.builtLevels]) for (const [id, typed] of Object.entries(by ?? {})) named.push([id, Object.keys(typed)]);
    for (const [id, picked] of named) {
      const feature = design.regions.find((region) => region.id === Number(id))?.feature;
      if (feature?.model !== modelId || feature.lost || !feature.areas) continue;
      const have = feature.areas.map((area) => area.key).filter((key): key is string => key !== undefined);
      const carry = keys.get(Number(id)) ?? new Map<string, string[]>();
      for (const key of picked) {
        if (have.includes(key) || carry.has(key)) continue;
        const pieces = have.filter((other) => other.startsWith(key + PIECE) && !other.slice(key.length + PIECE.length).includes(PIECE));
        if (pieces.length > 0) carry.set(key, pieces);
      }
      if (carry.size > 0) keys.set(Number(id), carry);
    }
  }
  return stepsWithLevelsCarried(steps, keys);
}
