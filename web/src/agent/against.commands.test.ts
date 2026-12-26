// What an agent is told of how the stock differs from the 3D parts: the form of each answer, the picture's colours, project_get's
// line for each part, and the smallest difference said. Run against the app's own reducer, with a core that answers what is asked.

import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ result: null as unknown, relief: [] as unknown[] }));

vi.mock("../core/client", () => ({
  core: {
    work: (_tag: string, _progress: unknown, method: string) => (method === "stockTimeline" ? Promise.resolve(mocks.result) : Promise.reject(new Error("no core in a test"))),
    cancel: () => undefined,
    call: (method: string, project: { name?: string; check?: { smallest?: number } }) => {
      if (method === "modelMapsLacking" || method === "buildPartsLacking") return Promise.resolve([]);
      if (method === "projectToFile") {
        if (project.name === "Refused") return Promise.reject(new Error("the project cannot be written"));
        const s = project.check?.smallest;
        if (s !== undefined && !(s >= 0.01 && s <= 1)) return Promise.reject(new Error("the smallest difference the comparison with the part says must be from 0.01 to 1 mm"));
        return Promise.resolve("{}");
      }
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));

// No canvas in a test: the picture is asked for, and what it was given is kept.
vi.mock("./render", async (original) => ({
  ...(await original<typeof import("./render")>()),
  reliefPng: (relief: unknown) => {
    mocks.relief.push(relief);
    return { data: "PNG", width: 10, height: 10, lowest: -1, highest: 0, through: false };
  },
}));

import type { Design, Found, PartChecked, PlacedModel, Project, Ring, ShapeJudged, StockTimeline } from "../core/types";
import { AGAINST_COLOURS, againstColour, blendHex } from "../components/against";
import { AGAINST_BITS } from "../model/maps";
import { unaccountedCut } from "../model/partCard";
import { newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";
import { againstPixel, overlayAgainst } from "./render";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const second: PlacedModel = { id: 2, fingerprint: "b".repeat(64), name: "wedge.step", up: "+z", at: [60, 30], size: [40, 40, 12] };
const found = (most: number, change: Partial<Found> = {}): Found => ({ most, at: [10.12345, 20], area: 12.5, cells: 40, ...change });

function app(models: PlacedModel[] = [part, second]): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(150, 10, 190, 40), holes: [] }], models };
  const base = { ...initial.project, design, base: { ...initial.project.base, thickness: 18 } } as Project;
  const step = { ...newStep("flat", [0], [], base.setup), id: "s1", name: "Engrave" };
  let state: AppState = { ...initial, ready: true, project: { ...base, steps: [step] } };
  return { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
}

const { onPart, drawn, sloped } = AGAINST_BITS;
function partOf(change: Partial<PartChecked> = {}): PartChecked {
  return { model: 1, name: "bracket.step", unchecked: null, why: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, ...change };
}
const shape = (id: number, kind: ShapeJudged["kind"], verdict: ShapeJudged["verdict"], more: Partial<ShapeJudged> = {}): ShapeJudged => ({ shape: id, kind, verdict, cells: 10, share: 0.8, shareInside: 0.8, most: 3.12345, wall: null, ...more });

/** The stock after one step of the list: 2 × 2 cells, with a difference at the end and none at the start. */
function stock(models: PartChecked[] | undefined, more: Partial<StockTimeline> = {}): StockTimeline {
  const cells = new Float32Array(4);
  const snap = { heights: cells, owners: new Uint8Array(4), unders: cells, floors: cells };
  return {
    cell: 1, nx: 2, ny: 2, simulatedCell: 1, thickness: 18, glued: [], parts: [], files: [], smallest: 0.05, models,
    snapshots: [snap, { ...snap, against: Float32Array.from([NaN, 0.3, -0.2, NaN]), againstKinds: Uint8Array.from([0, onPart, onPart | drawn, 0]) }],
    steps: [{ stepId: "s1", byHand: false, file: null, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array(), tied: false, against: [{ model: 1, held: { left: found(0.3), leftSloped: null, cutInto: found(0.2) }, cutInto: found(0.2) }] }],
    ...more,
  } as unknown as StockTimeline;
}

async function run(host: Host, name: string, input: Record<string, unknown> = {}): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}
beforeEach(() => {
  mocks.relief.length = 0;
});

