import { describe, expect, it } from "vitest";
import type { Design, Project } from "../core/types";
import { moveShapes, type OffsetPiece } from "./arrange";
import {
  OFFSET_CHANGED,
  OFFSET_DEFAULT,
  OFFSET_MOST,
  OFFSET_WAY_DEFAULT,
  crossesItself,
  offsetAreas,
  offsetDelta,
  offsetLayer,
  offsetLine,
  offsetOutcome,
  offsetRefusal,
  offsetSelection,
  offsetTakes,
  signedDistance,
  clearsOffsetLine,
} from "./offset";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];

function design(): Design {
  return {
    sourceName: "",
    width: 100,
    height: 100,
    scale: 2,
    mirror: false,
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "Hidden", hidden: true },
      { id: 2, name: "Locked", locked: true },
    ],
    regions: [
      { id: 0, outer: square(0, 0, 10, 10), holes: [[...square(2, 2, 4, 4)].reverse()] },
      { id: 1, outer: [[20, 0], [30, 0]], holes: [], open: true },
      { id: 2, outer: square(40, 0, 50, 10), holes: [] },
    ],
  };
}

describe("what an offset asks of the core", () => {
  it("takes the shapes named as areas, once each, in the order named, and leaves the open lines out", () => {
    const asked = offsetAreas(design(), [2, 1, 0, 2, 9]);
    expect(asked.ids).toEqual([2, 0]);
    expect(asked.lines).toEqual([1]);
    expect(asked.areas[1].holes).toHaveLength(1);
  });

  it("asks in the drawing's millimetres for a distance on the stock", () => {
    expect(offsetDelta(design(), 3)).toBe(1.5);
    expect(offsetDelta(design(), -3)).toBe(-1.5);
  });

  it("goes on the layer drawn on, and not on a hidden or locked one", () => {
    expect(offsetLayer(design(), null)).toEqual({ layer: 0, name: "Layer 1" });
    expect(offsetLayer(design(), 1)).toEqual({ refused: 'The layer "Hidden" is hidden. Choose another layer to draw on, or show it.' });
    expect(offsetLayer(design(), 2)).toEqual({ refused: 'The layer "Locked" is locked. Choose another layer to draw on, or unlock it.' });
  });
});

describe("what is said when something came to nothing", () => {
  const none = { vanished: [], crossing: [], none: [] };
  it("says nothing when something came of each, and in one line what came to nothing", () => {
    expect(offsetLine(2, none, -2)).toBeNull();
    expect(offsetLine(1, { ...none, vanished: [0] }, -2)).toBe("Nothing is left of the shape 2 mm in.");
    expect(offsetLine(3, { ...none, vanished: [0, 1, 2] }, -0.5)).toBe("Nothing is left of the 3 shapes 0.5 mm in.");
    expect(offsetLine(3, { ...none, vanished: [1] }, -2)).toBe("Nothing is left of 1 of the 3 shapes 2 mm in.");
  });

  it("does not say nothing is left of a shape grown outwards: its outline crosses itself, or it could not be offset", () => {
    expect(offsetLine(1, { ...none, crossing: [4] }, 1)).toBe("The shape could not be offset: its outline crosses itself.");
    expect(offsetLine(2, { ...none, none: [4] }, 1)).toBe("1 of the 2 shapes could not be offset.");
    expect(offsetRefusal({ ...none, crossing: [4] }, 1)).toBe("Shape 4 could not be offset: its outline crosses itself. Nothing was changed.");
    expect(offsetRefusal({ ...none, none: [4, 5] }, 1)).toBe("Nothing came of shapes 4, 5 offset 1 mm outwards. Nothing was changed.");
    expect(offsetRefusal({ ...none, vanished: [2] }, -3)).toBe("Nothing is left of shape 2 at 3 mm inwards. Nothing was changed.");
  });
});

describe("an outline that crosses itself", () => {
  it("is told from one that does not", () => {
    expect(crossesItself([[0, 0], [10, 10], [10, 0], [0, 10]])).toBe(true);
    expect(crossesItself(square(0, 0, 10, 10))).toBe(false);
    expect(crossesItself([[0, 0], [10, 0], [10, 10], [5, 2], [0, 10]])).toBe(false);
  });
});

describe("what came of an offset, held against the drawing when the core is done", () => {
  const grown: OffsetPiece = { outer: square(38, -2, 52, 12), holes: [] };

  it("adds the pieces when the shapes are as they were sent", () => {
    const d = design();
    const asked = offsetAreas(d, [2]);
    const out = offsetOutcome(d, asked, [[grown]], 2, 0);
    expect("changed" in out ? out : out.made).toEqual([{ id: 3, from: 2 }]);
  });

  it("names the shapes that were moved or taken away meanwhile, and adds nothing", () => {
    const d = design();
    const asked = offsetAreas(d, [0, 2]);
    expect(offsetOutcome(moveShapes(d, [2], 1, 0), asked, [[grown], [grown]], 2, 0)).toEqual({ changed: [2] });
    expect(offsetOutcome({ ...d, regions: d.regions.filter((r) => r.id !== 0) }, asked, [[grown], [grown]], 2, 0)).toEqual({ changed: [0] });
  });

  it("tells a shape nothing is left of inwards from one whose outline crosses itself, and one nothing came of outwards", () => {
    const d: Design = { ...design(), regions: [...design().regions, { id: 3, outer: [[60, 0], [70, 10], [70, 0], [60, 10]], holes: [] }] };
    const inwards = offsetOutcome(d, offsetAreas(d, [2, 3]), [[], []], -2, 0);
    expect(inwards).toMatchObject({ vanished: [2], crossing: [3], none: [] });
    const outwards = offsetOutcome(d, offsetAreas(d, [2, 3]), [[], []], 2, 0);
    expect(outwards).toMatchObject({ vanished: [], crossing: [3], none: [2] });
  });
});

