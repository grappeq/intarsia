// Which views the front and back faces of a bar take, and the wall's surface, without the core (with it: wallsCore.test.ts).

import { describe, expect, it } from "vitest";
import type { Project, TimelineStep } from "../core/types";
import { FIRST_LIE, moved } from "./lie";
import { wallAsks, wallDepth, wallMesh, type WallView } from "./walls";

const project = (held: "axis" | "bed", turns: number[], bar: "rectangular" | "round" = "rectangular") =>
  ({ base: { held, bar }, steps: turns.map((to, i) => ({ id: `t${i}`, task: { type: "turn", to } })) }) as unknown as Project;
const cut = (face: string | null, angle: number) => ({ byHand: false, suppressed: false, errors: [], file: 0, side: { face, angle } }) as unknown as TimelineStep;

describe("which views the walls take", () => {
  const list = [cut("front", 270), cut("top", 0)];

  it("takes a face's view only of a face the list has cut from", () => {
    expect(wallAsks(list, 2, project("axis", [270, 0]), FIRST_LIE)).toEqual([{ side: "front", look: "front" }]);
    // Turned over: the front face is at the back.
    expect(wallAsks(list, 2, project("axis", [270, 0]), moved(FIRST_LIE, { about: "x", angle: 180 }))).toEqual([{ side: "back", look: "front" }]);
    expect(wallAsks(list, 0, project("axis", [270, 0]), FIRST_LIE)).toEqual([]);
  });

  it("takes the bar a quarter before and after in a list with a slant, once anything is cut", () => {
    const slant = project("axis", [270, 30]);
    expect(wallAsks(list, 2, slant, FIRST_LIE)).toEqual([{ side: "front", look: 270 }, { side: "back", look: 90 }]);
    expect(wallAsks(list, 1, slant, FIRST_LIE)).toEqual([{ side: "front", look: 180 }, { side: "back", look: 0 }]);
    expect(wallAsks(list, 0, slant, FIRST_LIE)).toEqual([]);
  });

  it("takes none for a round bar, on the bed or at a slant", () => {
    expect(wallAsks(list, 2, project("axis", [270, 0], "round"), FIRST_LIE)).toEqual([]);
    expect(wallAsks(list, 2, project("bed", []), FIRST_LIE)).toEqual([]);
    expect(wallAsks(list, 2, project("axis", [270, 30]), null)).toEqual([]);
  });
});

describe("a wall's surface", () => {
  // A bar 4 long, 2 deep and 2 high, its front face's view in the lie with that face up: one cell of it 0.5 deep.
  const lie = moved(FIRST_LIE, { about: "x", angle: 270 });
  const view: WallView = { seen: { nx: 4, ny: 2, cell: 1, start: [0, 0], thickness: 2, rotation: lie as number[][] }, heights: Float32Array.from([0, -0.5, 0, 0, 0, 0, 0, 0]) };
  const lying = { lie: FIRST_LIE, size: [4, 2, 2] as const };

  it("is as deep as the view says, and not at all where the view is of another face", () => {
    expect(wallDepth(view, lying, "front", [1, 2], [0, 1])).toBe(0.5);
    expect(wallDepth(view, lying, "front", [1, 2], [1, 2])).toBe(0);
    expect(wallDepth(view, lying, "back", [1, 2], [0, 1])).toBe(0);
  });

  it("keeps its first and last vertex on the wall's plane, and nothing is set in where no wall stands", () => {
    const columns = [{ x: 1.5, top: 0, foot: -2 }, { x: 2.5, top: -2, foot: -2 }];
    const mesh = wallMesh(view, lying, "front", columns, 0, 0, 2, 1, 2);
    const tall = mesh.depths.length / 2;
    expect(mesh.depths[0]).toBe(0);
    expect(mesh.depths[tall - 1]).toBe(0);
    expect(Math.max(...mesh.depths.slice(0, tall))).toBe(0.5);
    expect(Math.max(...mesh.depths.slice(tall))).toBe(0);
    expect(mesh.index.length).toBe((tall - 1) * 6);
  });
});