describe("timeline_build tells how the stock differs from each part", () => {
  const build = async (models: PartChecked[] | undefined, more: Partial<StockTimeline> = {}) => {
    mocks.result = stock(models, more);
    return run(app(), "timeline_build");
  };

  it("says what the words mean, once, and the smallest difference said", async () => {
    const said = await build([partOf()]);
    expect(said.againstMeaning).toContain("took material out of a part (tookOutByStepTiedToTheModel) made a FAULT: report it to the user");
    expect(said.againstMeaning).toContain("no fault");
    expect(said.againstMeaning).toContain("Material left is no error by itself");
    expect(said.againstMeaning).toContain("a finish step goes over those with a ball end mill");
    // A step's cut may have been filled again, and the cut with no step known is a fault too.
    expect(said.againstMeaning).toContain("the most it ever took, and a later step may have filled it again: cutIntoAtTheEnd is what stands below the part now");
    expect(said.againstMeaning).toContain("(cutIntoWithNoStepKnown) is a FAULT too");
    expect(said.againstMeaning).toContain("Held means the part is still joined to the stock by material there");
    expect(said.againstMeaning).toContain("measured up from the part's bottom");
    expect(said.againstModelsNote).toBeUndefined();
    expect(said.smallestDifference).toBe(0.05);
    // Its field is not the plug and insert files the answers call `parts`.
    expect(said.parts).toEqual([]);
    expect(Array.isArray(said.againstModels)).toBe(true);
  });

  it("is a part that is not checked, with why and the core's sentence", async () => {
    const said = await build([partOf({ unchecked: "Its STEP file is not here.", why: "notHere" }), partOf({ model: 2, name: "wedge.step", unchecked: "No map.", why: { noMap: "a corner is not a number" } })]);
    expect(said.againstModels[0]).toEqual({ model: 1, name: "bracket.step", checked: false, why: "notHere", says: "Its STEP file is not here." });
    expect(said.againstModels[1]).toMatchObject({ checked: false, why: "noMap" });
  });

  it("is a part where nothing differs: nothing left, nothing cut into, the shapes counted", async () => {
    const said = await build([partOf({ shapes: [shape(1, "area", "cut"), shape(2, "hole", "cut")] })]);
    expect(said.againstModels[0]).toMatchObject({
      checked: true,
      says: "the stock is as the part has it",
      leftOnLevelFaces: null,
      leftOnSlopedFaces: null,
      cutIntoAtTheEnd: null,
      cutIntoWithNoStepKnown: null,
      tookOutByStepTiedToTheModel: null,
      tookOutByDrawnStep: null,
      shapes: { cut: 2, withNoCells: 0, notCutOrPartlyCut: 0, byKind: {}, worst: [] },
      overlaps: [],
    });
  });

  it("is wood left, in places, level and sloped apart, the largest few with where and on which shape", async () => {
    const largest = Array.from({ length: 8 }, (_, i) => ({ most: 5 - i * 0.5, at: [10 + i, 20] as [number, number], area: 30 - i, cells: 9, shape: i < 7 ? 11 : null }));
    const said = await build([partOf({ end: { left: found(5), leftSloped: found(2), cutInto: null }, places: { largest, count: 8, area: 150.5 } })]);
    const p = said.againstModels[0];
    expect(p.leftOnLevelFaces).toEqual({ most: 5, at: [10.123, 20], area: 12.5 });
    expect(p.leftOnSlopedFaces.most).toBe(2);
    expect(p.places.count).toBe(8);
    expect(p.places.largest).toHaveLength(5);
    expect(p.places.largest[0]).toEqual({ most: 5, at: [10, 20], area: 30, shape: 11 });
    expect(p.says).toBe("material left up to 5 mm in 8 places, 150.5 mm² in all; material left on sloped or curved faces up to 2 mm, which a finish step goes over (a pocket down to the part leaves stairs), but for corners its ball does not get into");
  });

  it("is a cut by a step tied to the model, a fault, with the step and where", async () => {
    const p = (await build([partOf({ tied: { ...found(0.2), stepId: "s1" }, end: { left: null, leftSloped: null, cutInto: found(0.2) } })])).againstModels[0];
    expect(p.tookOutByStepTiedToTheModel).toEqual({ most: 0.2, at: [10.123, 20], area: 12.5, stepId: "s1", step: "Engrave" });
    expect(p.tookOutByDrawnStep).toBeNull();
    // Said of what a step took, in the past: a later step may have filled it.
    expect(p.says).toBe("FAULT: a step tied to the model took up to 0.2 mm out of the part (Engrave)");
    // What stands at the end is told apart from what the step took: here the same, so no cut is unaccounted for.
    expect(p.cutIntoAtTheEnd).toMatchObject({ most: 0.2 });
    expect(p.cutIntoWithNoStepKnown).toBeNull();
  });

  it("is a cut by a drawn step, what the user drew, and not a fault", async () => {
    const p = (await build([partOf({ drawn: { ...found(1), stepId: "s1" } })])).againstModels[0];
    expect(p.tookOutByDrawnStep).toMatchObject({ most: 1, stepId: "s1", step: "Engrave" });
    expect(p.tookOutByStepTiedToTheModel).toBeNull();
    expect(p.says).toBe("a drawn step took up to 1 mm out of the part, as drawn (Engrave)");
    expect(p.says).not.toContain("FAULT");
  });

  it("lists the shapes not cut and partly cut with what backs them, and counts those cut", async () => {
    const said = await build([
      partOf({
        shapes: [
          shape(1, "area", "notCut", { share: 0.93, shareWhole: 0.9, most: 4.5 }),
          shape(2, "hole", "inPart", { most: 1.2 }),
          shape(3, "area", "cut"),
          shape(4, "outline", "inPart", { wall: { places: 4, held: 30, length: 300, standing: 2.5, at: [[10, 10], [20, 10]] } }),
          shape(5, "area", "notCut", { wall: { places: 1, held: 12, length: 12 } }),
        ],
      }),
    ]);
    const p = said.againstModels[0];
    expect(p.shapes).toMatchObject({ cut: 1, withNoCells: 0, notCutOrPartlyCut: 4, byKind: { area: 2, hole: 1, outline: 1 } });
    // The worst first: not cut before the rest, and the core's kinds kept, with what each is judged by.
    expect(p.shapes.worst).toEqual([
      { shape: 5, kind: "area", judgedBy: "the material beside its wall", state: "notCut", heldInPlaces: 1, heldLengthMm: 12, wallLengthMm: 12 },
      { shape: 1, kind: "area", judgedBy: "its own cells", state: "notCut", share: 0.93, shareWhole: 0.9, mostMaterialLeftMm: 4.5 },
      { shape: 2, kind: "hole", judgedBy: "its own cells", state: "partlyCut", share: 0.8, mostMaterialLeftMm: 1.2 },
      { shape: 4, kind: "outline", judgedBy: "the material beside its wall", state: "stillHeld", heldInPlaces: 4, heldLengthMm: 30, wallLengthMm: 300, materialStandsMmAboveBottom: 2.5, heldAt: [[10, 10], [20, 10]] },
    ]);
  });

  it("names the parts that overlap, on both", async () => {
    const said = await build([partOf(), partOf({ model: 2, name: "wedge.step" })], { overlaps: [{ models: [1, 2], area: 30.456, at: [5, 6], cells: 9 }] });
    expect(said.againstModels[0].overlaps).toEqual([{ withModel: 2, name: "wedge.step", area: 30.456, at: [5, 6] }]);
    expect(said.againstModels[1].overlaps).toEqual([{ withModel: 1, name: "bracket.step", area: 30.456, at: [5, 6] }]);
  });

  it("says nothing of the check for an older core's timeline, and a project's without parts", async () => {
    const old = await build(undefined);
    for (const key of ["againstModels", "againstMeaning", "smallestDifference"]) expect(key in old).toBe(false);
    expect(old.steps).toHaveLength(1);
    mocks.result = stock([]);
    const none = await run(app([]), "timeline_build");
    expect("againstModels" in none).toBe(false);
  });

  it("copes with a part whose fields the older core did not give", async () => {
    const bare = { model: 1, name: "bracket.step", unchecked: null, cells: 1, tied: null, drawn: null } as unknown as PartChecked;
    const p = (await build([bare])).againstModels[0];
    expect(p).toMatchObject({ checked: true, leftOnLevelFaces: null });
    expect("places" in p).toBe(false);
    expect("shapes" in p).toBe(false);
  });
});

