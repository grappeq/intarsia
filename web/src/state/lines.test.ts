// Open lines in the drawing: how they are drawn, how they are arranged
// beside the shapes that have an area, and which steps take them.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, DesignRegion, Project, Ring, Step } from "../core/types";
import { addLine, addShape, boxOf, duplicateShapes, linesOf, linesRefused, shapesFor, unusedLines, mirrorShapes, moveShapes, moveToLayer, partOf, removeShapes, rotateShapes, shapesInBox, withInside } from "./arrange";
import { defaultInlay, matchingDrill, newProject, normaliseDesign } from "./model";
import { SMALLEST_DRAWN, cameBack, closedLine, drawnLine, lineAfter, linePoint, placePoint, snapIndex, snapPoint } from "./shapes";
import { counted } from "../util/counted";
import { initial, reducer } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];

/** A plate (0) with a square (1) in a hole of it, and a line (2) across the plate that lies wholly inside it. */
function design(): Design {
  return {
    sourceName: "test.svg",
    width: 100,
    height: 60,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: square(10, 10, 70, 50), holes: [[...square(20, 20, 40, 40)].reverse()] },
      { id: 1, outer: square(20, 20, 40, 40), holes: [] },
      {
        id: 2,
        outer: [
          [45, 15],
          [60, 15],
          [60, 45],
        ],
        holes: [],
        open: true,
      },
    ],
  };
}

const shape = (d: Design, id: number): DesignRegion => d.regions.find((r) => r.id === id)!;

describe("a line drawn point by point", () => {
  it("takes a point with each click, and none where the last one is", () => {
    let points: Ring = [];
    points = lineAfter(points, { type: "add", to: [10, 10], even: false });
    points = lineAfter(points, { type: "add", to: [30, 10], even: false });
    // The second click of a double click lands on the last point.
    points = lineAfter(points, { type: "add", to: [30, 10], even: false });
    points = lineAfter(points, { type: "add", to: [30, 25], even: false });
    expect(points).toEqual([
      [10, 10],
      [30, 10],
      [30, 25],
    ]);
    // Nor does the second click of a double click that moved a hair, within what the screen says a hair is.
    expect(lineAfter(points, { type: "add", to: [30.02, 24.99], even: false, within: 0.05 })).toBe(points);
    expect(lineAfter(points, { type: "add", to: [30.2, 25], even: false, within: 0.05 })).toHaveLength(4);
    // Backspace takes the last point back, down to none.
    expect(lineAfter(points, { type: "back" })).toEqual([
      [10, 10],
      [30, 10],
    ]);
    expect(lineAfter([], { type: "back" })).toEqual([]);
  });

  it("runs in steps of 15° with Shift, as far as the pointer is, dead straight along the axes", () => {
    const from: Ring = [[10, 10]];
    expect(linePoint(from, [30, 11], true)).toEqual([10 + Math.hypot(20, 1), 10]);
    expect(linePoint(from, [9, 30], true)).toEqual([10, 10 + Math.hypot(1, 20)]);
    expect(linePoint(from, [-10, 9], true)).toEqual([10 - Math.hypot(20, 1), 10]);
    const [x, y] = linePoint(from, [20, 21], true);
    expect(Math.atan2(y - 10, x - 10)).toBeCloseTo(Math.PI / 4, 9);
    expect(Math.hypot(x - 10, y - 10)).toBeCloseTo(Math.hypot(10, 11), 9);
    // Without Shift, and for the first point, it is where the pointer is.
    expect(linePoint(from, [30, 11], false)).toEqual([30, 11]);
    expect(linePoint([], [30, 11], true)).toEqual([30, 11]);
  });

  it("is a line from two points on, when it has a length", () => {
    expect(drawnLine([])).toBeNull();
    expect(drawnLine([[1, 1]])).toBeNull();
    expect(
      drawnLine([
        [1, 1],
        [1, 1],
      ]),
    ).toBeNull();
    expect(
      drawnLine([
        [0, 0],
        [SMALLEST_DRAWN / 2, 0],
      ]),
    ).toBeNull();
    expect(
      drawnLine([
        [0, 0],
        [0, 0],
        [5, 0],
        [5, 0],
        [5, 5],
      ]),
    ).toEqual([
      [0, 0],
      [5, 0],
      [5, 5],
    ]);
    // It may end where it began and cross itself: it is still a line, not a shape.
    expect(
      drawnLine([
        [0, 0],
        [5, 0],
        [0, 0],
      ]),
    )?.toHaveLength(3);
  });
});

