import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Feature, PlacedModel, Ring, Step, StepType, Tool } from "../core/types";
import { contourSettingsProblem, duplicateStep, missingFor, newProject, newStep, newStepOn, stepSummary, taskSettingsProblem } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { MARGIN, MIXED, chooseShape, isTied, lostShapes, shapesProblem, takesMargin, throughShapes, tieOf, tieOffered, vbitProblem, withShapesChosen, withTie, withoutLost } from "./tie";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };
const feature = (key: string, extra: Partial<Feature> = {}): Feature => ({ model: 1, key, kind: "area", floor: 7, ...extra });

/** A drawn square (0) and a drawn disc (1); the part's top area (10), pocket (11), a way through (12), its outline (13), a lost shape (14), and a shape of a part that is gone (15). */
function drawing(): Design {
  return {
    sourceName: "",
    width: 200,
    height: 150,
    scale: 1,
    mirror: false,
    regions: [
      { id: 0, outer: square(150, 10, 190, 40), holes: [] },
      { id: 1, outer: square(160, 60, 170, 70), holes: [] },
      { id: 10, layer: 1, outer: square(14, 24, 106, 96), holes: [], feature: feature("area@top", { floor: 12, open: 6 }) },
      { id: 11, layer: 1, outer: square(40, 40, 60, 60), holes: [], feature: feature("area@pocket", { top: 12 }) },
      { id: 12, layer: 1, outer: square(48, 48, 52, 52), holes: [], feature: feature("area@way", { floor: 0, top: 7, hole: { diameter: 4, end: "through" } }) },
      { id: 13, layer: 1, outer: square(20, 30, 100, 90), holes: [], feature: feature("outline@0", { kind: "outline", floor: 0 }) },
      { id: 14, layer: 1, outer: square(70, 40, 80, 50), holes: [], feature: feature("area@gone", { lost: true }) },
      { id: 15, layer: 2, outer: square(120, 100, 130, 110), holes: [], feature: feature("area@x", { model: 9 }) },
    ],
    layers: [
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ],
    models: [part],
  };
}
const setup = newProject().setup;
const step = (type: StepType, regionIds: number[] = []): Step => newStep(type, regionIds, [], setup);
/** Chooses the shapes one after the other into the step, as clicks would. */
function clicks(start: Step, ...ids: number[]): ReturnType<typeof chooseShape> {
  let chosen: ReturnType<typeof chooseShape> = { step: start };
  for (const id of ids) {
    if ("refused" in chosen) return chosen;
    chosen = chooseShape(chosen.step, drawing(), id);
  }
  return chosen;
}
const stepOf = (chosen: ReturnType<typeof chooseShape>): Step => {
  if ("refused" in chosen) throw new Error(chosen.refused);
  return chosen.step;
};

describe("a part's shape chosen into a step", () => {
  it("ties an empty pocket, contour, chamfer or drilling to the model, and the next ones go in", () => {
    for (const type of ["pocket", "contour", "chamfer", "drill"] as const) {
      const made = stepOf(clicks(step(type), 11, 12));
      expect(made.regionIds, type).toEqual([11, 12]);
      expect(tieOf(made), type).toEqual({});
    }
  });

  it("is refused in a step on drawn shapes, and a drawn shape in a tied step: the two are never in one operation", () => {
    expect(clicks(step("pocket"), 0, 11)).toEqual({ refused: MIXED });
    expect(clicks(step("contour"), 11, 0)).toEqual({ refused: MIXED });
    expect(MIXED).toBe("The part's shapes and drawn shapes: not in one operation.");
  });

  it("is refused in an inlay, which is for drawn shapes", () => {
    expect(clicks(step("vcarve"), 11)).toEqual({ refused: "Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock." });
    expect(clicks(step("flat"), 0, 11)).toEqual({ refused: "Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock." });
    expect(stepOf(clicks(step("flat"), 0, 1)).regionIds).toEqual([0, 1]);
  });

  it("is refused when it is lost from its part, or of a part that is no longer in the drawing", () => {
    expect(clicks(step("pocket"), 14)).toEqual({ refused: "Shape 14 is lost: the part as it stands has no such shape." });
    expect(clicks(step("pocket"), 15)).toEqual({ refused: "Shape 15: its part is no longer in the drawing." });
  });

  it("goes into a facing, which takes any shape and is never tied", () => {
    const made = stepOf(clicks(step("facing"), 11, 0));
    expect(made.regionIds).toEqual([11, 0]);
    expect(isTied(made)).toBe(false);
  });

  it("is taken out again by a second click; the step stays tied with its settings when its last shape goes, until a drawn shape unties it", () => {
    const tied = withTie(stepOf(clicks(step("pocket"), 11)), { leave: 1, margin: 0 });
    const emptied = stepOf(chooseShape(tied, drawing(), 11));
    expect(emptied.regionIds).toEqual([]);
    expect(tieOf(emptied)).toEqual({ leave: 1, margin: 0 });
    // Another of the part's shapes keeps the settings.
    expect(tieOf(stepOf(chooseShape(emptied, drawing(), 12)))).toEqual({ leave: 1, margin: 0 });
    // A drawn one unties it.
    const drawn = stepOf(chooseShape(emptied, drawing(), 0));
    expect(drawn.regionIds).toEqual([0]);
    expect(isTied(drawn)).toBe(false);
  });

  it("leaves a step made before this, on a part's shapes and not tied, as it is, and that step is offered to be tied", () => {
    const old = step("pocket", [11]);
    const more = stepOf(chooseShape(old, drawing(), 12));
    expect(more.regionIds).toEqual([11, 12]);
    expect(isTied(more)).toBe(false);
    expect(tieOffered(more, drawing())).toBe(true);
    expect(chooseShape(old, drawing(), 0)).toEqual({ refused: MIXED });
    // Not offered: tied already, drawn, mixed, lost, an inlay, empty.
    expect(tieOffered(withTie(more, {}), drawing())).toBe(false);
    expect(tieOffered(step("pocket", [0]), drawing())).toBe(false);
    expect(tieOffered(step("pocket", [0, 11]), drawing())).toBe(false);
    expect(tieOffered(step("pocket", [11, 14]), drawing())).toBe(false);
    expect(tieOffered(step("flat", [11]), drawing())).toBe(false);
    expect(tieOffered(step("pocket"), drawing())).toBe(false);
  });

  it("changes nothing for a shape that is not in the drawing", () => {
    const start = step("pocket");
    expect(chooseShape(start, drawing(), 99)).toEqual({ step: start });
  });
});