describe("stock_render", () => {
  const render = async (input: Record<string, unknown> = {}, models: PartChecked[] | undefined = [partOf()], more: Partial<StockTimeline> = {}) => {
    mocks.result = stock(models, more);
    return run(app(), "stock_render", input);
  };

  it("is as before without the option: no colours laid over, and nothing of a legend", async () => {
    const said = await render();
    expect("against" in said).toBe(false);
    expect((mocks.relief[0] as { against?: unknown }).against).toBeUndefined();
    expect(said.images[0].label).toBe("From above: the stock after \"Engrave\", as simulated.");
  });

  it("tells at the end of the list how the stock differs from each part once, and what the last step itself took, under a name that says so", async () => {
    const said = await render();
    expect(said.againstModels).toHaveLength(1);
    expect(said.againstMeaning).toContain("of the end of the list");
    expect("againstModelsNote" in said).toBe(false);
    // Not the same numbers twice.
    expect("heldAtThisPoint" in said).toBe(false);
    expect(said.lastStepTook).toEqual([{ model: 1, name: "bracket.step", step: "Engrave", tookOutOfThePart: { most: 0.2, at: [10.123, 20], area: 12.5 }, thisStepIsTiedToTheModel: false }]);
  });

  it("tells at an earlier point what the stock holds over each part there, as it did", async () => {
    mocks.result = stock([partOf()], { steps: [stock([]).steps[0], { ...stock([]).steps[0], stepId: "s2" }] as never, snapshots: [...stock([]).snapshots, ...stock([]).snapshots.slice(1)] as never });
    const said = await run(app(), "stock_render", { at: 1 });
    expect("lastStepTook" in said).toBe(false);
    expect(said.heldAtThisPoint).toEqual([
      { model: 1, name: "bracket.step", says: "the stock stands up to 0.2 mm below the part; this step took up to 0.2 mm out of the part; material left up to 0.3 mm", left: { most: 0.3, at: [10.123, 20], area: 12.5 }, leftSloped: null, cutInto: { most: 0.2, at: [10.123, 20], area: 12.5 }, cutIntoByThisStep: { most: 0.2, at: [10.123, 20], area: 12.5 }, thisStepIsTiedToTheModel: false },
    ]);
    // The fresh stock has no step to say it of.
    expect("heldAtThisPoint" in (await render({ at: 0 }))).toBe(false);
    expect("lastStepTook" in (await render({ at: 0 }))).toBe(false);
  });

  it("gives the numbers of the end of the list with a picture of the end only: a picture of another point has its own and says where the rest is", async () => {
    mocks.result = stock([partOf()], { steps: [stock([]).steps[0], { ...stock([]).steps[0], stepId: "s2" }] as never, snapshots: [...stock([]).snapshots, ...stock([]).snapshots.slice(1)] as never });
    const middle = await run(app(), "stock_render", { at: 1 });
    for (const key of ["againstModels", "againstMeaning", "smallestDifference"]) expect(key in middle, key).toBe(false);
    expect(middle.againstModelsNote).toContain("timeline_build, or with stock_render at 2");
    expect(middle.heldAtThisPoint).toHaveLength(1);
    expect(middle.heldAtThisPoint[0].says).toContain("material left up to 0.3 mm");
    const end = await run(app(), "stock_render", { at: 2 });
    expect(end.againstModels).toHaveLength(1);
    expect(end.againstMeaning).toContain("of the end of the list");
  });

  it("draws the difference over the wood with the option, and says what each colour means and the scale", async () => {
    const said = await render({ against: true });
    const given = mocks.relief[0] as { against: { diff: Float32Array; bits: Uint8Array; smallest: number } };
    expect(Array.from(given.against.diff.slice(1, 3))).toEqual([Math.fround(0.3), Math.fround(-0.2)]);
    expect(given.against.smallest).toBe(0.05);
    expect(said.against.colours).toEqual([
      { colour: AGAINST_COLOURS.left, means: expect.stringContaining("material left on level faces") },
      { colour: AGAINST_COLOURS.sloped, means: expect.stringContaining("a finish step goes over") },
      { colour: AGAINST_COLOURS.fault, means: expect.stringContaining("FAULT") },
      { colour: AGAINST_COLOURS.drawn, means: expect.stringContaining("no fault") },
    ]);
    expect(said.against.scale).toContain("0.05 to 0.5 mm");
    expect(said.images[0].label).toContain("with the difference from the 3D parts in colour");
  });

  describe("where no colour is drawn it says why, in a sentence that is true", () => {
    const none = (text: unknown) => expect((mocks.relief.at(-1) as { against?: unknown }).against, String(text)).toBeUndefined();

    it("the parts are checked and nothing differs at this point: the fresh stock, and an array of nothing said", async () => {
      const fresh = await render({ against: true, at: 0 });
      expect(fresh.against).toBe("The parts are checked and nothing differs from them by 0.05 mm or more at this point, so there is nothing to colour.");
      none(fresh.against);
      const quiet = stock([partOf()]);
      quiet.snapshots[1].against = new Float32Array(4).fill(NaN);
      mocks.result = quiet;
      const said = await run(app(), "stock_render", { against: true });
      expect(said.against).toContain("nothing differs from them by 0.05 mm or more at this point");
      none(said.against);
    });

    it("an older core gives no difference at all", async () => {
      const old = stock(undefined);
      old.snapshots = old.snapshots.map(({ against: _a, againstKinds: _k, ...rest }) => rest) as never;
      mocks.result = old;
      const said = await run(app(), "stock_render", { against: true });
      expect(said.against).toBe("This core does not say how the stock differs from the parts, so the picture is drawn without the difference.");
      none(said.against);
    });

    it("no part is checked, or the project has none", async () => {
      const said = await render({ against: true }, [partOf({ unchecked: "No map.", why: "noRoom" })]);
      expect(said.against).toContain("No part of a 3D model is checked");
      none(said.against);
      mocks.result = stock([]);
      const bare = await run(app([]), "stock_render", { against: true });
      expect(bare.against).toBe("The project has no 3D part to hold the stock against, so the picture is drawn without the difference.");
      none(bare.against);
    });

    it("and has no legend where nothing is drawn", async () => {
      const said = await render({ against: true, at: 0 });
      expect(typeof said.against).toBe("string");
    });
  });
});

