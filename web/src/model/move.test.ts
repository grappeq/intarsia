import { describe, expect, it } from "vitest";
import type { Design, PlacedModel } from "../core/types";
import { modelBox } from "../state/arrange";
import { centredOn, draggedBy, inDrawing, liftedTo, MOST_AWAY, movedBy, movedTo, opposite, SIDES, stoodOn, tidyTurn, turnedTo, withModel, withoutModel } from "./place";
import { UPS } from "./turn";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });
const drawing = (models?: PlacedModel[]): Design => ({ sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], ...(models ? { models } : {}) });
const middle = (model: PlacedModel) => {
  const [x0, y0, x1, y1] = modelBox(model);
  return [(x0 + x1) / 2, (y0 + y1) / 2];
};
const near = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) < 1e-6);

describe("a part moved", () => {
  it("has the corner of its box where it is put, and nothing else of it changes", () => {
    expect(movedTo(part(), [5, -7.5])).toEqual(part({ at: [5, -7.5] }));
    expect(movedBy(part({ turn: 30, lift: 2 }), 1.5, -40)).toEqual(part({ at: [21.5, -10], turn: 30, lift: 2 }));
  });

  it("is the same part when it is put where it lies", () => {
    const model = part();
    expect(movedTo(model, [20, 30])).toBe(model);
    expect(movedBy(model, 0, 0)).toBe(model);
    // Less than can be told apart is nothing.
    expect(movedBy(model, 1e-9, 0)).toBe(model);
  });

  it("is put in the middle of the page, turned or not", () => {
    expect(centredOn(part(), drawing()).at).toEqual([60, 45]);
    // Turned a quarter, its box is 60 by 80.
    expect(centredOn(part({ turn: 90 }), drawing()).at).toEqual([70, 35]);
    expect(centredOn(part({ at: [60, 45] }), drawing())).toEqual(part({ at: [60, 45] }));
  });
});

describe("a part turned", () => {
  it("is turned about the middle of its box, which stays where it was", () => {
    for (const degrees of [90, 180, -90, 30, 45, 200]) {
      const turned = turnedTo(part(), degrees);
      expect(near(middle(turned), middle(part())), String(degrees)).toBe(true);
    }
    // A quarter turn of an 80 by 60 part at (20, 30): its box is then 60 by 80 about the same middle.
    expect(turnedTo(part(), 90)).toEqual(part({ turn: 90, at: [30, 20] }));
  });

  it("keeps its turn within half a turn either way, and no turn at all is not written", () => {
    expect([tidyTurn(0), tidyTurn(360), tidyTurn(-360), tidyTurn(190), tidyTurn(-190), tidyTurn(180), tidyTurn(-180), tidyTurn(540), tidyTurn(-0)]).toEqual([0, 0, 0, -170, 170, 180, 180, 180, 0]);
    expect("turn" in turnedTo(part({ turn: 90, at: [30, 20] }), 0)).toBe(false);
    expect(turnedTo(part({ turn: 90, at: [30, 20] }), 360)).toEqual(part());
  });

  it("is the same part when it is turned to where it stands", () => {
    const model = part({ turn: 90 });
    expect(turnedTo(model, 90)).toBe(model);
    expect(turnedTo(model, 450)).toBe(model);
    const straight = part();
    expect(turnedTo(straight, 0)).toBe(straight);
    expect(turnedTo(straight, 720)).toBe(straight);
  });
});

describe("a part stood with another side up", () => {
  it("has its size said anew, as it then stands, and the middle of its box where it was", () => {
    // 80 by 60 and 12 high; with the file's y up it is 80 by 12 and 60 high.
    const stood = stoodOn(part(), "+y");
    expect(stood.size).toEqual([80, 12, 60]);
    expect(stood.up).toBe("+y");
    expect(near(middle(stood), middle(part()))).toBe(true);
    expect(stoodOn(part(), "-x").size).toEqual([12, 60, 80]);
  });

  it("comes back to what it was, through any of the sides", () => {
    for (const first of UPS) {
      for (const second of UPS) {
        const back = stoodOn(stoodOn(stoodOn(part(), first), second), "+z");
        expect(back.size, `${first} ${second}`).toEqual([80, 60, 12]);
        expect(near(back.at, [20, 30]), `${first} ${second}`).toBe(true);
      }
    }
  });

  it("is turned over by the side opposite to the one that is up, which changes neither its size nor its place", () => {
    expect(UPS.map(opposite)).toEqual(["-z", "+z", "-y", "+y", "-x", "+x"]);
    expect(stoodOn(part(), opposite("+z"))).toEqual(part({ up: "-z" }));
    const model = part();
    expect(stoodOn(model, "+z")).toBe(model);
  });

  it("can be any of the six sides, each named once", () => {
    expect(SIDES.map((side) => side.up).sort()).toEqual([...UPS].sort());
    expect(new Set(SIDES.map((side) => side.name)).size).toBe(6);
  });
});

describe("a part lifted off the stock's bottom", () => {
  it("is lifted so far, never below the bottom, and no lift at all is not written", () => {
    expect(liftedTo(part(), 2.5)).toEqual(part({ lift: 2.5 }));
    expect("lift" in liftedTo(part({ lift: 2.5 }), 0)).toBe(false);
    expect("lift" in liftedTo(part({ lift: 2.5 }), -3)).toBe(false);
    const model = part({ lift: 2 });
    expect(liftedTo(model, 2)).toBe(model);
    const down = part();
    expect(liftedTo(down, 0)).toBe(down);
  });
});