describe("a step made from shapes chosen all at once", () => {
  it("is tied when they are a part's, untied when they are drawn, as it is when it has none", () => {
    expect(tieOf(stepOf(withShapesChosen(step("drill", [12]), drawing())))).toEqual({});
    expect(isTied(stepOf(withShapesChosen(withTie(step("pocket", [0]), {}), drawing())))).toBe(false);
    const empty = step("contour");
    expect(withShapesChosen(empty, drawing())).toEqual({ step: empty });
    // Settings it had stay.
    expect(tieOf(stepOf(withShapesChosen(withTie(step("pocket", [11]), { leave: 2 }), drawing())))).toEqual({ leave: 2 });
  });

  it("is refused for mixed shapes, a part's in an inlay, lost ones and those of a part that is gone, naming them", () => {
    expect(withShapesChosen(step("pocket", [0, 11]), drawing())).toEqual({ refused: MIXED });
    expect(withShapesChosen(step("vcarve", [11, 12]), drawing())).toEqual({ refused: "Shapes 11, 12 are the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock." });
    expect(withShapesChosen(step("pocket", [11, 14]), drawing())).toEqual({ refused: "Shape 14 is lost: the part as it stands has no such shape." });
    expect(withShapesChosen(step("contour", [15]), drawing())).toEqual({ refused: "Shape 15: its part is no longer in the drawing." });
  });

  it("is a facing on a part's shapes as it is, and anything without a drawing as it is", () => {
    const facing = step("facing", [11]);
    expect(withShapesChosen(facing, drawing())).toEqual({ step: facing });
    const pocket = step("pocket", [11]);
    expect(withShapesChosen(pocket, null)).toEqual({ step: pocket });
  });
});

describe("a tied step's lost shapes", () => {
  it("are named, and taken out on asking", () => {
    const lost = withTie(step("pocket", [11, 14, 12]), {});
    expect(lostShapes(lost, drawing())).toEqual([14]);
    expect(withoutLost(lost, drawing()).regionIds).toEqual([11, 12]);
    const none = step("pocket", [11]);
    expect(withoutLost(none, drawing())).toBe(none);
  });
});

