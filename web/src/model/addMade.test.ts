// Where a cuboid or a cylinder added goes, what it is called, and how it stands.

import { describe, expect, it } from "vitest";
import type { Design, PlacedModel, Project } from "../core/types";
import { modelBox } from "../state/arrange";
import { newProject } from "../state/model";
import { madeAs, madeName, placeMade } from "./addMade";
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

  it("has a lying cylinder's middle on the bar's axis, beside what is there, however thin the bar, and elsewhere across it only where asked", () => {
    const rod = (diameter: number): MadeShape => ({ kind: "cylinder", diameter, tall: 20 });
    const bar = project({ width: 100, height: 30 }, { held: "axis", thickness: 30 });
    expect(placeMade(rod(20), bar).placed).toMatchObject({ at: [40, 5], lift: 5 });
    const regions = [{ id: 0, outer: [[5, 0], [30, 0], [30, 30], [5, 30]] as [number, number][], holes: [] }];
    // 28 of 30: less than the margin is left on either side.
    const beside = placeMade(rod(28), project({ width: 100, height: 30, regions }, { held: "axis", thickness: 30 }));
    expect(beside).toMatchObject({ room: true, placed: { at: [36, 1], lift: 1 } });
    const thick = placeMade(rod(40), bar).placed;
    expect([thick.at[1], thick.lift ?? 0]).toEqual([-5, 0]);
    expect(placeMade(rod(20), project({ width: 100, height: 30 }, { thickness: 30 })).placed.lift).toBeUndefined();
    const asked = madeAs(rod(20), bar, { y: 2 }).as.place({ fingerprint: "f", name: "", size: [20, 20, 20] }, bar as Project);
    // Beside the axis it is on the bottom, not at the axis' height with nothing under it; asked for on the axis it is on it.
    expect(asked.placed.at).toEqual([40, 2]);
    expect(asked.placed.lift).toBeUndefined();
    const there = madeAs(rod(20), bar, { y: 5 }).as.place({ fingerprint: "f", name: "", size: [20, 20, 20] }, bar as Project);
    expect(there.placed).toMatchObject({ at: [40, 5], lift: 5 });
  });

  it("has no room only where it lies over another, wherever it was asked to be", () => {
    // No place 5 mm inside and 6 mm clear, yet 3 mm beside the drawn one in the middle.
    const strip = project({ width: 50, height: 100, regions: [drawn(0, [[0, 0], [4, 0], [4, 100], [0, 100]])] });
    expect(placeMade(cuboid(36, 20), strip)).toMatchObject({ room: true, placed: { at: [7, 40] } });
    const full = project({ models: [part(1, [5, 5], [190, 90, 10])] });
    expect(placeMade(cuboid(40, 20), full).room).toBe(false);
    for (const [at, over] of [[{ y: 30 }, true], [{ x: 30 }, true], [{ x: 30, y: 30 }, true], [{ x: 300 }, false]] as const) {
      const { as } = madeAs(cuboid(40, 20), full, at);
      const { placed } = as.place({ fingerprint: "f", name: "", size: [40, 20, 10] }, full);
      expect(as.said(placed).endsWith("It lies over what is there."), JSON.stringify(at)).toBe(over);
    }
  });

  it("is named by the next free number of its kind", () => {
    const names = [{ name: "Cuboid 1" }, { name: "Cuboid 3" }, { name: "Cylinder 2" }, { name: "plate.step" }];
    expect(madeName("cuboid", names)).toBe("Cuboid 2");
    expect(madeName("cylinder", names)).toBe("Cylinder 1");
  });
});
