// A part's slopes (shapes of kind surface: sloped or curved faces that hang together, seen from above) on the page: their name and
// words, the rows of a pocket down to the part that holds them, the line under its numbers, the choice made for it when one is put in,
// the box, how they are drawn, which face of the 3D view stands for one, the mark on the part's row, and a part moved or turned.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, DesignRegion, Feature, FromModel, PlacedModel, Ring, ShapeCut, Step } from "../core/types";
import { missingFor, newProject, newStep } from "../state/model";
import { boxIntoStep } from "./boxPick";
import { DOWN_TO_PART_ONLY, clearedWhole, clearsOf, openStep, downToPartProblem, heldToLine, holdsSlope, offersDownToPart, SLOPE_DOWN_ONLY } from "./downToPart";
import { carried, featureWords, isSlope, kindWord, shapeLabel } from "./features";
import { readOnlyEnds, slopeGroups, type Making } from "./groups";
import { partWarnings, shapeMarks, SLOPES_BEHIND } from "./partRow";
import { aimOffered, aimPassed, faceAction, faceTable, REASONS, slopeAt, targetCut, trianglesOf, type Aim, type FaceTable } from "./pickFace";
import type { PartFace } from "./reader";
import { chooseShape, tieOf, withShapesChosen, withTie } from "./tie";
import { drawnArea, givesWay, givingWay, HATCH_PIXELS, hatchSpacing, slopeClass } from "./tiedLook";
import { stepPicked } from "./levels";
import { withShapesAdded } from "./alike";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const circle = (cx: number, cy: number, r: number, n = 64): Ring => Array.from({ length: n }, (_, k) => [cx + r * Math.cos((2 * Math.PI * k) / n), cy + r * Math.sin((2 * Math.PI * k) / n)]);

const slopeOf = (model: number, key: string, floor: number, top: number): Feature => ({ model, key, kind: "surface", floor, top });
const outline: DesignRegion = { id: 1, layer: 1, outer: square(0, 0, 80, 60), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } };
const hole: DesignRegion = { id: 2, layer: 1, outer: square(10, 10, 15, 15), holes: [], feature: { model: 1, key: "area@hole", kind: "area", floor: 0, top: 12 } };
// Two slopes alike, a ring-shaped fillet whose hole is a floor, and a dome: round.
const ramp: DesignRegion = { id: 5, layer: 1, outer: square(20, 0, 40, 30), holes: [], feature: slopeOf(1, "surface@a", 4, 10) };
const ramp2: DesignRegion = { id: 6, layer: 1, outer: square(50, 0, 70, 30), holes: [], feature: slopeOf(1, "surface@b", 4, 10) };
const fillet: DesignRegion = { id: 7, layer: 1, outer: square(20, 35, 75, 55), holes: [square(25, 40, 70, 50)], feature: slopeOf(1, "surface@c", 6, 9) };
const dome: DesignRegion = { id: 8, layer: 1, outer: circle(10, 45, 20), holes: [], feature: slopeOf(1, "surface@d", 2, 12) };
// Another part, with its own outline and slope.
const outlineB: DesignRegion = { id: 11, layer: 2, outer: square(100, 0, 150, 40), holes: [], feature: { model: 2, key: "outline@0", kind: "outline", floor: 0 } };
const slopeB: DesignRegion = { id: 12, layer: 2, outer: square(110, 10, 120, 20), holes: [], feature: slopeOf(2, "surface@e", 5, 8) };
const drawn: DesignRegion = { id: 20, layer: 0, outer: square(0, 0, 5, 5), holes: [] };

const model = (id: number, at: [number, number]): PlacedModel => ({ id, fingerprint: `${id}`.repeat(64).slice(0, 64), name: `part${id}.step`, up: "+z", at, size: [80, 60, 12] });
const design = (extra: DesignRegion[] = []): Design => ({
  sourceName: "",
  width: 200,
  height: 150,
  scale: 1,
  mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "part1.step", locked: true, model: 1 }, { id: 2, name: "part2.step", locked: true, model: 2 }],
  regions: [outline, hole, ramp, ramp2, fillet, dome, outlineB, slopeB, drawn, ...extra],
  models: [model(1, [0, 0]), model(2, [100, 0])],
});

const setup = newProject("x").setup;
const pocketOf = (regionIds: number[], tie: FromModel | undefined = {}): Step => {
  const blank = { ...newStep("pocket", regionIds, [], setup), id: "p" };
  return tie === undefined ? blank : withTie(blank, tie);
};
const stepOf = (type: "contour" | "drill" | "chamfer", regionIds: number[]): Step => withTie({ ...newStep(type, regionIds, [], setup), id: "c" }, {});

