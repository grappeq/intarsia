import { describe, expect, it } from "vitest";
import type { ChuckJaws, JawsTicked, Project } from "../core/types";
import { axisKept, axisRefusal, holdOn } from "./axis";
import { hasJaws, heldInJawsRefusal, jawsRefusal, readJaws, typedJaws, withJaws } from "./axisJaws";
import { axisDefault, axisSizeRefusal, readAxis } from "./machineAxis";
import { DEFAULT_MACHINE, newProject, readMachine, storedMachine } from "./model";

/** Made up. */
const JAW: ChuckJaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };

const bar = (base: Partial<Project["base"]> = {}): Project => {
  const p = newProject("Bar");
  return { ...p, base: { ...p.base, held: "axis", inChuck: 5, ...base }, machine: { ...DEFAULT_MACHINE, axis: { jaws: JAW } } };
};

describe("the chucks' jaws with the machine", () => {
  it("are kept as they are, and come back out of what is stored", () => {
    const made = withJaws(DEFAULT_MACHINE, JAW);
    if ("refused" in made) throw new Error(made.refused);
    expect(made.machine.axis).toEqual({ jaws: JAW });
    expect(readMachine(storedMachine(made.machine))).toEqual(made.machine);
    expect(withJaws(made.machine, undefined)).toEqual({ machine: DEFAULT_MACHINE });
    expect(readJaws({ ...JAW, name: "x", steps: JAW.steps.map((s) => ({ ...s, more: 1 })) })).toEqual(JAW);
  });

  it("are said to be none apart from being left out, for the default", () => {
    const none = withJaws({ ...DEFAULT_MACHINE, axis: { jaws: JAW, chuckDiameter: 60 } }, "none");
    if ("refused" in none) throw new Error(none.refused);
    expect(none.machine.axis).toEqual({ jaws: "none", chuckDiameter: 60 });
    expect(readMachine(storedMachine(none.machine))).toEqual(none.machine);
    expect(readAxis({ jaws: null })).toBeUndefined();
    expect([undefined, {}, { jaws: JAW }, { jaws: "none" as const }].map(hasJaws)).toEqual([true, true, true, false]);
    expect([undefined, { jaws: "none" as const }, { jaws: JAW }].map(typedJaws)).toEqual([undefined, undefined, JAW]);
    expect(axisRefusal({ ...bar(), machine: none.machine })).toBeNull();
  });

  it("are refused where they are no jaw", () => {
    const steps = (list: [number, number][]) => ({ steps: list.map(([wide, out]) => ({ wide, out })), thick: 10 });
    for (const wrong of [null, 3, "some", {}, { steps: [] }, steps([[6, 20]]), steps([[6, 20], [6, 15], [6, 10], [6, 5], [6, 2]]), steps([[6, 12], [7, 12]]), steps([[6, 5], [7, 12]]), steps([[0, 12], [7, 5]]), steps([[6, 1001], [7, 5]]), { ...JAW, thick: 0 }, { ...JAW, thick: "10" }]) {
      expect(jawsRefusal(wrong), JSON.stringify(wrong)).toBeTruthy();
      expect(readJaws(wrong)).toBeUndefined();
      expect("refused" in withJaws(DEFAULT_MACHINE, wrong as ChuckJaws) || wrong === undefined).toBe(true);
    }
    expect(jawsRefusal(steps([[6, 20], [6, 15], [6, 10], [6, 5]]))).toBeNull();
  });

  it("travel from a nearest that may be the axis itself to a furthest that is no nearer", () => {
    expect(axisSizeRefusal("jawsFrom", 0)).toBeNull();
    expect(axisSizeRefusal("jawsTo", 0)).toBeTruthy();
    expect(axisSizeRefusal("jawsFrom", -1)).toBeTruthy();
    expect([axisDefault(undefined, "jawsFrom"), axisDefault(undefined, "jawsTo")]).toEqual([undefined, undefined]);
    expect(readAxis({ jawsFrom: 0, jawsTo: 20 })).toEqual({ jawsFrom: 0, jawsTo: 20 });
    expect(readAxis({ jawsFrom: 21, jawsTo: 20, jawsFace: 40 })).toEqual({ jawsFace: 40 });
    const p = bar();
    const with_ = (axis: object): Project => ({ ...p, machine: { ...p.machine, axis: { ...p.machine.axis, ...axis } } });
    expect(axisRefusal(with_({ jawsFrom: 20, jawsTo: 20 }))).toBeNull();
    expect(axisKept(p, with_({ jawsFrom: 21, jawsTo: 20 }))).toHaveProperty("refused");
  });
});

const ticked = (readings: number[], of: object = {}): JawsTicked => ({ readings, of: { jaws: JAW, heldOn: "inner", bar: { sides: [40, 20] }, at: 20, ...of } });

describe("the jaws with the bar", () => {
  it("are refused for another face, and for readings that are none", () => {
    expect(axisRefusal(bar({ heldOn: "inner", jawsChecked: ticked([66]) }))).toBeNull();
    expect(axisRefusal(bar({ jawsChecked: ticked([66], { bar: { diameter: 40 } }) }))).toBeNull();
    expect(axisRefusal(bar({ heldOn: "middle" as never }))).toBeTruthy();
    for (const wrong of [[], [1, 2, 3, 4, 5], [0], [-1], [NaN], "66" as never]) expect(heldInJawsRefusal({ ...bar().base, jawsChecked: ticked(wrong) }), String(wrong)).toBeTruthy();
  });

  it("are refused where the tick does not say what it was read on", () => {
    const refused = (jawsChecked: unknown) => heldInJawsRefusal({ ...bar().base, jawsChecked: jawsChecked as never });
    for (const wrong of [[66], null, 66, { readings: [66] }, { readings: [66], of: null }]) expect(refused(wrong), JSON.stringify(wrong)).toBeTruthy();
    for (const of of [{ jaws: { steps: [], thick: 10 } }, { heldOn: "middle" }, { heldOn: undefined }, { bar: {} }, { bar: { sides: [40] } }, { bar: { sides: [40, 20], diameter: 40 } }, { bar: { diameter: "40" } }, { at: undefined }])
      expect(refused(ticked([66], of)), JSON.stringify(of)).toContain("the jaw, the face and the bar it was read on");
  });

  it("are dropped as the stock goes back on the bed", () => {
    const back = holdOn(bar({ heldOn: "outer", jawsChecked: ticked([56]) }), "bed");
    if ("refused" in back) throw new Error(back.refused);
    expect(back.project.base).not.toHaveProperty("heldOn");
    expect(back.project.base).not.toHaveProperty("jawsChecked");
  });
});