describe("a point of a line near what is drawn", () => {
  const shapes = design().regions;

  it("snaps to a point that is there, of a shape, a hole or a line", () => {
    expect(snapPoint(shapes, [], [10.4, 9.7], 1)).toEqual({ point: [10, 10], to: "point" });
    expect(snapPoint(shapes, [], [39.6, 40.5], 1)).toEqual({ point: [40, 40], to: "point" });
    // The end of an open line, and its corner.
    expect(snapPoint(shapes, [], [45.3, 14.6], 1)).toEqual({ point: [45, 15], to: "point" });
    expect(snapPoint(shapes, [], [60.2, 15.2], 1)).toEqual({ point: [60, 15], to: "point" });
    // The nearest of two within reach.
    expect(snapPoint([{ outer: [[0, 0], [1, 0], [1, 5]], holes: [], open: true }], [], [0.6, 0.1], 1).point).toEqual([1, 0]);
  });

  it("snaps to the nearest place on a line where no point is near, and a point wins over a line", () => {
    // The bottom edge of the plate, and its left edge, which joins its last point to its first.
    expect(snapPoint(shapes, [], [30, 10.6], 1)).toEqual({ point: [30, 10], to: "line" });
    expect(snapPoint(shapes, [], [9.5, 30], 1)).toEqual({ point: [10, 30], to: "line" });
    // An open line is not joined from its last point to its first.
    expect(snapPoint(shapes, [], [52, 30], 1)).toEqual({ point: [52, 30], to: null });
    expect(snapPoint(shapes, [], [60.4, 30], 1)).toEqual({ point: [60, 30], to: "line" });
    // Nearer the edge than the corner, but the corner is within reach: the corner it is.
    expect(snapPoint(shapes, [], [10.9, 10.1], 1)).toEqual({ point: [10, 10], to: "point" });
  });

  it("stays where the pointer is when nothing is near, or with no reach at all", () => {
    expect(snapPoint(shapes, [], [80, 55], 1)).toEqual({ point: [80, 55], to: null });
    expect(snapPoint(shapes, [], [10.4, 9.7], 0)).toEqual({ point: [10.4, 9.7], to: null });
    expect(snapPoint([], [], [1, 1], 5)).toEqual({ point: [1, 1], to: null });
  });

  it("snaps to the line being drawn, so that it can close on itself, but not to the point it continues from", () => {
    const own: Ring = [
      [80, 10],
      [90, 10],
      [90, 20],
    ];
    expect(snapPoint([], own, [80.3, 10.2], 1)).toEqual({ point: [80, 10], to: "point" });
    expect(snapPoint([], own, [85, 10.4], 1)).toEqual({ point: [85, 10], to: "line" });
    // Its last point, and the stretch that ends there, pull nothing: the new point is free beside them.
    expect(snapPoint([], own, [90.3, 20.2], 1)).toEqual({ point: [90.3, 20.2], to: null });
    expect(snapPoint([], own, [90.4, 16], 1)).toEqual({ point: [90.4, 16], to: null });
    // A snapped point is its own: changing it does not move the shape it lies on.
    const snapped = snapPoint(shapes, [], [10.1, 10.1], 1).point;
    expect(snapped).not.toBe(shapes[0].outer[0]);
  });
});

describe("a line drawn back to where it began", () => {
  it("is a closed outline, its points once round", () => {
    // Drawn as it is in the app: the last click snaps to the first point.
    let points: Ring = [];
    for (const to of [[10, 10], [30, 10], [30, 25]] as [number, number][]) points = lineAfter(points, { type: "add", to, even: false });
    expect(closedLine(points)).toBeNull();
    const back = snapPoint([], points, [10.3, 10.2], 1);
    expect(back).toEqual({ point: [10, 10], to: "point" });
    points = lineAfter(points, { type: "add", to: back.point, even: false });
    expect(closedLine(points)).toEqual([
      [10, 10],
      [30, 10],
      [30, 25],
    ]);
    // As a shape it has an area, nests as any other, and is no line.
    const { design: d, id } = addShape(design(), closedLine(points)!);
    expect(shape(d, id).open).toBeUndefined();
    expect(linesOf(d)).toEqual([2]);
  });

  it("stays a line while it is open, or encloses nothing", () => {
    expect(closedLine([])).toBeNull();
    expect(closedLine([[0, 0], [5, 0], [5, 5]])).toBeNull();
    // Ending near its start is not ending on it.
    expect(closedLine([[0, 0], [5, 0], [5, 5], [0.01, 0]])).toBeNull();
    // Out and back, along itself.
    expect(closedLine([[0, 0], [5, 0], [0, 0]])).toBeNull();
    expect(closedLine([[0, 0], [5, 0], [9, 0], [0, 0]])).toBeNull();
    // Smaller across or up than the smallest shape that can be drawn.
    expect(closedLine([[0, 0], [0.4, 0], [0, 0.4], [0, 0]])).toBeNull();
    expect(closedLine([[0, 0], [5, 0], [5, 0.2], [0, 0]])).toBeNull();
    expect(closedLine([[0, 0], [0.5, 0], [0, 0.5], [0, 0]])).toHaveLength(3);
    // Coming back to a point that is not its first leaves it open.
    expect(closedLine([[0, 0], [5, 0], [5, 5], [5, 0]])).toBeNull();
  });
});

