// The pieces of one floor: a part's flat area that narrows at a neck is kept by the core as levels of its own, the key of each the
// whole area's key followed by `/p@x,y`. Free of the window and the core, so that it can be tested.

import { pickedLevel, pickedKeys, type Level, type Picked } from "./levels";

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
