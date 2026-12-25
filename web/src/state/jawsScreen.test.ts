// The settings and the bar's panel of the stepped jaws: the rows' logic, the bar's one number, the pictures, the tick and the 3D
// blocks, with a made-up jaw, and against the core where the page's copy of it is built (`npm run wasm`).

import { describe, expect, it } from "vitest";
import { commitNumber } from "../components/numberEntry";
import { lineProbe, type MissingValue } from "../components/axisProbe";
import type { ChuckJaws, FarEnd, JawsOnBar, MaterialHeld, Project } from "../core/types";
import { jawBlocks } from "../model/axisJawBlocks";
import { axisView } from "../model/axisView";
import { holdOn } from "./axis";
import { screenShows, sidePlaceholder } from "./axisScreen";
import { barNumber, holdDepth, holdsAsJaws, setBarNumber, setFace, setTick, startOnFace } from "./barBetween";
import { addStep, draftOf, jawOfDraft, removeStep, setStep } from "./jawDraft";
import { jawPicture, type PictureInput } from "./jawPictures";
import { withAxisSize } from "./machineAxis";
import { emptyDesign, newProject } from "./model";

const JAWS: ChuckJaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };

/** A round bar 20 across and 100 long on the axis of a machine with the made-up jaw. */
function barred(farEnd: FarEnd = "chuck"): Project {
  const project = newProject();
  const on = holdOn(project, "axis");
  if (!("project" in on)) throw new Error("not on the axis");
  const design = { ...emptyDesign(), width: 100, height: 20, scale: 1 };
  return { ...on.project, design, base: { ...on.project.base, bar: "round", thickness: 20 }, machine: { ...project.machine, axis: { jaws: JAWS, farEnd } } };
}

/** What the core says of the made-up jaw the usual way in on a bar 20 across: made up here too. */
const said = (over: Partial<JawsOnBar> = {}): JawsOnBar => ({
  heldOn: "tip",
  faces: ["tip", "inner", "outer"],
  startsOn: "tip",
  readings: [32, 46, 64],
  checked: false,
  tickedFor: { jaws: JAWS, heldOn: "tip", bar: { diameter: 20 }, at: 10 },
  mostIn: null,
  rangeWarning: null,
  chuck: [
    { from: 0, to: 8, radius: 16.8 },
    { from: 8, to: 15, radius: 23.5 },
    { from: 15, to: 20, radius: 32.4 },
    { from: 20, to: null, radius: 32.4 },
  ],
  secondChuck: null,
  ...over,
});

const made = <T extends object>(r: T | { refused: string }): T => {
  if ("refused" in r) throw new Error(r.refused);
  return r;
};

describe("the jaws' rows", () => {
  it("add and remove a step between two and four, and keep nothing until every size is typed", () => {
    let draft = draftOf(undefined);
    expect(draft.steps).toHaveLength(2);
    expect(removeStep(draft, 0)).toBe(draft);
    draft = addStep(addStep(addStep(draft)));
    expect(draft.steps).toHaveLength(4);
    expect(removeStep(draft, 3).steps).toHaveLength(3);
    expect(jawOfDraft(draftOf(undefined))).toEqual({ waiting: true });
    expect(jawOfDraft(draftOf(JAWS))).toEqual({ jaws: JAWS });
    expect(jawOfDraft(setStep(draftOf(JAWS), 2, "out", 30))).toHaveProperty("refused");
    expect(jawOfDraft(setStep(draftOf(JAWS), 2, "out", undefined))).toEqual({ waiting: true });
    expect(jawOfDraft(removeStep(draftOf(JAWS), 1))).toEqual({ jaws: { steps: [JAWS.steps[0], JAWS.steps[2]], thick: 10 } });
  });

  it("show the sweeps of the chucks there are only with no jaw, and the tailstock's body only with a tailstock", () => {
    expect(screenShows(undefined)).toEqual({ jawTyped: false, tailstockBody: true, sweeps: ["chuckDiameter"] });
    expect(screenShows({ farEnd: "chuck" })).toEqual({ jawTyped: false, tailstockBody: false, sweeps: ["chuckDiameter", "farChuckDiameter"] });
    expect(screenShows({ farEnd: "none" })).toEqual({ jawTyped: false, tailstockBody: false, sweeps: ["chuckDiameter"] });
    expect(screenShows({ farEnd: "chuck", jaws: JAWS }).sweeps).toEqual([]);
  });

  it("store a sweep of 50 typed, the field being empty until then", () => {
    const stored: (number | undefined)[] = [];
    commitNumber("50", undefined, { optional: true }, String, (v) => stored.push(v), true);
    expect(stored).toEqual([50]);
    expect(made(withAxisSize(newProject().machine, "chuckDiameter", 50)).machine.axis).toEqual({ chuckDiameter: 50 });
  });

  it("show in an empty side of the housing half of the typed width, else what the core ships", () => {
    const machine = newProject().machine;
    expect([sidePlaceholder(machine, "spindleLeft"), sidePlaceholder(machine, "spindleRight")]).toEqual(["35", "45"]);
    expect(sidePlaceholder({ ...machine, spindleDiameter: 60 }, "spindleRight")).toBe("30");
  });
});