describe("a line that crosses itself", () => {
  it("comes back to its first point and ends there, but is no shape with an area", () => {
    // A figure of eight: out, across itself, and back.
    const eight: Ring = [[0, 0], [10, 10], [10, 0], [0, 10], [0, 0]];
    expect(cameBack(eight)).toBe(true);
    expect(closedLine(eight)).toBeNull();
    // It is kept as the line it is, ending where it began.
    expect(drawnLine(eight)).toHaveLength(5);
    // One that touches itself at a corner, or runs back along a stretch, is none either.
    expect(closedLine([[0, 0], [10, 0], [10, 10], [5, 0], [0, 10], [0, 0]])).toBeNull();
    expect(closedLine([[0, 0], [10, 0], [4, 0], [4, 8], [0, 0]])).toBeNull();
    // Nor one whose last stretch runs back over its first.
    expect(closedLine([[0, 0], [10, 0], [10, 10], [5, 0], [0, 0]])).toBeNull();
  });

  it("is a shape where it does not: a square, a hollow corner, a star without its crossings", () => {
    expect(closedLine([[0, 0], [10, 0], [10, 10], [0, 10], [0, 0]])).toHaveLength(4);
    expect(closedLine([[0, 0], [10, 0], [10, 10], [5, 4], [0, 10], [0, 0]])).toHaveLength(5);
    // Points in a row along a side are no crossing.
    expect(closedLine([[0, 0], [5, 0], [10, 0], [10, 10], [0, 10], [0, 0]])).toHaveLength(5);
    expect(cameBack([[0, 0], [10, 0], [0, 0]])).toBe(false);
    expect(cameBack([[0, 0], [10, 0], [10, 10]])).toBe(false);
    expect(cameBack([])).toBe(false);
  });
});

describe("a point of a line with Shift held", () => {
  const square = [{ outer: [[20, 0], [30, 0], [30, 10], [20, 10]] as Ring, holes: [] }];
  const index = snapIndex(square);

  it("keeps to steps of 15° where nothing is near", () => {
    expect(placePoint(index, [[0, 0]], [10, 1], 1, true)).toEqual({ point: [Math.hypot(10, 1), 0], to: null });
    // With no point to turn from there is no direction to keep: it snaps as without Shift.
    expect(placePoint(index, [], [20.3, 0.2], 1, true)).toEqual({ point: [20, 0], to: "point" });
  });

  it("still goes to a point within reach, so that a line can be closed", () => {
    const own: Ring = [[0, 0], [10, 0], [10, 10], [0, 10]];
    // Straight down from the last point ends 0.4 short of the first: within reach of it.
    const back = placePoint(index, own, [0.3, 0.4], 1, true);
    expect(back).toEqual({ point: [0, 0], to: "point" });
    expect(cameBack([...own, back.point])).toBe(true);
    // Out of reach, the step stands.
    expect(placePoint(index, own, [0.3, 0.4], 0.2, true).to).toBeNull();
  });

  it("goes along its direction to where that crosses a stretch, and no further", () => {
    // Level from (0, 5) towards the square's left side at x 20.
    const at = placePoint(index, [[0, 5]], [19.5, 5.4], 1, true);
    expect(at.to).toBe("line");
    expect(at.point[0]).toBeCloseTo(20, 9);
    expect(at.point[1]).toBe(5);
    // A stretch that runs the same way is not crossed, and one behind the last point is not turned back to.
    expect(placePoint(index, [[0, 0]], [19.5, 0.1], 0.3, true)).toEqual({ point: [Math.hypot(19.5, 0.1), 0], to: null });
    expect(placePoint(index, [[20.5, 5]], [20.6, 5], 1, true).to).toBeNull();
    // Without snapping the step alone is taken.
    expect(placePoint(index, [[0, 5]], [19.5, 5.4], 0, true)).toEqual({ point: [Math.hypot(19.5, 0.4), 5], to: null });
  });
});

