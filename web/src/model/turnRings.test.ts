import { describe, expect, it } from "vitest";
import type { Design, PlacedModel } from "../core/types";
import { partPickable } from "../state/arrangeParts";
import { isClick, pickAction, pressTracker, ringRadius, type Quat, type V3 } from "./turnRings";
import { about } from "./rotateSums";


describe("the rings", () => {
  it("is ringed beyond its farthest corner, and never by nothing", () => {
    expect(ringRadius([3, 4, 0])).toBeGreaterThan(5);
    expect(ringRadius([10, 1, 1])).toBeGreaterThan(10);
    expect(ringRadius([0, 0, 0])).toBeGreaterThan(0);
  });
});

describe("a point turned about another", () => {
  it("goes round it, and the middle stays", () => {
    const quarter: Quat = [0, 0, Math.SQRT1_2, Math.SQRT1_2];
    const centre: V3 = [10, 20, 5];
    expect(about(quarter, centre, [14, 20, 5]).map((v) => Math.round(v * 1e9) / 1e9)).toEqual([10, 24, 5]);
    expect(about(quarter, centre, centre)).toEqual(centre);
  });
});

describe("a click on the view", () => {
  const pickable = (id: number) => id !== 9;
  const click = (more: Partial<Parameters<typeof pickAction>[0]> = {}) => pickAction({ moved: false, hit: null, add: false, editing: true, pickable, ...more });

  it("is a click where the pointer stayed within a few pixels, and a drag of the view where it went further", () => {
    expect(isClick({ x: 10, y: 10 }, { x: 12, y: 11 })).toBe(true);
    expect(isClick({ x: 10, y: 10 }, { x: 10, y: 10 })).toBe(true);
    expect(isClick({ x: 10, y: 10 }, { x: 14, y: 10 })).toBe(false);
    expect(isClick({ x: 10, y: 10 }, { x: 20, y: 30 })).toBe(false);
  });

  it("selects the part it is on, or adds it with a key", () => {
    expect(click({ hit: 3 })).toEqual({ type: "clickPart", id: 3, add: false });
    expect(click({ hit: 3, add: true })).toEqual({ type: "clickPart", id: 3, add: true });
  });

  it("clears the selection on nothing, unless a key is held", () => {
    expect(click()).toEqual({ type: "setSelection", ids: [] });
    expect(click({ add: true })).toBeNull();
  });

  it("does nothing for a drag, while shapes are picked, or on a part that cannot be selected", () => {
    expect(click({ moved: true, hit: 3 })).toBeNull();
    expect(click({ moved: true })).toBeNull();
    expect(click({ editing: false, hit: 3 })).toBeNull();
    expect(click({ editing: false })).toBeNull();
    expect(click({ hit: 9 })).toBeNull();
  });
});

const FP = "a".repeat(64);
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const plate: PlacedModel = { id: 2, fingerprint: FP, name: "plate.step", up: "+y", at: [100, 10], size: [30, 14, 8], lift: 2, turn: 90 };
const board = (extra: Partial<Design> = {}): Design => ({
  sourceName: "t.svg",
  width: 200,
  height: 100,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, model: 1 }],
  regions: [],
  models: [bracket, plate],
  ...extra,
});

describe("a click on a part on a hidden layer", () => {
  it("does nothing, where the store's own rule says the part cannot be picked", () => {
    const hidden = board({ layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "bracket.step", locked: true, hidden: true, model: 1 }] });
    const pickable = (id: number) => partPickable(hidden, id);
    expect(pickAction({ moved: false, hit: 1, add: false, editing: true, pickable })).toBeNull();
    expect(pickAction({ moved: false, hit: 2, add: false, editing: true, pickable })).toEqual({ type: "clickPart", id: 2, add: false });
  });
});

describe("the pointers on the view", () => {
  it("make a click of one pointer let go where it was pressed, and a drag of one that went further", () => {
    const press = pressTracker();
    press.down(1, 10, 10, 0);
    expect(press.up(1, 11, 10)).toEqual({ moved: false });
    press.down(1, 10, 10, 0);
    expect(press.up(1, 40, 10)).toEqual({ moved: true });
  });

  it("make nothing of a button that is not the first, of a pointer that was not pressed, or of one cancelled", () => {
    const press = pressTracker();
    press.down(1, 0, 0, 2);
    expect(press.up(1, 0, 0)).toBeNull();
    expect(press.up(7, 0, 0)).toBeNull();
    press.down(1, 0, 0, 0);
    press.cancel(1);
    expect(press.up(1, 0, 0)).toBeNull();
  });

  it("make no click of a pinch, even when one finger is let go alone", () => {
    const press = pressTracker();
    press.down(1, 0, 0, 0);
    press.down(2, 50, 0, 0);
    expect(press.up(2, 50, 0)).toBeNull();
    expect(press.up(1, 0, 0)).toBeNull();
    // After both are up, a new press is a click again.
    press.down(3, 5, 5, 0);
    expect(press.up(3, 5, 5)).toEqual({ moved: false });
  });
});