describe("a slope's name and words", () => {
  it("is a slope, by the kind surface, and other kinds keep their own names", () => {
    expect(isSlope(ramp.feature)).toBe(true);
    expect(isSlope(outline.feature)).toBe(false);
    expect(isSlope(undefined)).toBe(false);
    expect(kindWord("surface")).toBe("slope");
    expect(kindWord("area")).toBe("area");
  });

  it("says where it lies, from its highest point to its lowest, in the drawing's label", () => {
    expect(featureWords(ramp.feature!, "part1.step", 12)).toBe("on part1.step, slope, 2 to 8 mm deep");
    expect(shapeLabel({ id: 5, open: false, feature: ramp.feature, partName: "part1.step", locked: false, selected: false, thickness: 12 })).toBe("Shape 5, on part1.step, slope, 2 to 8 mm deep");
    expect(featureWords({ ...ramp.feature!, lost: true }, "part1.step", 12)).toBe("on part1.step, slope, 2 to 8 mm deep, lost");
  });
});

/** The core's cut of a slope down to the part: from the step's start to its lowest point less what is left, or nothing to cut. */
const cut = (shape: number, start: number, depth: number, nothing?: string): ShapeCut => ({ shape, start, depth, through: false, side: "inside", ...(nothing ? { nothingToCut: nothing } : {}) });

describe("the rows of a pocket down to the part that holds slopes", () => {
  const making = (step: Step, d = design()): Making => ({ step, design: d, thickness: 12, rest: false, wood: null });

  it("are a row to each slope, its number, Slope and its size, From and To as the core cuts it; the outline has none", () => {
    const step = pocketOf([1, 7, 8], { toModel: {} });
    const rows = slopeGroups([{ ...cut(1, 0, 11), levels: [] }, cut(7, 0, 6), cut(8, 1.5, 10)], making(step));
    expect(rows.map((g) => [g.name, g.size, readOnlyEnds(g)])).toEqual([
      ["Slope 7", "55 × 20 mm", { from: "0", to: "6" }],
      ["Slope 8", "Ø 40 mm", { from: "1.5", to: "10" }],
    ]);
    expect(rows.every((g) => g.kind === "slope")).toBe(true);
  });

  it("put alike slopes cut alike in one row, as other shapes are, and one cut otherwise in a row of its own", () => {
    const step = pocketOf([5, 6], { toModel: {} });
    const [both] = slopeGroups([cut(5, 0, 8), cut(6, 0, 8)], making(step));
    expect([both.name, both.size, both.which]).toEqual(["2 slopes", "30 × 20 mm", "5, 6"]);
    const apart = slopeGroups([cut(5, 0, 8), cut(6, 2, 8)], making(step));
    expect(apart.map((g) => g.name)).toEqual(["Slope 5", "Slope 6"]);
    // Opened by the triangle, each in its own row.
    expect(slopeGroups([cut(5, 0, 8), cut(6, 0, 8)], making(step), new Set(["5"])).map((g) => g.name)).toEqual(["Slope 5", "Slope 6"]);
  });

  it("say a slope with nothing to cut, and give none for a step without slopes", () => {
    const step = pocketOf([5], { toModel: { start: 9 } });
    const [row] = slopeGroups([cut(5, 9, 8, "Shape 5, a sloped or curved face, has nothing to cut down to the part.")], making(step));
    expect(row.nothing).toContain("nothing to cut");
    expect(slopeGroups([{ ...cut(1, 0, 11), levels: [] }], making(pocketOf([1], { toModel: {} })))).toEqual([]);
    expect(slopeGroups([], making(step))).toEqual([]);
  });

  it("show From and To as text, through as through", () => {
    expect(readOnlyEnds({ start: 0.12345, end: 7.5, through: false })).toEqual({ from: "0.123", to: "7.5" });
    expect(readOnlyEnds({ start: 2, end: 12.2, through: true })).toEqual({ from: "2", to: "through" });
  });
});

describe("the line under the numbers of a pocket held to slopes", () => {
  it("counts the slopes held without their part's outline, one or more", () => {
    expect(heldToLine(pocketOf([5, 6]), design())).toBe("Held to 2 slopes: cut over them and up to the bit's width beside.");
    expect(heldToLine(pocketOf([7]), design())).toBe("Held to 1 slope: cut over it and up to the bit's width beside.");
  });

  it("is none with the outline of their part, which the file is then, and counts those of another part", () => {
    expect(heldToLine(pocketOf([1, 5, 6]), design())).toBeNull();
    expect(heldToLine(pocketOf([1]), design())).toBeNull();
    expect(heldToLine(pocketOf([1, 5, 12]), design())).toBe("Held to 1 slope: cut over it and up to the bit's width beside.");
    expect(heldToLine(pocketOf([]), design())).toBeNull();
    expect(heldToLine(pocketOf([5]), null)).toBeNull();
  });

  it("does not count a slope lost from its part", () => {
    const lost: DesignRegion = { ...ramp2, feature: { ...ramp2.feature!, lost: true } };
    const d = { ...design(), regions: design().regions.map((r) => (r.id === 6 ? lost : r)) };
    expect(heldToLine(pocketOf([5, 6]), d)).toBe("Held to 1 slope: cut over it and up to the bit's width beside.");
    expect(heldToLine(pocketOf([6]), d)).toBeNull();
  });
});

