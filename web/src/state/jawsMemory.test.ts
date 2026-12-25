// "Remove the jaws", "Put back the jaws' steps" and the steps added and removed. Made-up jaw, but where the default is the point.
import { describe, expect, it } from "vitest";
import type { ChuckJaws, Machine, MachineAxis } from "../core/types";
import { addStep, applyDraft, applySteps, draftOf, removeStep, setStep } from "./jawDraft";
import { putBackJaws, removeJaws } from "./jawsMemory";
import { JAWS_DEFAULT, withAxisSize } from "./machineAxis";
import { DEFAULT_MACHINE } from "./model";

const jaws: ChuckJaws = { steps: [{ wide: 6, out: 20 }, { wide: 8, out: 12 }, { wide: 9, out: 5 }], thick: 10 };
const with_ = (axis?: MachineAxis): Machine => (axis ? { ...DEFAULT_MACHINE, axis } : DEFAULT_MACHINE);
const swept = (machine: Machine, chuck: number, far?: number): Machine => {
  const one = withAxisSize(machine, "chuckDiameter", chuck);
  if ("refused" in one) throw new Error(one.refused);
  const two = withAxisSize(one.machine, "farChuckDiameter", far);
  if ("refused" in two) throw new Error(two.refused);
  return two.machine;
};

describe("removing the jaws and putting them back", () => {
  it("returns the typed jaw that was removed, or the default where none was typed", () => {
    for (const machine of [with_({ jaws }), with_()]) {
      const removed = removeJaws(machine, {});
      expect(removed.machine.axis).toEqual({ jaws: "none" });
      expect(putBackJaws(removed.machine, removed.memory).machine).toEqual(machine);
    }
    // After a reload nothing is kept.
    expect(putBackJaws(with_({ jaws: "none", chuckDiameter: 60 }), {}).machine).toEqual(DEFAULT_MACHINE);
  });

  it("leaves no sweep behind that no field shows, and brings it back when the jaws are removed again", () => {
    const removed = removeJaws(with_({ jaws }), {});
    const back = putBackJaws(swept(removed.machine, 60, 62), removed.memory);
    expect(back.machine.axis).toEqual({ jaws });
    expect(removeJaws(back.machine, back.memory).machine.axis).toEqual({ jaws: "none", chuckDiameter: 60, farChuckDiameter: 62 });
  });

  it("keeps a sweep that stood beside the jaws", () => {
    const machine = with_({ jaws, chuckDiameter: 55 });
    const removed = removeJaws(machine, {});
    expect(removed.machine.axis).toEqual({ jaws: "none", chuckDiameter: 55 });
    expect(putBackJaws(swept(removed.machine, 60), removed.memory).machine).toEqual(machine);
  });
});

describe("a step added and removed", () => {
  it("stores nothing where no jaw was typed and it comes back to the default", () => {
    const added = addStep(draftOf(JAWS_DEFAULT));
    expect(applySteps(DEFAULT_MACHINE, added).machine).toBeUndefined();
    expect(applySteps(DEFAULT_MACHINE, removeStep(added, 3))).toEqual({ refused: null });
  });

  it("stores a jaw of other steps, and keeps a typed one typed", () => {
    expect(applySteps(DEFAULT_MACHINE, removeStep(draftOf(JAWS_DEFAULT), 2)).machine?.axis?.jaws).toEqual({ ...JAWS_DEFAULT, steps: JAWS_DEFAULT.steps.slice(0, 2) });
    expect(applySteps(with_({ jaws }), removeStep(addStep(draftOf(jaws)), 3)).machine?.axis?.jaws).toEqual(jaws);
  });

  it("leaves a default number that the user typed their own", () => {
    expect(applyDraft(DEFAULT_MACHINE, setStep(draftOf(JAWS_DEFAULT), 0, "wide", JAWS_DEFAULT.steps[0].wide)).machine?.axis?.jaws).toEqual(JAWS_DEFAULT);
  });
});
