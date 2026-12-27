// The bar on the 4th axis after the machine changed under it, the face it starts on, the jaws' rows and the fields
// that take a number typed anew. With a made-up jaw, and no window.

import { describe, expect, it } from "vitest";
import { commitNumber, entryKind } from "../components/numberEntry";
import type { ChuckJaws, FarEnd, Machine, MachineAxis, Project } from "../core/types";
import { barLength, holdOn, setBarLength, setFarEnd } from "./axis";
import { withFarEnd } from "./axisFarEnd";
import { typedJaws, withJaws } from "./axisJaws";
import { barStale } from "./barStale";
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

/** A bar with 80 mm between two chucks, as the page makes it. */
const between = (): Project => made(setBarLength(made(setFarEnd(barred(), true)).project, 80)).project;
const onMachine = (project: Project, machine: Machine): Project => ({ ...project, machine });
const farTo = (project: Project, far: FarEnd): Project => onMachine(project, made(withFarEnd(project.machine, far)).machine);

describe("a bar after the far end changed", () => {
  it("says nothing while the bar is as the machine is", () => {
    expect(barStale(between())).toBeNull();
    expect(barStale(made(setBarLength(barred("none"), 80)).project)).toBeNull();
    // A free end on a tailstock machine is a choice, not stale.
    expect(barStale(made(setBarLength(barred("tailstock"), 80)).project)).toBeNull();
    expect(barStale(made(setBarLength(made(setFarEnd(barred("tailstock"), true)).project, 80)).project)).toBeNull();
  });

  it("puts a bar of a second chuck on the tailstock, and asks the length again", () => {
    const bar = farTo(between(), "tailstock");
    expect(bar.base.farEnd).toBe("chuck");
    const stale = barStale(bar)!;
    expect(stale.line).toContain("set up in a second chuck, and the machine has a tailstock");
    expect(stale.button).toBe("Put it on the tailstock, and type the length");
    const put = made(stale.put(bar)).project;
    expect([put.base.farEnd, put.base.lengthNotSaid, barLength(put)]).toEqual(["tailstock", true, 80]);
    expect(barStale(put)).toBeNull();
  });

  it("frees the far end where nothing stands there, the length staying only from a tailstock", () => {
    const bar = farTo(between(), "none");
    const stale = barStale(bar)!;
    expect(stale.button).toBe("Free the far end, and type the length");
    const put = made(stale.put(bar)).project;
    expect(put.base).not.toHaveProperty("farEnd");
    expect(put.base.lengthNotSaid).toBe(true);
    const tail = farTo(made(setBarLength(made(setFarEnd(barred("tailstock"), true)).project, 80)).project, "none");
    const held = barStale(tail)!;
    expect(held.button).toBe("Free it: the bar stays 80 mm long");
    const freed = made(held.put(tail)).project;
    expect(freed.base).not.toHaveProperty("farEnd");
    expect([freed.base.lengthNotSaid, barLength(freed)]).toEqual([undefined, 80]);
    expect(barStale(freed)).toBeNull();
  });

  it("holds a bar in a second chuck the machine has got, whether it was free or on a tailstock", () => {
    const free = made(setBarLength(barred("none"), 80)).project;
    const tail = made(setBarLength(made(setFarEnd(barred("tailstock"), true)).project, 80)).project;
    for (const [was, word] of [[free, "free"], [tail, "tailstock"]] as const) {
      const bar = farTo(was, "chuck");
      const stale = barStale(bar)!;
      expect(stale.line).toContain(word);
      const put = made(stale.put(bar)).project;
      expect([put.base.farEnd, put.base.lengthNotSaid]).toEqual(["chuck", true]);
      expect(barStale(put)).toBeNull();
    }
  });

  it("is put right by the length typed", () => {
    const bar = farTo(between(), "tailstock");
    const typed = made(setBarLength(bar, 90)).project;
    expect(typed.base.farEnd).toBe("tailstock");
    expect(barStale(typed)).toBeNull();
  });
});

describe("a bar after the jaws were removed", () => {
  it("keeps its far end and its length", () => {
    const bar = between();
    const bare = onMachine(bar, made(withJaws(bar.machine, undefined)).machine);
    expect(bare.machine.axis).toEqual({ farEnd: "chuck" });
    expect([bare.base.farEnd, barLength(bare)]).toEqual(["chuck", 80]);
    expect(barStale(bare)).toBeNull();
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

  it("leaves a face that was changed elsewhere, and a project opened as it was", () => {
    const bar = barred();
    beginStartFace(bar.id);
    expect(startFaceNow(faced(bar, "inner"), "outer")).toBeNull();
    expect(startFaceNow(bar, "outer")).toBeNull();
    expect(startFaceNow(barred(), "outer")).toBeNull();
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