describe("down to the part, chosen for a pocket a slope is put in", () => {
  it("is offered for outlines and slopes, and for nothing else", () => {
    expect(offersDownToPart(pocketOf([5]), design())).toBe(true);
    expect(offersDownToPart(pocketOf([1, 5, 8]), design())).toBe(true);
    expect(offersDownToPart(pocketOf([5, 2]), design())).toBe(false);
    expect(offersDownToPart(stepOf("contour", [5]), design())).toBe(false);
    expect(holdsSlope(pocketOf([1, 5]), design())).toBe(true);
    expect(holdsSlope(pocketOf([1, 2]), design())).toBe(false);
    expect(SLOPE_DOWN_ONLY).toBe("A slope is cut down to the part only.");
  });

  it("is chosen when a slope is clicked into an empty pocket or one that holds only slopes, its numbers none", () => {
    const one = chooseShape(pocketOf([], undefined), design(), 5);
    expect("step" in one && tieOf(one.step)?.toModel).toEqual({});
    expect("step" in one && clearsOf(one.step)).toBe("part");
    const slopesOnly = chooseShape(pocketOf([5]), design(), 6);
    expect("step" in slopesOnly && slopesOnly.step.regionIds).toEqual([5, 6]);
    expect("step" in slopesOnly && tieOf(slopesOnly.step)?.toModel).toEqual({});
  });

  it("is never chosen by a slope put into a pocket on its flat levels that holds an outline, which says why it cannot be cut", () => {
    const onOutline = chooseShape(pocketOf([1], { levels: { "1": ["area@x"] } }), design(), 8);
    expect("step" in onOutline && tieOf(onOutline.step)).toEqual({ levels: { "1": ["area@x"] } });
    expect("step" in onOutline && clearsOf(onOutline.step)).toBe("levels");
    expect("step" in onOutline && downToPartProblem(onOutline.step, design())).toBe(SLOPE_DOWN_ONLY);
    const whole = withShapesChosen(pocketOf([1, 5], {}), design(), pocketOf([1], {}));
    expect("step" in whole && tieOf(whole.step)?.toModel).toBeUndefined();
  });

  it("takes a slope clicked into a pocket down to the part that holds an outline, as it is", () => {
    const down = chooseShape(pocketOf([1], { toModel: {} }), design(), 5);
    expect("step" in down && down.step.regionIds).toEqual([1, 5]);
    expect("step" in down && tieOf(down.step)?.toModel).toEqual({});
    expect("step" in down && downToPartProblem(down.step, design())).toBeNull();
  });

  it("keeps the numbers a pocket down to the part has, and does nothing to a pocket on flat levels that holds an area", () => {
    const down = chooseShape(pocketOf([1], { toModel: { allowance: 0.3 } }), design(), 5);
    expect("step" in down && tieOf(down.step)?.toModel).toEqual({ allowance: 0.3 });
    const mixed = chooseShape(pocketOf([1, 2]), design(), 5);
    expect("step" in mixed && mixed.step.regionIds).toEqual([1, 2, 5]);
    expect("step" in mixed && clearsOf(mixed.step)).toBe("levels");
  });

  it("goes again with the last slope taken out, where the app set it and no outline is left, so that an area clicked in next is not refused", () => {
    const one = chooseShape(pocketOf([], undefined), design(), 5);
    const out = "step" in one ? chooseShape(one.step, design(), 5) : one;
    expect("step" in out && tieOf(out.step)?.toModel).toBeUndefined();
    const area = "step" in out ? chooseShape(out.step, design(), 2) : out;
    expect("step" in area && downToPartProblem(area.step, design())).toBeNull();
    // With numbers typed, or an outline left, it stays.
    const typed = chooseShape(pocketOf([5], { toModel: { allowance: 0.2 } }), design(), 5);
    expect("step" in typed && tieOf(typed.step)?.toModel).toEqual({ allowance: 0.2 });
    const outlineLeft = chooseShape(pocketOf([1, 5], { toModel: {} }), design(), 5);
    expect("step" in outlineLeft && tieOf(outlineLeft.step)?.toModel).toEqual({});
    // One slope of two taken out: the other holds it.
    const other = chooseShape(pocketOf([5, 6], { toModel: {} }), design(), 5);
    expect("step" in other && tieOf(other.step)?.toModel).toEqual({});
  });

  it("is said before building of a pocket on its flat levels that holds a slope, and of no other", () => {
    expect(missingFor(pocketOf([1, 5]), design())).toBe(SLOPE_DOWN_ONLY);
    expect(missingFor(pocketOf([1, 2]), design())).not.toBe(SLOPE_DOWN_ONLY);
    expect(missingFor(pocketOf([1, 5], { toModel: {} }), design())).not.toBe(SLOPE_DOWN_ONLY);
    expect(missingFor(pocketOf([5], { toModel: {} }), design())).not.toBe(SLOPE_DOWN_ONLY);
  });

  it("is no choice of a contour, a drilling or a chamfer, which take no slope", () => {
    for (const type of ["contour", "drill", "chamfer"] as const) {
      const chosen = chooseShape(stepOf(type, []), design(), 5);
      expect("step" in chosen && tieOf(chosen.step)?.toModel).toBeUndefined();
    }
  });

  it("is chosen for a pocket made from slopes picked, or given them all at once, and as the button adds alike ones", () => {
    const made = withShapesChosen(pocketOf([5, 6], undefined), design());
    expect("step" in made && tieOf(made.step)?.toModel).toEqual({});
    const withArea = withShapesChosen(pocketOf([5, 2], undefined), design());
    expect("step" in withArea && tieOf(withArea.step)?.toModel).toBeUndefined();
    const added = withShapesAdded(pocketOf([5]), design(), [6]);
    expect(tieOf(added)?.toModel).toEqual({});
  });

  it("refuses, in words, a pocket down to the part that mixes slopes with areas", () => {
    expect(downToPartProblem(pocketOf([5, 2], { toModel: {} }), design())).toBe(DOWN_TO_PART_ONLY);
    expect(DOWN_TO_PART_ONLY).toBe("Down to the part is for a part's outline and its slopes only: take it away, or take the other shapes out.");
    expect(downToPartProblem(pocketOf([1, 5], { toModel: {} }), design())).toBeNull();
  });
});