describe("the picture's colours", () => {
  const base: [number, number, number] = [200, 180, 140];
  const hexOf = ([r, g, b]: number[]) => `#${[r, g, b].map((n) => n.toString(16).padStart(2, "0")).join("")}`;

  it("is the page's own function: each kind at known cells", () => {
    const cases: [number, number, "left" | "sloped" | "fault" | "drawn"][] = [
      [0.3, onPart, "left"],
      [0.3, onPart | sloped, "sloped"],
      [-0.2, onPart, "fault"],
      [-0.2, onPart | drawn, "drawn"],
    ];
    for (const [diff, bits, kind] of cases) {
      const said = againstColour(diff, bits, 0.05)!;
      expect(said.kind).toBe(kind);
      expect(againstPixel(base, diff, bits, 0.05), kind).toEqual(parse(blendHex(hexOf(base), AGAINST_COLOURS[kind], said.mix)));
    }
  });

  it("is stronger with more and full from half a millimetre", () => {
    const [r1, , b1] = againstPixel(base, 0.05, onPart, 0.05);
    const [r2, , b2] = againstPixel(base, 0.5, onPart, 0.05);
    expect(r2).toBeLessThan(r1);
    expect(b2).toBeGreaterThanOrEqual(b1 - 1);
    expect(againstPixel(base, 0.5, onPart, 0.05)).toEqual(parse(AGAINST_COLOURS.left));
    expect(againstPixel(base, 9, onPart, 0.05)).toEqual(parse(AGAINST_COLOURS.left));
  });

  it("leaves the pixel as it is where nothing is said", () => {
    expect(againstPixel(base, NaN, onPart, 0.05)).toEqual(base);
    expect(againstPixel(base, undefined, undefined, 0.05)).toEqual(base);
    expect(againstPixel(base, 0, 0, 0.05)).toEqual(base);
  });

  function parse(hex: string): [number, number, number] {
    const n = parseInt(hex.slice(1), 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }
});

describe("project_get says what the last stock found", () => {
  it("has nothing of it for a project without a part", async () => {
    const said = await run(app([]), "project_get");
    expect("stockCheck" in said).toBe(false);
  });

  it("says the stock is not worked out, with the smallest difference said", async () => {
    const said = await run(app(), "project_get");
    expect(said.stockCheck).toMatchObject({ state: "notWorkedOut", smallestDifference: 0.05 });
    expect(said.models.map((m: { lastCheck: unknown }) => m.lastCheck)).toEqual([null, null]);
  });

  it("says a line for each part when it is up to date, and that it is out of date once the project has changed", async () => {
    mocks.result = stock([partOf({ tied: { ...found(0.2), stepId: "s1" } }), partOf({ model: 2, name: "wedge.step", unchecked: "No map.", why: "noRoom" })]);
    const host = app();
    await run(host, "timeline_build");
    const up = await run(host, "project_get");
    expect(up.stockCheck).toMatchObject({ state: "upToDate", smallestDifference: 0.05 });
    expect(up.models[0].lastCheck).toBe("FAULT: a step tied to the model took up to 0.2 mm out of the part (Engrave)");
    expect(up.models[1].lastCheck).toBe("not checked: No map.");
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, name: "Renamed" }) });
    const old = await run(host, "project_get");
    expect(old.stockCheck.state).toBe("outOfDate");
    expect(old.stockCheck.note).toContain("timeline_build");
    expect(old.models[0].lastCheck).toBe("out of date: FAULT: a step tied to the model took up to 0.2 mm out of the part (Engrave)");
  });
});

