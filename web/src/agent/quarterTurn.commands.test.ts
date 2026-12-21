// An agent turning the material to any way it can lie: step_add and step_update for the turn given as one move, as moves, or as the faces
// that are to be up and at the front, written as the page writes it; the answers in the core's words; project_get's lie of each step; the
// shapes of an edge; the facts of what was not checked. The core's sides are the real core's where the page's copy of it is built
// (`npm run wasm`), so that its words are the ones the answers carry.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

const mocks = vi.hoisted(() => ({ wasm: null as null | { stepSides(project: string): string }, seen: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string, ...args: unknown[]) => {
      if (method === "projectToFile") return Promise.resolve("{}");
      if (method === "stepSides" && mocks.wasm) return Promise.resolve(JSON.parse(mocks.wasm.stepSides(JSON.stringify(args[0]))));
      if (method === "seenFrom") return Promise.resolve(mocks.seen);
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: () => ({ data: "PNG", width: 10, height: 10, lowest: -2, highest: 0, through: false }),
}));

if (built) {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
}

import type { PartChecked, Project, Step, StepSide, StockTimeline } from "../core/types";
import { ALL_LIES, FIRST_LIE, changeTo, frontOf, fewestMoves, sizeLying, turnFields, upOf } from "../model/lie";
import { bottomShapes, feature, pocket, project as projectOf, square, topShapes, turn } from "../model/testParts";
import { partShapesTaken, NOT_ON_EDGE } from "../model/partShapeKinds";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { describeAgainst } from "./check";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { notCheckedAs } from "./notChecked";
import { placeNewStep, updateRefused } from "./otherSide";
import { drawingSvg } from "./render";
import { seenFromSaid } from "./seenFrom";
import { fileSide } from "./turn";
import { lieBefore, lieOfFaces, turnTaskRefused } from "./turnTask";

const edgeShape = () => ({ outer: square(5, 5, 20, 8), holes: [], feature: feature("front:area@5.00,5.00,3.00", { top: 12, floor: 8 }) });