describe("the box, Shift and drag, over slopes", () => {
  const none = new Map<number, Pick<Step, "id">>();

  it("puts slopes in an empty pocket, down to the part", () => {
    const { step, left } = boxIntoStep(pocketOf([], undefined), design(), [5, 6], none);
    expect(step.regionIds).toEqual([5, 6]);
    expect(tieOf(step)?.toModel).toEqual({});
    expect(left).toBeNull();
  });

  it("round a part with holes, clears its levels as before and leaves its slopes out, said", () => {
    const { step, left } = boxIntoStep(pocketOf([], undefined), design(), [1, 2, 5, 6, 7, 8], none);
    expect(step.regionIds).toEqual([1, 2]);
    expect(tieOf(step)?.toModel).toBeUndefined();
    expect(left).toBe("Left out: 4 slopes (cut down to the part only).");
    const one = boxIntoStep(pocketOf([2]), design(), [5], none);
    expect(one.left).toBe("Left out: 1 slope (cut down to the part only).");
  });

  it("round a part without holes, takes its outline on its flat levels and leaves its slopes out, as a click there would", () => {
    const { step, left } = boxIntoStep(pocketOf([], undefined), design(), [1, 5, 8], none);
    expect(step.regionIds).toEqual([1]);
    expect(tieOf(step)?.toModel).toBeUndefined();
    expect(left).toBe("Left out: 2 slopes (cut down to the part only).");
  });

  it("puts slopes in a pocket down to the part that holds the outline", () => {
    const { step, left } = boxIntoStep(pocketOf([1], { toModel: {} }), design(), [1, 5, 8], none);
    expect(step.regionIds).toEqual([1, 5, 8]);
    expect(tieOf(step)?.toModel).toEqual({});
    expect(left).toBeNull();
  });

  it("puts no slope in a contour, as a click would not", () => {
    const { step, left } = boxIntoStep(stepOf("contour", []), design(), [5, 6], none);
    expect(step.regionIds).toEqual([]);
    expect(left).toBe("Left out: 2 shapes this step does not cut.");
  });
});

