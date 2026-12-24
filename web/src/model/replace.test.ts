// A new version of a part's file, with a reader, a store and a core that
// are made up, and through the app's own reducer for undo.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, FoundShape, PlacedModel, Project, Ring, Step } from "../core/types";
import { missingFor, newProject, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { near, shapesOf, withFeatures, withMatched, isMatching } from "./features";
import { withModel, movedBy, stoodOn, turnedTo } from "./place";
import type { ReadPart } from "./reader";
import { carriedPlacement, partWords, replaceModel, replacedWords, type Replacing } from "./replace";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const OLD = "a".repeat(64);
const NEW = "b".repeat(64);
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: OLD, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });
const shape = (key: string, outer: Ring, extra: Partial<Feature> = {}): FoundShape => ({ outer, holes: [], feature: { model: 1, key, kind: "area", floor: 7, ...extra } });

/** The old part's shapes: the outline, a pocket, and a slot the new file has not. */
const oldShapes = (): FoundShape[] => [shape("outline@0", square(20, 30, 100, 90), { kind: "outline", floor: 0 }), shape("area@pocket", square(40, 40, 60, 60), { top: 12 }), shape("area@slot", square(70, 40, 80, 50), { top: 12 })];
/** The new file's: the outline as it was, the pocket made deeper, and a new hole. */
const newShapes = (): FoundShape[] => [shape("outline@0", square(20, 30, 100, 90), { kind: "outline", floor: 0 }), shape("area@pocket", square(40, 40, 60, 60), { top: 12, floor: 4 }), shape("area@hole", square(85, 70, 90, 75), { floor: 0, top: 12 })];
const readPart = (size: [number, number, number] = [80, 60, 12], bodies = 1): ReadPart => ({ triangles: new Float32Array(9 * bodies), size, bodies, kinds: {}, ...(bodies > 1 ? { starts: Array.from({ length: bodies }, (_, i) => i) } : {}) });

/** A project with the part and its shapes, a step on the pocket and one on the slot, and a drawn square (0). */
function opened(models: PlacedModel[] = [part()]): Project {
  const drawn: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(150, 10, 190, 40), holes: [] }], models };
  let design = drawn;
  for (const model of models) design = withFeatures(design, model.id, oldShapes().map((s) => ({ ...s, feature: { ...s.feature, model: model.id } })), []);
  const blank = newProject("Bracket");
  const pocket = { ...newStep("pocket", [2], [], blank.setup), id: "pocket", task: { ...newStep("pocket", [], [], blank.setup).task, fromModel: {} } } as Step;
  const slot = { ...newStep("pocket", [3], [], blank.setup), id: "slot" } as Step;
  return { ...blank, design, steps: [pocket, slot] };
}

/** A made-up world: a store, a reader, a core whose refitting moves the part by (−5, 0) and whose matching goes by key. */
function world(
  start: Project,
  options: { readFails?: string; part?: ReadPart; meanwhile?: (p: Project) => Project; noOld?: boolean; oldFails?: string; refit?: (placed: PlacedModel) => PlacedModel; matches?: unknown; shapes?: () => FoundShape[] } = {},
) {
  const state = { open: start, kept: [] as string[], looked: [] as string[], changes: 0, carried: [] as string[][] };
  const to: Replacing = {
    fingerprintOf: async (bytes) => String.fromCharCode(bytes[0]).repeat(64),
    read: async () => {
      if (options.readFails) throw new Error(options.readFails);
      return options.part ?? readPart();
    },
    keep: async (model) => void state.kept.push(model.fingerprint),
    lookAgain: (fingerprint) => void state.looked.push(fingerprint),
    partOf: async () => {
      if (options.oldFails) throw new Error(options.oldFails);
      return options.noOld ? undefined : readPart();
    },
    refit: async (placed) => (options.refit ? options.refit(placed) : { ...placed, at: [placed.at[0] - 5, placed.at[1]] }),
    features: async (_part, placed) => {
      if (options.meanwhile) state.open = options.meanwhile(state.open);
      return { shapes: (options.shapes ?? newShapes)().map((s) => ({ ...s, feature: { ...s.feature, model: placed.id } })), notes: ["A round hole 5 mm wide at (87.5, 72.5) lies closed inside the part: it is not reached."], unreached: 12 };
    },
    match: async (old, found) => (options.matches as (number | null)[]) ?? old.map((o) => {
      const j = found.findIndex((f) => f.feature.key === o.feature.key);
      return j < 0 ? null : j;
    }),
    // As the core: by key, else the new area at the same floor.
    carryLevels: async (picked, old, found) => {
      state.carried.push(picked);
      return picked.map((key) => (found.some((a) => a.key === key) ? key : (found.find((a) => a.floor === old.find((o) => o.key === key)?.floor)?.key ?? key)));
    },
    project: () => state.open,
    change: async (update) => {
      const next = update(state.open);
      if (next !== state.open) state.changes++;
      state.open = next;
      return state.open;
    },
  };
  return { to, state };
}
const file = (text = "b part") => ({ name: "bracket-v2.step", bytes: new TextEncoder().encode(text) });

