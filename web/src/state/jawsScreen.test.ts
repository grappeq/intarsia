// The settings and the bar's panel of the stepped jaws: the rows' logic, the bar's one number, the pictures, the caliper's marks and the 3D
// blocks, with a made-up jaw, and against the core where the page's copy of it is built (`npm run wasm`).

import { describe, expect, it } from "vitest";
import { commitNumber } from "../components/numberEntry";
import { lineProbe, type MissingValue } from "../components/axisProbe";
import type { ChuckJaws, FarEnd, JawsOnBar, MaterialHeld, Project } from "../core/types";
import { jawBlocks } from "../model/axisJawBlocks";
import { axisView } from "../model/axisView";
import { barLength, holdOn, setBarLength, setFace, setFarEnd } from "./axis";
import { screenShows, sideDefault } from "./axisScreen";
import { holdDepth, jawsTakeIn } from "./axisJaws";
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
  gripsAt: 10,
  gripped: 10,
  steps: [
    { from: 0, to: 6, inner: 10, outer: 16 },
    { from: 6, to: 13, inner: 10, outer: 23 },
    { from: 13, to: 20, inner: 10, outer: 32 },
    // One wholly past the axis.
    { from: 20, to: 21, inner: 0, outer: 0 },
  ],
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

  it("show the sweeps of the chucks there are only with the jaws removed, and the tailstock's body only with a tailstock", () => {
    expect(screenShows(undefined)).toEqual({ jaws: true, tailstockBody: true, sweeps: [] });
    expect(screenShows({ farEnd: "chuck", jaws: "none" })).toEqual({ jaws: false, tailstockBody: false, sweeps: ["chuckDiameter", "farChuckDiameter"] });
    expect(screenShows({ farEnd: "none", jaws: "none" })).toEqual({ jaws: false, tailstockBody: false, sweeps: ["chuckDiameter"] });
    expect(screenShows({ farEnd: "chuck", jaws: JAWS }).sweeps).toEqual([]);
  });

  it("store a sweep of 50 typed, the field being empty until then", () => {
    const stored: (number | undefined)[] = [];
    commitNumber("50", undefined, { optional: true }, String, (v) => stored.push(v), true);
    expect(stored).toEqual([50]);
    expect(made(withAxisSize(newProject().machine, "chuckDiameter", 50)).machine.axis).toEqual({ chuckDiameter: 50 });
  });

  it("show in a side of the housing that is not typed half of the typed width, else what the core ships", () => {
    const machine = newProject().machine;
    expect([sideDefault(machine, "spindleLeft"), sideDefault(machine, "spindleRight")]).toEqual([35, 45]);
    expect(sideDefault({ ...machine, spindleDiameter: 60 }, "spindleRight")).toBe(30);
  });
});

describe("the bar's one length", () => {
  const held = (far: FarEnd): Project => made(setBarLength(made(setFarEnd(barred(far), far !== "none")).project, 80)).project;

  it("is the page's width, whatever holds the far end", () => {
    for (const far of ["chuck", "tailstock", "none"] as const) {
      const bar = held(far);
      expect([bar.design!.width, barLength(bar)]).toEqual([80, 80]);
    }
  });

  it("is refused past the longest bar, what the jaws take in counted, and at 0", () => {
    // The made-up jaw takes the bar 20 mm past its tips at each chuck: 200 mm in all.
    expect(setBarLength(barred(), 160)).toHaveProperty("project");
    expect(setBarLength(barred(), 160.1)).toHaveProperty("refused");
    expect(setBarLength(barred("tailstock"), 180)).toHaveProperty("project");
    expect(setBarLength(barred("tailstock"), 180.1)).toHaveProperty("refused");
    expect(setBarLength(barred(), 0)).toHaveProperty("refused");
  });

  it("stays as the face changes, with the shapes, what the jaws take in following the face", () => {
    const bar = held("chuck");
    const faced = made(setFace(bar, "inner")).project;
    expect(faced.base.heldOn).toBe("inner");
    expect(faced.design).toEqual(bar.design);
    expect([jawsTakeIn(bar.machine.axis, "tip"), jawsTakeIn(bar.machine.axis, "inner")]).toEqual([20, 15]);
    expect(made(setFace(faced, "tip")).project.base.heldOn).toBeUndefined();
  });

  it("is what the core's stretches begin at, to draw the grey ends by", () => {
    expect(holdDepth(said())).toBe(20);
    expect(holdDepth(said({ mostIn: 12 }))).toBe(12);
    expect(holdDepth(said({ chuck: null }))).toBeNull();
  });
});

