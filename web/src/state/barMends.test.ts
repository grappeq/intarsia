// The bar on the 4th axis after the machine changed under it, the face it starts on, the jaws' rows, the tick's storing and the fields
// that take a number typed anew. With a made-up jaw, and no window.

import { describe, expect, it } from "vitest";
import { commitNumber, entryKind } from "../components/numberEntry";
import type { ChuckJaws, FarEnd, JawsOnBar, Machine, MachineAxis, Project } from "../core/types";
import { barLength, holdOn, setSticksOut, sticksOut } from "./axis";
import { withFarEnd } from "./axisFarEnd";
import { typedJaws, withJaws } from "./axisJaws";
import { barNumber, setBarNumber, tickAction } from "./barBetween";
import { barStale, mended, setInFarChuck } from "./barStale";
import { addStep, applyDraft, draftOf, removeStep, setStep } from "./jawDraft";
import { withAxisSize } from "./machineAxis";
import { emptyDesign, newProject } from "./model";
import { beginStartFace, endStartFace, startFaceNow } from "./startFace";

const JAWS: ChuckJaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };

function barred(farEnd: FarEnd = "chuck", jaws: ChuckJaws | undefined = JAWS): Project {
  const project = newProject();
  const on = holdOn(project, "axis");
  if (!("project" in on)) throw new Error("not on the axis");
  const design = { ...emptyDesign(), width: 100, height: 20, scale: 1 };
  return { ...on.project, design, base: { ...on.project.base, bar: "round", thickness: 20 }, machine: { ...project.machine, axis: { ...(jaws ? { jaws } : {}), farEnd } } };
}

const made = <T extends object>(r: T | { refused: string }): T => {
  if ("refused" in r) throw new Error(r.refused);
  return r;
};

/** A bar with 80 mm between two chucks that hold 20 mm each: 120 mm long, as the page makes it. */
const between = (): Project => made(setBarNumber(barred(), 80, 20)).project;
const onMachine = (project: Project, machine: Machine): Project => ({ ...project, machine });
const farTo = (project: Project, far: FarEnd): Project => onMachine(project, made(withFarEnd(project.machine, far)).machine);

describe("a bar after the far end changed", () => {
  it("says the second chuck's stretch it still holds, and clears it, the length staying", () => {
    const bar = farTo(between(), "tailstock");
    expect(bar.base.inFarChuck).toBe(20);
    const stale = barStale(bar, 20)!;
    expect(stale.line).toContain("20 mm are in a second chuck");
    expect(stale.button).toBe("Clear it: the bar stays 120 mm long");
    const put = made(stale.put(bar)).project;
    expect(put.base).not.toHaveProperty("inFarChuck");
    expect(put.base.tailstock).toBe(true);
    expect([barLength(put), barNumber(put)]).toEqual([120, 100]);
    expect(barStale(put, 20)).toBeNull();
  });

  it("frees the far end too where nothing stands there, and says where only that is left", () => {
    const bar = farTo(between(), "none");
    const stale = barStale(bar, 20)!;
    expect(stale.button).toBe("Clear it and free the far end: the bar stays 120 mm long");
    const put = made(stale.put(bar)).project;
    expect(put.base).not.toHaveProperty("tailstock");
    const held = { ...put, base: { ...put.base, tailstock: true } };
    expect(barStale(held, 20)!.button).toContain("Free it");
    expect(made(barStale(held, 20)!.put(held)).project.base).not.toHaveProperty("tailstock");
  });

  it("is put right by the shown number typed again", () => {
    const bar = farTo(between(), "tailstock");
    expect(barNumber(bar)).toBe(100);
    const typed = made(setBarNumber(bar, 100, 20)).project;
    expect(typed.base).not.toHaveProperty("inFarChuck");
    expect(barStale(typed, 20)).toBeNull();
    const bed = farTo(made(setBarNumber(barred("chuck", undefined), 80, 20)).project, "tailstock");
    expect(made(setSticksOut(mended(bed), sticksOut(bed)!)).project.base).not.toHaveProperty("inFarChuck");
  });

  it("holds a free far end in a second chuck that the bar says something is in", () => {
    const bar = between();
    const free = { ...bar, base: { ...bar.base, tailstock: undefined } };
    const stale = barStale(free, 20)!;
    expect(stale.line).toContain("the far end is free");
    expect(made(stale.put(free)).project.base).toMatchObject({ tailstock: true, inFarChuck: 20 });
  });

  it("says the length the bar becomes where the jaws let in another stretch", () => {
    const bar = between();
    expect(barStale(bar, 20)).toBeNull();
    const stale = barStale(bar, 12)!;
    expect(stale.button).toBe("Put it so: the bar becomes 104 mm long");
    expect(made(stale.put(bar)).project.base).toMatchObject({ inChuck: 12, inFarChuck: 12 });
  });
});

