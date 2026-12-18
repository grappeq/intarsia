import { describe, expect, it } from "vitest";

import { floorKey, isPiece, pickedFloorClick, piecesOfFloor } from "./floorPieces";
import { pickedLevel, type Picked } from "./levels";

// A floor kept as three pieces, another level that is not split, and a second split floor.
const C = "area@c/p@50,6";
const C1 = "area@c/p@10,-2";
const C2 = "area@c/p@20,14";
const B = "area@b";
const D = "area@d/p@5,5";
const D1 = "area@d/p@9,9";
const ALL = [C, C1, C2, B, D, D1];
const none: Picked = { ids: [], levels: {} };
const pick = (shape: number, key: string) => ({ shape, key });

describe("the pieces of one floor", () => {
  it("name the floor a piece's key starts with, and a level that is not split by its own key", () => {
    expect(floorKey(C1)).toBe("area@c");
    expect(floorKey(B)).toBe("area@b");
    expect(isPiece(C)).toBe(true);
    expect(isPiece(B)).toBe(false);
  });

  it("are every key of the outline that starts with the floor's, and one level alone where it is not split", () => {
    expect(piecesOfFloor(ALL, C2)).toEqual([C, C1, C2]);
    expect(piecesOfFloor(ALL, D)).toEqual([D, D1]);
    expect(piecesOfFloor(ALL, B)).toEqual([B]);
  });
});

describe("a plain click on a piece", () => {
  it("picks the piece under the pointer", () => {
    expect(pickedFloorClick(none, ALL, pick(13, C1))).toEqual({ ids: [13], levels: { "13": [C1] } });
  });

  it("picks every piece of its floor when it is the only thing picked already, and no piece of another floor", () => {
    const once = pickedFloorClick(none, ALL, pick(13, C1));
    expect(pickedFloorClick(once, ALL, pick(13, C1))).toEqual({ ids: [13], levels: { "13": [C1, C, C2] } });
    // With the whole floor picked, a click on one of its pieces picks that piece alone.
    const floor = pickedFloorClick(once, ALL, pick(13, C1));
    expect(pickedFloorClick(floor, ALL, pick(13, C1))).toEqual({ ids: [13], levels: { "13": [C1] } });
  });

  it("picks one piece alone where something else is picked too, as a click on a level does", () => {
    const two = pickedLevel(pickedLevel(none, ALL, { shape: 13, key: C1 }, "only"), ALL, { shape: 13, key: B }, "add");
    expect(pickedFloorClick(two, ALL, pick(13, C1))).toEqual({ ids: [13], levels: { "13": [C1] } });
    const other = { ids: [13, 7], levels: { "13": [C1] } };
    expect(pickedFloorClick(other, ALL, pick(13, C1))).toEqual({ ids: [13], levels: { "13": [C1] } });
  });

  it("picks a piece of a floor after another's whole floor as the piece alone", () => {
    const floor = { ids: [13], levels: { "13": [D, D1] } };
    expect(pickedFloorClick(floor, ALL, pick(13, C))).toEqual({ ids: [13], levels: { "13": [C] } });
  });

  it("leaves a level that is not split as it is, picked alone however often it is clicked", () => {
    const once = pickedFloorClick(none, ALL, pick(13, B));
    expect(once).toEqual({ ids: [13], levels: { "13": [B] } });
    expect(pickedFloorClick(once, ALL, pick(13, B))).toEqual(once);
  });
});

describe("a click with ctrl or shift on a piece", () => {
  it("adds it to what is picked and takes it out again, one piece at a time", () => {
    const one = pickedFloorClick(none, ALL, pick(13, C));
    const two = pickedLevel(one, ALL, { shape: 13, key: C1 }, "toggle");
    expect(two).toEqual({ ids: [13], levels: { "13": [C, C1] } });
    expect(pickedLevel(two, ALL, { shape: 13, key: C }, "toggle")).toEqual({ ids: [13], levels: { "13": [C1] } });
  });

  it("adds a level that is not split as before", () => {
    const one = pickedFloorClick(none, ALL, pick(13, C));
    expect(pickedLevel(one, ALL, { shape: 13, key: B }, "add")).toEqual({ ids: [13], levels: { "13": [C, B] } });
  });
});