describe("what a point snaps to, filed in a grid", () => {
  it("answers as looking through everything does, for any drawing, place and reach", () => {
    let seed = 7;
    const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
    for (let round = 0; round < 30; round++) {
      const shapes = Array.from({ length: 1 + Math.floor(random() * 40) }, () => {
        const [x, y, w, h] = [random() * 200, random() * 150, 0.2 + random() * (round % 3 ? 20 : 250), 0.2 + random() * 20];
        const outer: Ring = [[x, y], [x + w, y], [x + w, y + h], [x, y + h]];
        const hole: Ring = [[x + w / 4, y + h / 4], [x + w / 2, y + h / 4], [x + w / 2, y + h / 2]];
        return random() < 0.3 ? { outer: outer.slice(0, 2 + Math.floor(random() * 3)), holes: [], open: true } : { outer, holes: random() < 0.5 ? [hole] : [] };
      });
      const filed = snapIndex(shapes, 0);
      const whole = snapIndex(shapes, Infinity);
      expect(filed.grid).not.toBeNull();
      expect(whole.grid).toBeNull();
      for (let k = 0; k < 200; k++) {
        const to: [number, number] = [random() * 260 - 30, random() * 210 - 30];
        const within = [0.05, 0.5, 3, 40, 1000][k % 5];
        const own: Ring = k % 4 ? [[random() * 200, random() * 150], [random() * 200, random() * 150], [random() * 200, random() * 150]] : [];
        for (const even of [false, true]) expect(placePoint(filed, own, to, within, even), `round ${round} at ${to} within ${within}`).toEqual(placePoint(whole, own, to, within, even));
      }
    }
  });

  it("finds what lies beyond the last cell of a grid that has as many cells as it may", () => {
    // 20 000 points in a row a metre long: more columns than a grid has.
    const row = { outer: Array.from({ length: 20_000 }, (_, i): [number, number] => [i * 0.05, 0]), holes: [], open: true };
    // And a long thin drawing with a little height.
    const thin = { outer: Array.from({ length: 5000 }, (_, i): [number, number] => [i * 0.2, (i % 2) * 0.001]), holes: [], open: true };
    for (const shape of [row, thin]) {
      const filed = snapIndex([shape]);
      const whole = snapIndex([shape], Infinity);
      expect(filed.grid!.nx).toBe(4096);
      for (const x of [0.01, 3.33, 250.02, 900.01, 999.93, 1003])
        for (const within of [0.02, 0.3, 5])
          for (const y of [0, 0.2, -0.2]) expect(placePoint(filed, [], [x, y], within), `${x} ${y} within ${within}`).toEqual(placePoint(whole, [], [x, y], within));
      expect(placePoint(filed, [], [900.01, 0.004], 0.02).to).toBe("point");
    }
  });

  it("with Shift, does not take a stretch that ends on the last point for one that is crossed", () => {
    const index = snapIndex([{ outer: [[0, 0], [10, 0], [10, 10], [0, 10]], holes: [] }]);
    // From the corner (10, 0), level and on: the side that ends there is not ahead.
    expect(placePoint(index, [[10, 0]], [10.5, 0.02], 0.3, true)).toEqual({ point: [10 + Math.hypot(0.5, 0.02), 0], to: null });
  });

  it("looks at what lies near the pointer, not at all of a drawing of many points", () => {
    // 200 000 points on 2000 outlines of 100 each.
    const shapes = Array.from({ length: 2000 }, (_, n) => {
      const [cx, cy] = [(n % 50) * 10, Math.floor(n / 50) * 10];
      return { outer: Array.from({ length: 100 }, (_, i): [number, number] => [cx + 4 * Math.cos((i * Math.PI) / 50), cy + 4 * Math.sin((i * Math.PI) / 50)]), holes: [] };
    });
    const index = snapIndex(shapes);
    expect(index.points).toHaveLength(200_000);
    expect(index.grid).not.toBeNull();
    const count = { reads: 0, most: 200 * 1000 };
    const watched = { ...index, points: counted(index.points, count), stretches: counted(index.stretches, count) };
    for (let k = 0; k < 1000; k++) placePoint(watched, [], [(k * 37) % 500, (k * 53) % 400], 0.5);
    // A move of the pointer looks at a few dozen of the points and stretches, not at all 400 000.
    expect(count.reads).toBeGreaterThan(0);
    expect(count.reads).toBeLessThanOrEqual(count.most);
    expect(placePoint(index, [], [4.1, 0.05], 0.5)).toEqual({ point: [4, 0], to: "point" });
  });
});

