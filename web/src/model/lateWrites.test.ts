// A part's shapes that come from the core late, through the app's own
// reducer: what the user did while the core worked stays done, and the
// shapes fit the part as it then is.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, FoundShape, PlacedModel, Ring, Tool } from "../core/types";
import { featureMargin, shapesOf, withFeatures } from "./features";
import { liftedTo, movedBy, removeModel, stoodOn, withModel } from "./place";
import { rewriteShapes, type Writing } from "./rewrite";
import { newProject, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });

/** The made-up core's shapes of a part placed as `model` says: its outline, and an open area 10 mm square at its corner, keyed by the side that is up. */
function shapesFor(model: PlacedModel, margin: number): FoundShape[] {
  const [x, y] = model.at;
  const [w, h] = (model.turn ?? 0) % 180 === 0 ? [model.size[0], model.size[1]] : [model.size[1], model.size[0]];
  const lift = model.lift ?? 0;
  return [
    { outer: square(x, y, x + w, y + h), holes: [], feature: { model: model.id, key: `outline@${model.up}`, kind: "outline", floor: lift } },
    { outer: square(x, y, x + 10, y + 10), holes: [], feature: { model: model.id, key: `area@${model.up}`, kind: "area", floor: lift + 6, open: margin } },
  ];
}

/** The app with a project open that has the part with its shapes (1, 2), a core that answers when it is told to, and the app's own reducer. */
function opened() {
  const design: Design = withFeatures({ sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(150, 10, 190, 40), holes: [] }], models: [part()] }, 1, shapesFor(part(), 6), []);
  let state: AppState = reducer(initial, {
    type: "loaded",
    tools: [],
    lists: {},
    home: "browser",
    machine: initial.machine,
    defaults: initial.defaults,
    project: { ...newProject("Bracket"), design },
    projects: [],
    folders: [],
    route: null,
  } as Action);
  const apply = (action: Action) => (state = reducer(state, action));
  let answer: () => void = () => undefined;
  const to: Writing = {
    project: () => state.project,
    margin: () => featureMargin(state.tools),
    // The core works until it is told to answer.
    find: (model, margin) => new Promise((resolve) => (answer = () => resolve(shapesFor(model, margin)))),
    change: async (update) => apply({ type: "editDrawing", update }).project,
  };
  return { now: () => state, apply, to, answer: () => answer() };
}
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const edit = (change: (design: Design) => Design): Action => ({ type: "editDrawing", update: (p) => ({ ...p, design: change(p.design!) }) });

describe("shapes that come from the core late", () => {
  it("are lifted with the part when it was lifted meanwhile, and keep the margin they were asked with when the tool list changed", async () => {
    const app = opened();
    const writing = rewriteShapes(app.to, 1, (m) => stoodOn(m, "-z"));
    await settle();
    app.apply(edit((d) => withModel(d, 1, (m) => liftedTo(m, 3))));
    app.apply({ type: "setTools", tools: [{ id: "big", name: "Big", kind: "flat_end", diameter: 10, shankDiameter: 10, cutting: [] } as unknown as Tool] });
    app.answer();
    expect(await writing).toMatchObject({ how: "written", shapes: 2 });
    const design = app.now().project.design!;
    expect(design.models![0]).toMatchObject({ up: "-z", lift: 3 });
    const area = shapesOf(design, 1).find((r) => r.feature?.key === "area@-z")!;
    expect(area.feature).toMatchObject({ floor: 9, open: 6 });
    // The lift, then the side: two steps to undo.
    expect(app.now().undo.length).toBe(2);
  });

  it("go to where an undo put the part while they were worked out, as a step of their own", async () => {
    const app = opened();
    app.apply(edit((d) => withModel(d, 1, (m) => movedBy(m, 30, 0))));
    const writing = rewriteShapes(app.to, 1, (m) => stoodOn(m, "-z"));
    await settle();
    app.apply({ type: "undoDrawing" });
    expect(app.now().project.design!.models![0].at).toEqual([20, 30]);
    app.answer();
    expect((await writing).how).toBe("written");
    const model = app.now().project.design!.models![0];
    expect(model).toMatchObject({ up: "-z", at: [20, 30] });
    expect(shapesOf(app.now().project.design!, 1).find((r) => r.feature?.key === "outline@-z")!.outer).toEqual(square(20, 30, 100, 90));
    expect(app.now().undo.length).toBe(1);
    expect(app.now().redo.length).toBe(0);
    // Undone, the part is as it was before the side was changed, with its shapes.
    app.apply({ type: "undoDrawing" });
    expect(app.now().project.design!.models![0].up).toBe("+z");
    expect(shapesOf(app.now().project.design!, 1).map((r) => r.id)).toEqual([1, 2]);
  });

  it("keep a shape that a step made meanwhile uses, lost, and the step keeps it", async () => {
    const app = opened();
    const writing = rewriteShapes(app.to, 1, (m) => stoodOn(m, "-z"));
    await settle();
    app.apply({ type: "updateProject", update: (p) => ({ ...p, steps: [{ ...newStep("pocket", [2], [], p.setup), id: "s" }] }) });
    app.answer();
    expect(await writing).toMatchObject({ how: "written", lost: [2] });
    expect(app.now().project.steps[0].regionIds).toEqual([2]);
    expect(shapesOf(app.now().project.design!, 1).find((r) => r.id === 2)?.feature?.lost).toBe(true);
  });

  it("fit a part that was taken away and placed again with the same id from the same file: they are carried to where it now lies", async () => {
    const app = opened();
    const writing = rewriteShapes(app.to, 1, (m) => stoodOn(m, "-z"));
    await settle();
    app.apply({ type: "editDrawing", update: (p) => removeModel(p, 1) });
    // Placed again elsewhere, with its shapes, under the same id.
    const again = part({ at: [100, 60] });
    app.apply(edit((d) => withFeatures({ ...d, models: [again] }, 1, shapesFor(again, 6), [])));
    app.answer();
    expect((await writing).how).toBe("written");
    const design = app.now().project.design!;
    expect(design.models![0]).toMatchObject({ up: "-z", at: [100, 60] });
    expect(shapesOf(design, 1).find((r) => r.feature?.key === "outline@-z")!.outer).toEqual(square(100, 60, 180, 120));
  });
});
