// "Fit stock to shapes" on the axis, and what is said of a change of the bar's shape.

import { describe, expect, it } from "vitest";

import type { Project } from "../core/types";
import { axisStock } from "../agent/axisStock";
import { setBarShape } from "./axis";
import { barSwitchNote, fitStock, noteStands, ROUND_NOT_FITTED } from "./axisFit";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

const bar = (base: Partial<Project["base"]> = {}): Project =>
  ({
    id: "p",
    name: "Bar",
    design: { sourceName: "a.dxf", width: 200, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: square(20, 10, 160, 50), holes: [] }] },
    tools: [],
    base: { thickness: 40, material: "hardwood", held: "axis", inChuck: 15, ...base },
    machine: { name: "Carvera Air", minRpm: 5000, maxRpm: 13000, rapidRate: 2000, travel: [300, 200], firstTool: 1 },
    steps: [],
  }) as unknown as Project;

describe("fit stock to shapes on the 4th axis", () => {
  it("refuses a round bar in the agent's words and changes nothing", () => {
    const round = bar({ bar: "round", thickness: 60 });
    expect(fitStock(round, 5)).toEqual({ refused: ROUND_NOT_FITTED });
    expect(axisStock(round, { fitToShapes: 5 }, {} as never)).toEqual({ refused: ROUND_NOT_FITTED });
  });

  it("shortens a rectangular bar and says what sticks out now", () => {
    const made = fitStock(bar(), 5);
    expect(made).toMatchObject({ said: "The bar is now 150 mm long and 50 wide: 135 mm of it sticks out of the jaws." });
    expect("project" in made && made.project.base.inChuck).toBe(15);
  });

  it("says nothing where no size changes, and nothing on the bed", () => {
    const fitted = fitStock(bar(), 5);
    if (!("project" in fitted)) throw new Error("refused");
    expect(fitStock(fitted.project, 5)).toMatchObject({ said: null });
    const bed = bar({ held: undefined, inChuck: undefined });
    expect(fitStock(bed, 5)).toMatchObject({ said: null });
  });

  it("refuses a fit that would leave nothing out of the jaws", () => {
    const made = fitStock(bar({ inChuck: 180 }), 5);
    expect("refused" in made && made.refused).toContain("Nothing of the bar would stick out");
  });
});

describe("the line by the Bar switch", () => {
  it("says the width taken by going round, and what it stays at on the way back", () => {
    expect(barSwitchNote(bar(), "round")).toBe("Width 60 mm is now 40 mm: a round bar's diameter is its thickness.");
    const made = setBarShape(bar(), "round");
    if (!("project" in made)) throw new Error("refused");
    expect(barSwitchNote(made.project, "rectangular")).toBe("Width is 40 mm, the round bar's diameter.");
  });

  it("goes once another width is typed, or the shape or thickness changes", () => {
    const note = { line: "x", bar: "rectangular" as const, thickness: 40 };
    const left = bar();
    left.design!.height = 40;
    expect(noteStands(note, left)).toBe(true);
    expect(noteStands(note, bar())).toBe(false);
    expect(noteStands({ ...note, bar: "round" }, left)).toBe(false);
  });

  it("says nothing where the width is the thickness already, or nothing is switched", () => {
    const made = setBarShape(bar(), "round");
    if (!("project" in made)) throw new Error("refused");
    expect(barSwitchNote(made.project, "round")).toBeNull();
    const square40 = bar();
    square40.design!.height = 40;
    expect(barSwitchNote(square40, "round")).toBeNull();
  });
});