describe("a line among the shapes", () => {
  it("is added as it was drawn, on its layer, and is no hole in what lies round it", () => {
    const points: Ring = [
      [60, 45],
      [45, 15],
    ];
    const { design: d, id } = addLine(design(), points, 0);
    expect(shape(d, id)).toEqual({ id: 3, outer: points, holes: [], open: true });
    expect(shape(d, 0).holes).toHaveLength(1);
    expect(addLine(design(), points, 4).design.regions[3].layer).toBe(4);
    expect(linesOf(d)).toEqual([2, 3]);
    expect(linesOf(d, [0, 3])).toEqual([3]);
  });

  it("belongs to no part, and nothing lies inside it", () => {
    const d = design();
    expect(partOf(d, 2)).toEqual([2]);
    expect(withInside(d, [0]).sort()).toEqual([0, 1]);
    // A shape drawn round a line does not take it for a hole, nor does one inside the box of a line of three points.
    const round = addShape(d, square(42, 12, 65, 48));
    expect(shape(round.design, round.id).holes).toEqual([]);
    const within = addShape(d, square(50, 20, 58, 30));
    expect(shape(within.design, 2).holes).toEqual([]);
    expect(shape(within.design, 0).holes).toHaveLength(2);
  });

  it("is moved, turned and mirrored with its points in the order they were drawn", () => {
    const moved = moveShapes(design(), [2], 5, -2);
    expect(shape(moved, 2).outer).toEqual([
      [50, 13],
      [65, 13],
      [65, 43],
    ]);
    expect(shape(moved, 0).holes).toHaveLength(1);
    const mirrored = mirrorShapes(design(), [2], "x");
    expect(shape(mirrored, 2).outer).toEqual([
      [60, 15],
      [45, 15],
      [45, 45],
    ]);
    const turned = rotateShapes(design(), [2], 180);
    expect(shape(turned, 2).outer).toEqual([
      [60, 45],
      [45, 45],
      [45, 15],
    ]);
    expect(shape(turned, 2).open).toBe(true);
    // Moved with the plate it lies on, nothing of the plate's holes changes.
    const both = moveShapes(design(), [0, 2], 10, 0);
    expect(shape(both, 0).holes).toHaveLength(0);
    expect(boxOf([shape(both, 2)])).toEqual([55, 15, 70, 45]);
  });

  it("is copied, put on another layer and deleted as a line", () => {
    const { design: copied, ids } = duplicateShapes(design(), [2], 4);
    expect(shape(copied, ids[0])).toMatchObject({ open: true, holes: [] });
    expect(shape(copied, 0).holes).toHaveLength(1);
    const layered: Design = { ...design(), layers: [{ id: 0, name: "A" }, { id: 1, name: "B" }] };
    const moved = moveToLayer(layered, [2], 1);
    expect(shape(moved, 2)).toMatchObject({ layer: 1, open: true, holes: [] });
    // A line moved onto a layer is no hole in a shape there, nor a shape moved onto the line's layer a hole in it.
    const shapeOver = moveToLayer(moved, [1], 1);
    expect(shape(shapeOver, 2).holes).toEqual([]);
    const project = { ...newProject(), design: design(), steps: [{ id: "s", name: "Engrave", material: "hardwood", regionIds: [2], task: defaultInlay("contour") } as Step] } as Project;
    const gone = removeShapes(project, [2]);
    expect(gone.design!.regions.map((r) => r.id)).toEqual([0, 1]);
    expect(gone.steps).toEqual([]);
  });

  it("is picked by a box that holds all of it", () => {
    expect(shapesInBox(design(), [44, 14, 61, 46])).toEqual([2]);
    expect(shapesInBox(design(), [44, 14, 55, 46])).toEqual([]);
  });

  it("keeps the order of its points when a mirrored drawing is laid out as it is", () => {
    const laid = normaliseDesign({ ...design(), mirror: true, scale: 2 });
    expect(shape(laid, 2).outer).toEqual([
      [110, 30],
      [80, 30],
      [80, 90],
    ]);
    expect(shape(laid, 2).open).toBe(true);
  });

  it("is no circle to drill, whatever its points", () => {
    const ring: Ring = Array.from({ length: 64 }, (_, i) => [10 + 1.5 * Math.cos((i * Math.PI) / 32), 10 + 1.5 * Math.sin((i * Math.PI) / 32)]);
    const d: Design = { ...design(), regions: [{ id: 0, outer: ring, holes: [], open: true }] };
    const drill = { id: "d", name: "D", kind: "drill", diameter: 3 } as never;
    expect(matchingDrill(d, [0], [drill])).toBeUndefined();
    expect(matchingDrill({ ...d, regions: [{ id: 0, outer: ring, holes: [] }] }, [0], [drill])).toBeDefined();
  });
});