const input = (over: Partial<PictureInput> = {}): PictureInput => ({
  jaws: said(),
  half: 10,
  free: 80,
  said: true,
  clearance: 2,
  bodyRadius: 25,
  farEnd: "chuck",
  held: true,
  tailstockRadius: 35,
  ...over,
});

describe("the pictures from the core's steps and stretches", () => {
  it("draw a rect on each side of the axis for each step, mirrored at a second chuck, with the walls at the tips", () => {
    const picture = jawPicture(input());
    const jaws = picture.rects.filter((r) => r.kind === "jaw");
    expect(jaws).toHaveLength(12);
    // The first step is at the tips, from its inner to its outer; one wholly past the axis draws nothing.
    expect(jaws[1]).toMatchObject({ x: -6, width: 6, y: 10, height: 6 });
    // Mirrored at the second chuck.
    expect(jaws[7]).toMatchObject({ x: 80, width: 6, y: 10, height: 6 });
    expect(picture.walls).toEqual([0, 80]);
    expect(picture.sweeps).toHaveLength(2);
    // What the jaws sweep, as the core says it, and no more.
    expect(picture.sweeps[0].startsWith("M0 -16.8L-8 -16.8")).toBe(true);
    expect(picture.dims.map((d) => d.label)).toEqual(["80 between the jaws", "2"]);
    expect(picture.rects.find((r) => r.kind === "bar")).toMatchObject({ x: 0, width: 80 });
    expect(picture.rects.filter((r) => r.kind === "held")).toMatchObject([{ x: -20, width: 20 }, { x: 80, width: 20 }]);
  });

  it("draw the bar to the step reversed, and a tailstock or nothing at the far end", () => {
    const reversed = jawPicture(input({ jaws: said({ mostIn: 12, chuck: [{ from: 0, to: 20, radius: 33 }, { from: 20, to: null, radius: 33 }], readings: [46], steps: [{ from: 4, to: 12, inner: 10, outer: 23 }] }), farEnd: "none" }));
    expect(reversed.rects.find((r) => r.kind === "bar")).toMatchObject({ x: 0, width: 80 });
    expect(reversed.rects.filter((r) => r.kind === "held")).toMatchObject([{ x: -12, width: 12 }]);
    expect(reversed.walls).toEqual([0]);
    // The step the core gives, and no other made up behind where the bar ends.
    expect(reversed.rects.filter((r) => r.kind === "jaw")).toEqual([
      { kind: "jaw", x: -12, width: 8, y: -23, height: 13 },
      { kind: "jaw", x: -12, width: 8, y: 10, height: 13 },
    ]);
    const tail = jawPicture(input({ farEnd: "tailstock" }));
    expect(tail.paths).toHaveLength(1);
    expect(tail.rects.some((r) => r.kind === "tail")).toBe(true);
    expect(jawPicture(input({ chuckOnly: true })).walls).toEqual([0]);
  });

  it("mark where a caliper is held at each stretch, with its reading and room for it, only where asked", () => {
    expect(jawPicture(input({ chuckOnly: true })).calipers).toEqual([]);
    const picture = jawPicture(input({ chuckOnly: true, caliper: true }));
    expect(picture.calipers).toEqual([
      { at: -4, half: 16, label: "32" },
      { at: -11.5, half: 23, label: "46" },
      { at: -17.5, half: 32, label: "64" },
    ]);
    const [x, y, width, height] = picture.viewBox;
    for (const c of picture.calipers) {
      expect(c.at + 2 + c.label.length * 0.6 * picture.font).toBeLessThan(x + width);
      expect(-c.half - picture.font / 2).toBeGreaterThan(y);
      expect(c.half).toBeLessThan(y + height);
    }
  });

  it("make the 3D jaws' blocks at each chuck, the first's tips at x 0 and the second's where the core says", () => {
    const of = (farEnd: "chuck" | "tailstock" | "none"): MaterialHeld =>
      ({
        held: "axis",
        length: 80,
        jawsGrip: { chuck: 20, secondChuck: farEnd === "chuck" ? 20 : null },
        module: { jaws: { value: JAWS }, jawsFace: { value: 44 }, chuckDiameter: { value: 50 }, farChuckDiameter: { value: 50 } },
        noToolGoes: { chuck: { diameter: 65, reachesTo: 0 }, tailstock: farEnd === "tailstock" ? { diameter: 70, beginsAt: 80 } : null, secondChuck: farEnd === "chuck" ? { diameter: 65, beginsAt: 80 } : null, clearance: 2 },
      }) as unknown as MaterialHeld;
    const held = of("chuck");
    const blocks = jawBlocks(said(), held)!;
    expect(blocks.first.face).toBe(-20);
    expect(blocks.first.blocks).toEqual([
      { from: -6, to: 0, inner: 10, outer: 16 },
      { from: -13, to: -6, inner: 10, outer: 23 },
      { from: -20, to: -13, inner: 10, outer: 32 },
    ]);
    expect(blocks.second!.face).toBe(100);
    expect(blocks.second!.blocks[0]).toEqual({ from: 80, to: 86, inner: 10, outer: 16 });
    for (const far of ["tailstock", "none"] as const) {
      expect(jawBlocks(said(), of(far))!.first).toEqual(blocks.first);
      expect(jawBlocks(said(), of(far))!.second).toBeNull();
    }
    expect(jawBlocks(null, held)).toBeNull();
    const view = axisView(held, { depth: 20, thickness: 20 }, 20, false, "", undefined, said())!;
    expect(view.chuck).toEqual({ body: { from: -66, to: -20, radius: 25 } });
    expect(view.jaws).toEqual(blocks);
    expect(axisView(held, { depth: 20, thickness: 20 }, 20, false)!.chuck.body).toEqual({ from: -46, to: 0, radius: 32.5 });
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

  it("says the lines of a sweep by its field where the chucks are said to have no jaws, and none where the jaws are by default", () => {
    for (const far of ["tailstock", "chuck"] as const) {
      const bare = barred(far);
      const none = { ...bare, machine: { ...bare.machine, axis: { jaws: "none" as const, farEnd: far } } };
      expect(line(none, "sweep")).toContain("jaws reach as they turn is not known");
      expect(lineProbe({ ...bare, machine: { ...bare.machine, axis: { farEnd: far } } }, "sweep")).toBeNull();
    }
    const two = barred("chuck");
    expect(line({ ...two, machine: { ...two.machine, axis: { jaws: "none", farEnd: "chuck" } } }, "farSweep")).toContain("second chuck's jaws");
  });

  it("takes in as much past the tips as the page counts towards the longest bar", () => {
    const bar = barred();
    for (const on of jawsOn(bar).faces) {
      const faced = made(setFace(bar, on)).project;
      expect(holdDepth(jawsOn(faced)), on).toBe(jawsTakeIn(faced.machine.axis, on));
    }
    expect(jawsTakeIn(bar.machine.axis, "tip")).toBe(20);
  });

  it("draws every face's picture from the core's steps, with a caliper reading for each stretch", () => {
    const bar = barred();
    for (const on of jawsOn(bar).faces) {
      const jaws = jawsOn(made(setFace(bar, on)).project);
      const picture = jawPicture(input({ jaws, half: jaws.gripped!, chuckOnly: true, caliper: true }));
      const drawn = jaws.steps!.filter((s) => s.outer > s.inner);
      expect(picture.rects.filter((r) => r.kind === "jaw"), on).toHaveLength(2 * drawn.length);
      expect(picture.calipers.map((c) => c.half * 2), on).toEqual(jaws.readings!.map((r) => expect.closeTo(r, 1)));
      expect(jaws.readings, on).toHaveLength(jaws.chuck!.length - 1);
    }
  });

  it("opens a project that holds the old jawsChecked, of any shape, without it", () => {
    const bar = barred();
    for (const jawsChecked of [{ readings: [32], of: { jaws: JAWS, heldOn: "tip", at: 10, bar: { diameter: 20 } } }, [1, 2], "yes", 5, null]) {
      const opened: Project = JSON.parse(wasm.projectFromFile(wasm.projectToFile(JSON.stringify({ ...bar, base: { ...bar.base, jawsChecked } }))));
      expect(opened.base, JSON.stringify(jawsChecked)).not.toHaveProperty("jawsChecked");
      expect(opened.base.held).toBe("axis");
      const file = JSON.parse(wasm.projectToFile(JSON.stringify(bar)));
      file.project.base.jawsChecked = jawsChecked;
      expect(JSON.parse(wasm.projectFromFile(JSON.stringify(file))).base, JSON.stringify(jawsChecked)).not.toHaveProperty("jawsChecked");
    }
  });
});