function app(steps: Step[], shapes = [...topShapes(), ...bottomShapes(), edgeShape()]) {
  let state: AppState = { ...initial, ready: true, project: projectOf(steps, shapes) as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}
const steps = (host: { now(): AppState }) => host.now().project.steps;
const sidesOf = (host: { now(): AppState }): StepSide[] => JSON.parse(mocks.wasm!.stepSides(JSON.stringify({ ...host.now().project, design: null })));

describe.skipIf(!built)("step_add for a turn to any way the material can lie", () => {
  it("writes one move as about and angle, and two moves as the page does: their fewest", async () => {
    const host = app([pocket("a", [1])]);
    const one = await run(host, "step_add", { type: "turn", task: { about: "x", angle: 270 } });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "x", angle: 270 });
    // Two quarter turns about X are the turn over about X, written as it.
    await run(host, "step_add", { type: "turn", task: { moves: [{ about: "x", angle: 90 }, { about: "x", angle: 90 }] } });
    expect(steps(host)[2].task).toEqual({ type: "turn", about: "x", angle: 180 });
    // A turn the core writes as two moves stays moves.
    await run(host, "step_add", { type: "turn", task: { moves: [{ about: "x", angle: 90 }, { about: "z", angle: 90 }] } });
    expect(steps(host)[3].task).toEqual({ type: "turn", ...turnFields(changeOf([{ about: "x", angle: 90 }, { about: "z", angle: 90 }])) });
    expect(one.step).toMatchObject({ type: "turn", side: 2 });
  });

  it("says where the material ends up and the moves, in the core's words", async () => {
    const host = app([pocket("a", [1])]);
    const said = await run(host, "step_add", { type: "turn", task: { about: "x", angle: 270 } });
    const core = sidesOf(host)[1];
    expect(core.ends).toBeTruthy();
    expect(said.step.ends).toBe(core.ends);
    expect(said.step.moves).toEqual(core.moves!.map((m) => m.words));
    expect(said.step.moves.length).toBe(1);
    expect(said.step).toMatchObject({ up: "front", turn: core.turn, lie: core.lie });
    // The size as it lies: the material is 70 by 50 and 12 thick, stood on its front edge.
    expect(said.step.size).toEqual({ width: 70, depth: 12, thickness: 50 });
  });

  it("takes the faces that are to be up and at the front, as the first lay names them", async () => {
    const host = app([pocket("a", [1])]);
    const said = await run(host, "step_add", { type: "turn", task: { up: "left", front: "top" } });
    expect(said.step).toMatchObject({ up: "left", front: "top" });
    // The same file as the page writes for that lie.
    const want = ALL_LIES.find((lie) => upOf(lie) === "left" && frontOf(lie) === "top")!;
    expect(steps(host)[1].task).toEqual({ type: "turn", ...turnFields(changeTo(FIRST_LIE, want)) });
    // After another turn the lie asked for is the lie wanted, not another turn on top of it.
    await run(host, "step_add", { type: "turn", task: { up: "top", front: "front" } });
    expect(sidesOf(host)[2]).toMatchObject({ up: "top", front: "front" });
    expect(lieBefore(steps(host), 2)).toEqual(want);
  });

  it("is a turn over about Y by default, as before", async () => {
    const host = app([pocket("a", [1])]);
    await run(host, "step_add", { type: "turn" });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "y", angle: 180 });
    await run(host, "step_add", { type: "turn", task: { about: "z" } });
    expect(steps(host)[2].task).toEqual({ type: "turn", about: "z", angle: 180 });
  });

  it("refuses in plain words an angle, an axis, mixed forms and a face pair that is no lie", async () => {
    const host = app([pocket("a", [1])]);
    const said = async (task: Record<string, unknown>) => (await run(host, "step_add", { type: "turn", task })).refused as string;
    expect(await said({ about: "w" })).toContain('"x", "y" or "z"');
    expect(await said({ angle: 45 })).toBe("A move of a turn is by 90, 180 or 270 degrees: 45 is none of them.");
    expect(await said({ moves: [] })).toContain("one at least");
    expect(await said({ moves: [{ about: "x", angle: 90 }, { about: "q", angle: 90 }] })).toContain('"x", "y" or "z"');
    expect(await said({ moves: [{ about: "x" }] })).toContain("90, 180 or 270");
    expect(await said({ about: "x", moves: [{ about: "x", angle: 90 }] })).toContain("one way only");
    expect(await said({ up: "top", front: "top" })).toBe("The face up and the face at the front cannot be the same face (top).");
    expect(await said({ up: "top", front: "bottom" })).toContain("opposite faces");
    expect(await said({ up: "top" })).toContain("needs both up and front");
    expect(await said({ up: "above", front: "front" })).toContain("a face of the material");
    expect(steps(host)).toHaveLength(1);
  });

  it("finds a lie for every pair of faces that meet, and none for the rest", () => {
    const faces = ["top", "bottom", "front", "back", "left", "right"] as const;
    let found = 0;
    for (const up of faces) for (const front of faces) {
      const lie = lieOfFaces(up, front);
      expect(turnTaskRefused({ up, front }) === null).toBe(lie !== null);
      if (lie) found++;
    }
    expect(found).toBe(24);
  });
});

/** The change of lie the moves make, in the page's own arithmetic. */
function changeOf(moves: { about: "x" | "y" | "z"; angle: 90 | 180 | 270 }[]) {
  return ALL_LIES.find((lie) => JSON.stringify(fewestMoves(lie)) === JSON.stringify(fewestMoves(lieFrom(moves))))!;
}
function lieFrom(moves: { about: "x" | "y" | "z"; angle: 90 | 180 | 270 }[]) {
  return lieBefore([{ ...turn("t"), task: { type: "turn", moves } } as Step, turn("u")], 1);
}