describe("a click on a line", () => {
  const step = (type: "contour" | "pocket" | "drill" | "vcarve"): Step => ({ id: type, name: type, material: "hardwood", regionIds: [], task: defaultInlay(type) }) as Step;
  const open = (type: "contour" | "pocket" | "drill" | "vcarve") => {
    const project = { ...initial.project, design: design(), steps: [step(type)] } as Project;
    return { ...initial, project, activeStepId: type, arranging: false };
  };
  const ids = (state: typeof initial) => state.project.steps[0].regionIds;

  it("adds it to a contour, and takes it out again", () => {
    const added = reducer(open("contour"), { type: "clickRegion", id: 2 });
    expect(ids(added)).toEqual([2]);
    expect(added.notice).toBeNull();
    expect(ids(reducer(added, { type: "clickRegion", id: 2 }))).toEqual([]);
  });

  it("is refused by every other step, which says why", () => {
    for (const type of ["pocket", "drill", "vcarve"] as const) {
      const refused = reducer(open(type), { type: "clickRegion", id: 2 });
      expect(ids(refused), type).toEqual([]);
      expect(refused.notice?.text, type).toBe("That is an open line. Only a contour can run along it.");
      // A shape with an area goes in as ever.
      expect(ids(reducer(open(type), { type: "clickRegion", id: 1 })), type).toEqual([1]);
    }
  });

  it("still takes a line out of a step that has one", () => {
    const state = open("pocket");
    const has = { ...state, project: { ...state.project, steps: [{ ...state.project.steps[0], regionIds: [1, 2] }] } };
    expect(ids(reducer(has, { type: "clickRegion", id: 2 }))).toEqual([1]);
  });

  it("is refused in what an agent sets, too, for every step but a contour", () => {
    const d = design();
    expect(linesRefused(d, { regionIds: [0, 2], task: { type: "pocket" } })).toEqual([2]);
    expect(linesRefused(d, { regionIds: [0, 1], task: { type: "pocket" } })).toEqual([]);
    expect(linesRefused(d, { regionIds: [0, 2], task: { type: "contour" } })).toEqual([]);
    expect(linesRefused(null, { regionIds: [2], task: { type: "drill" } })).toEqual([]);
  });

  it("is left out of a new step made from a selection that holds it, unless that is a contour", () => {
    const d = design();
    expect(shapesFor(d, "pocket", [0, 2, 1])).toEqual([0, 1]);
    expect(shapesFor(d, "vcarve", [2])).toEqual([]);
    expect(shapesFor(d, "contour", [0, 2, 1])).toEqual([0, 2, 1]);
    expect(shapesFor(null, "drill", [2])).toEqual([2]);
  });

  it("is offered to be removed only while no step runs along it", () => {
    const base = { ...initial.project, design: addLine(design(), [[1, 1], [9, 1]]).design } as Project;
    expect(unusedLines({ ...base, steps: [] })).toEqual([2, 3]);
    const used = { ...base, steps: [{ ...step("contour"), regionIds: [0, 3] }] };
    expect(unusedLines(used)).toEqual([2]);
    // Removing those leaves the contour and its line as they are.
    const left = removeShapes(used, unusedLines(used));
    expect(left.design!.regions.map((r) => r.id)).toEqual([0, 1, 3]);
    expect(left.steps).toHaveLength(1);
    expect(unusedLines({ ...base, design: null })).toEqual([]);
  });

  it("selects it while the drawing is edited, as any shape", () => {
    const editing = { ...open("contour"), activeStepId: null, arranging: true };
    expect(reducer(editing, { type: "clickRegion", id: 2 }).selection).toEqual([2]);
  });
});
