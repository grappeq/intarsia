// What an agent is told of a list that turns the material: per part its sides, what stands between them and what still joins it, per step
// where it stops short or its tabs are cut into; and of a list with no turn, none of those names. Run against the app's own reducer.

import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ result: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => (method === "stockTimeline" ? Promise.resolve(mocks.result) : Promise.reject(new Error("no core in a test"))),
    cancel: () => undefined,
    call: (method: string) => (method === "modelMapsLacking" || method === "buildPartsLacking" ? Promise.resolve([]) : Promise.reject(new Error("no core in a test"))),
  },
}));

// No canvas in a test: the picture is asked for, and nothing is drawn.
vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: () => ({ data: "PNG", width: 10, height: 10, lowest: -1, highest: 0, through: false }),
}));

import type { Design, PartChecked, PlacedModel, Project, Ring, StockTimeline } from "../core/types";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const plate: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "plate.step", up: "+z", at: [10, 10], size: [100, 40, 6] };

function app(): Host {
  const design: Design = { sourceName: "", width: 120, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: square(2, 10, 10, 50), holes: [] }], models: [plate] };
  const base = { ...initial.project, design, base: { ...initial.project.base, thickness: 6 } } as Project;
  const steps = ["one", "long", "two"].map((id) => ({ ...newStep("flat", [0], [], base.setup), id, name: `step ${id}` }));
  let state: AppState = { ...initial, ready: true, project: { ...base, steps } };
  return { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
}

const none = { left: null, leftSloped: null, cutInto: null };
const side = (n: number) => ({ side: n, sideName: `side ${n}`, face: n === 2 ? "bottom" : "top", tied: null, drawn: null, end: none });
const part = (change: Record<string, unknown> = {}) => ({ model: 1, name: "plate.step", unchecked: null, why: null, cells: 100, end: none, tied: null, drawn: null, ...change }) as unknown as PartChecked;

function stock(models: PartChecked[], steps: Record<string, unknown>[]): StockTimeline {
  const cells = new Float32Array(4);
  const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
  const base = { byHand: false, file: null, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array() };
  return {
    cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 6, glued: [], parts: [], files: [], smallest: 0.05, models,
    snapshots: steps.map(() => snap).concat(snap),
    steps: steps.map((s) => ({ ...base, ...s })),
  } as unknown as StockTimeline;
}

async function build(models: PartChecked[], steps: Record<string, unknown>[]): Promise<Record<string, any>> {
  mocks.result = stock(models, steps);
  return (await runCommand("timeline_build", {}, app())) as Record<string, any>;
}

describe("timeline_build after a turn: a web between the sides", () => {
  const web = part({
    sides: [side(1), side(2)],
    leftBetween: { places: 2, thickest: 0.36, at: [5.1234, 30], area: 20, between: [1, 2], lastCut: { stepId: "two", side: 2, shortBy: 0.36, meets: 3 }, largest: [{ thickest: 0.36, at: [5, 30], area: 10, cells: 8, between: [1, 2], lastCut: { stepId: "two", side: 2, shortBy: 0.36, meets: 3 } }] },
    stillJoined: { places: 1, tabs: 0, others: 1, thinnest: 0.36, list: [{ kind: "other", at: [5, 30], length: 8, thickest: 0.36, thinnest: 0.36 }], more: 0 },
  });
  const steps = [
    { stepId: "one" },
    { stepId: "long", tabsHeld: { tabs: 4, whole: 3, gone: 0, cutInto: [{ at: [30, 10], asCut: 1, left: 0.4, side: 2, stepId: "two" }], more: 0 } },
    { stepId: "two", warnings: ["Stops 0.36 mm short of the cut from side 1, in 2 places: a depth of 3 mm meets it."], shortOf: { fromSide: 1, places: 2, shortBy: 0.36, meets: 3, at: [5, 30] } },
  ];

  it("tells each part's sides, what stands between them and what still joins it, and how to read them", async () => {
    const said = await build([web], steps);
    const one = said.againstModels[0];
    expect(one.sides).toHaveLength(2);
    expect(one.sides[1]).toMatchObject({ side: 2, face: "bottom", says: "this side is as the part has it" });
    expect(one.leftBetweenSides).toMatchObject({ places: 2, thickest: 0.36, at: [5.123, 30], between: [1, 2], lastCutBy: { stepId: "two", step: "step two", side: 2, shortBy: 0.36, meetsAtDepth: 3 } });
    expect(one.leftBetweenSides.largest).toHaveLength(1);
    expect(one.stillJoined).toEqual({ places: 1, tabs: 0, others: 1, thinnest: 0.36, list: [{ kind: "other", at: [5, 30], length: 8, thickness: 0.36 }] });
    expect(one.says).toContain("FAULT: up to 0.36 mm of material is left between the sides in 2 places");
    expect(said.againstMeaning).toContain("leftBetweenSides is material that stands between the cuts of two sides");
    expect(said.againstMeaning).toContain("shortOf says a step stops short");
  });

  it("tells a step where it stops short, and what became of its tabs", async () => {
    const said = await build([web], steps);
    expect(said.steps[2].shortOf).toEqual({ fromSide: 1, places: 2, shortBy: 0.36, meetsAtDepth: 3, at: [5, 30] });
    expect(said.steps[2].warnings[0]).toContain("Stops 0.36 mm short");
    expect(said.steps[1].tabsHeld).toEqual({ tabs: 4, whole: 3, gone: 0, cutInto: [{ at: [30, 10], asCut: 1, left: 0.4, cutIntoFromSide: 2, cutIntoBy: "step two", cutIntoByStepId: "two" }] });
    expect(said.steps[0]).not.toHaveProperty("shortOf");
    expect(said.steps[0]).not.toHaveProperty("tabsHeld");
  });
});