describe("a slope in the drawing", () => {
  const ways = (step: Step | undefined, id: number, d = design()) => givesWay(d.regions.find((r) => r.id === id)!, openStep(step, d), false);

  it("gives way to what is under it, as before slopes were found, with a pocket open on its flat levels that holds shapes", () => {
    expect(ways(pocketOf([1]), 5)).toBe(true);
    expect(ways(pocketOf([1, 2], { levels: { "1": ["area@x"] } }), 8)).toBe(true);
    expect(ways(pocketOf([20], undefined), 5)).toBe(true);
    // What lies under it does not, and takes the click as it did.
    expect(ways(pocketOf([1]), 1)).toBe(false);
    expect(ways(pocketOf([1]), 2)).toBe(false);
  });

  it("takes the click with an empty pocket, one holding only slopes, or one down to the part; and one held, to be taken out", () => {
    expect(ways(pocketOf([], undefined), 5)).toBe(false);
    expect(ways(pocketOf([6]), 5)).toBe(false);
    expect(ways(pocketOf([1], { toModel: {} }), 5)).toBe(false);
    expect(ways(pocketOf([1, 5]), 5)).toBe(false);
    // With no step open, or one that cannot cut it, as before.
    expect(ways(undefined, 5)).toBe(false);
    expect(ways(stepOf("contour", [1]), 5)).toBe(true);
  });

  it("is hatched by its class, whatever else it is, and no other shape is", () => {
    expect(slopeClass(ramp.feature)).toBe(" slope");
    expect(slopeClass(outline.feature)).toBe("");
    expect(slopeClass(undefined)).toBe("");
  });

  it("is drawn over its part's outline, to take the click, even where it is as large as the part", () => {
    const outlines = new Map([[1, 4800]]);
    // A dome over the whole part: a hair under the outline, so drawn after it, the largest being drawn first.
    expect(drawnArea(4800, dome.feature, outlines)).toBeLessThan(4800);
    expect(drawnArea(4800.4, dome.feature, outlines)).toBeLessThan(4800);
    // A smaller slope, and any other shape, by its own area.
    expect(drawnArea(600, ramp.feature, outlines)).toBe(600);
    expect(drawnArea(4800, outline.feature, outlines)).toBe(4800);
    expect(drawnArea(25, hole.feature, outlines)).toBe(25);
    // A slope of a part without an outline in the drawing, and a drawn shape.
    expect(drawnArea(100, slopeB.feature, outlines)).toBe(100);
    expect(drawnArea(25, undefined, outlines)).toBe(25);
  });

  it("has its hatch's lines as far apart on the screen at any zoom", () => {
    expect(hatchSpacing(0.5)).toBe(HATCH_PIXELS * 0.5);
    expect(hatchSpacing(2)).toBe(HATCH_PIXELS * 2);
    expect(hatchSpacing(0)).toBe(HATCH_PIXELS);
    expect(hatchSpacing(Number.NaN)).toBe(HATCH_PIXELS);
  });
});

type P3 = [number, number, number];
const sub = (a: P3, b: P3): P3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const crossP = (a: P3, b: P3): P3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dotP = (a: P3, b: P3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const tri = (a: P3, b: P3, c: P3, out: P3): P3[] => (dotP(crossP(sub(b, a), sub(c, a)), out) >= 0 ? [a, b, c] : [a, c, b]);
const quad = (a: P3, b: P3, c: P3, d: P3, out: P3): P3[][] => [tri(a, b, c, out), tri(a, c, d, out)];
const UP: P3 = [0, 0, 1];
const RAMP_OUT: P3 = [-6, 0, 20];

/**
 * A part 40 by 20 standing at the stock's corner: a low floor at 4 on the left, a ramp up to 10 in two faces, a high top at 10 on the
 * right; a little bump on the low floor the core made no slope of; and a sloped face under the ramp, lower than it.
 */
function ramped(extra: { name: string; normal: P3; tris: P3[][]; meets?: number[] }[] = [], more: DesignRegion[] = []): { pick: Parameters<typeof faceTable>[0]; names: string[] } {
  const made: { name: string; normal: P3; tris: P3[][]; meets?: number[] }[] = [
    { name: "low", normal: UP, tris: quad([0, 0, 4], [10, 0, 4], [10, 20, 4], [0, 20, 4], UP) },
    { name: "ramp a", normal: RAMP_OUT, tris: quad([10, 0, 4], [30, 0, 10], [30, 10, 10], [10, 10, 4], RAMP_OUT) },
    { name: "ramp b", normal: RAMP_OUT, tris: quad([10, 10, 4], [30, 10, 10], [30, 20, 10], [10, 20, 4], RAMP_OUT) },
    { name: "high", normal: UP, tris: quad([30, 0, 10], [40, 0, 10], [40, 20, 10], [30, 20, 10], UP) },
    { name: "bump", normal: [-1, 0, 4], tris: quad([2, 2, 4], [6, 2, 5], [6, 6, 5], [2, 6, 4], [-1, 0, 4]) },
    { name: "under", normal: [-1, 0, 4], tris: quad([15, 5, 1], [19, 5, 2], [19, 9, 2], [15, 9, 1], [-1, 0, 4]) },
    ...extra,
  ];
  const mesh: number[] = [];
  const faces: PartFace[] = [];
  const names: string[] = [];
  for (const face of made) {
    faces.push({ kind: "plane", first: mesh.length / 9, count: face.tris.length, reversed: false, area: 1, meets: face.meets ?? [], normal: face.normal });
    for (const t of face.tris) {
      for (const p of t) mesh.push(...p);
      names.push(face.name);
    }
  }
  const regions: DesignRegion[] = [
    { id: 1, layer: 1, outer: square(0, 0, 40, 20), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [{ key: "area@low", outer: square(0, 0, 10, 20), floor: 4, top: 10 }, { key: "area@high", outer: square(10, 0, 40, 20), floor: 10 }] } },
    { id: 5, layer: 1, outer: square(10, 0, 30, 20), holes: [], feature: slopeOf(1, "surface@ramp", 4, 10) },
    ...more,
  ];
  return { pick: { mesh: new Float32Array(mesh), at: [0, 0, 0], faces, file: new Float32Array(mesh), regions, thickness: 12 }, names };
}