describe("a new version of a part's file", () => {
  it("makes the part of it in one step, placed by the core, its shapes matched to the old: kept, changed, new, lost in a step", async () => {
    const { to, state } = world(opened());
    const replaced = await replaceModel(file(), 1, to);
    expect(replaced.how).toBe("replaced");
    expect(state.changes).toBe(1);
    expect(state.kept).toEqual([NEW]);
    const model = state.open.design!.models![0];
    expect(model).toMatchObject({ fingerprint: NEW, name: "bracket-v2.step", at: [15, 30], up: "+z" });
    const shapes = shapesOf(state.open.design!, 1);
    // The outline and the pocket keep their ids, 1 and 2; the hole is new, 4, above the largest; the slot, which a step uses, is kept lost.
    expect(shapes.map((r) => [r.id, r.feature!.key, r.feature!.lost ?? false])).toEqual([
      [1, "outline@0", false],
      [2, "area@pocket", false],
      [4, "area@hole", false],
      [3, "area@slot", true],
    ]);
    // The pocket is cut as the new file has it: deeper.
    expect(shapes[1].feature?.floor).toBe(4);
    if (replaced.how !== "replaced") return;
    // The pocket, which a step holds, is cut deeper: changed in a step.
    expect(replaced.what).toEqual({ changed: [2], inSteps: [2], same: [1], added: [4], lost: [3], gone: [] });
    expect(replaced.text).toBe("bracket-v2.step: its box moved (-5, 0) mm · 1 shape changed · 1 changed in steps · 1 new · 1 lost in steps.");
    expect(replaced.notes).toHaveLength(1);
    expect(replaced.unreached).toBe(12);
    // What failed of the new file before in this visit is asked for again.
    expect(state.looked).toEqual([NEW]);
    // The step that held the slot is not ready until the lost shape is taken out; the pocket's step holds its shape, deeper.
    expect(missingFor(state.open.steps[1], state.open.design)).toBe("Shape 3 is lost from the part. Take it out first.");
    expect(state.open.steps[0].regionIds).toEqual([2]);
  });

  it("takes away an old shape that no step uses and that the new file has not", async () => {
    const start = opened();
    const { to, state } = world({ ...start, steps: [start.steps[0]] });
    const replaced = await replaceModel(file(), 1, to);
    expect(replaced.how === "replaced" && replaced.what.gone).toEqual([3]);
    expect(shapesOf(state.open.design!, 1).some((r) => r.id === 3)).toBe(false);
  });

  it("changes nothing for the part's own file, and says so", async () => {
    const { to, state } = world(opened());
    expect(await replaceModel(file("a part"), 1, to)).toEqual({ how: "same", text: "bracket-v2.step is the file the part is of already: nothing changed." });
    expect(state.changes).toBe(0);
  });

  it("changes nothing for a file that cannot be read, a flat part, or a part that is not there", async () => {
    await expect(replaceModel(file(), 1, world(opened(), { readFails: "importStep: failed to read STEP data" }).to)).rejects.toThrow("bracket-v2.step could not be read as a STEP file: failed to read STEP data");
    const flat = world(opened(), { part: readPart([80, 60, 0]) });
    await expect(replaceModel(file(), 1, flat.to)).rejects.toThrow("bracket-v2.step cannot be placed: it is flat");
    expect(flat.state.changes).toBe(0);
    await expect(replaceModel(file(), 7, world(opened()).to)).rejects.toThrow("There is no part 7.");
  });

  it("changes nothing for a matching that is no answer to the shapes", async () => {
    for (const matches of [[0, 1], [0, 1, 9], "no"]) {
      const { to, state } = world(opened(), { matches });
      await expect(replaceModel(file(), 1, to)).rejects.toThrow("The core's matching");
      expect(state.changes).toBe(0);
    }
  });

  it("keeps the body where the new file has it, and is all of the file where it has not, which is said", async () => {
    const two = world(opened([part({ body: 1 })]), { part: readPart([80, 60, 12], 2) });
    const kept = await replaceModel(file(), 1, two.to);
    expect(two.state.open.design!.models![0].body).toBe(1);
    expect(kept.text).not.toContain("bodies");
    const one = world(opened([part({ body: 1 })]), { part: readPart([80, 60, 12], 1) });
    const all = await replaceModel(file(), 1, one.to);
    expect("body" in one.state.open.design!.models![0]).toBe(false);
    expect(all.text).toContain("The new file has one body: the part is all of it.");
  });

  it("places the part by the corner of its box where the old file is not here to refit it by, and says so", async () => {
    const { to, state } = world(opened(), { noOld: true });
    const replaced = await replaceModel(file(), 1, to);
    expect(state.open.design!.models![0].at).toEqual([20, 30]);
    expect(replaced.text).toBe("bracket-v2.step: 1 shape changed · 1 changed in steps · 1 new · 1 lost in steps. The old file, bracket.step, is not here: the part is placed by the corner of its box.");
  });

  it("changes nothing where the core cannot place the new file, or the old file is here and cannot be read, saying what failed", async () => {
    const failing = world(opened(), {
      refit: () => {
        throw new Error("Internal error: the old body has no triangles.");
      },
    });
    await expect(replaceModel(file(), 1, failing.to)).rejects.toThrow("bracket-v2.step was not brought in: the core could not place it as the old file lay: Internal error: the old body has no triangles.");
    expect(failing.state.changes).toBe(0);
    const unread = world(opened(), { oldFails: "importStep: failed to read STEP data" });
    await expect(replaceModel(file(), 1, unread.to)).rejects.toThrow("the part's present file, bracket.step, could not be read to place the new one by: importStep: failed to read STEP data.");
    expect(unread.state.changes).toBe(0);
  });

  it("says when the part grew or was put elsewhere", async () => {
    const { to } = world(opened(), { refit: (placed) => ({ ...placed, at: [placed.at[0] - 10, placed.at[1]], size: [90, 60, 13] }) });
    const replaced = await replaceModel(file(), 1, to);
    expect(replaced.text).toMatch(/^bracket-v2\.step: part now 90 × 60 × 13 mm · its box moved \(-10, 0\) mm · 1 shape changed/);
  });

  it("is carried to where the part was moved or turned while the core worked", async () => {
    const meanwhile = (p: Project) => ({ ...p, design: withModel(p.design!, 1, (m) => turnedTo(movedBy(m, 10, 0), 90)) });
    const { to, state } = world(opened(), { meanwhile });
    expect((await replaceModel(file(), 1, to)).how).toBe("replaced");
    const model = state.open.design!.models![0];
    expect(model.turn).toBe(90);
    // The refit's (−5, 0), carried the same way: the box's middle went from (60, 60) to (70, 60) and was turned a quarter, so the new
    // box's middle, 5 to the left of the old one's, is 5 below it: (70, 55), and the box, 60 by 80 turned, has its corner at (40, 15).
    expect(model.at[0]).toBeCloseTo(40, 9);
    expect(model.at[1]).toBeCloseTo(15, 9);
  });

  it("is dropped where the part was stood on another side, replaced, or taken away meanwhile, with the file kept", async () => {
    for (const meanwhile of [
      (p: Project) => ({ ...p, design: { ...p.design!, models: p.design!.models!.map((m) => stoodOn(m, "-z")) } }),
      (p: Project) => ({ ...p, design: { ...p.design!, models: p.design!.models!.map((m) => ({ ...m, fingerprint: "c".repeat(64) })) } }),
      (p: Project) => ({ ...p, design: { ...p.design!, models: [] } }),
    ]) {
      const { to, state } = world(opened(), { meanwhile });
      const replaced = await replaceModel(file(), 1, to);
      expect(replaced.how).toBe("dropped");
      expect(replaced.text).toContain("the part was changed meanwhile: it was not replaced");
      expect(state.kept).toEqual([NEW]);
    }
  });

  it("is refused at a small size where the new file is read too coarsely to give every body, so that none is taken for another", async () => {
    // Three bodies, the first thin: read for a tenth of the size it is left out, and the second and third are counted first and second.
    const read = (scale: number | undefined, bodies = 3) => readPart([8, 6, 1.2], scale === 0.1 ? bodies : 3);
    for (const body of [1, undefined]) {
      const { to, state } = world(opened([part({ scale: 0.1, body })]));
      const asked: (number | undefined)[] = [];
      const coarse: Replacing = { ...to, read: async (of) => (asked.push(of.scale), read(of.scale, 2)) };
      await expect(replaceModel(file(), 1, coarse)).rejects.toThrow("bracket-v2.step cannot be brought in at 10% of its size: read for so small a part, not every body of it is there. Make the part larger first.");
      expect([state.changes, state.kept]).toEqual([0, []]);
      expect(state.open.design!.models![0]).toMatchObject({ fingerprint: OLD, scale: 0.1 });
      // All there: replaced, of the body it was.
      const fine = world(opened([part({ scale: 0.1, body })]));
      expect((await replaceModel(file(), 1, { ...fine.to, read: async (of) => read(of.scale) })).how).toBe("replaced");
      expect(fine.state.open.design!.models![0].body).toBe(body);
    }
  });

  it("replaces only the part asked for, where two are of one file", async () => {
    const { to, state } = world(opened([part(), part({ id: 2, at: [120, 80] })]));
    await replaceModel(file(), 2, to);
    expect(state.open.design!.models!.map((m) => m.fingerprint)).toEqual([OLD, NEW]);
    expect(shapesOf(state.open.design!, 1).every((r) => r.feature!.key !== "area@hole")).toBe(true);
  });

  it("of two at once, the second is dropped: the part it was asked about is of another file by then", async () => {
    const start = opened();
    const one = world(start);
    const [a, b] = [replaceModel(file(), 1, one.to), replaceModel(file("c part"), 1, one.to)];
    const results = await Promise.all([a, b]);
    expect(results.map((r) => r.how).sort()).toEqual(["dropped", "replaced"]);
    expect(one.state.changes).toBe(1);
  });
});

