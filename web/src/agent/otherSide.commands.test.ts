// An agent and a part's other side: what project_get says of each shape's face and of what waits, where step_add and step_update put
// a step on the underside's shapes and what they refuse, what step_build and step_move say of a step that waits, what no side reaches,
// and the pictures. No window and no core: the core is a stand-in that numbers the sides as the real one does, the face now up
// changing with each turn that counts.

import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ asked: [] as string[], unreached: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    work: () => Promise.reject(new Error("no core in a test")),
    cancel: () => undefined,
    call: (method: string, project: { steps: { id: string; suppressed?: boolean; task: { type: string; about?: string } }[] }) => {
      mocks.asked.push(method);
      if (method === "projectToFile") return Promise.resolve("{}");
      if (method === "stepSides") {
        let stretch = 0;
        return Promise.resolve(
          project.steps.map((s) => {
            if (s.task.type === "turn" && !s.suppressed) stretch++;
            return { stepId: s.id, side: stretch + 1, sideName: `side ${stretch + 1}`, face: stretch % 2 === 1 ? "bottom" : "top", stretch, lie: null, rotation: stretch % 2 === 1 ? [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] : [[1, 0, 0], [0, 1, 0], [0, 0, 1]] };
          }),
        );
      }
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

// What no side reaches is asked of the core by the page's notes; here they answer from a stand-in.
vi.mock("../model/live", async (original) => ({
  ...(await original<typeof import("../model/live")>()),
  unreachedNotes: { ask: async () => null, get: () => mocks.unreached, failure: () => undefined },
}));

import type { Project, Step, Unreached } from "../core/types";
import { shapesAs } from "./check";
import { drawingSvg } from "./render";
import { bottomShapes, pocket, project as projectOf, topShapes, turn } from "../model/testParts";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

// Ids: 0 outline, 1 pocket and 2 through hole of the face first up; 3 outline, 4 recess and 5 through hole of the face underneath.
const TOP_POCKET = 1;
const RECESS = 4;

function app(steps: Step[], shapes = [...topShapes(), ...bottomShapes()]) {
  const project: Project = projectOf(steps, shapes);
  let state: AppState = { ...initial, ready: true, project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
const onTop = () => app([pocket("a", [TOP_POCKET]), turn("t1"), pocket("b", [RECESS])]);

async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}
const ids = (host: { now(): AppState }) => host.now().project.steps.map((s) => s.id);

beforeEach(() => {
  mocks.asked.length = 0;
  mocks.unreached = null;
});

describe("project_get of a part's two faces", () => {
  it("says each shape's face and the sides that have it up, once a turn counts", async () => {
    const got = await run(onTop(), "project_get");
    const by = new Map<number, any>(got.shapes.map((s: any) => [s.id, s]));
    expect(by.get(1)).toMatchObject({ face: "top", sides: [1] });
    expect(by.get(4)).toMatchObject({ face: "bottom", sides: [2] });
  });

  it("lists the underside's heights as the side that cuts them sees them, and counts them apart", async () => {
    const got = await run(onTop(), "project_get");
    const recess = got.shapes.find((s: any) => s.id === RECESS);
    // Thickness 12, the recess's top at 12 and floor at 8: from the face now up, 0 to 4 down.
    expect(recess).toMatchObject({ from: 0, to: 4 });
    expect(got.shapeCount).toBe(3);
    expect(got.models[0]).toMatchObject({ shapes: 3, undersideShapes: 3 });
    expect(got.models[0].fromOtherSide).toMatchObject({ sides: [2], says: "From side 2: a recess" });
  });

  it("says a step on the face now up has no wait, and one on the other face waits and why", async () => {
    const host = app([pocket("a", [RECESS]), turn("t1"), pocket("b", [TOP_POCKET])]);
    const got = await run(host, "project_get");
    const [a, , b] = got.steps;
    expect(a.waiting).toMatchObject({ shapesOnSides: [2] });
    expect(a.waiting.says).toBe("Its shapes are on side 2. No file until you drag it back or pick shapes of side 1.");
    expect(a.missing).toBe(a.waiting.says);
    expect(b.waiting).toMatchObject({ shapesOnSides: [1] });
    const fine = await run(onTop(), "project_get");
    expect(fine.steps.every((s: any) => s.waiting === undefined)).toBe(true);
  });

  it("says no face, side or wait of a list with no turn, and what no side reaches only where a turn counts", async () => {
    mocks.unreached = { model: 1, from: ["top", "bottom"], byFaces: true, area: 40, faces: [{ face: 6, area: 40, at: [20, 30], low: 4, high: 8 }] };
    const none = await run(app([pocket("a", [TOP_POCKET])], topShapes()), "project_get");
    expect(JSON.stringify(none)).not.toMatch(/"face":|"sides":|undersideShapes|fromOtherSide|noSideReaches|waiting/);
  });

  it("says what no side reaches of a part, with one sentence of what it is", async () => {
    mocks.unreached = { model: 1, from: ["top", "bottom"], byFaces: true, area: 40.1234, faces: [{ face: 6, area: 40.1234, at: [20, 30], low: 4, high: 8 }] } satisfies Unreached;
    const got = await run(onTop(), "project_get");
    const said = got.models[0].noSideReaches;
    expect(said).toMatchObject({ count: 1, area: 40.123, faces: [{ label: "Face 7", faceOfFile: 6, at: { x: 20, y: 30 }, lowMm: 4, highMm: 8, area: 40.123 }] });
    expect(said.says).toContain("not from what the steps cut");
    expect(said.says).toContain("files are still given");
    mocks.unreached = { model: 1, from: ["top"], byFaces: true, area: 0, faces: [] };
    expect((await run(onTop(), "project_get")).models[0].noSideReaches).toBeUndefined();
  });
});

describe("step_add on a part's two faces", () => {
  it("puts a step on the underside's shapes after the turn, and on the top's before it", async () => {
    const host = onTop();
    const under = await run(host, "step_add", { type: "pocket", shapeIds: [RECESS] });
    expect(ids(host).slice(0, 3)).toEqual(["a", "t1", "b"]);
    expect(under.step.side).toBe(2);
    expect(under.step.waiting).toBeUndefined();
    const top = await run(host, "step_add", { type: "pocket", shapeIds: [TOP_POCKET] });
    // Before the turn, as the page puts a step of the first side.
    expect(ids(host).indexOf(top.step.id)).toBe(1);
    expect(top.step.side).toBe(1);
  });

  it("keeps the place an agent names, and then says plainly that the step waits and why", async () => {
    const host = onTop();
    const said = await run(host, "step_add", { type: "pocket", shapeIds: [RECESS], after: "a" });
    expect(ids(host)[1]).toBe(said.step.id);
    expect(said.step.waiting).toMatchObject({ shapesOnSides: [2] });
    expect(said.step.waiting.says).toContain("Its shapes are on side 2");
    expect(said.step.missing).toBe(said.step.waiting.says);
  });

  it("refuses a kind the core does not build on a part's shapes after a turn, in its words, and shapes of two faces", async () => {
    const host = onTop();
    const facing = await run(host, "step_add", { type: "facing", shapeIds: [RECESS] });
    expect(facing.refused).toBe("A step of this kind on the part's shapes after a turn is not built yet: draw the shapes, or move the step above the turn.");
    expect((await run(host, "step_add", { type: "pocket", shapeIds: [TOP_POCKET, RECESS] })).refused).toContain("a step holds shapes of one face");
    expect(host.now().project.steps).toHaveLength(3);
  });

  it("takes drawn shapes beside the underside's as the page does: refused for a kind that is tied to the part, one step on the side that has the underside up for the rest", async () => {
    const host = onTop();
    const design = host.now().project.design!;
    const drawn = Math.max(...design.regions.map((r) => r.id)) + 1;
    host.apply({ type: "updateProject", update: (p) => ({ ...p, design: { ...p.design!, regions: [...p.design!.regions, { id: drawn, layer: 0, outer: [[1, 1], [5, 1], [5, 5], [1, 5]], holes: [] }] } }) });
    const mixed = await run(host, "step_add", { type: "pocket", shapeIds: [drawn, RECESS] });
    expect(mixed.refused).toContain("not in one operation");
    expect((await run(host, "step_update", { id: "a", shapeIds: [drawn, RECESS] })).refused).toContain("not in one operation");
    // Facing is not tied to the part: drawn shapes with the underside's are refused as the underside's alone are, after a turn.
    expect((await run(host, "step_add", { type: "facing", shapeIds: [drawn, RECESS] })).refused).toContain("not built yet");
    // Drawn shapes alone are cut from whichever side is up: the end of the list; with the face first up's, on side 1 as the page puts it.
    expect((await run(host, "step_add", { type: "facing", shapeIds: [drawn, TOP_POCKET] })).step.side).toBe(1);
    expect(host.now().project.steps).toHaveLength(4);
  });

  it("is what it was for a list with no turn", async () => {
    const host = app([pocket("a", [TOP_POCKET])], topShapes());
    await run(host, "step_add", { type: "facing", shapeIds: [TOP_POCKET] });
    expect(ids(host)).toHaveLength(2);
  });
});

describe("stock_set on a part with underside shapes", () => {
  it("carries their heights with the new thickness in the same change, so that the next build reads them true", async () => {
    const host = onTop();
    const floors = () => host.now().project.design!.regions.filter((r) => r.feature?.key.startsWith("bottom:")).map((r) => r.feature!.floor);
    const before = floors();
    await run(host, "stock_set", { thickness: 15 });
    expect(host.now().project.base.thickness).toBe(15);
    expect(floors()).toEqual(before.map((f) => f + 3));
  });
});

describe("step_update, step_build and step_move on a step that waits", () => {
  it("makes a step wait when it is given shapes of the face not up where it stands, and refuses a kind the core does not take", async () => {
    const host = onTop();
    const said = await run(host, "step_update", { id: "a", shapeIds: [RECESS] });
    expect(said.step.waiting).toMatchObject({ shapesOnSides: [2] });
    expect((await run(host, "step_update", { id: "a", shapeIds: [TOP_POCKET, RECESS] })).refused).toContain("one face");
  });

  it("builds no file for a step that waits, and does not ask the core", async () => {
    const host = app([pocket("a", [RECESS]), turn("t1")]);
    const said = await run(host, "step_build", { id: "a" });
    expect(said.refused).toBe("Its shapes are on side 2. No file until you drag it back or pick shapes of side 1.");
    expect(mocks.asked.filter((m) => m !== "stepSides")).toEqual([]);
  });

  it("lists the steps that wait after a move across the turn", async () => {
    const host = onTop();
    const moved = await run(host, "step_move", { id: "b", index: 0 });
    expect(moved.waiting).toEqual([{ id: "b", name: "b", says: "Its shapes are on side 2. No file until you drag it back or pick shapes of side 1." }]);
    const back = await run(host, "step_move", { id: "b", index: 2 });
    expect(back.waiting).toBeUndefined();
  });
});

describe("the pictures and the check", () => {
  it("draws the underside's shapes dashed with an arrow, and says so; a drawing with none is as it was", () => {
    const both = drawingSvg(projectOf([], [...topShapes(), ...bottomShapes()]), 600, initial.lists);
    expect(both.svg).toContain('stroke-dasharray="5 3"');
    expect(both.svg).toContain(">↓4</text>");
    expect(both.svg).toContain("dashed ↓");
    const top = drawingSvg(projectOf([], topShapes()), 600, initial.lists);
    expect(top.svg).not.toContain("dasharray");
    expect(top.svg).not.toContain("↓");
  });

  it("leaves the underside's shapes out of what the check says of a part's shapes", () => {
    const judged = (shape: number) => ({ shape, kind: "area", verdict: "notCut" }) as never;
    const said = shapesAs([judged(1), judged(4)], projectOf([], [...topShapes(), ...bottomShapes()]));
    expect(said.notCutOrPartlyCut).toBe(1);
  });
});