describe("the bar's one number", () => {
  it("is the material between the tips with two chucks: each chuck holds what the jaws let in, and the length follows", () => {
    expect(holdDepth(said())).toBe(20);
    expect(holdDepth(said({ mostIn: 12 }))).toBe(12);
    expect(holdDepth(said({ chuck: null }))).toBeNull();
    const bar = made(setBarNumber(barred(), 80, 20)).project;
    expect(bar.design!.width).toBe(120);
    expect(bar.base).toMatchObject({ inChuck: 20, inFarChuck: 20, tailstock: true });
    expect(barNumber(bar)).toBe(80);
  });

  it("is what sticks out of the jaws with a tailstock or nothing", () => {
    for (const far of ["tailstock", "none"] as const) {
      const bar = made(setBarNumber(barred(far), 80, 20)).project;
      expect(bar.design!.width).toBe(100);
      expect(bar.base.inChuck).toBe(20);
      expect(bar.base.inFarChuck).toBeUndefined();
      expect(barNumber(bar)).toBe(80);
    }
  });

  it("is not there until what is in the chucks is said, and is refused past the longest bar", () => {
    expect(barNumber(barred())).toBeNull();
    expect(setBarNumber(barred(), 190, 20)).toHaveProperty("refused");
    expect(setBarNumber(barred(), 0, 20)).toHaveProperty("refused");
    expect(made(setBarNumber(made(setBarNumber(barred(), 80, 20)).project, undefined, 20)).project.base).not.toHaveProperty("inChuck");
  });

  it("stays as the face changes, what is in each chuck following the face", () => {
    const bar = made(setBarNumber(barred(), 80, 20)).project;
    const faced = made(setFace(bar, "inner", 12)).project;
    expect(faced.base).toMatchObject({ heldOn: "inner", inChuck: 12, inFarChuck: 12 });
    expect([faced.design!.width, barNumber(faced)]).toEqual([104, 80]);
    expect(made(setFace(faced, "tip", 20)).project.base.heldOn).toBeUndefined();
  });

  it("says where what is in the chucks is no more what the jaws let in", () => {
    const bar = made(setBarNumber(barred(), 80, 20)).project;
    expect(holdsAsJaws(bar, 20)).toBe(true);
    expect(holdsAsJaws(bar, 12)).toBe(false);
    expect(holdsAsJaws(barred(), 12)).toBe(true);
  });

  it("starts a bar newly on the axis on the face offered, and leaves a said one", () => {
    expect(startOnFace(barred(), "outer").base.heldOn).toBe("outer");
    const inner = made(setFace(barred(), "inner", null)).project;
    expect(startOnFace(inner, "outer")).toBe(inner);
    expect(startOnFace(barred(), "tip").base.heldOn).toBeUndefined();
  });

  it("keeps the readings with what they are ticked for, and takes them off", () => {
    const ticked = setTick(barred(), said(), true);
    expect(ticked.base.jawsChecked).toEqual({ readings: [32, 46, 64], of: said().tickedFor });
    expect(setTick(ticked, said(), false).base).not.toHaveProperty("jawsChecked");
    expect(setTick(barred(), said({ readings: null }), true).base.jawsChecked).toBeUndefined();
  });
});

const input = (over: Partial<PictureInput> = {}): PictureInput => ({
  jaws: said(),
  half: 10,
  free: 80,
  clearance: 2,
  bodyRadius: 25,
  farEnd: "chuck",
  held: true,
  tailstockRadius: 35,
  ...over,
});