describe("check_set", () => {
  it("sets the smallest difference said, as one undo step, and leaves the usual out of the project", async () => {
    const host = app();
    const said = await run(host, "check_set", { smallest: 0.2 });
    expect(said).toMatchObject({ smallest: 0.2, undo: { steps: 1 } });
    expect(host.now().project.check).toEqual({ smallest: 0.2 });
    expect((await run(host, "project_get")).stockCheck.smallestDifference).toBe(0.2);
    // Undo takes it back, as the page's field is taken back.
    await run(host, "history_undo");
    expect(host.now().project.check).toBeUndefined();
    // The usual is not written.
    await run(host, "check_set", { smallest: 0.2 });
    await run(host, "check_set", { smallest: 0.05 });
    expect(Object.keys(host.now().project)).not.toContain("check");
  });

  it("is refused outside 0.01 to 1 in the core's words, and nothing is changed", async () => {
    const host = app();
    for (const smallest of [0.005, 1.5, 0]) {
      const said = await run(host, "check_set", { smallest });
      expect(said.refused, String(smallest)).toContain("must be from 0.01 to 1 mm");
    }
    expect(host.now().project.check).toBeUndefined();
    expect(host.now().undo).toHaveLength(0);
  });

  it("changes nothing, and is no step to undo, where the number is the one in force", async () => {
    const host = app();
    expect(await run(host, "check_set", { smallest: 0.05 })).toMatchObject({ smallest: 0.05, undo: { steps: 0 } });
    expect((await run(host, "check_set", {})).refused).toContain("smallest");
  });

  it("is told of the stock worked out before as out of date", async () => {
    mocks.result = stock([partOf()]);
    const host = app();
    await run(host, "timeline_build");
    await run(host, "check_set", { smallest: 0.1 });
    expect((await run(host, "project_get")).stockCheck.state).toBe("outOfDate");
  });
});

describe("a cut that no step accounts for", () => {
  const build = async (change: Partial<PartChecked>) => {
    mocks.result = stock([partOf(change)]);
    return (await run(app(), "timeline_build")).againstModels[0];
  };

  it("is said as a fault beside what the drawn step took: the tester's case", async () => {
    const p = await build({ drawn: { ...found(0.2), stepId: "s1" }, end: { left: null, leftSloped: null, cutInto: found(1.5) } });
    expect(p.tookOutByDrawnStep).toMatchObject({ most: 0.2 });
    expect(p.cutIntoAtTheEnd).toMatchObject({ most: 1.5 });
    expect(p.cutIntoWithNoStepKnown).toMatchObject({ most: 1.5 });
    expect(p.says).toBe("a drawn step took up to 0.2 mm out of the part, as drawn (Engrave); FAULT: the stock stands up to 1.5 mm below the part, deeper than any step named took it");
  });

  it("is said where no step is named, and not where the steps account for it, by the card's own rule", async () => {
    expect((await build({ end: { left: null, leftSloped: null, cutInto: found(0.4) } })).says).toBe("FAULT: the stock stands up to 0.4 mm below the part, deeper than any step named took it");
    expect((await build({ tied: { ...found(0.4), stepId: "s1" }, end: { left: null, leftSloped: null, cutInto: found(0.42) } })).cutIntoWithNoStepKnown).toBeNull();
    expect((await build({ tied: { ...found(0.4), stepId: "s1" }, end: { left: null, leftSloped: null, cutInto: found(0.45) } })).cutIntoWithNoStepKnown).toMatchObject({ most: 0.45 });
  });

  it("is the card's function and the answer's one", () => {
    expect(unaccountedCut(partOf({ end: { left: null, leftSloped: null, cutInto: found(0.5) }, drawn: { ...found(0.45), stepId: "a" } }), 0.05)).toMatchObject({ most: 0.5 });
    expect(unaccountedCut(partOf({ end: { left: null, leftSloped: null, cutInto: found(0.49) }, drawn: { ...found(0.45), stepId: "a" } }), 0.05)).toBeNull();
    expect(unaccountedCut(partOf(), 0.05)).toBeNull();
  });
});