describe.skipIf(!built)("step_update for a turn", () => {
  it("replaces the turn when it is given the other form, never both", async () => {
    const host = app([pocket("a", [1]), { ...turn("t"), task: { type: "turn", moves: [{ about: "x", angle: 90 }, { about: "z", angle: 90 }] } } as Step]);
    const first = await run(host, "step_update", { id: "t", task: { about: "y", angle: 180 } });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "y", angle: 180 });
    expect(first.step.moves).toHaveLength(1);
    await run(host, "step_update", { id: "t", task: { moves: [{ about: "x", angle: 90 }, { about: "z", angle: 90 }] } });
    expect(steps(host)[1].task).not.toHaveProperty("about");
    expect(steps(host)[1].task).toHaveProperty("moves");
    // Given about alone on a turn with moves: a turn of its own, by 180.
    await run(host, "step_update", { id: "t", task: { about: "x" } });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "x", angle: 180 });
  });

  it("replaces the whole turn: a lone angle on a turn over about X is about Y by that angle, as step_add gives it, not about X kept", async () => {
    const host = app([pocket("a", [1]), { ...turn("t"), task: { type: "turn", about: "x", angle: 180 } } as Step]);
    await run(host, "step_update", { id: "t", task: { angle: 90 } });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "y", angle: 90 });
    await run(host, "step_add", { type: "turn", task: { angle: 90 } });
    expect(steps(host)[2].task).toEqual({ type: "turn", about: "y", angle: 90 });
  });

  it("takes an angle alone as about Y, and takes the faces as step_add does", async () => {
    const host = app([pocket("a", [1]), turn("t")]);
    await run(host, "step_update", { id: "t", task: { angle: 90 } });
    expect(steps(host)[1].task).toEqual({ type: "turn", about: "y", angle: 90 });
    const said = await run(host, "step_update", { id: "t", task: { up: "back", front: "top" } });
    expect(said.step).toMatchObject({ up: "back", front: "top" });
    expect((await run(host, "step_update", { id: "t", task: { up: "top", front: "bottom" } })).refused).toContain("opposite");
  });
});

describe.skipIf(!built)("project_get of how the material lies", () => {
  it("says for each step the face up, the face at the front, the size and the lie; a turn also its moves and where it ends", async () => {
    const host = app([pocket("a", [1]), { ...turn("t"), task: { type: "turn", about: "x", angle: 270 } } as Step, pocket("b", [])]);
    const got = await run(host, "project_get");
    const core = sidesOf(host);
    const [a, t, b] = got.steps;
    expect(a).toMatchObject({ side: 1, up: "top", front: "front", size: { width: 70, depth: 50, thickness: 12 }, lie: "as laid down" });
    expect(t).toMatchObject({ side: 2, up: "front", lie: core[1].lie, turn: core[1].turn, ends: core[1].ends, moves: core[1].moves!.map((m) => m.words) });
    expect(b).toMatchObject({ side: 2, up: "front", size: sizeLying(core[2].rotation, [70, 50, 12]).length ? { width: 70, depth: 12, thickness: 50 } : {} });
    expect(b.moves).toBeUndefined();
  });

  it("lists a shape of an edge with its face, counted apart in the part's edgeShapes", async () => {
    const host = app([pocket("a", [1]), { ...turn("t"), task: { type: "turn", about: "x", angle: 270 } } as Step]);
    const got = await run(host, "project_get");
    const edge = got.shapes.find((s: any) => s.id === 6);
    expect(edge).toMatchObject({ face: "front", sides: [2] });
    expect(got.models[0].edgeShapes).toEqual({ front: 1 });
    expect(got.shapeCount).toBe(3);
  });

  it("says a step on drawn shapes waits where an edge is up, in the core's words", async () => {
    // Drawn shapes: no feature.
    const host = app([{ ...turn("t"), task: { type: "turn", about: "x", angle: 270 } } as Step, pocket("d", [3])], [...topShapes(), { outer: square(1, 1, 5, 5), holes: [] } as never]);
    const got = await run(host, "project_get");
    const step = got.steps.find((s: any) => s.id === "d");
    expect(step.waiting.says).toContain("front edge");
  });
});

describe("a step on an edge's shapes, as the page's control does it", () => {
  const design = projectOf([], [...topShapes(), ...bottomShapes(), edgeShape()]).design!;
  const sides = (face: string, side = 2) => [{ stepId: "a", side: 1, face: "top", stretch: 0 }, { stepId: "t", side, face, stretch: 1 }, { stepId: "b", side, face, stretch: 1 }] as unknown as StepSide[];
  const list = [pocket("a", []), turn("t"), pocket("b", [])];

  it("refuses a glue-up or a sawing off on an edge's shapes in the core's words", () => {
    expect(placeNewStep("saw", design, list, sides("front"), [6])).toEqual({ refused: NOT_ON_EDGE });
    expect(updateRefused("saw", design, sides("front"), "b", [6])).toBe(NOT_ON_EDGE);
    expect(partShapesTaken("saw", true, true)).toEqual({ ok: false, why: NOT_ON_EDGE });
  });

  it("refuses them on the shapes of the face up where an edge is up, whichever shapes", () => {
    expect(placeNewStep("saw", design, list, sides("front"), [4], "b")).toMatchObject({ refused: expect.any(String) });
  });

  it("places a pocket on an edge's shapes at the end of the side that has the edge up", () => {
    expect(placeNewStep("pocket", design, list, sides("front"), [6])).toEqual({ index: 3 });
  });
});