function byFace(table: FaceTable, names: string[]): Record<string, Aim> {
  const out: Record<string, Aim> = {};
  names.forEach((name, i) => (out[name] ??= table.aims[table.of[i]]));
  return out;
}

describe("a slope in the 3D view", () => {
  it("is what each face lying in it stands for, so that pointing at one lights the whole slope", () => {
    const { pick, names } = ramped();
    const table = faceTable(pick);
    const aims = byFace(table, names);
    expect(aims["ramp a"]).toEqual({ target: { shape: 5 } });
    expect(aims["ramp b"]).toEqual({ target: { shape: 5 } });
    const lit = trianglesOf(table, { shape: 5 }).map((i) => names[i]);
    expect(new Set(lit)).toEqual(new Set(["ramp a", "ramp b"]));
    // The flat faces are their levels as before.
    expect(aims.low).toEqual({ target: { shape: 1, key: "area@low" } });
    expect(aims.high).toEqual({ target: { shape: 1, key: "area@high" } });
  });

  it("is not a face lower than the slope, under it, nor one of no slope, which is as it was", () => {
    const { pick, names } = ramped();
    const aims = byFace(faceTable(pick), names);
    expect(aims.under).toEqual({ reason: REASONS.slope });
    expect(REASONS.slope).toBe("This sloped face is on no slope of the part.");
    // A bump on the floor rises from the level at its foot, as a fillet does.
    expect(aims.bump).toEqual({ target: { shape: 1, key: "area@low" } });
    // With no slope in the drawing, the ramp is as it was before slopes: no slope target.
    const without = faceTable({ ...pick, regions: pick.regions.filter((r) => r.id !== 5) });
    expect(byFace(without, names)["ramp a"]).not.toEqual({ target: { shape: 5 } });
  });

  it("is a gentle ramp too, which looks up as a floor does but rises", () => {
    // Rising 0.5 mm over 4 mm, about 7°, on the high side: a slope of its own, from 10 to 10.5.
    const gentle = { name: "gentle", normal: [-0.5, 0, 4] as P3, tris: quad([32, 12, 10], [36, 12, 10.5], [36, 16, 10.5], [32, 16, 10], [-0.5, 0, 4]) };
    const { pick, names } = ramped([gentle], [{ id: 9, layer: 1, outer: square(32, 12, 36, 16), holes: [], feature: slopeOf(1, "surface@gentle", 10, 10.5) }]);
    expect(byFace(faceTable(pick), names).gentle).toEqual({ target: { shape: 9 } });
    // Without slopes in the drawing a face that looks up is judged as a floor, as before.
    const without = ramped([gentle]);
    const none = faceTable({ ...without.pick, regions: without.pick.regions.filter((r) => r.id === 1) });
    expect(byFace(none, without.names).gentle).toEqual({ reason: REASONS.noLevel });
  });

  it("leaves a hole's own faces to the hole, though they lie in the slope", () => {
    // A cone at the bottom of a hole 4 wide in the ramp's plan, between its heights.
    const cone = { name: "cone", normal: [1, 0, 1] as P3, tris: [tri([20, 10, 5], [22, 8, 6], [22, 12, 6], [1, 0, 1])] };
    const holeIn: DesignRegion = { id: 10, layer: 1, outer: square(18, 8, 22, 12), holes: [], feature: { model: 1, key: "hole@x", kind: "hole", floor: 5, top: 7, hole: { diameter: 4, end: "point", tip: 5 } } };
    const { pick, names } = ramped([cone], [holeIn]);
    expect(byFace(faceTable(pick), names).cone).toEqual({ target: { shape: 10 } });
  });

  it("is in a slope by plan and by height", () => {
    const slopes = [ramp];
    expect(slopeAt(slopes, 30, 15, 7)?.id).toBe(5);
    expect(slopeAt(slopes, 30, 15, 3.99)?.id).toBe(5);
    expect(slopeAt(slopes, 30, 15, 3.9)).toBeUndefined();
    expect(slopeAt(slopes, 30, 15, 10.1)).toBeUndefined();
    expect(slopeAt(slopes, 45, 15, 7)).toBeUndefined();
    expect(slopeAt([fillet], 50, 45, 7)).toBeUndefined();
    expect(slopeAt([fillet], 22, 45, 7)?.id).toBe(7);
  });

  it("lets a click on its face through to the level at its foot, as before slopes, with a pocket open on its flat levels that holds the outline", () => {
    // A fillet in the ramp's plan, rising from 4 to 6 out of reach of the low floor's plan, that meets the low face: without slopes it
    // is of the level at its foot by the face it meets.
    const fillet = { name: "fillet", normal: [-1, 0, 1] as P3, tris: quad([12, 2, 4], [14, 2, 6], [14, 4, 6], [12, 4, 4], [-1, 0, 1]), meets: [0] };
    const { pick, names } = ramped([fillet]);
    const table = faceTable(pick);
    const before = faceTable({ ...pick, regions: pick.regions.filter((r) => r.id !== 5) });
    expect(table.aims[table.of[names.indexOf("fillet")]]).toEqual({ target: { shape: 5 } });
    expect(before.aims[before.of[names.indexOf("fillet")]]).toEqual({ target: { shape: 1, key: "area@low" } });
    const step = pocketOf([1], { levels: { "1": ["area@high"] } });
    const yields = givingWay(pick.regions, openStep(step, pick), false);
    const face = (t: FaceTable, y: (shape: number) => boolean, name: string) => {
      const aim = aimOffered(t, names.indexOf(name), true, y);
      return faceAction({ aim, onPart: true, add: false, take: false, picked: false, stepOpen: true, outline: 1 });
    };
    const was = (name: string) => face(before, givingWay(pick.regions.filter((r) => r.id !== 5), openStep(step, pick), false), name);
    expect(was("fillet")).toEqual({ type: "clickLevel", shape: 1, key: "area@low" });
    for (const name of ["fillet", "ramp a", "ramp b", "low", "high"]) expect(face(table, yields, name)).toEqual(was(name));
    // An empty pocket, or one down to the part, takes the slope; the store then puts it down to the part, or adds it.
    for (const open of [pocketOf([], undefined), pocketOf([1], { toModel: {} })])
      for (const name of ["fillet", "ramp a"]) expect(face(table, givingWay(pick.regions, openStep(open, pick), false), name)).toEqual({ type: "clickRegion", id: 5 });
  });

  it("is lit as cut with the outline in a pocket down to the part, which clears the whole part, and only then", () => {
    const fillet = { name: "fillet", normal: [-1, 0, 1] as P3, tris: quad([12, 2, 4], [14, 2, 6], [14, 4, 6], [12, 4, 4], [-1, 0, 1]), meets: [0] };
    const { pick, names } = ramped([fillet]);
    const table = faceTable(pick);
    const lit = (step: Step, name = "ramp a") => {
      const at = names.indexOf(name);
      const aim = aimPassed(table, table.of[at], table.under?.[at] ?? -1, true, givingWay(pick.regions, openStep(step, pick), false));
      return "target" in aim && targetCut(aim.target, stepPicked(step), 1, clearedWhole(step, pick));
    };
    expect(lit(pocketOf([1], { toModel: {} }))).toBe(true);
    expect(lit(pocketOf([1], { toModel: {} }), "fillet")).toBe(true);
    expect(lit(pocketOf([1, 5], { toModel: {} }))).toBe(true);
    // Levels picked before are kept and not used down to the part: the core clears the whole part all the same.
    expect(lit(pocketOf([1], { levels: { "1": ["area@low"] }, toModel: {} }))).toBe(true);
    expect(lit(pocketOf([6], { toModel: {} }))).toBe(false);
    // On its flat levels a fillet's face is the level at its foot, lit as that level is.
    expect(lit(pocketOf([1], { levels: { "1": ["area@low"] } }), "fillet")).toBe(true);
    expect(lit(pocketOf([1], { levels: { "1": ["area@high"] } }), "fillet")).toBe(false);
  });

  it("is cleared whole only for a pocket down to the part holding its own part's outline whole, not lost", () => {
    const d = design();
    expect(clearedWhole(pocketOf([1], { toModel: {} }), d)(5)).toBe(true);
    expect(clearedWhole(pocketOf([1], { toModel: {} }), d)(2)).toBe(false);
    expect(clearedWhole(pocketOf([1], { toModel: {} }), d)(12)).toBe(false);
    expect(clearedWhole(pocketOf([1, 11], { toModel: {} }), d)(12)).toBe(true);
    expect(clearedWhole(pocketOf([1]), d)(5)).toBe(false);
    expect(clearedWhole(stepOf("contour", [1]), d)(5)).toBe(false);
    expect(clearedWhole(undefined, d)(5)).toBe(false);
    const lostSlope = { ...d, regions: d.regions.map((r) => (r.id === 5 ? { ...r, feature: { ...r.feature!, lost: true } } : r)) };
    expect(clearedWhole(pocketOf([1], { toModel: {} }), lostSlope)(5)).toBe(false);
  });

  it("is taken into the open pocket by a click, and lets a step that cannot cut it through to what lies under it", () => {
    const { pick, names } = ramped();
    const table = faceTable(pick);
    const at = names.indexOf("ramp a");
    const aim = aimOffered(table, at, true);
    expect(faceAction({ aim, onPart: true, add: false, take: false, picked: false, stepOpen: true, outline: 1 })).toEqual({ type: "clickRegion", id: 5 });
    const passed = aimOffered(table, at, true, (shape) => shape === 5);
    expect(passed && "target" in passed && passed.target.shape === 5).toBe(false);
  });
});