describe("the levels a step picks of the part's outline, through a new version of the file", () => {
  const area = (key: string, floor: number, outer: Ring) => ({ key, outer, floor, top: 12 });
  const withAreas = (shapes: FoundShape[], areas: ReturnType<typeof area>[]): FoundShape[] =>
    shapes.map((s) => (s.feature.kind === "outline" ? { ...s, feature: { ...s.feature, areas } } : s));
  /** The project with the outline's two levels, and a pocket on the outline that picks the lower one. */
  function levelled(): Project {
    const start = opened();
    const design = withFeatures(start.design!, 1, withAreas(oldShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area("area@low", 5, square(60, 30, 100, 90))]), start.steps);
    const blank = newStep("pocket", [], [], start.setup);
    const onOutline = { ...blank, id: "levels", regionIds: [1], task: { ...blank.task, fromModel: { levels: { "1": ["area@low"] } } } } as Step;
    return { ...start, design, steps: [...start.steps, onOutline] };
  }
  const levelsOf = (project: Project) => (project.steps.find((j) => j.id === "levels")!.task as { fromModel?: { levels?: unknown } }).fromModel?.levels;

  it("keeps a level the new file has by its key", async () => {
    const { to, state } = world(levelled(), { shapes: () => withAreas(newShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area("area@low", 5, square(60, 30, 100, 90))]) });
    expect((await replaceModel(file(), 1, to)).how).toBe("replaced");
    expect(levelsOf(state.open)).toEqual({ "1": ["area@low"] });
  });

  it("carries a level to the new key the core matches it to, and keeps one it does not find, lost", async () => {
    const { to, state } = world(levelled(), { shapes: () => withAreas(newShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area("area@low2", 5, square(60, 30, 100, 90))]) });
    await replaceModel(file(), 1, to);
    expect(state.carried).toEqual([["area@high"], ["area@low"]]);
    expect(levelsOf(state.open)).toEqual({ "1": ["area@low2"] });

    const { to: again, state: there } = world(levelled(), { shapes: () => withAreas(newShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area("area@deep", 3, square(60, 30, 100, 90))]) });
    await replaceModel(file(), 1, again);
    expect(levelsOf(there.open)).toEqual({ "1": ["area@low"] });
  });

  it("carries the levels picked when the change is made, not those picked when the file was brought", async () => {
    // While the file is read, the pocket is changed to pick the higher level instead.
    const meanwhile = (p: Project): Project => ({
      ...p,
      steps: p.steps.map((j) => (j.id === "levels" ? ({ ...j, task: { ...j.task, fromModel: { levels: { "1": ["area@high"] } } } } as Step) : j)),
    });
    const { to, state } = world(levelled(), { meanwhile, shapes: () => withAreas(newShapes(), [area("area@high2", 9, square(20, 30, 60, 90)), area("area@low2", 5, square(60, 30, 100, 90))]) });
    expect((await replaceModel(file(), 1, to)).how).toBe("replaced");
    expect(levelsOf(state.open)).toEqual({ "1": ["area@high2"] });
  });

  it("carries a level now split by height to every piece, with what was typed for it on each", async () => {
    const [near, far] = ["area@low/p@70,60", "area@low/p@90,60"];
    const start = levelled();
    const typed = { ...start, steps: start.steps.map((j) => (j.id === "levels" ? ({ ...j, task: { ...j.task, fromModel: { levels: { "1": ["area@low"] }, levelCuts: { "1": { "area@low": { depth: 3 } } } } } } as Step) : j)) };
    const { to, state } = world(typed, { shapes: () => withAreas(newShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area(near, 5, square(60, 30, 80, 90)), area(far, 5, square(80, 30, 100, 90))]) });
    // As the core gives it: every piece of the old key.
    to.carryLevels = async (picked) => picked.flatMap((key) => (key === "area@low" ? [near, far] : [key]));
    expect((await replaceModel(file(), 1, to)).how).toBe("replaced");
    const tie = (state.open.steps.find((j) => j.id === "levels")!.task as { fromModel?: { levels?: unknown; levelCuts?: unknown } }).fromModel;
    expect(tie?.levels).toEqual({ "1": [near, far] });
    expect(tie?.levelCuts).toEqual({ "1": { [near]: { depth: 3 }, [far]: { depth: 3 } } });
  });

  it("keeps a piece picked, and what was typed for it, where the core does not carry it: never to the floor whole again", async () => {
    // The old file had the floor split; the new one has it whole, as area@low. The core carries no piece to a larger area: each
    // piece comes back as it was, and so stays in the step, lost, rather than going to the whole floor.
    const [near, far] = ["area@low/p@70,60", "area@low/p@90,60"];
    const start = levelled();
    const pieces = [area("area@high", 9, square(20, 30, 60, 90)), area(near, 5, square(60, 30, 80, 90)), area(far, 5, square(80, 30, 100, 90))];
    const split = { ...start, design: { ...start.design!, regions: start.design!.regions.map((r) => (r.feature?.kind === "outline" ? { ...r, feature: { ...r.feature, areas: pieces } } : r)) } };
    const typed = { ...split, steps: split.steps.map((j) => (j.id === "levels" ? ({ ...j, task: { ...j.task, fromModel: { levels: { "1": [near] }, levelCuts: { "1": { [near]: { depth: 3 } } } } } } as Step) : j)) };
    const { to, state } = world(typed, { shapes: () => withAreas(newShapes(), [area("area@high", 9, square(20, 30, 60, 90)), area("area@low", 5, square(60, 30, 100, 90))]) });
    to.carryLevels = async (picked) => picked;
    expect((await replaceModel(file(), 1, to)).how).toBe("replaced");
    const tie = (state.open.steps.find((j) => j.id === "levels")!.task as { fromModel?: { levels?: unknown; levelCuts?: unknown } }).fromModel;
    expect(tie?.levels).toEqual({ "1": [near] });
    expect(tie?.levelCuts).toEqual({ "1": { [near]: { depth: 3 } } });
  });

  it("asks nothing of the core for a part without levels", async () => {
    const { to, state } = world(opened());
    await replaceModel(file(), 1, to);
    expect(state.carried).toEqual([]);
  });
});