describe("a bar after the jaws were removed", () => {
  it("keeps what the second chuck holds, which the panel without a jaw has a field for", () => {
    const bar = between();
    const bare = onMachine(bar, made(withJaws(bar.machine, undefined)).machine);
    expect(bare.machine.axis).toEqual({ farEnd: "chuck" });
    expect(bare.base.inFarChuck).toBe(20);
    expect(barStale(bare, null)).toBeNull();
    expect(made(setInFarChuck(bare, undefined)).project.base).not.toHaveProperty("inFarChuck");
    expect(made(setInFarChuck(bare, 35)).project.base.inFarChuck).toBe(35);
    expect(setInFarChuck(bare, 100)).toHaveProperty("refused");
  });
});

describe("the face a bar newly on the axis starts on", () => {
  const faced = (project: Project, heldOn: Project["base"]["heldOn"]): Project => ({ ...project, base: { ...project.base, heldOn } });

  it("follows the core's offer as the bar's size is typed, and no further once a face is said", () => {
    const bar = barred();
    beginStartFace(bar.id);
    expect(startFaceNow(bar, "tip")).toBeNull();
    expect(startFaceNow(bar, "outer")).toBe("outer");
    expect(startFaceNow(faced(bar, "outer"), "outer")).toBeNull();
    expect(startFaceNow(faced(bar, "outer"), "tip")).toBe("tip");
    endStartFace(bar.id);
    expect(startFaceNow(bar, "inner")).toBeNull();
  });

  it("leaves a face that was changed elsewhere, ticked readings, and a project opened as it was", () => {
    const bar = barred();
    beginStartFace(bar.id);
    expect(startFaceNow(faced(bar, "inner"), "outer")).toBeNull();
    expect(startFaceNow(bar, "outer")).toBeNull();
    beginStartFace(bar.id);
    const ticked = { ...bar, base: { ...bar.base, jawsChecked: { readings: [32], of: { jaws: JAWS, heldOn: "tip" as const, at: 10, bar: { diameter: 20 } } } } };
    expect(startFaceNow(ticked, "outer")).toBeNull();
    expect(startFaceNow(barred(), "outer")).toBeNull();
  });
});

describe("the tick", () => {
  it("is stored from the box as it was tapped, whatever the box says later", () => {
    const jaws = { readings: [32, 46], tickedFor: { jaws: JAWS, heldOn: "tip", bar: { diameter: 20 }, at: 10 } } as unknown as JawsOnBar;
    const box = { checked: true };
    const action = tickAction(jaws, box);
    box.checked = false;
    expect(action.update(barred()).base.jawsChecked).toEqual({ readings: [32, 46], of: jaws.tickedFor });
  });
});

describe("the jaws' rows", () => {
  const bare: Machine = { ...newProject().machine, axis: { farEnd: "chuck" } };

  const steps = (made: { machine?: { axis?: MachineAxis } }) => typedJaws(made.machine?.axis)!.steps;

  it("keep the jaw as a size is edited, a row added and filled, and a row removed", () => {
    let draft = draftOf(JAWS);
    expect(steps(applyDraft(bare, setStep(draft, 1, "wide", 8)))[1]).toEqual({ wide: 8, out: 12 });
    draft = addStep(draft);
    expect(applyDraft(bare, draft)).toEqual({ refused: null });
    draft = setStep(setStep(draft, 3, "wide", 4), 3, "out", 2);
    expect(steps(applyDraft(bare, draft))).toHaveLength(4);
    expect(steps(applyDraft(bare, removeStep(draft, 1))).map((s) => s.wide)).toEqual([6, 9, 4]);
    expect(applyDraft(bare, setStep(draft, 3, "out", 9)).refused).toContain("standing less far out");
  });
});

describe("a number typed", () => {
  const show = (v: number | undefined) => (v === undefined ? "" : String(v));

  it("is taken although it is the default shown, where the field says so", () => {
    const stored: (number | undefined)[] = [];
    commitNumber("44", 44, { retake: true }, show, (v) => stored.push(v), true);
    expect(stored).toEqual([44]);
    expect(entryKind("44", 44, { retake: true }, show)).toBe("new");
    commitNumber("44", 44, {}, show, (v) => stored.push(v), true);
    expect(stored).toEqual([44]);
    expect(made(withAxisSize(newProject().machine, "jawsFace", 44)).machine.axis).toEqual({ jawsFace: 44 });
  });

  it("may be below 0 for where the back is", () => {
    const stored: (number | undefined)[] = [];
    commitNumber("-190,5", undefined, { min: -1000, max: 0, optional: true }, show, (v) => stored.push(v), true);
    expect(stored).toEqual([-190.5]);
    expect(made(withAxisSize(newProject().machine, "backY", -190.5)).machine.axis).toEqual({ backY: -190.5 });
  });
});
