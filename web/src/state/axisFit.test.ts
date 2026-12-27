// "Fit stock to shapes" on the axis, and what is said of a change of the bar's shape.

import { describe, expect, it } from "vitest";

import type { Project } from "../core/types";
import { axisStock } from "../agent/axisStock";
import { barLength, setBarShape } from "./axis";
import { barSwitchNote, fitStock, noteStands } from "./axisFit";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

const bar = (base: Partial<Project["base"]> = {}): Project =>
  ({
    id: "p",
    name: "Bar",
    design: { sourceName: "a.dxf", width: 185, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: square(20, 10, 160, 50), holes: [] }] },
    tools: [],
    base: { thickness: 40, material: "hardwood", held: "axis", ...base },
    machine: { name: "Carvera Air", minRpm: 5000, maxRpm: 13000, rapidRate: 2000, travel: [300, 200], firstTool: 1 },
    steps: [],
  }) as unknown as Project;

describe("fit stock to shapes on the 4th axis", () => {
  it("fits a round bar along its length only, and `stock_set` does what the button does", () => {
    const round = bar({ bar: "round", thickness: 60 });
    const made = fitStock(round, 5);
    expect(made).toMatchObject({ said: "The shapes need 155 mm out of the jaws: type the length." });
    if (!("project" in made)) throw new Error("refused");
    expect([made.project.design!.width, made.project.design!.height]).toEqual([155, 60]);
    expect(made.project.design!.regions[0].outer).toEqual(square(10, 10, 150, 50));
    expect(axisStock(round, { fitToShapes: 5 }, {} as never)).toEqual({ project: made.project, fit: made.said });
  });

  it("shortens a rectangular bar and has the length typed at its free end", () => {
    const made = fitStock(bar(), 5);
    // No bit: the collet's half and the 2 mm kept off are left at the jaws, the margin at the free end.
    expect(made).toMatchObject({ said: "The shapes need 155 mm out of the jaws: type the length. The width is now 50 mm." });
    expect("project" in made && barLength(made.project)).toBe(155);
    expect(fitStock(bar({ lengthNotSaid: true }), 5)).toMatchObject({ said: "The shapes need 155 mm out of the jaws: type the length. The width is now 50 mm." });
  });

  it("says nothing where no size changes, and nothing on the bed", () => {
    const fitted = fitStock(bar(), 5);
    if (!("project" in fitted)) throw new Error("refused");
    const { lengthNotSaid: _typed, ...base } = fitted.project.base;
    expect(fitStock({ ...fitted.project, base }, 5)).toMatchObject({ said: null, project: { base } });
    const bed = bar({ held: undefined });
    expect(fitStock(bed, 5)).toMatchObject({ said: null });
  });

  it("refuses a fit that would make the bar longer than the axis takes", () => {
    const long = bar();
    long.design = { ...long.design!, width: 180, regions: [{ id: 0, outer: square(1, 10, 179, 50), holes: [] }] };
    const made = fitStock(long, 20);
    expect("refused" in made && made.refused).toContain("the 4th axis takes 200 mm at most");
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
