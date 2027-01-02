// A cuboid and a cylinder added and resized by the app's own reader and the core: the part has the size typed, and the steps keep
// its shapes and give their files, however much it changed and however it lies. Where the page's copy of the core is built
// (`npm run wasm`).

import { OcctKernel } from "occt-wasm";
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Record<string, (json: string) => string>;
      if (method === "modelChecks") return [];
      if (method === "projectToFile") return wasm.projectToFile(JSON.stringify(args[0]));
      if (["stepSides", "materialHeld"].includes(method)) return JSON.parse(wasm[method](JSON.stringify(args[0])));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import type { DesignRegion, Face, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { modelBox } from "../state/arrange";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { addMade } from "./addMade";
import { bodyRange, rangeOf } from "./bodies";
import { withAngleWritten, withAnglesFound, anglesAsked } from "./angleShapes";
import type { Bringing } from "./bring";
import { facesAsked } from "./facesUp";
import { withFeatures } from "./features";
import { withMade } from "./madeRead";
import type { MadeShape, MadeSize } from "./madeShape";
import { stepOfMade } from "./madeStep";
import type { Found } from "./notes";
import { createParts } from "./parts";
import { ANGLE } from "./reader";
import { readStep } from "./readStep";
import type { Replacing } from "./replace";
import { angleOfKey, faceOfKey } from "./shapeFaces";
import { resizeMade, type Fractions } from "./resizeMade";
import { TOOLS } from "./scaledKit";
import { readScaled, type PartOf } from "./scaledPart";
import { withFacesFound } from "./undersides";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

// Long enough to cut through the thick stock the largest part lies in, in few passes and so quickly.
const LONG = TOOLS.map((tool) => ({ ...tool, fluteLength: 200, cutting: tool.cutting.map((row) => ({ ...row, stepover: tool.diameter / 2, stepdown: 60 })) }));

const CUBOID: MadeShape = { kind: "cuboid", width: 80, height: 60, tall: 20 };
const CYLINDER: MadeShape = { kind: "cylinder", diameter: 30, tall: 20 };
const MIDDLE: Fractions = [0.5, 0.5, 0.5];

describe.skipIf(!existsSync(wasmFile))("a made shape in a project", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const k = await OcctKernel.init();
  const files = new Map<string, Uint8Array>();
  const read = withMade(
    readScaled(async (bytes, deflection) => {
      const part = readStep(k, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer, { deflection, angle: ANGLE });
      k.releaseAll();
      return part;
    }),
  );
  const parts = createParts(read, async (fingerprint) => files.get(fingerprint));
  const triangles = async (model: PlacedModel) => {
    const part = await parts(model);
    return rangeOf(part.triangles, bodyRange(part, model.body));
  };
  const find = async (model: PlacedModel): Promise<Found> => {
    const part = await parts(model);
    return JSON.parse(wasm.modelFeaturesOfFace(part.triangles, JSON.stringify(model), JSON.stringify(part.faces ?? null), JSON.stringify(newProject("x")), "top"));
  };
  const fingerprintOf = async (bytes: Uint8Array) => wasm.modelFingerprint(bytes);
  const ofFace = async (model: PlacedModel, project: Project, face: Face): Promise<Found> => {
    const part = await parts(model);
    return JSON.parse(wasm.modelFeaturesOfFace(part.triangles, JSON.stringify(model), JSON.stringify(part.faces ?? null), JSON.stringify(project), face));
  };
  const ofAngle = async (model: PlacedModel, project: Project, angle: number): Promise<Found> => {
    const part = await parts(model);
    return JSON.parse(wasm.modelFeaturesOfAngle(part.triangles, JSON.stringify(model), JSON.stringify(part.faces ?? null), JSON.stringify(project), angle));
  };
  /** The shapes the page finds of a new file (live.ts): of the top, and of each face and angle the project asks for. */
  const findAll = async (model: PlacedModel, project: Project): Promise<Found> => {
    const faces = await withFacesFound(await find(model), facesAsked(project).map((face) => [face, () => ofFace(model, project, face)] as const), project.base.held === "axis");
    return withAnglesFound(faces, anglesAsked(project).map((angle) => [angle, () => ofAngle(model, project, angle)] as const));
  };

  function app(first: Partial<Project> = {}) {
    let state: AppState = { ...initial, ready: true, tools: LONG, machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP, project: { ...newProject("Made"), base: { thickness: 150, material: "hardwood" }, design: { sourceName: "", width: 260, height: 260, scale: 1, mirror: false, regions: [] }, ...first } as Project };
    const send = (action: Action) => void (state = reducer(state, action));
    const host: Host = { state: () => state, preview: (action) => reducer(state, action), apply: async (action) => (send(action), state) };
    const change = async (update: (p: Project) => Project) => (send({ type: "editDrawing", update }), state.project);
    const keep = async ({ fingerprint, bytes }: { fingerprint: string; bytes: Uint8Array }) => void files.set(fingerprint, bytes);
    const bringing: Bringing = {
      fingerprintOf,
      read: (of: PartOf, bytes) => (files.set(of.fingerprint, bytes), parts(of)),
      has: async (fingerprint) => files.has(fingerprint),
      keep,
      project: () => state.project,
      change,
      checks: async () => [],
      features: async (_part, placed) => (await find(placed)).shapes,
    };
    const replacing: Replacing = {
      fingerprintOf,
      read: (of, bytes) => (files.set(of.fingerprint, bytes), parts(of)),
      keep,
      lookAgain: () => {},
      partOf: (of) => parts(of),
      refit: async (placed, before, after, body) => JSON.parse(wasm.modelRefitted(JSON.stringify(placed), rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, body)))),
      features: async (_part, placed) => findAll(placed, state.project),
      match: async (old, found) => JSON.parse(wasm.matchFeatures(JSON.stringify(old), JSON.stringify(found))),
      carryLevels: async (picked, old, found) => JSON.parse(wasm.carriedLevels(JSON.stringify(picked), JSON.stringify(old), JSON.stringify(found))),
      project: () => state.project,
      change,
    };
    const model = () => state.project.design!.models![0];
    const regions = () => state.project.design!.regions;
    const add = async (type: string, shape: number, task: object) => void (await runCommand("step_add", { type, shapeIds: [shape], task }, host));
    /** The files of the steps, or why there is none. */
    const built = async () => {
      const project = state.project;
      const text = JSON.stringify(project);
      for (const id of JSON.parse(wasm.buildPartsLacking(text)) as number[]) wasm.buildPartKeep(await triangles(model()), JSON.stringify(project.design!.models!.find((m) => m.id === id)));
      return project.steps.map((step) => {
        try {
          return String(JSON.parse(wasm.exportSteps(text, JSON.stringify([step.id]))).gcode).length > 100;
        } catch (error) {
          return `${step.task.type}: ${(error as Error).message ?? error}`;
        }
      });
    };
    return { state: () => state, send, host, bringing, replacing, model, regions, add, built };
  }

  /** The part added, made to stand as `stance` says, with a pocket and a contour on its outline and a chamfer on its top rim where it has one. */
  async function opened(shape: MadeShape, stance: Partial<PlacedModel>, files = true) {
    const a = app();
    const got = await addMade(shape, a.bringing);
    expect(got.how).toBe("placed");
    if (Object.keys(stance).length > 0) {
      const first = { ...a.model(), ...stance, at: [70, 70] as [number, number] };
      const placed: PlacedModel = JSON.parse(wasm.modelRefitted(JSON.stringify(first), await triangles(first), await triangles(first)));
      const design = { ...a.state().project.design!, models: [placed], regions: [], layers: undefined };
      const shapes = (await find(placed)).shapes;
      a.send({ type: "editDrawing", update: (p) => ({ ...p, design: withFeatures(design, placed.id, shapes, []) }) });
    }
    const outline = a.regions().find((r) => r.feature!.kind === "outline")!.id;
    // A cylinder lying down has no flat floor over the bottom to pocket: its outline is a contour's alone.
    if (!(shape.kind === "cylinder" && stance.up === "+x")) await a.add("pocket", outline, { clearingToolIds: ["l"] });
    await a.add("contour", outline, { toolId: "l" });
    const rim = a.regions().find((r) => r.feature!.kind === "edge");
    if (rim) await a.add("chamfer", rim.id, { toolId: "v", width: 0.5 });
    if (files) expect(await a.built()).toEqual(a.state().project.steps.map(() => true));
    return a;
  }

  /** How wide and deep the part's outline is, mm, along the part's own axes. */
  const outlineSize = (a: Awaited<ReturnType<typeof opened>>) => {
    const turn = (-(a.model().turn ?? 0) * Math.PI) / 180;
    const ring: Ring = a.regions().find((r) => r.feature!.kind === "outline" && !r.feature!.lost)!.outer.map(([x, y]) => [x * Math.cos(turn) - y * Math.sin(turn), x * Math.sin(turn) + y * Math.cos(turn)]);
    return [0, 1].map((i) => Math.max(...ring.map((p) => p[i])) - Math.min(...ring.map((p) => p[i])));
  };

  const CHANGES: Record<MadeShape["kind"], [string, Partial<Record<MadeSize, number>>][]> = {
    cuboid: [
      ["wider", { width: 95 }],
      ["narrower", { width: 55 }],
      ["much smaller", { width: 20, height: 20 }],
      ["much larger", { width: 140, height: 105 }],
      ["taller", { tall: 45 }],
      ["lower", { tall: 5 }],
      ["several at once", { width: 25, height: 140, tall: 35 }],
    ],
    cylinder: [
      ["wider", { diameter: 38 }],
      ["narrower", { diameter: 22 }],
      ["much smaller", { diameter: 9 }],
      ["much larger", { diameter: 110 }],
      ["taller", { tall: 45 }],
      ["lower", { tall: 5 }],
      ["several at once", { diameter: 17, tall: 40 }],
    ],
  };
  const STANCES: [string, Partial<PlacedModel>][] = [
    ["as added", {}],
    ["scaled before", { scale: 1.5 }],
    ["turned by 30 degrees", { turn: 30 }],
    ["on another side", { up: "+x" }],
    ["lifted", { lift: 9 }],
  ];

  describe.each([CUBOID, CYLINDER])("of kind $kind", (shape) => {
    describe.each(STANCES)("%s", (_name, stance) => {
      it.each(CHANGES[shape.kind])("keeps the steps' shapes made %s, and back", async (change, sizes) => {
        // The files are made for the change of every size alone: they take the most of the time.
        const files = change === "several at once";
        const a = await opened(shape, stance, files);
        const ids = a.state().project.steps.map((s) => s.regionIds);
        const s = stance.scale ?? 1;
        const first: Partial<Record<MadeSize, number>> = Object.fromEntries(Object.entries(shape).filter(([key]) => key !== "kind").map(([key, v]) => [key, (v as number) * s]));
        for (const typed of [sizes, first]) {
          // A lifted part is held by its bottom, which a size cannot take down to the stock's.
          const got = await resizeMade(a.replacing, 1, typed, stance.lift ? [0.5, 0.5, 0] : MIDDLE);
          if (got.how !== "replaced") throw new Error(got.text);
          expect([got.what.lost, got.what.gone, got.what.added]).toEqual([[], [], []]);
          expect(a.state().project.steps.map((step) => step.regionIds)).toEqual(ids);
          expect(a.regions().filter((r) => ids.flat().includes(r.id) && !r.feature!.lost).length).toBe(new Set(ids.flat()).size);
          expect("scale" in a.model()).toBe(false);
          const now = { ...first, ...sizes, ...(typed === first ? first : {}) };
          const [x, y, z] = [now.width ?? now.diameter!, now.height ?? now.diameter!, now.tall!];
          const stood = stance.up === "+x" ? [z, y, x] : [x, y, z];
          stood.forEach((v, i) => expect(Math.abs(a.model().size[i] - v)).toBeLessThan(0.01));
          outlineSize(a).forEach((v, i) => expect(Math.abs(v - stood[i])).toBeLessThan(0.01));
          if (files) expect(await a.built()).toEqual(a.state().project.steps.map(() => true));
        }
      });
    });
  });

  it("keeps the point held where it was, is one step to undo, and says nothing changed for the size it has", async () => {
    const a = app();
    await addMade(CUBOID, a.bringing, undefined, { x: 100, y: 120 });
    expect(modelBox(a.model())).toEqual([100, 120, 180, 180]);
    const was = structuredClone(a.state().project);
    const undo = a.state().undo.length;
    expect((await resizeMade(a.replacing, 1, { width: 80 }, MIDDLE)).how).toBe("same");
    expect(a.state().undo.length).toBe(undo);
    await resizeMade(a.replacing, 1, { width: 40, height: 20 }, [1, 1, 0]);
    modelBox(a.model()).forEach((v, i) => expect(v).toBeCloseTo([140, 160, 180, 180][i], 3));
    expect(a.state().undo.length).toBe(undo + 1);
    a.send({ type: "undoDrawing" });
    expect(a.state().project.design).toEqual(was.design);
  });

  it("refuses a lifted part a size that reaches the bottom, and changes nothing", async () => {
    const a = await opened(CUBOID, { lift: 9 });
    const was = a.state().project;
    await expect(resizeMade(a.replacing, 1, { tall: 40 }, [0.5, 0.5, 1])).rejects.toThrow("reaches the stock's bottom");
    expect(a.state().project).toBe(was);
    await resizeMade(a.replacing, 1, { tall: 40 }, [0.5, 0.5, 0]);
    expect(a.model().lift).toBeCloseTo(9, 6);
  });

  it("refuses a part it did not make, a size the kind has not, and one out of the limits", async () => {
    const a = app();
    await addMade(CYLINDER, a.bringing);
    await expect(resizeMade(a.replacing, 1, { width: 5 }, MIDDLE)).rejects.toThrow("A cylinder has no width");
    await expect(resizeMade(a.replacing, 1, { tall: 6000 }, MIDDLE)).rejects.toThrow("at most 5000");
    await expect(resizeMade(a.replacing, 2, { tall: 6 }, MIDDLE)).rejects.toThrow("no part 2");
    const theirs = new TextEncoder().encode(new TextDecoder().decode(stepOfMade(CYLINDER)) + "\n");
    const fingerprint = await fingerprintOf(theirs);
    files.set(fingerprint, theirs);
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, models: [{ ...p.design!.models![0], fingerprint }] } }) });
    await expect(resizeMade(a.replacing, 1, { tall: 6 }, MIDDLE)).rejects.toThrow("not a cuboid or a cylinder made here");
  });

  it("is added as a part like any other: named in turn, placed again where its file is not kept, and on the axis a cylinder lies along the bar", async () => {
    const a = app();
    expect((await addMade(CUBOID, a.bringing)).text).toBe("Cuboid 1: 80 × 60 × 20 mm.");
    await addMade(CUBOID, a.bringing);
    expect(a.state().project.design!.models!.map((m) => m.name)).toEqual(["Cuboid 1", "Cuboid 2"]);
    files.clear();
    expect((await addMade(CUBOID, a.bringing)).how).toBe("placed");
    const bar = app({ base: { thickness: 30, material: "hardwood", held: "axis", bar: "round" }, design: { sourceName: "", width: 200, height: 30, scale: 1, mirror: false, regions: [] } } as Partial<Project>);
    await addMade({ kind: "cylinder", diameter: 20, tall: 90 }, bar.bringing);
    expect(bar.model().up).toBe("+x");
    [90, 20, 20].forEach((v, i) => expect(Math.abs(bar.model().size[i] - v)).toBeLessThan(0.01));
  });

  it("makes the page of a project without a drawing, from the part", async () => {
    const a = app({ design: null });
    await addMade(CUBOID, a.bringing);
    expect([a.state().project.design!.width, a.state().project.design!.height, a.model().at]).toEqual([90, 70, [5, 5]]);
  });

  /** A part of `shape` standing as `stance` says in the middle of the stock, its middle at half its thickness. */
  async function inTheMiddle(shape: MadeShape, stance: Partial<PlacedModel>, first: Partial<Project>) {
    const a = app(first);
    await addMade(shape, a.bringing);
    const design = a.state().project.design!;
    const thickness = a.state().project.base.thickness;
    let placed: PlacedModel = JSON.parse(wasm.modelRefitted(JSON.stringify({ ...a.model(), ...stance }), await triangles(a.model()), await triangles(a.model())));
    const [x0, y0, x1, y1] = modelBox(placed);
    placed = { ...placed, at: [placed.at[0] + design.width / 2 - (x0 + x1) / 2, placed.at[1] + design.height / 2 - (y0 + y1) / 2], lift: thickness / 2 - placed.size[2] / 2 };
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, models: [placed], regions: [], layers: undefined } }) });
    return a;
  }

  /** A step on every shape of the drawing that is the part's, as one that holds it. */
  const holdAll = (a: ReturnType<typeof app>) =>
    a.send({
      type: "editDrawing",
      update: (p) => ({ ...p, steps: p.design!.regions.map((region) => ({ id: `s${region.id}`, name: "Held", regionIds: [region.id], task: { type: "contour" } })) as unknown as Project["steps"] }),
    });

  /** Where a shape lies on its page: its middle, its extents, and its heights. */
  const lies = ({ outer, feature }: DesignRegion) => {
    const [xs, ys] = [outer.map((p) => p[0]), outer.map((p) => p[1])];
    const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
    return { middle: [(x0 + x1) / 2, (y0 + y1) / 2], size: [x1 - x0, y1 - y0], floor: feature!.floor, top: feature!.top };
  };
  const near = (got: number, want: number, within = 0.05) => expect(Math.abs(got - want), `${got} for ${want}`).toBeLessThan(within);

  /** That a level face's shape lies `half` over or under `middle`: its outline at the part's far side with its floor up at the near one, a rim at the near one. */
  const level = ({ feature }: DesignRegion, middle: number, half: number) => {
    if (feature!.kind !== "outline") return near(feature!.top ?? feature!.floor, middle + half);
    near(feature!.floor, middle - half);
    for (const area of feature!.areas ?? []) near(area.floor, middle + half);
  };

  /** Resizes and asks that every shape a step holds is found again, each still the one seen from its side and of its kind. */
  async function resized(a: ReturnType<typeof app>, sizes: Partial<Record<MadeSize, number>>) {
    const held = () => a.state().project.steps.map((step) => a.regions().find((r) => r.id === step.regionIds[0])!);
    const sort = () => held().map((r) => [r.id, r.feature!.key.split("@")[0], r.feature!.kind, r.feature!.edge?.side, !!r.feature!.lost]);
    const was = sort();
    const got = await resizeMade(a.replacing, 1, sizes, MIDDLE);
    if (got.how !== "replaced") throw new Error(got.text);
    expect([got.what.lost, got.what.gone]).toEqual([[], []]);
    expect(sort()).toEqual(was);
    return held();
  }

  /** The part's shapes seen with the bar turned to `angle`, written in the drawing and held. */
  async function heldAtAngle(a: ReturnType<typeof app>, angle: number) {
    const found = (await ofAngle(a.model(), a.state().project, angle)).shapes;
    const steps = found.map((_, i) => ({ regionIds: [i] }));
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: withAngleWritten(p.design!, 1, ((angle % 360) + 360) % 360, found, steps) }) });
    holdAll(a);
    expect(a.regions().every((r) => angleOfKey(r.feature!.key) !== null)).toBe(true);
    return found;
  }

  const axis = (thickness: number, bar: "round" | "rectangular", height = thickness): Partial<Project> => ({
    base: { thickness, material: "hardwood", held: "axis", bar },
    design: { sourceName: "", width: 260, height, scale: 1, mirror: false, regions: [] },
  });

  /** How high and wide a bar `across` by `thickness` is seen at an angle, and what a box `deep` by `tall` on its axis reaches to. */
  const seenAt = (angle: number, across: number, thickness: number, deep: number, tall: number) => {
    const [s, c] = [Math.abs(Math.sin((angle * Math.PI) / 180)), Math.abs(Math.cos((angle * Math.PI) / 180))];
    return { wide: across * c + thickness * s, high: across * s + thickness * c, half: [(deep * c + tall * s) / 2, (deep * s + tall * c) / 2], flank: Math.abs(deep * s - tall * c) / 2 };
  };

  describe.each([30, -45, 120])("on a bar turned to %d degrees", (angle) => {
    it("keeps a cuboid's outline and slopes, made another size", async () => {
      const a = await inTheMiddle({ kind: "cuboid", width: 60, height: 30, tall: 30 }, {}, axis(60, "rectangular"));
      await heldAtAngle(a, angle);
      expect(a.regions().map((r) => r.feature!.kind).sort()).toEqual(["outline", "surface"]);
      const shapes = await resized(a, { width: 100, height: 20, tall: 24 });
      const { wide, high, half, flank } = seenAt(angle, 60, 60, 20, 24);
      for (const region of shapes) {
        const got = lies(region);
        near(got.size[0], 100);
        near(got.size[1], 2 * half[0]);
        near(got.middle[0], 130);
        near(got.middle[1], wide / 2);
        if (region.feature!.kind === "outline") near(got.floor, high / 2 - half[1]);
        else {
          near(got.floor, high / 2 - flank);
          near(got.top!, high / 2 + half[1]);
        }
      }
    });

    it.each([
      ["wider", { diameter: 40 }, 40, 90],
      ["longer", { tall: 180 }, 20, 180],
    ] as const)("keeps a lying cylinder's shapes, made %s", async (_how, sizes, diameter, long) => {
      const a = await inTheMiddle({ kind: "cylinder", diameter: 20, tall: 90 }, { up: "+x" }, axis(60, "round"));
      await heldAtAngle(a, angle);
      expect(a.regions().map((r) => r.feature!.kind).sort()).toEqual(["outline", "surface"]);
      for (const region of await resized(a, sizes)) {
        const got = lies(region);
        near(got.size[0], long);
        near(got.size[1], diameter, 0.1);
        near(got.middle[0], 130);
        near(got.middle[1], 30, 0.1);
        // The side is made of flats: its lowest line up is a hair off the axis.
        near(got.floor, region.feature!.kind === "outline" ? 30 - diameter / 2 : 30, 0.5);
        if (region.feature!.kind === "surface") near(got.top!, 30 + diameter / 2);
      }
    });
  });

  // Tilted by 60 degrees, a side of the part is level where the bar is turned to 30, and its underside where it is turned to 120.
  it.each([
    [30, "tall", "height"],
    [120, "height", "tall"],
  ] as const)("keeps the floor, the rim and the outline of the face level at %d degrees, each on that face", async (angle, across, away) => {
    const first: Record<"width" | "height" | "tall", number> = { width: 60, height: 40, tall: 20 };
    const a = await inTheMiddle({ kind: "cuboid", ...first }, { tilt: [60, 0] }, axis(200, "round"));
    await heldAtAngle(a, angle);
    const kinds = a.regions().map((r) => r.feature!.kind);
    expect(kinds).toContain("edge");
    expect(a.regions().find((r) => r.feature!.kind === "outline")!.feature!.areas?.length).toBe(1);
    const sizes = { width: 90, height: 24, tall: 34 };
    for (const region of await resized(a, sizes)) {
      const got = lies(region);
      near(got.size[0], sizes.width);
      near(got.size[1], sizes[across]);
      near(got.middle[0], 130);
      near(got.middle[1], 100);
      level(region, 100, sizes[away] / 2);
    }
  });

  it("keeps a tilted cylinder's end on its axis' end, made another size", async () => {
    const a = await inTheMiddle({ kind: "cylinder", diameter: 30, tall: 40 }, { up: "+z", tilt: [-30, 0] }, axis(200, "round"));
    await heldAtAngle(a, 30);
    expect(a.regions().map((r) => r.feature!.kind)).toContain("edge");
    for (const region of await resized(a, { diameter: 50, tall: 24 })) {
      const got = lies(region);
      near(got.size[0], 50, 0.1);
      near(got.size[1], 50, 0.1);
      near(got.middle[1], 100, 0.1);
      level(region, 100, 12);
    }
  });

  it("keeps the shapes of the underside and of an edge, each on its own face", async () => {
    const a = await inTheMiddle(CUBOID, {}, {});
    const project = a.state().project;
    const shapes: FoundShape[] = [...(await ofFace(a.model(), project, "bottom")).shapes, ...(await ofFace(a.model(), project, "front")).shapes];
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: withFeatures(p.design!, 1, shapes, []) }) });
    holdAll(a);
    const faces = () => a.state().project.steps.map((step) => faceOfKey(a.regions().find((r) => r.id === step.regionIds[0])!.feature!.key));
    expect([...new Set(faces())].sort()).toEqual(["bottom", "front"]);
    const was = faces();
    const [width, height, tall] = [110, 44, 32];
    const held = await resized(a, { width, height, tall });
    expect(faces()).toEqual(was);
    // The part's middle stays at (130, 130), 75 mm up in the stock of 150 mm.
    held.forEach((region, i) => {
      const got = lies(region);
      near(got.size[0], width);
      near(got.size[1], was[i] === "bottom" ? height : tall);
      near(got.middle[0], 130);
      // Heights are from the far side of the material as it lies with that face up.
      if (was[i] === "bottom") level(region, 150 - 75, tall / 2);
      else level(region, 260 - 130, height / 2);
    });
  });

  it("keeps the shapes of a part tilted to an odd angle, made another size", async () => {
    const a = await inTheMiddle(CUBOID, { tilt: [37, 0] }, {});
    const found = (await find(a.model())).shapes;
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: withFeatures(p.design!, 1, found, []) }) });
    holdAll(a);
    const [width, height, tall] = [50, 90, 12];
    const [s, c] = [Math.sin((37 * Math.PI) / 180), Math.cos((37 * Math.PI) / 180)];
    for (const region of await resized(a, { width, height, tall })) {
      const got = lies(region);
      near(got.size[0], width);
      near(got.size[1], height * c + tall * s);
      near(got.middle[1], 130);
      near(region.feature!.top ?? got.floor + (height * s + tall * c), 75 + (height * s + tall * c) / 2);
    }
  });

  /** Every way off the axis of the bar the part's middle is, mm. */
  const offAxis = (a: ReturnType<typeof app>) => {
    const { design, base } = a.state().project;
    const [, y0, , y1] = modelBox(a.model());
    return [(y0 + y1) / 2 - design!.height / 2, (a.model().lift ?? 0) + a.model().size[2] / 2 - base.thickness / 2];
  };

  it("adds a cylinder on the bar's axis, its shapes there too, and says nothing of its being off the bottom", async () => {
    const a = app(axis(60, "round", 60));
    a.bringing.checks = async () => [
      { model: 1, kind: "lifted", refused: false, text: "It is lifted." },
      { model: 1, kind: "pastEdge", refused: false, text: "It is past the edge." },
    ];
    const got = await addMade({ kind: "cylinder", diameter: 30, tall: 90 }, a.bringing);
    offAxis(a).forEach((off) => near(off, 0, 0.001));
    const outline = a.regions().find((r) => r.feature!.kind === "outline")!;
    near(lies(outline).middle[1], 30);
    near(lies(outline).floor, 15);
    expect(got.text).toBe("Cylinder 1: ⌀30 × 90 mm. It is past the edge.");
  });

  it("says that a part came over what is there, and not of one that did not", async () => {
    const a = app(axis(30, "round", 30));
    const rod: MadeShape = { kind: "cylinder", diameter: 20, tall: 200 };
    expect((await addMade(rod, a.bringing)).text).toBe("Cylinder 1: ⌀20 × 200 mm.");
    expect((await addMade(rod, a.bringing)).text).toBe("Cylinder 2: ⌀20 × 200 mm. It lies over what is there.");
    expect((await addMade(rod, a.bringing, undefined, { x: 250 })).text).toBe("Cylinder 3: ⌀20 × 200 mm.");
  });

  it("has a lathe step cut a cylinder as it was added, and again once it is another size", async () => {
    const bar = axis(15, "round", 15);
    const a = app({ ...bar, design: { ...bar.design!, width: 50 } });
    const run = (name: string, input: object) => runCommand(name, input as Record<string, unknown>, a.host);
    a.send({ type: "setMachine", machine: { ...DEFAULT_MACHINE, holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as AppState["machine"] });
    await run("stock_set", { held: "axis", bar: "round", diameter: 15, width: 50, tailstock: false });
    await addMade({ kind: "cylinder", diameter: 14, tall: 30 }, a.bringing);
    const x = a.model().at[0];
    await run("step_add", { type: "lathe", task: { from: x + 1, to: x + 3, ridge: 0.5, allowance: 0, clearingToolIds: ["m"] } });
    expect(await a.built()).toEqual([true]);
    // Held by the bottom: one on the axis stays on it all the same.
    expect((await resizeMade(a.replacing, 1, { diameter: 13 }, [0, 0, 0])).how).toBe("replaced");
    offAxis(a).forEach((off) => near(off, 0, 0.001));
    expect(a.model().at[0]).toBeCloseTo(x, 6);
    expect(await a.built()).toEqual([true]);
  });

  it("keeps a part on the bar's axis made another size, whatever point is held, and one that is not where it was held", async () => {
    const a = app(axis(60, "round", 60));
    await addMade({ kind: "cylinder", diameter: 30, tall: 90 }, a.bringing);
    const right = () => modelBox(a.model())[2];
    const was = right();
    // As thick as the bar, then thin again: it is on the bottom and on the axis between.
    for (const sizes of [{ diameter: 60 }, { diameter: 20 }, { tall: 40 }]) {
      expect((await resizeMade(a.replacing, 1, sizes, [1, 1, 1])).how).toBe("replaced");
      offAxis(a).forEach((off) => near(off, 0, 0.001));
      near(right(), was, 0.001);
    }
    a.send({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, models: [{ ...a.model(), at: [a.model().at[0], a.model().at[1] - 5] }] } }) });
    const low = modelBox(a.model())[1];
    await resizeMade(a.replacing, 1, { diameter: 24 }, [0, 0, 0.5]);
    near(modelBox(a.model())[1], low, 0.001);
  });

  it("keeps a cuboid on the stock's bottom of a bar, also one as high as the bar made lower", async () => {
    const a = app(axis(30, "rectangular", 60));
    await addMade({ kind: "cuboid", width: 40, height: 20, tall: 30 }, a.bringing);
    expect(a.model().lift ?? 0).toBe(0);
    await resizeMade(a.replacing, 1, { tall: 12 }, MIDDLE);
    expect(a.model().lift ?? 0).toBe(0);
  });

  it("keeps the side up a shape was asked with where the 4th axis is switched off while its shapes are found", async () => {
    const a = app(axis(60, "round", 60));
    const features = a.bringing.features;
    a.bringing.features = async (part, placed, watch) => {
      const found = await features(part, placed, watch);
      a.send({ type: "editDrawing", update: (p) => ({ ...p, base: { ...p.base, held: undefined } }) });
      return found;
    };
    await addMade({ kind: "cylinder", diameter: 20, tall: 90 }, a.bringing);
    expect(a.model().up).toBe("+x");
    // On the bed nothing holds it up: it lies on the bottom.
    expect(a.model().lift).toBeUndefined();
    near(lies(a.regions().find((r) => r.feature!.kind === "outline")!).floor, 0);
    [90, 20].forEach((v, i) => near(lies(a.regions().find((r) => r.feature!.kind === "outline")!).size[i], v, 0.1));
  });

  it("says in its own words that it was not added where another project was opened meanwhile", async () => {
    const a = app();
    const features = a.bringing.features;
    a.bringing.features = async (part, placed, watch) => {
      const found = await features(part, placed, watch);
      a.send({ type: "editDrawing", update: (p) => ({ ...p, id: "another" }) });
      return found;
    };
    expect(await addMade(CUBOID, a.bringing)).toEqual({ how: "kept", text: "Cuboid 1 was not added: another project was opened meanwhile." });
  });
});