describe("what an agent can misread", () => {
  const build = async (change: Partial<PartChecked>, more: Partial<StockTimeline> = {}) => {
    mocks.result = stock([partOf(change)], more);
    return (await run(app(), "timeline_build")).againstModels[0];
  };
  const wall = { places: 3, held: 40, length: 200, standing: 2, at: [[1, 1], [2, 2], [3, 3], [4, 4], [5, 5]] as [number, number][] };

  it("names a wall's fields so that they read by themselves, with the wood's height and where it is held, a few places only", async () => {
    const p = await build({ shapes: [shape(4, "outline", "inPart", { wall })] });
    expect(p.shapes.worst[0]).toEqual({ shape: 4, kind: "outline", judgedBy: "the material beside its wall", state: "stillHeld", heldInPlaces: 3, heldLengthMm: 40, wallLengthMm: 200, materialStandsMmAboveBottom: 2, heldAt: [[1, 1], [2, 2], [3, 3]] });
  });

  it("gives a wall its own words: a free wall is not listed, still held, and not cut (held all along)", async () => {
    const p = await build({ shapes: [shape(1, "outline", "cut", { wall }), shape(2, "outline", "inPart", { wall }), shape(3, "area", "notCut", { wall }), shape(4, "area", "inPart")] });
    expect(p.shapes.worst.map((s: { shape: number; state: string }) => [s.shape, s.state])).toEqual([[3, "notCut"], [4, "partlyCut"], [2, "stillHeld"]]);
    expect(p.shapes.cut).toBe(1);
  });

  it("keeps the core's kind for a round hole right through, and says what it is judged by", async () => {
    const p = await build({ shapes: [shape(7, "hole", "notCut", { wall })] });
    expect(p.shapes.worst[0]).toMatchObject({ kind: "hole", judgedBy: "the material beside its wall" });
  });

  it("counts the shapes with no cells, so that the numbers add up", async () => {
    const p = await build({ shapes: [shape(1, "area", "cut"), shape(2, "area", "noCells"), shape(3, "area", "notCut")] });
    expect(p.shapes).toMatchObject({ cut: 1, withNoCells: 1, notCutOrPartlyCut: 1 });
  });

  it("says a part with no cells on the stock has nothing to compare, and not that the stock is as the part has it", async () => {
    const p = await build({ cells: 0 });
    expect(p.says).toBe("the part has no cells on the stock to compare");
  });

  it("names the other part of an overlap as the project names it, as every part is named in an answer", async () => {
    mocks.result = stock([partOf(), partOf({ model: 2, name: "wedge.step" })], { overlaps: [{ models: [1, 2], area: 3, at: [1, 2], cells: 4 }] });
    const said = await run(app(), "timeline_build");
    expect(said.againstModels[0].overlaps[0].name).toBe("wedge.step");
    expect(said.againstModels[1].overlaps[0].name).toBe("bracket.step");
  });

  it("tells two parts of one name apart by where each lies, in every line that names one", async () => {
    const twin: PlacedModel = { ...part, id: 2, at: [50, 30] };
    const one: PlacedModel = { ...part, at: [20.04, 60] };
    mocks.result = stock([partOf({ tied: { ...found(0.2), stepId: "s1" } }), partOf({ model: 2, name: "bracket.step" })], {
      overlaps: [{ models: [1, 2], area: 3, at: [1, 2], cells: 4 }],
      steps: [{ ...stock([]).steps[0], against: [{ model: 1, held: { left: null, leftSloped: null, cutInto: null }, cutInto: null }, { model: 2, held: { left: null, leftSloped: null, cutInto: null }, cutInto: null }] }] as never,
    });
    const said = await run(app([one, twin]), "timeline_build");
    const first = 'bracket.step, the one 20 mm from the left, 60 mm from the front';
    const second = 'bracket.step, the one 50 mm from the left, 30 mm from the front';
    expect(said.againstModels.map((m: { name: string }) => m.name)).toEqual([first, second]);
    expect(said.againstModels[0].overlaps[0].name).toBe(second);
    expect(said.againstModels[1].overlaps[0].name).toBe(first);
    const picture = await run(app([one, twin]), "stock_render", {});
    expect(picture.lastStepTook.map((m: { name: string }) => m.name)).toEqual([first, second]);
    mocks.result = stock([partOf(), partOf({ model: 2 })], { overlaps: [{ models: [1, 2], area: 3, at: [1, 2], cells: 4 }], steps: [{ ...stock([]).steps[0], against: [1, 2].map((model) => ({ model, held: { left: null, leftSloped: null, cutInto: null }, cutInto: null })) }, { ...stock([]).steps[0], stepId: "s2" }] as never, snapshots: [...stock([]).snapshots, ...stock([]).snapshots.slice(1)] as never });
    const middle = await run(app([one, twin]), "stock_render", { at: 1 });
    expect(middle.heldAtThisPoint.map((m: { name: string }) => m.name)).toEqual([first, second]);
  });

  it("names parts of names of their own as it did", async () => {
    mocks.result = stock([partOf(), partOf({ model: 2, name: "wedge.step" })], { overlaps: [{ models: [1, 2], area: 3, at: [1, 2], cells: 4 }] });
    const said = await run(app(), "timeline_build");
    expect(said.againstModels[0].name).toBe("bracket.step");
  });

  it("bounds the overlaps told", async () => {
    const overlaps = Array.from({ length: 15 }, (_, i) => ({ models: [1, 100 + i], area: 1, at: [0, 0], cells: 1 }));
    const p = await build({}, { overlaps: overlaps as never });
    expect(p.overlaps).toHaveLength(10);
    expect(p.overlapsInAll).toBe(15);
  });
});