describe("a tied step's settings and copies", () => {
  it("keep their typed depths to the rules of any other step: the core checks them at every call and save", () => {
    const tied = { type: "pocket", depth: 0, startDepth: -1, fromModel: {} } as { type: string };
    expect(taskSettingsProblem(tied)).toBe("depth must be a number greater than 0.");
    expect(taskSettingsProblem(tied, ["startDepth"])).toBe("startDepth must be a number, 0 or more.");
    expect(taskSettingsProblem(tied, ["pattern"])).toBeNull();
    const contour = { type: "contour", depth: -2, fromModel: { leave: 1 } } as { type: string };
    expect(taskSettingsProblem(contour, ["depth"])).toBe("depth must be a number greater than 0.");
  });

  it("are spared only a depth they do not use: a tied contour's V-bit is not asked for one", () => {
    const vbit = { kind: "v_bit" } as Tool;
    expect(contourSettingsProblem({ depth: null, tabs: false, fromModel: {} }, vbit)).toBeNull();
    expect(contourSettingsProblem({ depth: null, tabs: false }, vbit)).toBe("depth must be a number for a V-bit, which does not cut through the stock.");
    expect(contourSettingsProblem({ depth: null, tabs: true, fromModel: {} }, vbit)).toBe("tabs must be false for a V-bit, which leaves none.");
  });

  it("is copied tied, without what was cut when the step was last made", () => {
    const made = withTie(step("pocket", [11]), { leave: 1, built: { "11": [6, 11] } });
    const copy = duplicateStep(made, [made])!;
    expect(tieOf(copy)).toEqual({ leave: 1 });
    expect(copy.regionIds).toEqual([11]);
    expect(tieOf(made)).toEqual({ leave: 1, built: { "11": [6, 11] } });
  });

  it("is untied only where it can be tied", () => {
    const inlay = step("flat", [0]);
    expect(withTie(inlay, {})).toBe(inlay);
  });
});

describe("clicking shapes into an open step, through the app's reducer", () => {
  function opened(steps: Step[]): AppState {
    const project = { ...newProject("Bracket"), design: drawing(), steps };
    let state = reducer(initial, { type: "loaded", tools: [], lists: {}, home: "browser", machine: initial.machine, defaults: initial.defaults, project, projects: [], folders: [], route: null } as Action);
    state = reducer(state, { type: "setActiveStep", id: steps[0].id });
    return state;
  }

  it("ties a pocket by its first shape, and says in a notice what it refuses, changing nothing", () => {
    const pocket = step("pocket");
    let state = opened([pocket]);
    state = reducer(state, { type: "clickRegion", id: 11 });
    expect(tieOf(state.project.steps[0])).toEqual({});
    const before = state.project;
    state = reducer(state, { type: "clickRegion", id: 0 });
    expect(state.notice).toEqual({ kind: "info", text: MIXED });
    expect(state.project).toBe(before);
  });

  it("refuses a part's shape in an inlay with a notice", () => {
    const inlay = step("vcarve");
    const state = reducer(opened([inlay]), { type: "clickRegion", id: 12 });
    expect(state.notice?.text).toBe("Shape 12 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock.");
    expect(state.project.steps[0].regionIds).toEqual([]);
  });
});

describe("one rule for a step made before steps were tied, on a part's shapes and untied", () => {
  it("keeps it untied whether its shapes are added to by a click or given all at once", () => {
    const old = step("pocket", [11]);
    expect(isTied(stepOf(chooseShape(old, drawing(), 12)))).toBe(false);
    expect(isTied(stepOf(withShapesChosen({ ...old, regionIds: [11, 12] }, drawing(), old)))).toBe(false);
    // Given only drawn ones it is a step on drawn shapes; a new step on a part's shapes is tied.
    expect(isTied(stepOf(withShapesChosen({ ...old, regionIds: [0] }, drawing(), old)))).toBe(false);
    expect(isTied(stepOf(withShapesChosen(step("pocket", [11, 12]), drawing())))).toBe(true);
    // One that was on drawn shapes is tied by a part's.
    const drawn = step("pocket", [0]);
    expect(isTied(stepOf(withShapesChosen({ ...drawn, regionIds: [11] }, drawing(), drawn)))).toBe(true);
  });
});

describe("a tied contour and a V-bit", () => {
  const vbit = { kind: "v_bit" };
  it("is refused where it holds a cut right through the stock, naming the shapes", () => {
    expect(throughShapes(step("contour", [13, 11, 12]), drawing())).toEqual([13, 12]);
    const tied = withTie(step("contour", [13, 12]), {});
    expect(vbitProblem(tied, drawing(), vbit)).toBe("Shapes 13, 12 go right through the stock, which a V-bit does not cut: choose an end mill, or take them out.");
    expect(vbitProblem(withTie(step("contour", [13]), {}), drawing(), vbit)).toBe("Shape 13 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.");
  });

  it("is let be with an end mill, on shapes that do not go through, and untied", () => {
    expect(vbitProblem(withTie(step("contour", [13]), {}), drawing(), { kind: "flat_end" })).toBeNull();
    expect(vbitProblem(withTie(step("contour", [11]), {}), drawing(), vbit)).toBeNull();
    expect(vbitProblem(step("contour", [13]), drawing(), vbit)).toBeNull();
  });
});