describe("timeline_build after a turn where the cuts meet", () => {
  it("tells a tab cut into with what is left, and nothing of a web", async () => {
    const meeting = part({
      sides: [side(1), side(2)],
      stillJoined: {
        places: 4,
        tabs: 4,
        others: 0,
        thinnest: 0.4,
        list: [{ kind: "tab", at: [30, 10], length: 3, thickest: 1, thinnest: 0.4, stepId: "long", asCut: 1, left: 0.4, cutIntoFrom: 2, cutIntoBy: "two" }],
        more: 3,
      },
    });
    const said = await build([meeting], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two" }]);
    const one = said.againstModels[0];
    expect(one).not.toHaveProperty("leftBetweenSides");
    expect(one.stillJoined).toEqual({
      places: 4, tabs: 4, others: 0, thinnest: 0.4, more: 3,
      list: [{ kind: "tab", stepId: "long", step: "step long", at: [30, 10], length: 3, thickness: 0.4, asCut: 1, cutIntoFrom: 2, cutIntoBy: "step two", cutIntoByStepId: "two" }],
    });
  });
});

describe("timeline_build with no turn", () => {
  it("says none of the new names", async () => {
    const said = await build([part({ shapes: [] })], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two" }]);
    const text = JSON.stringify(said);
    for (const name of ["sides", "leftBetweenSides", "stillJoined", "shortOf", "tabsHeld", "BETWEEN"]) expect(text).not.toContain(`"${name}"`);
    expect(said.againstMeaning).not.toContain("leftBetweenSides");
    expect(said.againstModels[0].says).toBe("the stock is as the part has it");
  });
});

describe("stock_render at the end of a list that turns", () => {
  const web = part({
    sides: [side(1), side(2)],
    leftBetween: { places: 2, thickest: 0.36, at: [5, 30], area: 20, between: [1, 2], lastCut: { stepId: "two", side: 2, shortBy: 0.36, meets: 3 }, largest: [] },
    stillJoined: { places: 1, tabs: 0, others: 1, thinnest: 0.36, list: [{ kind: "other", at: [5, 30], length: 8, thickest: 0.36, thinnest: 0.36 }], more: 0 },
  });

  it("gives each part's sides, what stands between them and what still joins it, as timeline_build does", async () => {
    mocks.result = stock([web], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two" }]);
    const said = (await runCommand("stock_render", {}, app())) as Record<string, any>;
    const one = said.againstModels[0];
    expect(one.sides).toHaveLength(2);
    expect(one.leftBetweenSides).toMatchObject({ places: 2, thickest: 0.36, between: [1, 2] });
    expect(one.stillJoined).toMatchObject({ places: 1, others: 1, thinnest: 0.36 });
    expect(said.againstMeaning).toContain("leftBetweenSides");
  });

  it("gives none of it at an earlier point, and none for a list with no turn", async () => {
    mocks.result = stock([web], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two" }]);
    const early = (await runCommand("stock_render", { at: 1 }, app())) as Record<string, any>;
    expect(JSON.stringify(early)).not.toContain("leftBetweenSides");
    mocks.result = stock([part({ shapes: [] })], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two" }]);
    const flat = (await runCommand("stock_render", {}, app())) as Record<string, any>;
    expect(JSON.stringify(flat)).not.toContain('"stillJoined"');
  });
});

describe("timeline_build after a turn about X", () => {
  it("tells what stands between the sides as it does about Y, the frame of the drawing kept", async () => {
    const about = part({
      sides: [side(1), side(2)],
      leftBetween: { places: 1, thickest: 0.5, at: [60, 5.5], area: 12, between: [1, 2], lastCut: { stepId: "two", side: 2, shortBy: 0.5, meets: 2.5 }, largest: [] },
    });
    const said = await build([about], [{ stepId: "one" }, { stepId: "long" }, { stepId: "two", turn: { about: "x" }, shortOf: { fromSide: 1, places: 1, shortBy: 0.5, meets: 2.5, at: [60, 5.5] } }]);
    expect(said.againstModels[0].leftBetweenSides).toMatchObject({ at: [60, 5.5], between: [1, 2], lastCutBy: { stepId: "two", side: 2, shortBy: 0.5, meetsAtDepth: 2.5 } });
    expect(said.steps[2].shortOf).toEqual({ fromSide: 1, places: 1, shortBy: 0.5, meetsAtDepth: 2.5, at: [60, 5.5] });
  });
});

describe("where a list with a turn says a part's worst cuts are", () => {
  const worst = (stepId: string) => ({ stepId, most: 1, at: [10, 20], area: 4, cells: 9 });
  const at = (face: string, n: number) => ({ ...side(n), face, tied: worst("two"), end: { left: worst("two"), leftSloped: null, cutInto: null } });
  const onSides = (face: string) =>
    build(
      [part({ sides: [{ ...side(1), drawn: worst("one") }, at(face, 2)], tied: worst("two"), drawn: worst("one") })],
      [
        { stepId: "one", side: { stepId: "one", side: 1, face: "top" } },
        { stepId: "two", side: { stepId: "two", side: 2, face } },
      ],
    );

  it("names the side beside each, and says a place on an edge is on that edge's page", async () => {
    const [said] = (await onSides("front")).againstModels;
    expect(said.tookOutByStepTiedToTheModel).toMatchObject({ at: [10, 20], side: 2, atIsOn: "the front edge's page" });
    expect(said.sides[1].tookOutByStepTiedToTheModel.atIsOn).toBe("the front edge's page");
    expect(said.sides[1].left.atIsOn).toBe("the front edge's page");
    // The step from above: its side, and no page of an edge.
    expect(said.tookOutByDrawnStep.side).toBe(1);
    expect(said.tookOutByDrawnStep).not.toHaveProperty("atIsOn");
    expect(said.sides[0].tookOutByDrawnStep).not.toHaveProperty("atIsOn");
  });

  it("says no page of an edge for a side from underneath", async () => {
    const [said] = (await onSides("bottom")).againstModels;
    expect(said.tookOutByStepTiedToTheModel.side).toBe(2);
    expect(JSON.stringify(said)).not.toContain("atIsOn");
  });

  it("adds nothing to a list with no turn", async () => {
    const [said] = (await build([part({ tied: worst("two") })], [{ stepId: "two", side: { stepId: "two", side: 1, face: "top" } }])).againstModels;
    expect(said.tookOutByStepTiedToTheModel).not.toHaveProperty("side");
  });
});

describe("stock_render at a point of a list that turns: the places of what a step holds and took", () => {
  const found = { most: 1, at: [10, 20], area: 4, cells: 9 };
  const against = [{ model: 1, held: { left: found, leftSloped: found, cutInto: found }, cutInto: found }];
  const step = (stepId: string, n: number, face: string) => ({ stepId, side: { stepId, side: n, face }, against });
  const steps = [step("one", 1, "top"), step("two", 2, "front")];
  const render = async (at?: number) => {
    mocks.result = stock([part({ sides: [side(1), side(2)] })], steps);
    return (await runCommand("stock_render", at === undefined ? {} : { at }, app())) as Record<string, any>;
  };

  it("says a place of a step cut with an edge up is on that edge's page, with the side", async () => {
    const last = (await render()).lastStepTook[0];
    expect(last).toMatchObject({ side: 2, tookOutOfThePart: { at: [10, 20], atIsOn: "the front edge's page" } });
    mocks.result = stock([part({ sides: [side(1), side(2)] })], [...steps, step("long", 2, "front")]);
    const held = ((await runCommand("stock_render", { at: 2 }, app())) as Record<string, any>).heldAtThisPoint[0];
    expect(held.side).toBe(2);
    for (const name of ["left", "leftSloped", "cutInto", "cutIntoByThisStep"]) expect(held[name].atIsOn, name).toBe("the front edge's page");
  });

  it("gives none for a step from above", async () => {
    const held = (await render(1)).heldAtThisPoint;
    expect(held[0]).toMatchObject({ side: 1, left: { at: [10, 20] } });
    expect(JSON.stringify(held)).not.toContain("atIsOn");
  });
});
