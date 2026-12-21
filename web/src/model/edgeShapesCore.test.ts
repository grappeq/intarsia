// A part's shapes of an edge against the core's own find, where the page's copy of the core is built (`npm run wasm`): the page's
// arithmetic for a stock made larger, a part moved or lifted, which edges a list brings up, and which parts cannot be seen from an
// edge, each held to what the core gives for the four edges.

import { describe, expect, it } from "vitest";
import type { Face, FoundShape, PlacedModel, Project, Ring, Step, StepSide, TurnStep, Unreached } from "../core/types";
import { blockPart, type Pockets } from "./edgeMesh";
import { edgeUnseen, EDGES, pageShift } from "./edgePage";
import { carrying, shapesOfFace } from "./features";
import { facesBroughtUp } from "./facesUp";
import { drawnOnEdgeWords, stepWaiting } from "./undersideWaits";
import { createUndersideKeeper } from "./undersides";
import { stockOf, withStockCarried } from "./undersideThickness";
import { newStep } from "../state/model";
import { faceOfShape, isEdgeShape } from "./shapeFaces";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("a part's shapes of an edge against the core's own", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A block 20 wide, 14 deep and 18 high with a hole 5 across in its front face and a pocket 5 by 5 in each of its other side faces,
  // each of another depth.
  const pockets: Pockets = { front: [14, 12, 2.5, 5], back: [8, 3, 13, 8, 5], right: [6, 10, 11, 15, 5], left: [2, 3, 7, 8, 4] };
  const { mesh, faces } = blockPart(20, 14, 18, pockets);
  const facesJson = JSON.stringify(faces);
  const placed = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [10, 10], size: [20, 14, 18], ...extra });
  const STOCK = [70, 50, 20] as const;
  const turn = (id: string, fields: Pick<TurnStep, "about" | "angle" | "moves">): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...fields } });
  const project = (model: PlacedModel, size: readonly [number, number, number] = STOCK, steps: Step[] = []): Project => ({
    ...read,
    base: { ...read.base, thickness: size[2] },
    steps,
    design: { ...read.design!, width: size[0], height: size[1], scale: 1, mirror: false, regions: [], layers: undefined, models: [model] },
  });
  const found = (model: PlacedModel, face: Face, size: readonly [number, number, number] = STOCK): FoundShape[] => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(model), facesJson, JSON.stringify(project(model, size)), face)).shapes;
  const sides = (steps: Step[]): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify(project(placed(), STOCK, steps))));

  /** A ring as a set of points, whatever its first point and its way round: sorted, to a thousandth. */
  const points = (ring: Ring) => ring.map(([x, y]) => [Math.round(x * 1000) / 1000 + 0, Math.round(y * 1000) / 1000 + 0]).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const near = (a: unknown, b: unknown): void => {
    if (typeof a === "number" && typeof b === "number") return void expect(Math.abs(a - b)).toBeLessThan(1e-6);
    if (Array.isArray(a) && Array.isArray(b)) {
      expect(a.length).toBe(b.length);
      return a.forEach((one, i) => near(one, b[i]));
    }
    expect(a).toEqual(b);
  };
  /** Two answers are the same shapes: the same keys, each with the same outline, levels and heights. */
  const alike = (carried: FoundShape[], now: FoundShape[], what: string): void => {
    expect(now.map((s) => s.feature.key).sort(), `${what}: keys`).toEqual(carried.map((s) => s.feature.key).sort());
    for (const shape of now) {
      const one = carried.find((s) => s.feature.key === shape.feature.key)!;
      near([points(one.outer), one.holes.map(points)], [points(shape.outer), shape.holes.map(points)]);
      near([one.feature.floor, one.feature.top ?? null, one.feature.hole?.tip ?? null], [shape.feature.floor, shape.feature.top ?? null, shape.feature.hole?.tip ?? null]);
      near((one.feature.areas ?? []).map((a) => [a.key, a.floor, a.top ?? null, points(a.outer)]), (shape.feature.areas ?? []).map((a) => [a.key, a.floor, a.top ?? null, points(a.outer)]));
    }
  };

  it("are found on each edge's own page, their keys saying the edge", () => {
    for (const face of EDGES) {
      const shapes = found(placed(), face);
      expect(shapes.length, face).toBeGreaterThan(0);
      expect(shapes.every((s) => faceOfShape(s.feature) === face && isEdgeShape(s.feature)), face).toBe(true);
      expect(shapes.every((s) => s.feature.key.startsWith(`${face}:`)), face).toBe(true);
    }
  });

  it("move with the stock: the page's shift for a stock made larger is the core's, on each edge", () => {
    const larger: (readonly [number, number, number])[] = [[90, 50, 20], [70, 64, 20], [70, 50, 26], [85, 61, 33], [70, 50, 19.6], [60, 41, 20]];
    for (const lift of [0, 1.5]) {
      const model = placed({ lift });
      for (const face of EDGES) {
        const was = found(model, face);
        let moved = false;
        for (const to of larger) {
          const by = pageShift(face, STOCK, to);
          moved ||= by.some((n) => n !== 0);
          const carried = withStockCarried(shapeProject(model, was), shapeProject(model, was, to)).design!.regions.map((r): FoundShape => ({ outer: r.outer, holes: r.holes, feature: r.feature! }));
          alike(carried, found(model, face, to), `${face} lift ${lift} to ${to}`);
        }
        // Not a test that moves nothing: some stock moves the shapes of every edge.
        expect(moved, face).toBe(true);
      }
    }
  });

  /** A project holding `shapes` as regions of the part's layer, as the keeper writes them, for a stock of `size`. */
  function shapeProject(model: PlacedModel, shapes: FoundShape[], size: readonly [number, number, number] = STOCK): Project {
    const p = project(model, size);
    return { ...p, design: { ...p.design!, regions: shapes.map((s, i) => ({ id: i, outer: s.outer, holes: s.holes, feature: { ...s.feature, model: model.id } })) } };
  }

  it("move with the part: a move and a lift carry an edge's shapes as the core finds them", () => {
    const before = placed();
    const cases: [string, PlacedModel][] = [
      ["lifted 1.5", placed({ lift: 1.5 })],
      ["lifted 2", placed({ lift: 2 })],
      ["moved", placed({ at: [13, 7] })],
      ["moved and lifted", placed({ at: [4, 9], lift: 1 })],
      ["moved a long way", placed({ at: [38.5, 30.25], lift: 0.5 })],
    ];
    for (const face of EDGES) {
      const was = found(before, face);
      for (const [what, after] of cases) {
        const carry = carrying(before, after)!;
        alike(was.map((s) => carry(s)), found(after, face), `${face} ${what}`);
      }
      // Not a test that moves nothing: the heights or the place of the shapes differ.
      expect(JSON.stringify(found(placed({ lift: 2 }), face)), face).not.toBe(JSON.stringify(was));
    }
  });

  it("are not carried by a part turned in its place: they are marked lost, to be found again", () => {
    const before = placed();
    const turned = placed({ turn: 90, at: [12, 8] });
    for (const face of EDGES) {
      const carry = carrying(before, turned)!;
      const lost = found(before, face).map((s) => carry(s));
      expect(lost.every((s) => s.feature.lost === true), face).toBe(true);
      // The core's shapes of the turned part are other shapes: it shows the edge another face of the part.
      expect(found(turned, face).map((s) => s.feature.key).sort(), face).not.toEqual(found(before, face).map((s) => s.feature.key).sort());
    }
  });

  it("are right on the underside too, in a list that also stands the material on an edge", () => {
    // The underside's heights hang on the thickness alone, whatever else the list does: the page's carrying for the thickness is the core's.
    const model = placed({ lift: 1 });
    const bottom = found(model, "bottom");
    expect(bottom.length).toBeGreaterThan(0);
    const steps = [turn("a", { about: "x", angle: 270 }), turn("b", { about: "x", angle: 270 })];
    for (const to of [[70, 50, 26], [90, 64, 26], [70, 50, 19]] as const) {
      const at = { ...shapeProject(model, bottom), steps };
      const next = { ...shapeProject(model, bottom, to), steps };
      const carried = withStockCarried(at, next).design!.regions.map((r): FoundShape => ({ outer: r.outer, holes: r.holes, feature: r.feature! }));
      alike(carried, found(model, "bottom", to), `underside, to ${to}`);
    }
  });

  it("are brought up by the faces a list's turns bring up: the page's own reading is the core's `from`", () => {
    const t = (id: string, about: "x" | "y" | "z", angle: 90 | 180 | 270) => turn(id, { about, angle });
    const cases: Step[][] = [
      [],
      [t("a", "x", 270)],
      [t("a", "x", 90)],
      [t("a", "y", 90)],
      [t("a", "y", 270)],
      [t("a", "y", 180)],
      [t("a", "x", 90), t("b", "x", 90)],
      [t("a", "x", 270), t("b", "x", 90)],
      [t("a", "z", 90)],
      [t("a", "x", 90), t("b", "z", 90), t("c", "y", 90)],
      [turn("m", { moves: [{ about: "x", angle: 90 }, { about: "y", angle: 90 }] })],
      [{ ...t("a", "x", 90), suppressed: true }, t("b", "y", 270)],
    ];
    for (const steps of cases) {
      const said: Unreached | null = JSON.parse(wasm.modelUnreached(mesh, facesJson, JSON.stringify(project(placed(), STOCK, steps)), 1));
      const mine = facesBroughtUp(steps);
      const name = JSON.stringify(steps.map((s) => s.task));
      if (said === null) expect(mine, name).toEqual([]);
      else expect([...said.from].filter((f) => f !== "top").sort(), name).toEqual([...mine].sort());
    }
  });

  it("are asked of a part only where it can be seen from the edge: the page's reading is the core's", () => {
    const cases: [string, Partial<PlacedModel>][] = [
      ["in the middle", {}],
      ["at the front edge", { at: [10, 0] }],
      ["past the front edge", { at: [10, -0.5] }],
      ["at the back edge", { at: [10, 36] }],
      ["past the back edge", { at: [10, 36.5] }],
      ["at the left edge", { at: [0, 10] }],
      ["past the right edge", { at: [50.5, 10] }],
      ["at the right edge", { at: [50, 10] }],
      ["turned 90", { turn: 90, at: [15, 5] }],
      ["turned 30", { turn: 30, at: [15, 15] }],
      ["lifted to the top", { lift: 2 }],
      ["lifted past the top", { lift: 2.5 }],
    ];
    for (const face of EDGES) {
      for (const [what, extra] of cases) {
        const model = placed(extra);
        let works = true;
        try {
          wasm.modelFeaturesOfFace(mesh, JSON.stringify(model), facesJson, JSON.stringify(project(model)), face);
        } catch {
          works = false;
        }
        expect(edgeUnseen(model, face, STOCK) === null, `${face} ${what}`).toBe(works);
      }
    }
  });

  it("are written by the keeper from the core's own answer for the hole into the front edge, with the material stood on its back edge", async () => {
    const model = placed();
    const steps = [turn("t", { about: "x", angle: 270 })];
    const p: Project = { ...project(model, STOCK, steps), design: { ...project(model).design!, layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "block", locked: true, model: 1 }], regions: [] } };
    expect(facesBroughtUp(steps)).toEqual(["front"]);
    const keeper = createUndersideKeeper(async (m, now, face) => JSON.parse(wasm.modelFeaturesOfFace(mesh, JSON.stringify(m), facesJson, JSON.stringify(now), face)).shapes);
    let current = p;
    await Promise.all(keeper(p, (update) => void (current = update(current))));
    const written = shapesOfFace(current.design!, 1, "front");
    expect(written.length).toBeGreaterThan(0);
    expect(shapesOfFace(current.design!, 1, "bottom")).toEqual([]);
    alike(written.map((r) => ({ outer: r.outer, holes: r.holes, feature: r.feature! })), found(model, "front"), "written");
    // The hole into the front face is a shape of the front edge, a round hole 5 across, its top the face now up and its floor 5 below it:
    // the stock is 50 deep and the block's front at 10.
    const pocket = written.find((r) => r.feature!.hole?.diameter === 5)!;
    expect(pocket.feature!.key.startsWith("front:")).toBe(true);
    near([pocket.feature!.top, pocket.feature!.floor], [STOCK[1] - 10, STOCK[1] - 10 - 5]);
    // Nothing more is asked once they are written, and a stock made deeper carries them to where the core gives them.
    expect(keeper(current, () => undefined)).toEqual([]);
    const deeper: Project = { ...current, design: { ...current.design!, height: 64 } };
    current = withStockCarried(current, deeper);
    alike(shapesOfFace(current.design!, 1, "front").map((r) => ({ outer: r.outer, holes: r.holes, feature: r.feature! })), found(model, "front", [70, 64, 20]), "deeper");
    expect(stockOf(current)).toEqual([70, 64, 20]);
    expect(keeper(current, () => undefined)).toEqual([]);

    // A drilling on that shape waits where the front edge is not up, and is free to build after the turn.
    const drilling: Step = { id: "d", name: "Drill", material: "hardwood", regionIds: [pocket!.id], task: { type: "drill" } as Step["task"] };
    const [front] = [{ ...drilling }];
    const before = [front, steps[0]];
    const after = [steps[0], front];
    expect(stepWaiting(front, current.design, sides(before), before)?.line).toBe("Shapes are on side 2");
    expect(stepWaiting(front, current.design, sides(after), after)).toBeNull();
    // With no turn that brings the front edge up, it says which edge, and that no turn brings it up.
    expect(stepWaiting(front, current.design, [], [front])?.line).toBe("Shapes are on the front edge");
  });
  it("refuse a step on drawn shapes with an edge up in the core's words, and none with the face first up", () => {
    // The fixture's drawn shapes; a pocket on shape 0, after a turn that brings each edge up, and before it.
    const pocket: Step = { ...newStep("pocket", [0], [], read.setup), id: "p" };
    for (const [face, fields] of [["front", { about: "x", angle: 270 }], ["back", { about: "x", angle: 90 }], ["left", { about: "y", angle: 90 }], ["right", { about: "y", angle: 270 }]] as const) {
      const steps = [turn("t", fields), pocket];
      const refused = JSON.parse(wasm.stepCuts(JSON.stringify({ ...read, steps }), "p")!) as { refused?: string[] };
      const mine = stepWaiting(pocket, read.design, sides(steps), steps);
      expect(refused.refused, face).toContain(drawnOnEdgeWords(face));
      expect(mine?.detail, face).toBe(drawnOnEdgeWords(face));
    }
    // With the face first up or the one underneath up, nothing is said of it.
    for (const steps of [[pocket], [turn("t", { about: "y", angle: 180 }), pocket]]) {
      expect(stepWaiting(pocket, read.design, sides(steps), steps)).toBeNull();
      expect(JSON.parse(wasm.stepCuts(JSON.stringify({ ...read, steps }), "p")!).refused ?? []).toEqual([]);
    }
  });
});