describe("what keeps a step from being made, as the drawing says it", () => {
  it("names lost shapes and shapes of a part that is gone, in any step", () => {
    expect(shapesProblem(step("pocket", [11, 14]), drawing())).toBe("Shape 14 is lost from the part. Take it out first.");
    expect(shapesProblem(step("facing", [15]), drawing())).toBe("Shape 15: its part is no longer in the drawing. Take it out first.");
    expect(shapesProblem(step("pocket", [11, 12]), drawing())).toBeNull();
  });

  it("is said by what the list and agents call missing, before tools and settings", () => {
    const lost = withTie(step("pocket", [11, 14]), {});
    expect(missingFor(lost, drawing())).toBe("Shape 14 is lost from the part. Take it out first.");
    expect(missingFor(lost)).toBe("Choose an end mill first.");
    const vbitContour = withTie({ ...step("contour", [13]), task: { ...step("contour").task, toolId: "v" } as Step["task"] }, {});
    expect(missingFor(vbitContour, drawing(), () => ({ kind: "v_bit" }) as Tool)).toBe("Shape 13 goes right through the stock, which a V-bit does not cut: choose an end mill, or take it out.");
  });
});

describe("a step made from the shapes selected", () => {
  it("is tied on a part's shapes, refused on mixed ones and for an inlay on a part's", () => {
    const made = newStepOn("drill", [12], drawing(), [], setup, 18);
    expect("step" in made && tieOf(made.step)).toEqual({});
    expect(newStepOn("pocket", [0, 11], drawing(), [], setup, 18)).toEqual({ refused: MIXED });
    expect(newStepOn("vcarve", [11], drawing(), [], setup, 18)).toEqual({ refused: "Shape 11 is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock." });
    expect(newStepOn("facing", [15], drawing(), [], setup, 18)).toEqual({ refused: "Shape 15: its part is no longer in the drawing." });
  });
});

describe("a tied step in the list", () => {
  it("says it takes its heights from the model, and how many shapes or holes", () => {
    expect(stepSummary(withTie(step("pocket", [11, 12]), {}), drawing())).toBe("Pocket, depths from the part, 2 shapes");
    expect(stepSummary(withTie(step("drill", [12]), {}), drawing())).toBe("Drilling, depths from the part, 1 hole");
    expect(stepSummary(withTie(step("chamfer", [11]), {}), drawing())).toBe("Chamfer or rounded edge, depths from the part, 1 shape");
    expect(stepSummary(step("pocket", [0]), drawing())).toMatch(/^Pocket \d+(\.\d+)? mm deep, 1 shape$/);
  });
});

describe("a tied step's settings through undo and redo", () => {
  it("are kept as they are now when the drawing goes back and forth", () => {
    const tied = withTie(step("pocket", [11]), { leave: 1, margin: 0 });
    const project = { ...newProject("Bracket"), design: drawing(), steps: [tied] };
    let state = reducer(initial, { type: "loaded", tools: [], lists: {}, home: "browser", machine: initial.machine, defaults: initial.defaults, project, projects: [], folders: [], route: null } as Action);
    state = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 210 } }) });
    state = reducer(state, { type: "updateStep", id: tied.id, update: (j) => withTie(j, { leave: 2 }) });
    state = reducer(state, { type: "undoDrawing" });
    expect(state.project.design!.width).toBe(200);
    expect(tieOf(state.project.steps[0])).toEqual({ leave: 2 });
    state = reducer(state, { type: "redoDrawing" });
    expect(tieOf(state.project.steps[0])).toEqual({ leave: 2 });
    const kept = reducer(state, { type: "undoDrawing" });
    expect(tieOf(reducer(kept, { type: "redoDrawing" }).project.steps[0])).toEqual({ leave: 2 });
  });
});

describe("the margin of a tied step", () => {
  const tied = (type: StepType, ...ids: number[]) => withTie(step(type, ids), {});
  it("is a Pocket's on the part's outline, and a Pocket's or a Contour's on an area open to the side written before version 8", () => {
    expect(takesMargin(tied("pocket", 13), drawing())).toBe(true);
    expect(takesMargin(tied("pocket", 13, 12), drawing())).toBe(true);
    expect(takesMargin(tied("contour", 13), drawing())).toBe(false);
    expect(takesMargin(tied("pocket", 10), drawing())).toBe(true);
    expect(takesMargin(tied("contour", 10), drawing())).toBe(true);
    expect(takesMargin(tied("pocket", 11, 12), drawing())).toBe(false);
    expect(takesMargin(tied("drill", 12), drawing())).toBe(false);
    expect(takesMargin(tied("chamfer", 13), drawing())).toBe(false);
  });

  it("is none of a step cut to its own numbers, and is 6 mm when the step says nothing, as the core takes it", () => {
    expect(takesMargin(step("pocket", [13]), drawing())).toBe(false);
    expect(takesMargin(tied("pocket", 13), null)).toBe(false);
    expect(MARGIN).toBe(6);
  });
});