describe("the pictures from the core's stretches", () => {
  it("draw a step for each stretch, mirrored at a second chuck, with the walls at the tips", () => {
    const picture = jawPicture(input());
    const jaws = picture.rects.filter((r) => r.kind === "jaw");
    expect(jaws).toHaveLength(12);
    // The first stretch is at the tips, from where the jaw grips to half the reading.
    expect(jaws[1]).toMatchObject({ x: -8, width: 8, y: 10, height: 6 });
    expect(picture.walls).toEqual([0, 80]);
    expect(picture.sweeps).toHaveLength(2);
    // The housing stays the clearance above the jaws, from the clearance before each stretch.
    expect(picture.sweeps[0].startsWith("M2 -18.8")).toBe(true);
    expect(picture.dims.map((d) => d.label)).toEqual(["80 between the tips", "2"]);
    expect(picture.rects.find((r) => r.kind === "bar")).toMatchObject({ x: -20, width: 120 });
  });

  it("draw the bar to the step reversed, and a tailstock or nothing at the far end", () => {
    const reversed = jawPicture(input({ jaws: said({ mostIn: 12, chuck: [{ from: 0, to: 20, radius: 33 }, { from: 20, to: null, radius: 33 }], readings: [46] }), farEnd: "none" }));
    expect(reversed.rects.find((r) => r.kind === "bar")).toMatchObject({ x: -12, width: 92 });
    expect(reversed.walls).toEqual([0]);
    const tail = jawPicture(input({ farEnd: "tailstock" }));
    expect(tail.paths).toHaveLength(1);
    expect(tail.rects.some((r) => r.kind === "tail")).toBe(true);
    expect(jawPicture(input({ chuckOnly: true })).walls).toEqual([0]);
  });

  it("make the 3D jaws' blocks at each chuck, and none while the bar does not say how much is in it", () => {
    const held = {
      held: "axis",
      length: 120,
      inChuck: 20,
      inFarChuck: 20,
      module: { jaws: { value: JAWS }, jawsFace: { value: 44 }, chuckDiameter: { value: 50 }, farChuckDiameter: { value: 50 } },
      noToolGoes: { chuck: { diameter: 65, reachesTo: 20 }, tailstock: null, secondChuck: { diameter: 65, beginsAt: 100, holds: 20 }, clearance: 2 },
    } as unknown as MaterialHeld;
    const blocks = jawBlocks(said(), held)!;
    expect(blocks.first.face).toBe(0);
    expect(blocks.first.blocks[0]).toEqual({ from: 12, to: 20, inner: 10, outer: 16 });
    expect(blocks.second!.face).toBe(120);
    expect(blocks.second!.blocks[0]).toEqual({ from: 100, to: 108, inner: 10, outer: 16 });
    expect(jawBlocks(said(), { ...held, inChuck: null })).toBeNull();
    expect(jawBlocks(null, held)).toBeNull();
    const view = axisView(held, { depth: 20, thickness: 20 }, 20, false, "", undefined, said())!;
    expect(view.chuck).toEqual({ body: { from: -46, to: 0, radius: 25 }, over: null });
    expect(view.jaws).toEqual(blocks);
    expect(axisView(held, { depth: 20, thickness: 20 }, 20, false)!.chuck.over).not.toBeNull();
  });
});

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const jawsOn = (project: Project): JawsOnBar => JSON.parse(wasm.jawsOnBar(JSON.stringify(project)));
  const line = (project: Project, missing: MissingValue): string => {
    const probe = lineProbe(project, missing)!;
    return JSON.parse(wasm.stepCuts(JSON.stringify(probe.project), probe.stepId)!).refused[0];
  };

  it("says the lines of a sweep and of the back by their fields", () => {
    for (const far of ["tailstock", "chuck"] as const) {
      const bare = barred(far);
      const none = { ...bare, machine: { ...bare.machine, axis: { farEnd: far } } };
      expect(line(none, "sweep")).toContain("jaws reach as they turn is not known");
      expect(line(none, "backY")).toContain("back");
    }
    const two = barred("chuck");
    expect(line({ ...two, machine: { ...two.machine, axis: { farEnd: "chuck" } } }, "farSweep")).toContain("second chuck's jaws");
  });

  it("holds what the jaws let in, and a tick that a change of the jaw takes back", () => {
    const bar = barred();
    const jaws = jawsOn(bar);
    const hold = holdDepth(jaws)!;
    expect(hold).toBe(20);
    const inner = holdDepth(jawsOn(made(setFace(bar, "inner", null)).project))!;
    expect(inner).toBeLessThan(hold);
    const numbered = made(setBarNumber(bar, 80, hold)).project;
    const ticked = setTick(numbered, jawsOn(numbered), true);
    expect(jawsOn(ticked).checked).toBe(true);
    const other = { ...ticked, machine: { ...ticked.machine, axis: { ...ticked.machine.axis, jaws: { ...JAWS, thick: 11 } } } };
    expect(jawsOn(other).checked).toBe(false);
  });
});