describe("a replacement through the app's reducer", () => {
  function app(project: Project) {
    let state: AppState = reducer(initial, { type: "loaded", tools: [], lists: {}, home: "browser", machine: initial.machine, defaults: initial.defaults, project, projects: [], folders: [], route: null } as Action);
    const apply = (action: Action) => (state = reducer(state, action));
    return { now: () => state, apply };
  }

  it("is undone and done again whole: the old part with its shapes, the steps' shapes as they were", async () => {
    const start = opened();
    const host = app(start);
    const { to } = world(start);
    const live: Replacing = { ...to, project: () => host.now().project, change: async (update) => host.apply({ type: "editDrawing", update }).project };
    await replaceModel(file(), 1, live);
    const replaced = host.now().project.design;
    expect(host.now().undo.length).toBe(1);
    host.apply({ type: "undoDrawing" });
    expect(host.now().project.design).toBe(start.design);
    expect(host.now().project.steps.map((s) => s.regionIds)).toEqual([[2], [3]]);
    host.apply({ type: "redoDrawing" });
    expect(host.now().project.design).toBe(replaced);
  });

  it("undone while a step made since holds a new shape: that step goes, as a step made since does whose shapes are gone", async () => {
    const start = opened();
    const host = app(start);
    const { to } = world(start);
    await replaceModel(file(), 1, { ...to, project: () => host.now().project, change: async (update) => host.apply({ type: "editDrawing", update }).project });
    host.apply({ type: "updateProject", update: (p) => ({ ...p, steps: [...p.steps, { ...newStep("drill", [4], p.steps, p.setup), id: "drill" }] }) });
    host.apply({ type: "undoDrawing" });
    expect(host.now().project.steps.map((s) => s.id)).toEqual(["pocket", "slot"]);
  });
});

