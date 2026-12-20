// A part's underside shapes against the core's own build, where the page's copy of the core is built (`npm run wasm`): how they move
// with the part, and what they hang on. These hold the page's arithmetic for a part moved, turned or lifted to what the core gives.

import { describe, expect, it } from "vitest";
import type { FoundShape, PlacedModel, Project, Ring, Unreached } from "../core/types";
import { carrying } from "./features";
import { plateMesh, PLATE_SIZE } from "./plateMesh";
import { isUnderside } from "./shapeFaces";
import { allShapesOf, undersideOf } from "./features";
import { createUndersideKeeper, projectForFaces } from "./undersides";
import { featureRaised, withThicknessCarried } from "./undersideThickness";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v23-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("underside shapes against the core's own build", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  const mesh = plateMesh([10, 8, 30, 22], [4, 4, 14, 26]);
  const placed = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "0".repeat(64), name: "plate", up: "+z", at: [10, 10], size: PLATE_SIZE, ...extra });
  /** The fixture's project (a turn over about Y among its steps), the plate placed, the material 70 by 50 and `thickness` thick. */
  const project = (model: PlacedModel, thickness = 12, turned = true): Project => {
    const read = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
    return { ...read, base: { ...read.base, thickness }, steps: turned ? read.steps : [], design: { ...read.design, width: 70, height: 50, scale: 1, mirror: false, regions: [], layers: undefined, models: [model] } };
  };
  const found = (model: PlacedModel, face: "top" | "bottom", thickness = 12): FoundShape[] => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(model), null, JSON.stringify(project(model, thickness)), face)).shapes;

  /** A ring as a set of points, whatever its first point and its way round: sorted, to a thousandth. */
  const points = (ring: Ring) => ring.map(([x, y]) => [Math.round(x * 1000) / 1000 + 0, Math.round(y * 1000) / 1000 + 0]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const heights = (shapes: FoundShape[]) =>
    shapes.map((s) => ({ key: s.feature.key, top: s.feature.top, floor: s.feature.floor, areas: (s.feature.areas ?? []).map((a) => [a.key, a.top, a.floor]) }));
  const near = (a: unknown, b: unknown): void => {
    if (typeof a === "number" && typeof b === "number") return void expect(Math.abs(a - b)).toBeLessThan(1e-6);
    if (Array.isArray(a) && Array.isArray(b)) {
      expect(a.length).toBe(b.length);
      return a.forEach((one, i) => near(one, b[i]));
    }
    if (a && b && typeof a === "object" && typeof b === "object") {
      const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
      return keys.forEach((key) => near((a as Record<string, unknown>)[key], (b as Record<string, unknown>)[key]));
    }
    expect(a).toEqual(b);
  };

  it("are found beside the shapes of the face first up, their keys saying the face", () => {
    const top = found(placed(), "top");
    const bottom = found(placed(), "bottom");
    expect(top.length).toBeGreaterThan(0);
    expect(top.some((s) => isUnderside(s.feature))).toBe(false);
    expect(bottom.length).toBeGreaterThan(0);
    expect(bottom.every((s) => isUnderside(s.feature))).toBe(true);
    // The recess under the plate is a level of the underside's outline, 4 deep: from the face now up at 12 mm down to 8.
    const outline = bottom.find((s) => s.feature.kind === "outline")!;
    expect((outline.feature.areas ?? []).some((a) => Math.abs(a.floor - 8) < 1e-6 && a.key?.startsWith("bottom:"))).toBe(true);
  });

  it("move with the part as the page carries them: a lift lowers the heights by as much, a move and a turn in the plane carry the outlines", () => {
    const before = placed();
    // The test is no vacuous one: a lift moves the heights the core gives, down for the underside and up for the top.
    expect(found(placed({ lift: 1.5 }), "bottom")[0].feature.floor).toBeCloseTo(found(before, "bottom")[0].feature.floor - 1.5, 6);
    expect(found(placed({ lift: 1.5 }), "top")[0].feature.floor).toBeCloseTo(found(before, "top")[0].feature.floor + 1.5, 6);
    const cases: [string, PlacedModel][] = [
      ["lifted 1.5", placed({ lift: 1.5 })],
      ["lifted 2", placed({ lift: 2 })],
      ["moved", placed({ at: [13, 7] })],
      ["turned 90", placed({ turn: 90, at: [20, 5] })],
      ["turned 30 about its middle", placed({ turn: 30, at: [17.2, 6.1] })],
      ["moved and lifted", placed({ at: [4, 9], lift: 1 })],
    ];
    for (const face of ["top", "bottom"] as const) {
      const was = found(before, face);
      for (const [what, after] of cases) {
        const carry = carrying(before, after);
        const carried = carry ? was.map((shape) => carry(shape)) : was;
        const now = found(after, face);
        expect(now.map((s) => s.feature.key), `${face} ${what}: keys`).toEqual(carried.map((s) => s.feature.key));
        near(heights(carried), heights(now));
        // The same rings, as sets of points: where the part is turned about the middle of its box, the core's and the page's agree.
        // A turn of 30 is not exact to the last digit of a float: a thousandth of a millimetre.
        for (const [i, shape] of now.entries()) {
          const [a, b] = [points(carried[i].outer), points(shape.outer)];
          expect(a.length, `${face} ${what}`).toBe(b.length);
          a.forEach((p, k) => near(p, b[k]));
        }
      }
    }
  });

  it("hang on the stock's thickness: as much higher as it is thicker", () => {
    const [thin, thick] = [found(placed(), "bottom", 12), found(placed(), "bottom", 15)];
    const raised = (shapes: FoundShape[], by: number) => shapes.map((s) => ({ ...s, feature: { ...s.feature, floor: s.feature.floor + by, top: s.feature.top === undefined ? undefined : s.feature.top + by, areas: s.feature.areas?.map((a) => ({ ...a, floor: a.floor + by, top: a.top === undefined ? undefined : a.top + by })) } }));
    near(heights(raised(thin, 3)), heights(thick));
    // The face first up does not.
    near(heights(found(placed(), "top", 12)), heights(found(placed(), "top", 15)));
  });

  it("hang on the stock's thickness by arithmetic for a part lifted and for a stock thicker than the part: the page's raising is the core's", () => {
    // The plate is 10 thick: stocks of 11.5 mm and more hold it lifted by 1.5. The page raises what it kept at the old thickness by
    // the change, and the core, asked at the new thickness, gives the same heights.
    for (const lift of [0, 1, 1.5]) {
      for (const [from, to] of [[12, 15], [12, 25], [15, 12], [25, 12], [12, 12.5], [20, 11.5]] as const) {
        const model = placed({ lift });
        const kept = found(model, "bottom", from).map((s) => ({ ...s, feature: featureRaised(s.feature, to - from) }));
        const now = found(model, "bottom", to);
        expect(now.length, `lift ${lift} ${from} to ${to}`).toBeGreaterThan(0);
        near(heights(kept), heights(now));
        // The face first up hangs on the bottom, not on the thickness: nothing of it is raised.
        near(heights(found(model, "top", from)), heights(found(model, "top", to)));
      }
    }
  });

  it("say what no side reaches only for a list with a turn that counts", () => {
    const said = (turned: boolean): Unreached | null => JSON.parse(wasm.modelUnreached(mesh, null, JSON.stringify(project(placed(), 12, turned)), 1));
    expect(said(false)).toBeNull();
    const turned = said(true)!;
    expect(turned.from).toEqual(["top", "bottom"]);
    expect(turned.faces).toEqual([]);
    expect(turned.area).toBe(0);
  });

  it("are written by the keeper from the core's own answer, for a project whose list has a turn, and carried to another thickness by the store", async () => {
    const model = placed();
    const read = project(model);
    const p: Project = { ...read, design: { ...read.design!, layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "plate", locked: true, model: 1 }], regions: [] } };
    const keeper = createUndersideKeeper(async (m, now) => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(m), null, JSON.stringify(projectForFaces(now)), "bottom")).shapes);
    let current = p;
    await Promise.all(keeper(p, (update) => void (current = update(current))));
    const written = undersideOf(current.design!, 1);
    expect(written.map((r) => r.feature!.key)).toEqual(found(model, "bottom").map((s) => s.feature.key));
    near(written.map((r) => r.feature!.floor), found(model, "bottom").map((s) => s.feature.floor));
    // The stock grows 3 mm thicker: the change carries the heights 3 mm higher, as the core gives them, and the keeper asks nothing.
    const thicker: Project = withThicknessCarried(current, { ...current, base: { ...current.base, thickness: 15 } });
    current = thicker;
    expect(keeper(thicker, () => undefined)).toEqual([]);
    near(undersideOf(current.design!, 1).map((r) => r.feature!.floor), found(model, "bottom", 15).map((s) => s.feature.floor));
    expect(allShapesOf(current.design!, 1)).toHaveLength(written.length);
  });
});