describe("a drawing whose part is changed", () => {
  const [one, two] = [part(), part({ id: 2, at: [100, 10] })];

  it("has that part changed and the others as they were", () => {
    const design = drawing([one, two]);
    const moved = withModel(design, 2, (model) => movedBy(model, 5, 5));
    expect(moved.models).toEqual([one, part({ id: 2, at: [105, 15] })]);
    expect(moved.models![0]).toBe(one);
    expect(design.models).toEqual([one, two]);
  });

  it("is the same drawing when nothing changes, or there is no such part", () => {
    const design = drawing([one, two]);
    expect(withModel(design, 2, (model) => movedBy(model, 0, 0))).toBe(design);
    expect(withModel(design, 9, (model) => movedBy(model, 5, 5))).toBe(design);
    expect(withModel(drawing(), 1, (model) => movedBy(model, 5, 5)).models).toBeUndefined();
  });

  it("is without a part that is taken away, and without a list of parts when the last is", () => {
    const design = drawing([one, two]);
    expect(withoutModel(design, 1).models).toEqual([two]);
    expect("models" in withoutModel(withoutModel(design, 1), 2)).toBe(false);
    expect(withoutModel(design, 9)).toBe(design);
    expect(withoutModel(drawing(), 1).models).toBeUndefined();
  });
});

describe("a project whose drawing is changed", () => {
  it("is the same project when the change changes nothing, or it has no drawing: no step to undo", () => {
    const project = { id: "p1", design: drawing([part()]) };
    expect(inDrawing(project, (d) => withModel(d, 1, (m) => movedBy(m, 0, 0)))).toBe(project);
    expect(inDrawing(project, (d) => withModel(d, 9, (m) => movedBy(m, 5, 5)))).toBe(project);
    const none = { id: "p2", design: null };
    expect(inDrawing(none, (d) => withoutModel(d, 1))).toBe(none);
    const moved = inDrawing(project, (d) => withModel(d, 1, (m) => movedBy(m, 5, 0)));
    expect(moved).not.toBe(project);
    expect([moved.id, moved.design?.models?.[0].at]).toEqual(["p1", [25, 30]]);
  });
});

describe("a part at the limit of what the core takes", () => {
  it("is not put further from the stock's corner than that, by hand or by being turned or stood anew", () => {
    expect(movedTo(part(), [2e5, -2e5]).at).toEqual([MOST_AWAY, -MOST_AWAY]);
    expect(movedBy(part({ at: [MOST_AWAY, 0] }), 50, 0).at).toEqual([MOST_AWAY, 0]);
    // An 80 by 60 part turned a quarter is 60 by 80: its corner would go 10 further right, and 10 further down at the other end.
    expect(turnedTo(part({ at: [MOST_AWAY, 30] }), 90).at).toEqual([MOST_AWAY, 20]);
    expect(turnedTo(part({ at: [20, -MOST_AWAY] }), 90).at).toEqual([30, -MOST_AWAY]);
    // Stood on its edge it is 80 by 12: its corner would go 24 further back.
    expect(stoodOn(part({ at: [20, MOST_AWAY] }), "+y").at).toEqual([20, MOST_AWAY]);
    expect(liftedTo(part(), 2e5).lift).toBe(MOST_AWAY);
  });

  it("is left as it is by what is no number", () => {
    const model = part({ turn: 30, lift: 2 });
    expect(movedTo(model, [NaN, 1])).toBe(model);
    expect(movedTo(model, [1, Infinity])).toBe(model);
    expect(movedBy(model, NaN, 0)).toBe(model);
    expect(turnedTo(model, NaN)).toBe(model);
    expect(turnedTo(model, -Infinity)).toBe(model);
    expect(liftedTo(model, NaN)).toBe(model);
  });
});

describe("a part stood on any side from any other", () => {
  it("has the size that side gives, whichever side it stood on before", () => {
    const sizes: Record<string, number[]> = { "+z": [80, 60, 12], "-z": [80, 60, 12], "+y": [80, 12, 60], "-y": [80, 12, 60], "+x": [12, 60, 80], "-x": [12, 60, 80] };
    for (const from of UPS) for (const to of UPS) expect(stoodOn(stoodOn(part(), from), to).size, `${from} to ${to}`).toEqual(sizes[to]);
  });
});

describe("how far a part is dragged", () => {
  it("is the way the pointer went, in millimetres, with up on the stock being up on the screen", () => {
    // Half a millimetre to a pixel: 40 pixels right and 20 up are 20 mm right and 10 mm up.
    expect(draggedBy([100, 200], [140, 180], 0.5)).toEqual([20, 10]);
    expect(draggedBy([100, 200], [60, 230], 0.25)).toEqual([-10, -7.5]);
  });

  it("is nothing for a press that does not move, and while the drawing's scale is not known", () => {
    expect(draggedBy([100, 200], [100, 200], 0.5)).toEqual([0, 0]);
    expect(draggedBy([100, 200], [140, 180], 0)).toEqual([0, 0]);
    expect(draggedBy([100, 200], [140, 180], NaN)).toEqual([0, 0]);
    const model = part();
    expect(movedBy(model, ...draggedBy([5, 5], [5, 5], 0.5))).toBe(model);
  });
});