describe("writing a part's shapes matched to a new file's", () => {
  const design = () => opened().design!;

  it("gives a new shape that two old shapes name to the first of them, the other not found again", () => {
    // The outline and the old pocket both name the new outline; the slot names the new pocket.
    const { design: after, what } = withMatched(design(), 1, [0, 0, 1], newShapes(), [{ regionIds: [2] }]);
    expect(shapesOf(after, 1).map((r) => [r.id, r.feature!.key, r.feature!.lost ?? false])).toEqual([
      [1, "outline@0", false],
      [3, "area@pocket", false],
      [4, "area@hole", false],
      [2, "area@pocket", true],
    ]);
    expect(what).toMatchObject({ added: [4], lost: [2], gone: [] });
  });

  it("knows an answer of the matching from what is none", () => {
    expect(isMatching([0, null, 2], 3, 3)).toBe(true);
    expect(isMatching([0, null], 3, 3)).toBe(false);
    expect(isMatching([0, null, 3], 3, 3)).toBe(false);
    expect(isMatching([0, -1, 1], 3, 3)).toBe(false);
    expect(isMatching([0.5, 1, 2], 3, 3)).toBe(false);
    expect(isMatching(null, 0, 0)).toBe(false);
  });

  it("says in short facts what changed", () => {
    expect(replacedWords("v2.step", { changed: [1, 2], inSteps: [2], same: [], added: [5], lost: [3], gone: [4] })).toBe("v2.step: 2 shapes changed · 1 changed in steps · 1 new · 1 lost in steps · 1 gone.");
    expect(replacedWords("v2.step", { changed: [], inSteps: [], same: [1], added: [], lost: [], gone: [] })).toBe("v2.step: its shapes as they were.");
    expect(replacedWords("v2.step", { changed: [], inSteps: [], same: [1], added: [], lost: [], gone: [] }, ["part now 81 × 60 × 12 mm"])).toBe("v2.step: part now 81 × 60 × 12 mm · its shapes as they were.");
  });

  it("tells a shape that did not change from one that did within a thousandth of a millimetre, its heights and numbers too", () => {
    const start = design();
    const old = shapesOf(start, 1).map(({ outer, holes, feature }) => ({ outer, holes, feature: feature! }));
    // The last digits of a float after a move or a turn: the same.
    const nudged = old.map((s) => ({ ...s, outer: s.outer.map(([x, y]) => [x + 3e-9, y - 4e-10] as [number, number]), feature: { ...s.feature, floor: s.feature.floor + 2e-7 } }));
    expect(withMatched(start, 1, [0, 1, 2], nudged, []).what).toMatchObject({ changed: [], same: [1, 2, 3] });
    // A hundredth of a millimetre, a height or a hole's width: changed.
    const moved = old.map((s, i) => (i === 0 ? { ...s, outer: s.outer.map(([x, y]) => [x + 0.01, y] as [number, number]) } : s));
    expect(withMatched(start, 1, [0, 1, 2], moved, []).what).toMatchObject({ changed: [1], same: [2, 3] });
    const deeper = old.map((s, i) => (i === 1 ? { ...s, feature: { ...s.feature, floor: 6.99 } } : s));
    expect(withMatched(start, 1, [0, 1, 2], deeper, []).what).toMatchObject({ changed: [2] });
    const holed = old.map((s, i) => (i === 2 ? { ...s, feature: { ...s.feature, hole: { diameter: 5.0004, end: "flat" as const } } } : s));
    const wider = holed.map((s, i) => (i === 2 ? { ...s, feature: { ...s.feature, hole: { diameter: 5.01, end: "flat" as const } } } : s));
    const holedDesign = withMatched(start, 1, [0, 1, 2], holed, []).design;
    expect(withMatched(holedDesign, 1, [0, 1, 2], holed.map((s, i) => (i === 2 ? { ...s, feature: { ...s.feature, hole: { diameter: 5.0009, end: "flat" as const } } } : s)), []).what.changed).toEqual([]);
    expect(withMatched(holedDesign, 1, [0, 1, 2], wider, []).what.changed).toEqual([3]);
    expect(near({ a: 1, b: undefined }, { a: 1.0005 })).toBe(true);
    expect(near("outline@0", "outline@1")).toBe(false);
  });

  it("counts among the changed the shapes a step holds whose cut is not as it was, and not those whose outline alone moved", () => {
    const start = design();
    const old = shapesOf(start, 1).map(({ outer, holes, feature }) => ({ outer, holes, feature: feature! }));
    // The outline (1) moved; the pocket (2) and the slot (3) deeper. Steps hold the outline and the pocket.
    const found = old.map((s, i) => (i === 0 ? { ...s, outer: s.outer.map(([x, y]) => [x + 1, y] as [number, number]) } : { ...s, feature: { ...s.feature, floor: 3 } }));
    expect(withMatched(start, 1, [0, 1, 2], found, [{ regionIds: [1, 2] }]).what).toMatchObject({ changed: [1, 2, 3], inSteps: [2] });
    // Right through where it was not: changed in its step.
    const through = old.map((s, i) => (i === 1 ? { ...s, feature: { ...s.feature, floor: 0 } } : s));
    expect(withMatched(start, 1, [0, 1, 2], through, [{ regionIds: [2] }]).what.inSteps).toEqual([2]);
    // An outline whose areas lie at other heights: a pocket on it cuts otherwise; whose areas alone moved, not.
    const kept = (floor: number, x = 0) => old.map((s, i) => (i === 0 ? { ...s, feature: { ...s.feature, areas: [{ outer: [[x, 0], [x + 5, 0], [x + 5, 5]] as Ring, floor }] } } : s));
    const withAreas = withMatched(start, 1, [0, 1, 2], kept(7), []).design;
    expect(withMatched(withAreas, 1, [0, 1, 2], kept(6), [{ regionIds: [1] }]).what).toMatchObject({ changed: [1], inSteps: [1] });
    expect(withMatched(withAreas, 1, [0, 1, 2], kept(7, 1), [{ regionIds: [1] }]).what).toMatchObject({ changed: [1], inSteps: [] });
  });
});