describe("the size of an answer", () => {
  it("is bounded: four parts of 300 shapes each, not cut and with walls held, tell the worst few and count the rest", async () => {
    const wall = { places: 12, held: 40, length: 200, standing: 2, at: Array.from({ length: 12 }, (_, i) => [i, i] as [number, number]) };
    const shapes = Array.from({ length: 300 }, (_, i) => shape(100 + i, i % 3 === 0 ? "area" : i % 3 === 1 ? "hole" : "edge", i % 2 ? "inPart" : "notCut", i % 5 === 0 ? { wall } : {}));
    const parts = [1, 2, 3, 4].map((model) => partOf({ model, name: `part ${model}`, shapes, places: { largest: Array.from({ length: 12 }, () => ({ most: 1, at: [1, 2] as [number, number], area: 5, cells: 3, shape: 1 })), count: 50, area: 200 } }));
    mocks.result = stock(parts);
    const said = await run(app(), "timeline_build");
    const size = JSON.stringify(said.againstModels).length;
    expect(size).toBeLessThan(30000);
    const p = said.againstModels[0];
    expect(p.shapes.worst).toHaveLength(20);
    expect(p.shapes).toMatchObject({ notCutOrPartlyCut: 300, omitted: 280 });
    expect(p.shapes.omittedNote).toContain("20 worst");
    expect(p.shapes.byKind).toEqual({ area: 100, hole: 100, edge: 100 });
    // The not cut come first.
    expect(p.shapes.worst.every((s: { state: string }) => s.state === "notCut")).toBe(true);
    expect(p.places.largest).toHaveLength(5);
  });
});

describe("project_get after a run that failed, and with an older core", () => {
  it("says the stock could not be worked out, with the first error", async () => {
    const host = app();
    await host.apply({ type: "setTimeline", timeline: { project: host.state().project, result: null, errors: ["The tool is too short.", "More."] } });
    const said = await run(host, "project_get");
    expect(said.stockCheck).toMatchObject({ state: "failed", firstError: "The tool is too short." });
    expect(said.models[0].lastCheck).toBeNull();
  });

  it("says that this core does not give the check, where the stock is up to date and has no fields", async () => {
    mocks.result = stock(undefined);
    const host = app();
    await run(host, "timeline_build");
    const said = await run(host, "project_get");
    expect(said.stockCheck).toMatchObject({ state: "upToDate", note: "This core does not give the check against the model." });
    expect(said.models[0].lastCheck).toBeNull();
  });
});

describe("check_set where nothing changes, and where the core refuses the project", () => {
  it("says nothing changed where the number is the one in force, and does not call the stock out of date", async () => {
    mocks.result = stock([partOf()]);
    const host = app();
    await run(host, "timeline_build");
    await run(host, "check_set", { smallest: 0.2 });
    await run(host, "timeline_build");
    const said = await run(host, "check_set", { smallest: 0.2 });
    expect(said).toMatchObject({ smallest: 0.2, changed: false, note: "That is the number in force already: nothing changed." });
    expect((await run(host, "project_get")).stockCheck.state).toBe("upToDate");
    expect((await run(host, "check_set", { smallest: 0.05 })).changed).toBe(true);
  });

  it("answers the refusal, and not success, where the open project is one the core refuses", async () => {
    const host = app();
    // A project the core refuses whatever the number.
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, name: "Refused" }) });
    const said = await run(host, "check_set", { smallest: 0.2 });
    expect(said.refused).toBe("the project cannot be written");
    expect(host.now().project.check).toBeUndefined();
  });
});

describe("the picture laid over the stock", () => {
  const WOOD: [number, number, number] = [200, 180, 140];
  const px = (data: Uint8ClampedArray, i: number) => Array.from(data.slice(i * 4, i * 4 + 4));

  /** A picture of 4 × 4 pixels of wood, opaque but where \`clear\` says. */
  function picture(width: number, height: number, clear: number[] = []) {
    const data = new Uint8ClampedArray(width * height * 4);
    for (let i = 0; i < width * height; i++) data.set(clear.includes(i) ? [0, 0, 0, 0] : [...WOOD, 255], i * 4);
    return data;
  }

  it("colours the cell of a difference at its place, the top row being the grid's last", () => {
    const data = picture(2, 2);
    // A 2 × 2 grid, row 0 the front: the fault at (1, 0) is at the picture's bottom right.
    overlayAgainst(data, 2, 2, { diff: Float32Array.from([NaN, NaN, NaN, -0.5]).fill(NaN, 0, 3).fill(NaN), smallest: 0.05 }, 2, 2, WOOD);
    expect(px(data, 3)).toEqual([200, 180, 140, 255]);
    const grid = Float32Array.from([NaN, -0.5, NaN, NaN]);
    const again = picture(2, 2);
    overlayAgainst(again, 2, 2, { diff: grid, bits: Uint8Array.from([0, onPart, 0, 0]), smallest: 0.05 }, 2, 2, WOOD);
    expect(px(again, 3)).toEqual([...againstPixel(WOOD, -0.5, onPart, 0.05), 255]);
    expect(px(again, 0)).toEqual([...WOOD, 255]);
  });

  it("draws a fault in a cell cut right through, opaque, over the base given", () => {
    const data = picture(2, 2, [2]);
    // Row 0 of the grid is the picture's bottom row: pixels 2 and 3.
    overlayAgainst(data, 2, 2, { diff: Float32Array.from([-0.5, NaN, NaN, NaN]), bits: Uint8Array.from([onPart, 0, 0, 0]), smallest: 0.05 }, 2, 2, WOOD);
    expect(px(data, 2)).toEqual([...againstPixel(WOOD, -0.5, onPart, 0.05), 255]);
    // Clear elsewhere stays clear.
    const other = picture(2, 2, [0]);
    overlayAgainst(other, 2, 2, { diff: Float32Array.from([NaN, NaN, NaN, NaN]), smallest: 0.05 }, 2, 2, WOOD);
    expect(px(other, 0)[3]).toBe(0);
  });

  it("keeps a single cell's difference visible where the picture is smaller than the grid: the worst of a block, a cut winning", () => {
    // An 8 × 8 grid in a 2 × 2 picture: one cut into a part among wood left in the same block.
    const diff = new Float32Array(64).fill(NaN);
    const bits = new Uint8Array(64);
    diff[9] = 0.4; // wood left
    bits[9] = onPart;
    diff[10] = -0.1; // a cut by a drawn step, in the same 4 × 4 block (row 1, column 2)
    bits[10] = onPart | drawn;
    const data = picture(2, 2);
    overlayAgainst(data, 2, 2, { diff, bits, smallest: 0.05 }, 8, 8, WOOD);
    // Block (0, 0) is the bottom left pixel, index 2.
    expect(px(data, 2)).toEqual([...againstPixel(WOOD, -0.1, onPart | drawn, 0.05), 255]);
    expect(px(data, 3)).toEqual([...WOOD, 255]);
    expect(px(data, 0)).toEqual([...WOOD, 255]);
  });
});

