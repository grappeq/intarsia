// project_get's depths of a part's shapes: from, to, fullWidthTo and the levels of an outline are below the face the shape is of, so an
// edge's shape is read against the material's size that way, not the thickness it first lay with. The core is not needed: the sides it
// would say play no part.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string) => (method === "modelMapsLacking" || method === "buildPartsLacking" ? Promise.resolve([]) : Promise.reject(new Error("no core in a test"))),
  },
}));

import type { FlatArea, FoundShape, Project } from "../core/types";
import { feature, project as projectOf, square, turn } from "../model/testParts";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

/** An outline with two levels, its heights measured from the far side of material `high` mm along the way its face looks. */
const outline = (mark: string, high: number): FoundShape => {
  const areas: FlatArea[] = [
    { key: `${mark}area@top`, outer: square(1, 1, 30, 9), floor: high, open: true },
    { key: `${mark}area@pocket`, outer: square(5, 2, 10, 8), top: high, floor: high - 5 },
  ];
  return { outer: square(1, 1, 30, 9), holes: [], feature: feature(`${mark}outline@1.00,1.00,0.00`, { kind: "outline", floor: 0, areas }) };
};
/** A hole ending in a point: 20 mm down at full width, 23 mm to its point. */
const hole = (mark: string, high: number): FoundShape => ({
  outer: square(12, 2, 18, 8),
  holes: [],
  feature: feature(`${mark}hole@15.00,5.00,0.00`, { kind: "hole", top: high, floor: high - 20, hole: { diameter: 6, end: "point", tip: high - 23, angle: 118 } }),
});
const area = (mark: string, high: number): FoundShape => ({ outer: square(20, 2, 28, 8), holes: [], feature: feature(`${mark}area@24.00,5.00,0.00`, { top: high, floor: high - 4 }) });

// The stock is 70 by 50 and 12 thick: 12 along the top and the underside, 50 with the front edge up, 70 with the right edge up.
const FACES = [
  { face: "top", mark: "", high: 12 },
  { face: "underside", mark: "bottom:", high: 12 },
  { face: "front edge", mark: "front:", high: 50 },
  { face: "right edge", mark: "right:", high: 70 },
];
const SHAPES = FACES.flatMap(({ mark, high }) => [area(mark, high), outline(mark, high), ...(high > 23 ? [hole(mark, high)] : [])]);

async function shapesSaid(steps = [turn()]) {
  let state: AppState = { ...initial, ready: true, project: projectOf(steps, SHAPES) as Project };
  const host: Host = { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  const got = (await runCommand("project_get", {}, host)) as { shapes: Record<string, any>[] };
  return (mark: string, kind: "area" | "outline" | "hole") => got.shapes.find((s) => s.id === SHAPES.findIndex((shape) => shape.feature.key.startsWith(`${mark}${kind}@`)))!;
}

describe("project_get's depths of a part's shapes", () => {
  for (const { face, mark, high } of FACES) {
    it(`are below the face of the ${face}, against the material's ${high} mm that way`, async () => {
      const shape = await shapesSaid();
      expect(shape(mark, "area")).toMatchObject({ from: 0, to: 4 });
      expect(shape(mark, "outline")).toMatchObject({ from: 0, to: "through" });
      expect(shape(mark, "outline").levels).toEqual([
        { key: `${mark}area@top`, from: 0, to: 0, open: true, label: "Level 0 mm down, open to the side" },
        { key: `${mark}area@pocket`, from: 0, to: 5, open: false, label: "Level 5 mm down" },
      ]);
      if (high > 23) expect(shape(mark, "hole")).toMatchObject({ from: 0, to: 23, fullWidthTo: 20 });
    });
  }

  it("are the same for an edge's shape where no turn is in the list", async () => {
    const shape = await shapesSaid([]);
    expect(shape("front:", "hole")).toMatchObject({ from: 0, to: 23, fullWidthTo: 20 });
    expect(shape("right:", "area")).toMatchObject({ from: 0, to: 4 });
  });
});
