// Where a cuboid or a cylinder added goes, what it is called, and how it stands.

import { describe, expect, it } from "vitest";
import type { Design, PlacedModel, Project } from "../core/types";
import { modelBox } from "../state/arrange";
import { newProject } from "../state/model";
import { madeName, placeMade } from "./addMade";
import type { MadeShape } from "./madeShape";

const cuboid = (width: number, height: number, tall = 10): MadeShape => ({ kind: "cuboid", width, height, tall });
const part = (id: number, at: [number, number], size: [number, number, number], name = `Cuboid ${id}`): PlacedModel => ({ id, fingerprint: "a".repeat(64), name, up: "+z", at, size });
const square = (x: number, y: number, side: number): [number, number][] => [[x, y], [x + side, y], [x + side, y + side], [x, y + side]];

function project(design: Partial<Design> = {}, base: Partial<Project["base"]> = {}): Project {
  return { ...newProject("P"), base: { thickness: 30, material: "hardwood", ...base }, design: { sourceName: "", width: 200, height: 100, scale: 1, mirror: false, regions: [], ...design } };
}
const drawn = (id: number, outer: [number, number][]) => ({ id, outer, holes: [] });

describe("a made part's place", () => {
  it("is the middle of an empty page", () => {
    const { placed, room } = placeMade(cuboid(40, 20), project());
    expect([placed.at, placed.size, placed.up, placed.name, placed.id, room]).toEqual([[80, 40], [40, 20, 10], "+z", "Cuboid 1", 1, true]);
    expect(placed.lift).toBeUndefined();
  });

  it("is the first free place across from the left, in the middle row first, 6 mm from others and 5 mm inside", () => {
    const one = project({ models: [part(1, [80, 40], [40, 20, 10])] });
    expect(placeMade(cuboid(40, 20), one).placed.at).toEqual([5, 40]);
    // The left of the middle row taken: the next along it.
    const two = project({ models: [part(1, [5, 40], [40, 20, 10])] });
    expect(placeMade(cuboid(40, 20), two).placed.at).toEqual([51, 40]);
    // The middle row full: the row nearest it, under or over the part in it.
    const full = project({ models: [part(1, [5, 40], [190, 20, 10])] });
    expect(placeMade(cuboid(40, 20), full).placed.at).toEqual([5, 14]);
  });

  it("is clear of drawn shapes, on the board as they lie where the drawing is scaled and mirrored, and not of a part's own", () => {
    const shaped = project({ width: 100, height: 50, scale: 2, regions: [drawn(0, square(0, 20, 10))] });
    expect(placeMade(cuboid(40, 20), shaped).placed.at).toEqual([26, 40]);
    const mirrored = project({ mirror: true, regions: [drawn(0, square(180, 40, 20))] });
    expect(placeMade(cuboid(40, 20), mirrored).placed.at).toEqual([26, 40]);
    const own = project({ regions: [{ ...drawn(0, square(5, 40, 20)), feature: { model: 1, key: "k", kind: "outline", floor: 0 } }] });
    expect(placeMade(cuboid(40, 20), own).placed.at).toEqual([80, 40]);
  });

  it("is the middle of the page where there is no room, which is said", () => {
    const crowded = project({ regions: [drawn(0, square(0, 0, 100)), drawn(1, [[100, 0], [200, 0], [200, 100], [100, 100]])] });
    expect(placeMade(cuboid(40, 20), crowded)).toMatchObject({ room: false, placed: { at: [80, 40] } });
    expect(placeMade(cuboid(300, 20), crowded)).toMatchObject({ room: false, placed: { at: [-50, 40] } });
    expect(placeMade(cuboid(190, 90), project())).toMatchObject({ room: true, placed: { at: [5, 5] } });
  });

  it("is the middle of an empty page with no room to spare round it, and nothing is said of others", () => {
    expect(placeMade(cuboid(300, 20), project())).toMatchObject({ room: true, placed: { at: [-50, 40] } });
    expect(placeMade(cuboid(192, 20), project())).toMatchObject({ room: true, placed: { at: [4, 40] } });
  });

  it("is found among hundreds of shapes", () => {
    const regions = Array.from({ length: 600 }, (_, i) => drawn(i, square((i % 30) * 30, Math.floor(i / 30) * 30, 20)));
    const { placed, room } = placeMade(cuboid(10, 10), project({ width: 1000, height: 700, regions }));
    expect(room).toBe(true);
    const [x0, y0, x1, y1] = modelBox(placed);
    for (const { outer } of regions) {
      const [a, b] = outer[0];
      expect(x1 <= a - 6 + 1e-6 || x0 >= a + 26 - 1e-6 || y1 <= b - 6 + 1e-6 || y0 >= b + 26 - 1e-6).toBe(true);
    }
  });

  it("is from the part where there is no drawing", () => {
    expect(placeMade(cuboid(40, 20), { ...project(), design: null }).placed.at).toEqual([5, 5]);
  });

  it("has a cylinder lying along the bar on the 4th axis, and a cuboid standing as typed", () => {
    const bar = project({ height: 30 }, { held: "axis" });
    const lying = placeMade({ kind: "cylinder", diameter: 20, tall: 90 }, bar).placed;
    expect([lying.up, lying.size]).toEqual(["+x", [90, 20, 20]]);
    expect(placeMade(cuboid(40, 20), bar).placed.up).toBe("+z");
    expect(placeMade({ kind: "cylinder", diameter: 20, tall: 90 }, project()).placed).toMatchObject({ up: "+z", size: [20, 20, 90] });
  });

  it("is named by the next free number of its kind", () => {
    const names = [{ name: "Cuboid 1" }, { name: "Cuboid 3" }, { name: "Cylinder 2" }, { name: "plate.step" }];
    expect(madeName("cuboid", names)).toBe("Cuboid 2");
    expect(madeName("cylinder", names)).toBe("Cylinder 1");
  });
});