describe("the check's facts of what it did not look at", () => {
  const part = { notCheckedOn: [2], betweenUnsaid: "cutOnEdge", sides: [{ side: 1, face: "top" }, { side: 2, face: "front", notChecked: true }] } as unknown as PartChecked;

  it("says the sides and why what lies between the sides is not said, as facts", () => {
    const said = notCheckedAs(part).notChecked!;
    expect(said).toMatchObject({ onSides: [2], sideNames: ["Side 2"], betweenSidesUnsaid: "cutOnEdge" });
    expect(said.says).toContain("What was cut standing on an edge is not checked against the part");
    expect(notCheckedAs({ sides: [] } as unknown as PartChecked)).toEqual({});
  });

  it("is apart from what was found: a part with nothing found is never said to be as the part has it", () => {
    const result = {
      steps: [],
      models: [{ ...part, model: 1, name: "plate", unchecked: null, cells: 10, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null }],
      smallest: 0.05,
    } as unknown as StockTimeline;
    const said = describeAgainst(result, projectOf([])).againstModels![0] as any;
    expect(said.checked).toBe(true);
    expect(said.says).not.toBe("the stock is as the part has it");
    expect(said.says).toContain("nothing found in what was checked");
    expect(said.says).toContain("not checked");
    expect(said.notChecked.onSides).toEqual([2]);
    expect(said.sides[1]).toMatchObject({ notChecked: true });
    expect(said.sides[1].says).toContain("not checked");
    expect(describeAgainst(result, projectOf([])).againstMeaning).toContain("What the check did not look at");
  });
});

describe("the pictures with an edge's shapes", () => {
  it("drawing_render leaves an edge's shapes out and says so in the caption", () => {
    const project = projectOf([], [...topShapes(), edgeShape()]);
    const { svg } = drawingSvg(project, 600, { materials: [], tools: [] } as never);
    expect(svg).toContain("1 shape of the part's edges is not drawn");
    expect(svg).not.toContain(">3</text>");
  });

  it("stock_render looking from a face: its own grid, and why not where there is no view", async () => {
    const project = projectOf([pocket("a", [1])], topShapes());
    const result = { steps: [{ stepId: "a" }] } as unknown as StockTimeline;
    mocks.seen = { seen: { face: "front", from: "above", nx: 4, ny: 3, cell: 1, start: [0, 0], thickness: 50, rotation: [] }, heights: new Float32Array(12) };
    const said = await seenFromSaid(result, project, { materials: [], tools: [] } as never, 1, 300, "front");
    expect(said).toMatchObject({ said: { seenFrom: "front", from: "above", thickness: 50 } });
    mocks.seen = null;
    const none = await seenFromSaid(result, project, { materials: [], tools: [] } as never, 1, 300, "left");
    expect(none).toMatchObject({ why: expect.stringContaining("no view") });
  });

  it("stock_render refuses seenFrom beside from, stepId and against", async () => {
    const host = app([pocket("a", [1])]);
    for (const other of [{ from: "below" }, { stepId: "a" }, { against: true }]) {
      expect((await run(host, "stock_render", { seenFrom: "front", ...other })).refused).toContain("leave from, stepId and against out");
    }
  });
});

describe("the files of a side on an edge", () => {
  it("says the lie and that the edge is up, the name of the side staying the same", () => {
    const list = [pocket("a", []), turn("t"), pocket("b", [])];
    const sides = [
      { stepId: "a", side: 1, face: "top", up: "top", front: "front", stretch: 0, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] },
      { stepId: "t", side: 2, face: "front", up: "front", front: "bottom", stretch: 1, lie: "stood on an edge", rotation: [[1, 0, 0], [0, 0, 1], [0, -1, 0]], turn: "tipped" },
      { stepId: "b", side: 2, face: "front", up: "front", front: "bottom", stretch: 1, lie: "stood on an edge", rotation: [[1, 0, 0], [0, 0, 1], [0, -1, 0]] },
    ] as unknown as StepSide[];
    expect(fileSide(list, sides, ["b"], [70, 50, 12])).toMatchObject({ side: 2, sideName: "Side 2", up: "front", onEdge: "front edge up", lie: "stood on an edge", size: { width: 70, depth: 12, thickness: 50 } });
    expect(fileSide(list, sides, ["a"], [70, 50, 12])).not.toHaveProperty("onEdge");
  });
});
