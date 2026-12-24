// What holds the bar's far end: the machine's word for what its module has there, the stretch in a second chuck, and the words of the
// row on the bar's fields. That the page refuses what the core refuses, and reads what is left out as the core does, is `axis.test.ts`'s.

import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { holdOn } from "./axis";
import { farEndChoice, inFarChuckRefusal, withFarEnd } from "./axisFarEnd";
import { axisDefault, readAxis } from "./machineAxis";
import { DEFAULT_MACHINE, emptyDesign, newProject } from "./model";

describe("what holds the bar's far end", () => {
  it("is stored as the core would take it", () => {
    expect(readAxis({ farEnd: "chuck", farChuckDiameter: 60 })).toEqual({ farEnd: "chuck", farChuckDiameter: 60 });
    expect(readAxis({ farEnd: "none" })).toEqual({ farEnd: "none" });
    expect(readAxis({ farEnd: "vice", farChuckDiameter: 0 })).toBeUndefined();
  });

  it("is set and cleared on the machine, and another word is refused", () => {
    const set = withFarEnd(DEFAULT_MACHINE, "chuck");
    expect("machine" in set && set.machine.axis).toEqual({ farEnd: "chuck" });
    const cleared = "machine" in set && withFarEnd(set.machine, undefined);
    expect(cleared && "machine" in cleared && cleared.machine).toEqual(DEFAULT_MACHINE);
    expect("refused" in withFarEnd(DEFAULT_MACHINE, "vice" as "chuck")).toBe(true);
  });

  it("takes a second chuck's sweep left out as the first chuck's", () => {
    expect(axisDefault(undefined, "farChuckDiameter")).toBe(50);
    expect(axisDefault({ chuckDiameter: 64 }, "farChuckDiameter")).toBe(64);
  });

  it("leaves something of the bar between the two chucks, where the far end is held by a second chuck", () => {
    const base: Project["base"] = { thickness: 30, material: "hardwood", held: "axis", tailstock: true, inChuck: 15 };
    expect(inFarChuckRefusal({ ...base, inFarChuck: 170 }, 186, "chuck")).toBeNull();
    // Both chucks to the length of the bar leave nothing between them to be cut.
    expect(inFarChuckRefusal({ ...base, inFarChuck: 171 }, 186, "chuck")).toContain("nothing of it is left");
    // On a machine with no second chuck the project is read, and its steps are refused by the core.
    expect(inFarChuckRefusal({ ...base, inFarChuck: 171 }, 186, "tailstock")).toBeNull();
    expect(inFarChuckRefusal({ ...base, inFarChuck: 171 }, 186, "none")).toBeNull();
    expect(inFarChuckRefusal({ ...base, tailstock: false, inFarChuck: 500 }, 186, "chuck")).toBeNull();
    expect(inFarChuckRefusal({ ...base, inFarChuck: -1 }, null, "tailstock")).toContain("0 mm or more");
    expect(inFarChuckRefusal(base, 186, "chuck")).toBeNull();
  });

  it("names the choice on the bar's fields by what the machine has there", () => {
    expect(farEndChoice("tailstock")).toEqual({ label: "Free end", held: "On the tailstock" });
    expect(farEndChoice("chuck")).toEqual({ label: "Far end", held: "In the second chuck" });
    expect(farEndChoice("none")).toEqual({ label: "Free end", held: "Held" });
  });

  it("is dropped going back to the bed, with the second chuck's stretch", () => {
    const project: Project = {
      ...newProject("Bar"),
      design: { ...emptyDesign(), width: 185, height: 30 },
      base: { thickness: 30, material: "hardwood", held: "axis", tailstock: true, inFarChuck: 10 },
    };
    const bed = holdOn(project, "bed");
    expect("project" in bed && bed.project.base).toEqual({ thickness: 30, material: "hardwood" });
  });
});