describe("the mark of a part's slopes on its row", () => {
  const AS = "Sloped or curved: 12 faces, as 4 shapes a pocket down to the part can be held to.";
  const noted = (notes: string[]) => ({ notes, holes: [], plain: [] });

  it("counts the drawing's slopes of the part, the core's sentence behind it, a click lighting them, and is no warning", () => {
    const [mark] = shapeMarks(design(), { id: 1 }, noted([AS]));
    expect(mark).toEqual({ text: "Slopes: 4", title: AS, go: { to: "shapes", ids: [5, 6, 7, 8] }, quiet: true, help: "slopes", row: { label: "Slopes", value: "4 of 6 shapes" }, figures: { count: 4, all: 6 } });
    expect(partWarnings({ marks: [mark], checks: 0, unread: "", card: { state: "notWorked" } as never })).toBe(0);
  });

  it("says sloped faces too small to be shapes, as a warning", () => {
    const marks = shapeMarks(design(), { id: 1 }, noted(["Sloped or curved: 2 faces, too small to be shapes."]));
    expect(marks.map((m) => m.text)).toEqual(["Sloped faces: none large enough to be a shape"]);
    expect(marks[0].go).toBeUndefined();
    expect(partWarnings({ marks, checks: 0, unread: "", card: { state: "notWorked" } as never })).toBe(1);
  });

  it("counts a lost slope among the lost, not among the slopes", () => {
    const d = { ...design(), regions: design().regions.map((r) => (r.id === 6 ? { ...r, feature: { ...r.feature!, lost: true } } : r)) };
    expect(shapeMarks(d, { id: 1 }, noted([AS])).map((m) => m.text)).toEqual(["1 lost", "Slopes: 3"]);
  });

  it("is the core's count, a fact with nothing to light, where the part's slopes are all lost, or its shapes never written", () => {
    const d = { ...design(), regions: design().regions.map((r) => (r.feature?.kind === "surface" && r.feature.model === 1 ? { ...r, feature: { ...r.feature, lost: true } } : r)) };
    expect(shapeMarks(d, { id: 1 }, noted([AS]))).toEqual([{ text: "4 lost", title: "Not in the part as it stands now, and used by a step: cut by nothing", help: "lost-shapes", figures: { count: 4 } }, { text: "Slopes: 4", title: AS, quiet: true, help: "slopes" }]);
    const never = { ...design(), layers: design().layers!.filter((l) => l.model !== 1), regions: design().regions.filter((r) => r.feature?.model !== 1) };
    expect(shapeMarks(never, { id: 1 }, noted([AS]))).toEqual([{ text: "Slopes: 4", title: AS, quiet: true, help: "slopes" }]);
  });

  it("says the shapes are behind where the drawing has none of the slopes the core made", () => {
    const d = { ...design(), regions: design().regions.filter((r) => r.feature?.kind !== "surface" || r.feature.model !== 1) };
    expect(shapeMarks(d, { id: 1 }, noted([AS]))).toEqual([{ ...SLOPES_BEHIND }]);
    expect(SLOPES_BEHIND.text).toBe("No slopes yet");
  });
});

describe("a part moved or turned", () => {
  it("carries its slopes with it, their outline and holes moved and turned, their top and floor raised", () => {
    const d = design();
    const before = d.models![0];
    const after: PlacedModel = { ...before, at: [10, 5], lift: 2 };
    const moved = carried(d, before, after).regions.find((r) => r.id === 7)!;
    expect(moved.outer[0]).toEqual([30, 40]);
    expect(moved.holes[0][0]).toEqual([35, 45]);
    expect([moved.feature!.kind, moved.feature!.floor, moved.feature!.top]).toEqual(["surface", 8, 11]);
    // Turned a quarter: about the middle of its box, (40, 30), which goes to the middle of the box turned, (30, 40): (20, 35) to (25, 20).
    const turned = carried(d, before, { ...before, turn: 90 }).regions.find((r) => r.id === 7)!;
    expect(turned.outer[0][0]).toBeCloseTo(25, 9);
    expect(turned.outer[0][1]).toBeCloseTo(20, 9);
    expect(turned.feature).toEqual(fillet.feature);
  });
});