describe("the page's Offset", () => {
  const project = (d: Design) => ({ design: d }) as unknown as Project;
  const growing = (areas: OffsetPiece[], delta: number): Promise<OffsetPiece[][]> =>
    Promise.resolve(
      areas.map((a) => {
        const xs = a.outer.map((p) => p[0]);
        const ys = a.outer.map((p) => p[1]);
        const [x0, y0, x1, y1] = [Math.min(...xs) - delta, Math.min(...ys) - delta, Math.max(...xs) + delta, Math.max(...ys) + delta];
        return x1 > x0 && y1 > y0 ? [{ outer: square(x0, y0, x1, y1), holes: [] }] : [];
      }),
    );

  it("starts at 2 mm outwards, a way the sign follows, and takes no distance of 0 or past the most", () => {
    expect([OFFSET_DEFAULT, OFFSET_WAY_DEFAULT, OFFSET_MOST]).toEqual([2, "outwards", 1000]);
    expect(signedDistance(2, "outwards")).toBe(2);
    expect(signedDistance(2, "inwards")).toBe(-2);
    expect([offsetTakes(0), offsetTakes(1000), offsetTakes(-1000), offsetTakes(1000.1), offsetTakes(NaN)]).toEqual([false, true, true, false, false]);
  });

  it("asks the core in the drawing's millimetres, writes the new shapes and selects those it wrote", async () => {
    const d = design();
    const asked: number[] = [];
    const done = await offsetSelection({ design: d, selection: [2], distance: -4, activeLayer: null, ask: (areas, delta) => (asked.push(delta), growing(areas, delta)), now: () => d });
    expect(asked).toEqual([-2]);
    expect(done.say).toBeNull();
    expect(done.edit?.select).toEqual([3]);
    expect(done.edit?.layer).toBe(0);
    const written = done.edit!.update(project(d)).design!;
    expect(written.regions.map((r) => r.id)).toEqual([0, 1, 2, 3]);
    expect(written.regions[3].outer).toEqual(square(42, 2, 48, 8));
  });

  it("changes nothing and says so when the shape was moved or taken away while the core worked", async () => {
    const d = design();
    const moved = moveShapes(d, [2], 5, 0);
    const done = await offsetSelection({ design: d, selection: [2], distance: 2, activeLayer: null, ask: growing, now: () => moved });
    expect(done).toEqual({ say: { kind: "info", text: OFFSET_CHANGED }, edit: null });
  });

  it("writes nothing to a drawing that changed between the answer and the writing", async () => {
    const d = design();
    const done = await offsetSelection({ design: d, selection: [2], distance: 2, activeLayer: null, ask: growing, now: () => d });
    const moved = project(moveShapes(d, [2], 5, 0));
    expect(done.edit!.update(moved)).toBe(moved);
    // A shape added meanwhile would take the new shape's id: nothing is written, so what is selected is never another shape.
    const added = project({ ...d, regions: [...d.regions, { id: 3, outer: square(80, 80, 90, 90), holes: [] }] });
    expect(done.edit!.update(added)).toBe(added);
  });

  it("says in one line when nothing is left, and changes nothing", async () => {
    const d = design();
    const done = await offsetSelection({ design: d, selection: [2], distance: -12, activeLayer: null, ask: growing, now: () => d });
    expect(done).toEqual({ say: { kind: "info", text: "Nothing is left of the shape 12 mm in." }, edit: null });
  });

  it("refuses a hidden layer drawn on, a line, and says what the core could not do", async () => {
    const d = design();
    const hidden = await offsetSelection({ design: d, selection: [2], distance: 2, activeLayer: 1, ask: growing, now: () => d });
    expect(hidden.say?.text).toContain('The layer "Hidden" is hidden');
    expect(await offsetSelection({ design: d, selection: [1, 2], distance: 2, activeLayer: null, ask: growing, now: () => d })).toEqual({ say: null, edit: null });
    const failed = await offsetSelection({ design: d, selection: [2], distance: 2, activeLayer: null, ask: () => Promise.reject(new Error("past the most")), now: () => d });
    expect(failed.say).toEqual({ kind: "error", text: "The shapes could not be offset: past the most" });
  });

  it("takes away the line an earlier offset said once a later one is done, and no other line", () => {
    const done = { say: null, edit: { update: (p: Project) => p, select: [3], layer: 0 } };
    const said = "Nothing is left of the shape 12 mm in.";
    expect(clearsOffsetLine(done, said, said)).toBe(true);
    expect(clearsOffsetLine(done, "Imported 5 shapes from sample.svg.", said)).toBe(false);
    expect(clearsOffsetLine(done, null, said)).toBe(false);
    expect(clearsOffsetLine({ say: { kind: "info", text: said }, edit: null }, said, said)).toBe(false);
  });
});