describe("numbers an agent is given, without float noise", () => {
  it("rounds a hole's and an edge's numbers and an area's open margin to three decimals", async () => {
    const host = app();
    const noisy = { ...host.state().project.design!, regions: [
      { id: 20, layer: 1, outer: square(0, 0, 10, 10), holes: [], feature: { model: 1, key: "hole@a", kind: "hole", floor: 2, top: 12, open: 6.000000000000002, hole: { diameter: 10.30000000000002, end: "point", angle: 118.0000000000396, tip: 4.79827880859375 } } },
      { id: 21, layer: 1, outer: square(0, 0, 10, 10), holes: [], feature: { model: 1, key: "edge@a", kind: "edge", floor: 2, top: 12, edge: { side: "outside", width: 1.349999999999998, angle: 44.99999999999999 } } },
    ], layers: [{ id: 0, name: "L" }, { id: 1, name: "part", locked: true, model: 1 }] };
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, design: noisy as never }) });
    const shapes = (await run(host, "project_get")).shapes as Record<string, any>[];
    const of = (id: number) => shapes.find((s) => s.id === id)!;
    expect(of(20).hole).toEqual({ diameter: 10.3, end: "point", angle: 118, tip: 4.798 });
    expect(of(20).openMargin).toBe(6);
    expect(of(21).edge).toMatchObject({ side: "outside", width: 1.35, angle: 45 });
    // What is stored is as it came.
    expect(host.now().project.design!.regions[0].feature!.hole!.diameter).toBe(10.30000000000002);
  });

  it("rounds a file's board to three decimals in a timeline's answer", async () => {
    const built = { fileName: "f.nc", gcode: "", stock: { width: 61.50000095367432, height: 40, thickness: 18, through: 0.20000000000000018 }, stats: { lines: 1, cuttingLength: 1, minutes: 1, toolChangeMinutes: 0, toolChanges: 0, perTool: [] }, before: [], warnings: [], notes: [], narrow: [] };
    mocks.result = stock([partOf()], { files: [{ stepIds: ["s1"], built, complete: true, errors: [], problems: [] }] as never });
    const said = await run(app(), "timeline_build");
    expect(said.files[0].board).toEqual({ width: 61.5, height: 40, thickness: 18, through: 0.2 });
  });
});

describe("a part cut loose", () => {
  const build = async (change: Partial<PartChecked>) => {
    mocks.result = stock([partOf(change)]);
    return run(app(), "timeline_build");
  };

  it("is told with the step, where and how much, in the part's line, and as a fault to be reported", async () => {
    const said = await build({ cutLoose: { stepId: "s1", at: [25.04, 20], area: 1200.4 } });
    const p = said.againstModels[0];
    expect(p.cutLooseByStep).toEqual({ stepId: "s1", step: "Engrave", at: [25.04, 20], area: 1200.4 });
    expect(p.says).toBe('FAULT: cut loose by "Engrave": nothing holds it');
    expect(said.againstMeaning).toContain("A part cut loose (cutLooseByStep: a step cut it free of the stock and nothing holds it) is a FAULT too: report it to the user.");
  });

  it("is none where the core does not say, and is in project_get's line for the part", async () => {
    expect((await build({})).againstModels[0].cutLooseByStep).toBeNull();
    expect((await build({ cutLoose: null })).againstModels[0].cutLooseByStep).toBeNull();
    const host = app();
    mocks.result = stock([partOf({ cutLoose: { stepId: "s1", at: [1, 1], area: 3 } })]);
    await run(host, "timeline_build");
    expect((await run(host, "project_get")).models[0].lastCheck).toBe('FAULT: cut loose by "Engrave": nothing holds it');
  });
});