describe("what a new file made of the part itself", () => {
  it("says its size where it is another, how far its box moved, and its lift, and nothing for a part as it was", () => {
    expect(partWords(part(), { ...part(), at: [20 + 1e-9, 30] })).toEqual([]);
    expect(partWords(part(), { ...part(), size: [81, 60, 12.5] })).toEqual(["part now 81 × 60 × 12.5 mm"]);
    // Turned a quarter, the box is as wide as the part is deep.
    expect(partWords(part({ turn: 90 }), { ...part({ turn: 90 }), size: [80, 65, 12] })).toEqual(["part now 65 × 80 × 12 mm"]);
    expect(partWords(part(), { ...part(), at: [17.5, 31], lift: 2 })).toEqual(["its box moved (-2.5, 1) mm", "lift now 2 mm"]);
  });
});

describe("a placing worked out for a part, carried with what was done to the part since", () => {
  it("moves, turns and lifts with it, about the middle of its box", () => {
    const wanted = part({ at: [15, 30], size: [90, 60, 12] });
    expect(carriedPlacement(wanted, part(), part())).toBe(wanted);
    expect(carriedPlacement(wanted, part(), movedBy(part(), 3, 4)).at).toEqual([18, 34]);
    const lifted = carriedPlacement(wanted, part(), { ...part(), lift: 2 });
    expect(lifted.lift).toBe(2);
  });
});
