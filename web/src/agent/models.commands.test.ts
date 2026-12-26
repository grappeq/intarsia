// An agent's commands for the parts of 3D models, run against the app's own
// reducer, with a reader and a store that are made up: no window, no core
// and no browser's database are needed for these.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

const looked: string[] = [];
const kept = new Set<string>();
vi.mock("../model/live", () => ({
  lookAgain: (fingerprint: string) => looked.push(fingerprint),
  // What the core found of a part that is no shape: one note, for the model whose fingerprint is all c.
  featureNotes: { get: (model: PlacedModel) => (model.fingerprint === "c".repeat(64) ? { notes: ["A round hole 6 mm wide at (20, 20) lies closed inside the part: it is not reached."], holes: [], unreached: 790.00004 } : undefined) },
  // The core's shapes of a part, for the test: its outline and a pocket at its corner, keyed by the side that is up.
  featuresOf: async (_part: unknown, model: PlacedModel) => shapesFor(model),
  // The model whose fingerprint is all c is a file of three bodies: a plate 80 by 60 by 12, a pin 10 by 10 by 30 and a strip 40 by
  // 5 by 2, each one triangle that spans its box. Any other model is not kept.
  partOf: async ({ fingerprint }: { fingerprint: string }) => {
    if (fingerprint !== "c".repeat(64)) throw new Error("This model is not kept in this browser.");
    const spanning = (low: number[], high: number[]) => [...low, high[0], low[1], low[2], ...high];
    return { triangles: new Float32Array([...spanning([0, 0, 0], [80, 60, 12]), ...spanning([100, 0, 0], [110, 10, 30]), ...spanning([0, 70, 0], [40, 75, 2])]), size: [110, 75, 30], bodies: 3, kinds: {}, starts: [0, 1, 2] };
  },
  // The app's own, but for the reader, the store and the core: a file is a part 80 by 60 by 12, or what its first line says.
  bringingTo: (app: Host): Bringing => ({
    fingerprintOf: async (bytes) => String.fromCharCode(bytes[0]).repeat(64),
    read: async (_fingerprint, bytes) => {
      const text = new TextDecoder().decode(bytes);
      if (text.includes("broken")) throw new Error("importStep: failed to read STEP data");
      return { triangles: new Float32Array(9), size: text.includes("flat") ? [80, 60, 0] : [80, 60, 12], bodies: 1, kinds: {} };
    },
    has: async (fingerprint) => kept.has(fingerprint),
    keep: async (model) => void kept.add(model.fingerprint),
    project: () => app.state().project,
    change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
    checks: async () => [],
    features: async (_part, placed) => shapesFor(placed),
  }),
}));

/** The shapes the made-up core finds of a part placed as `model` says: its box as its outline, and a pocket 10 mm square at its corner. */
function shapesFor(model: PlacedModel): FoundShape[] {
  const [x, y] = model.at;
  const [w, h] = (model.turn ?? 0) % 180 === 0 ? [model.size[0], model.size[1]] : [model.size[1], model.size[0]];
  const ring = (x0: number, y0: number, x1: number, y1: number) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][];
  return [
    { outer: ring(x, y, x + w, y + h), holes: [], feature: { model: model.id, key: `outline@${model.up}`, kind: "outline", floor: model.lift ?? 0 } },
    { outer: ring(x, y, x + 10, y + 10), holes: [], feature: { model: model.id, key: `area@${model.up}`, kind: "area", floor: (model.lift ?? 0) + 6 } },
  ];
}

import type { Bringing } from "../model/bring";
import type { Design, FoundShape, PlacedModel, Project, Step } from "../core/types";
import { withFeatures } from "../model/features";
import { defaultInlay, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { listCommands, runCommand } from "./commands";
import type { Host } from "./host";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "c".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });

/** A stock 200 by 150 with the given parts on it, and a host that changes it as the page would. */
function app(models?: PlacedModel[], stock = true): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], ...(models ? { models } : {}) };
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design: stock ? design : null } as Project };
  return {
    state: () => state,
    now: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

/** What a command answers, or the sentence it refuses with. */
async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

const b64 = (text: string) => btoa(text);
/** What the made-up core found of the model whose fingerprint is all c. */
const CLOSED = "A round hole 6 mm wide at (20, 20) lies closed inside the part: it is not reached.";

describe("an agent told of a project's models", () => {
  it("is told where each part's box lies, how it stands, and nothing of models when there are none", async () => {
    const host = app([part(), part({ id: 2, at: [100, 10], turn: 90, lift: 2, up: "-z" })]);
    const { models } = await run(host, "project_get", {});
    expect(models).toEqual([
      { id: 1, name: "bracket.step", x: 20, y: 30, width: 80, height: 60, tall: 12, lift: 0, sideUp: "+z", turn: 0, shapes: 0, found: [CLOSED], unreached: 790, lastCheck: null },
      // Turned a quarter, the box round an 80 by 60 part is 60 by 80.
      { id: 2, name: "bracket.step", x: 100, y: 10, width: 60, height: 80, tall: 12, lift: 2, sideUp: "-z", turn: 90, shapes: 0, found: [CLOSED], unreached: 790, lastCheck: null },
    ]);
    expect("models" in (await run(app(), "project_get", {}))).toBe(false);
  });
});

describe("an agent placing a model's part", () => {
  it("moves it, lifts it, turns it and stands it on another side, changing only what is named", async () => {
    const host = app([part()]);
    expect((await run(host, "model_place", { id: 1, x: 5 })).model).toMatchObject({ x: 5, y: 30, lift: 0, sideUp: "+z", turn: 0 });
    expect((await run(host, "model_place", { id: 1, y: -4.5, lift: 3 })).model).toMatchObject({ x: 5, y: -4.5, lift: 3 });
    // Turned about the middle of its box, which was at (45, 25.5).
    expect((await run(host, "model_place", { id: 1, turn: 90 })).model).toMatchObject({ x: 15, y: -14.5, width: 60, height: 80, turn: 90, lift: 3 });
    // On its edge it is 12 deep and 60 tall.
    const stood = (await run(host, "model_place", { id: 1, sideUp: "+y", turn: 0 })).model;
    expect(stood).toMatchObject({ width: 80, height: 12, tall: 60, sideUp: "+y", turn: 0 });
    expect(host.now().project.design?.models?.[0]).toMatchObject({ up: "+y", size: [80, 12, 60], lift: 3 });
  });

  it("puts the corner where it is told when it is turned or stood anew in the same call", async () => {
    const host = app([part()]);
    const placed = (await run(host, "model_place", { id: 1, turn: 90, sideUp: "-z", x: 0, y: 0 })).model;
    expect(placed).toMatchObject({ x: 0, y: 0, width: 60, height: 80, sideUp: "-z", turn: 90 });
  });

  it("keeps a turn within half a turn either way, and a place within what the core takes", async () => {
    const host = app([part()]);
    expect((await run(host, "model_place", { id: 1, turn: 270 })).model.turn).toBe(-90);
    expect((await run(host, "model_place", { id: 1, turn: 360 })).model.turn).toBe(0);
    // At the very limit, turned: the corner of its box would go past it, and does not.
    const far = (await run(host, "model_place", { id: 1, x: 100000, y: 0, turn: 0 })).model;
    expect(far.x).toBe(100000);
    expect((await run(host, "model_place", { id: 1, turn: 90 })).model.x).toBe(100000);
  });

  it("is one step that can be taken back, and a call that changes nothing is none", async () => {
    const host = app([part()]);
    await run(host, "model_place", { id: 1, x: 20, y: 30 });
    expect(host.now().undo.length).toBe(0);
    await run(host, "model_place", { id: 1, x: 50, turn: 45, lift: 1 });
    expect(host.now().undo.length).toBe(1);
    await run(host, "history_undo", {});
    expect(host.now().project.design?.models).toEqual([part()]);
  });

  it("is refused for a model that is not there, and for what the schema does not take", async () => {
    const host = app([part()]);
    expect((await run(host, "model_place", { id: 7, x: 1 })).refused).toContain("There is no model 7");
    expect((await run(app(undefined, false), "model_place", { id: 1, x: 1 })).refused).toContain("There is no model 1");
    for (const bad of [{ id: 1, sideUp: "up" }, { id: 1, lift: -1 }, { id: 1, turn: 400 }, { id: 1, x: "left" }, { x: 5 }]) {
      expect((await run(host, "model_place", bad)).refused, JSON.stringify(bad)).toBeTruthy();
    }
    expect(host.now().project.design?.models).toEqual([part()]);
  });
});

describe("an agent choosing a body of a file with several", () => {
  it("makes the part be of that body, with its size as it stands, and is told how many bodies there are", async () => {
    const host = app([part({ size: [110, 75, 30] })]);
    const pin = await run(host, "model_place", { id: 1, body: 1 });
    expect(pin.bodies).toBe(3);
    expect(pin.model).toMatchObject({ body: 1, width: 10, height: 10, tall: 30 });
    expect(host.now().project.design?.models?.[0]).toMatchObject({ body: 1, size: [10, 10, 30] });
    // With another side up in the same call: the body first, then stood.
    const strip = (await run(host, "model_place", { id: 1, body: 2, sideUp: "+x" })).model;
    expect(strip).toMatchObject({ body: 2, width: 2, height: 5, tall: 40, sideUp: "+x" });
  });

  it("makes it be of all of them again with -1, which is then not said of the part", async () => {
    const host = app([part({ body: 1, size: [10, 10, 30] })]);
    const all = await run(host, "model_place", { id: 1, body: -1 });
    expect("body" in all.model).toBe(false);
    expect(all.model).toMatchObject({ width: 110, height: 75, tall: 30 });
    expect("body" in host.now().project.design!.models![0]).toBe(false);
    expect("body" in (await run(host, "project_get", {})).models[0]).toBe(false);
  });

  it("is refused for a body the file does not have, and for a model that is not at hand, with nothing changed", async () => {
    const host = app([part({ size: [110, 75, 30] }), part({ id: 2, fingerprint: "d".repeat(64) })]);
    expect((await run(host, "model_place", { id: 1, body: 3, x: 0 })).refused).toContain("3 bodies, counted from 0, and no body 3");
    expect((await run(host, "model_place", { id: 2, body: 0 })).refused).toContain("The body cannot be chosen: This model is not kept in this browser.");
    expect((await run(host, "model_place", { id: 1, body: -2 })).refused).toBeTruthy();
    expect((await run(host, "model_place", { id: 1, body: 0.5 })).refused).toBeTruthy();
    expect(host.now().project.design?.models?.[0]).toEqual(part({ size: [110, 75, 30] }));
    expect(host.now().undo.length).toBe(0);
  });

  it("is not asked of the model when no body is named", async () => {
    // The second part's model is not kept: it can be moved all the same.
    const host = app([part(), part({ id: 2, fingerprint: "d".repeat(64) })]);
    expect((await run(host, "model_place", { id: 2, x: 7 })).model).toMatchObject({ x: 7 });
  });
});

describe("an agent taking a model's part away", () => {
  it("takes that part and leaves the others, as one step that can be taken back", async () => {
    const host = app([part(), part({ id: 2, at: [100, 10] })]);
    expect((await run(host, "model_remove", { id: 1 })).models.map((m: { id: number }) => m.id)).toEqual([2]);
    expect((await run(host, "model_remove", { id: 2 })).models).toEqual([]);
    expect("models" in host.now().project.design!).toBe(false);
    await run(host, "history_undo", {});
    expect(host.now().project.design?.models?.map((m) => m.id)).toEqual([2]);
    expect((await run(host, "model_remove", { id: 9 })).refused).toContain("There is no model 9");
  });
});

describe("an agent taking away a part that a step turns", () => {
  it("has the step go with it, of a part with no shapes too, and is told of it", async () => {
    const host = app([part(), part({ id: 2, at: [100, 10] })]);
    const lathe = { id: "l", name: "Profile", material: "hardwood", regionIds: [], task: { ...defaultInlay("lathe"), model: 2 } };
    host.now().project.steps = [lathe as Step];
    expect(await run(host, "model_remove", { id: 1 })).toMatchObject({ removedSteps: [] });
    expect((await run(host, "model_remove", { id: 2 })).removedSteps).toEqual(["l"]);
    expect(host.now().project.steps).toEqual([]);
    await run(host, "history_undo", {});
    expect(host.now().project.steps.map((s) => s.id)).toEqual(["l"]);
  });
});

describe("an agent bringing a model in", () => {
  it("has the part placed in the middle of the stock, and is told of it", async () => {
    const host = app();
    const brought = await run(host, "model_import", { file: { name: "bracket.step", base64: b64("a part") } });
    expect(brought.how).toBe("placed");
    expect(brought.model).toEqual({ id: 1, name: "bracket.step", x: 60, y: 45, width: 80, height: 60, tall: 12, lift: 0, sideUp: "+z", turn: 0 });
    expect(brought.said).toContain("a part 80 by 60 by 12 mm");
    expect(host.now().project.design?.models?.length).toBe(1);
    expect(host.now().undo.length).toBe(1);
  });

  it("gives a project without a stock one from the part", async () => {
    const host = app(undefined, false);
    const brought = await run(host, "model_import", { file: { name: "bracket.step", text: "b part" } });
    expect(brought.model).toMatchObject({ x: 5, y: 5 });
    expect([host.now().project.design?.width, host.now().project.design?.height]).toEqual([90, 70]);
  });

  it("is told when the file was what a part was waiting for, and that part is looked for again", async () => {
    // The project names a model the browser does not keep: its fingerprint is that of a file that starts with w.
    const host = app([part({ fingerprint: "w".repeat(64) })]);
    const brought = await run(host, "model_import", { file: { name: "found.step", base64: b64("w part") } });
    expect(brought.how).toBe("awaited");
    expect("model" in brought).toBe(false);
    expect(looked).toContain("w".repeat(64));
    expect(host.now().project.design?.models?.length).toBe(1);
  });

  it("is refused for a file that cannot be read, a flat part, and a file without its bytes", async () => {
    const host = app();
    expect((await run(host, "model_import", { file: { name: "x.step", text: "d broken" } })).refused).toBe("x.step could not be read as a STEP file: failed to read STEP data");
    expect((await run(host, "model_import", { file: { name: "sheet.step", text: "e flat" } })).refused).toContain("sheet.step cannot be placed: it is flat");
    expect((await run(host, "model_import", { file: { name: "x.step" } })).refused).toContain("needs its bytes");
    expect((await run(host, "model_import", { file: { name: "x.step", base64: "not base64!" } })).refused).toBe("x.step: its bytes are not base64.");
    expect(host.now().project.design?.models).toBeUndefined();
  });

  it("takes a file from disk, as the commands that read one do", () => {
    const command = listCommands().find((c) => c.name === "model_import");
    expect(command?.takesFile).toBe(true);
  });
});

/** A stock with a drawn square (0) and the part with its shapes written (1, the outline; 2, the pocket), a pocket step on the part's pocket and the square, and a step on the outline alone. */
function withShapes(): Host & { now(): AppState } {
  const host = app([part()]);
  const design = host.now().project.design!;
  const drawn = { ...design, regions: [{ id: 0, outer: [[150, 10], [190, 10], [190, 40], [150, 40]] as [number, number][], holes: [] }] };
  const state = host.now();
  const step = { ...newStep("pocket", [2, 0], [], state.project.setup), id: "pocket", name: "Pocket" };
  const lone = { ...newStep("contour", [1], [], state.project.setup), id: "lone", name: "Lone" };
  const project = { ...state.project, design: withFeatures(drawn, 1, shapesFor(part()), []), steps: [step, lone] } as Project;
  let now: AppState = { ...state, project };
  return {
    state: () => now,
    now: () => now,
    preview: (action: Action) => reducer(now, action),
    apply: async (action: Action) => (now = reducer(now, action)),
  };
}

describe("an agent and a part's shapes", () => {
  it("is told which shapes are a part's, of which part and what they are, and how many each part has", async () => {
    const got = await run(withShapes(), "project_get", {});
    expect(got.shapes.map((s: Record<string, unknown>) => [s.id, s.model, s.kind])).toEqual([
      [0, undefined, undefined],
      [1, 1, "outline"],
      [2, 1, "area"],
    ]);
    expect(got.models[0].shapes).toBe(2);
  });

  it("is refused moving, turning, scaling, mirroring, copying or deleting them, in words, with nothing changed", async () => {
    const host = withShapes();
    const before = host.now().project;
    for (const [name, input] of [
      ["shapes_move", { ids: [2], dx: 5, dy: 0 }],
      ["shapes_rotate", { ids: [0, 2], degrees: 90 }],
      ["shapes_scale", { ids: [1], factor: 2 }],
      ["shapes_mirror", { ids: [2], axis: "x" }],
      ["shapes_duplicate", { ids: [2] }],
      ["shapes_remove", { ids: [1, 2] }],
    ] as const) {
      const said = (await run(host, name, input)).refused;
      expect(said, name).toMatch(/^Shapes? (1, 2|1|2) (is|are) the model's: (it moves|they move) with (its|their) part\./);
    }
    expect(host.now().project).toBe(before);
    expect((await run(host, "shapes_move", { ids: [0], dx: 5, dy: 0 })).shapes[0].x).toBe(155);
  });

  it("has them carried when it moves, turns or lifts the part, in one step", async () => {
    const host = withShapes();
    const placed = await run(host, "model_place", { id: 1, x: 30, lift: 2 });
    expect(placed.shapes).toBe(2);
    expect(placed.found).toEqual([CLOSED]);
    expect(placed.unreached).toBe(790);
    expect((await run(host, "project_get", {})).models[0].unreached).toBe(790);
    const pocket = host.now().project.design!.regions.find((r) => r.id === 2)!;
    expect(pocket.outer[0]).toEqual([30, 30]);
    expect(pocket.feature?.floor).toBe(8);
    expect(host.now().undo.length).toBe(1);
  });

  it("waits for them to be written anew when it stands the part on another side, and is told what was lost", async () => {
    const host = withShapes();
    const stood = await run(host, "model_place", { id: 1, sideUp: "-z" });
    expect(stood.model.sideUp).toBe("-z");
    expect(stood.shapes).toBe(2);
    // The pocket and the outline that steps use are not found on the other side: kept, and lost.
    expect(stood.lostShapes).toEqual([1, 2]);
    const keys = host.now().project.design!.regions.filter((r) => r.feature).map((r) => [r.id, r.feature!.key, r.feature!.lost ?? false]);
    expect(keys).toEqual([
      [3, "outline@-z", false],
      [4, "area@-z", false],
      [1, "outline@+z", true],
      [2, "area@+z", true],
    ]);
    expect(host.now().undo.length).toBe(1);
    await run(host, "history_undo", {});
    expect(host.now().project.design!.models![0].up).toBe("+z");
    expect(host.now().project.design!.regions.filter((r) => r.feature).map((r) => [r.id, r.feature!.lost ?? false])).toEqual([
      [1, false],
      [2, false],
    ]);
  });

  it("is refused standing the part on another side while its model is not at hand, with nothing changed", async () => {
    const host = app([part({ fingerprint: "d".repeat(64) })]);
    const before = host.now().project;
    expect((await run(host, "model_place", { id: 1, sideUp: "-z" })).refused).toContain("Nothing was changed: the part's shapes could not be worked out. This model is not kept in this browser.");
    expect(host.now().project).toBe(before);
  });

  it("is told which steps lost shapes when it takes the part away, and undo and redo take them back and forth", async () => {
    const host = withShapes();
    const removed = await run(host, "model_remove", { id: 1 });
    expect(removed.stepsLosingShapes).toEqual([
      { step: "pocket", name: "Pocket", shapes: [2] },
      { step: "lone", name: "Lone", shapes: [1] },
    ]);
    expect(removed.removedSteps).toEqual(["lone"]);
    const after = host.now().project;
    expect(after.design!.regions.map((r) => r.id)).toEqual([0]);
    expect(after.design!.layers).toBeUndefined();
    expect(after.steps.map((s) => [s.id, s.regionIds])).toEqual([["pocket", [0]]]);
    await run(host, "history_undo", {});
    const back = host.now().project;
    expect(back.design!.regions.map((r) => r.id)).toEqual([0, 1, 2]);
    expect(back.steps.map((s) => [s.id, s.regionIds])).toEqual([
      ["pocket", [2, 0]],
      ["lone", [1]],
    ]);
    await run(host, "history_redo", {});
    expect(host.now().project.steps.map((s) => [s.id, s.regionIds])).toEqual([["pocket", [0]]]);
  });

  it("brings a part in with its shapes", async () => {
    const host = app();
    await run(host, "model_import", { file: { name: "bracket.step", base64: b64("a part") } });
    const design = host.now().project.design!;
    expect(design.regions.map((r) => [r.id, r.feature?.key])).toEqual([
      [0, "outline@+z"],
      [1, "area@+z"],
    ]);
    expect(design.layers?.find((l) => l.model === 1)).toMatchObject({ name: "bracket.step", locked: true });
  });
});

describe("an agent placing a tilted part", () => {
  it("stands it on a side from its own triangles, with no tilt, and turns it keeping the tilt", async () => {
    const host = app([part({ body: 0, tilt: [20, 0], size: [80, 60, 31] })]);
    await run(host, "model_place", { id: 1, turn: 90 });
    expect(host.now().project.design?.models?.[0]).toMatchObject({ tilt: [20, 0], turn: 90, size: [80, 60, 31] });
    await run(host, "model_place", { id: 1, sideUp: "+z" });
    const model = host.now().project.design!.models![0];
    expect(model).toMatchObject({ up: "+z", body: 0, size: [80, 60, 12], turn: 90 });
    expect("tilt" in model).toBe(false);
  });

  it("is refused a side where the part's file is not at hand", async () => {
    const host = app([part({ fingerprint: "a".repeat(64), tilt: [20, 0] })]);
    expect((await run(host, "model_place", { id: 1, sideUp: "-z" })).refused).toContain("The side cannot be chosen");
  });
});
