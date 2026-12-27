// What ends a set-up of a bar on the 4th axis, and what a length said of one set-up is worth in another: undo and redo, the jaws turned
// round, a fit, a scaled drawing and a far end that changed in the machine. Through the store, as the page and an agent change it.

import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

const seen = vi.hoisted(() => ({ project: undefined as unknown }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
vi.mock("./store", async (actual) => ({
  ...(await actual<typeof import("./store")>()),
  useApp: () => ({ project: seen.project, machine: (seen.project as { machine: unknown }).machine, selection: [], selectedParts: [], drawTool: null }),
  useDispatch: () => () => undefined,
}));
vi.mock("./useJawsOnBar", () => ({ useJawsOnBar: () => null }));
vi.mock("./useMaterialHeld", () => ({ useMaterialHeld: () => undefined, useAxisEdit: () => () => null }));

import { axisStock } from "../agent/axisStock";
import { ArrangePanel } from "../components/ArrangePanel";
import { BarSizes } from "../components/BarFields";
import type { Design, HeldOn, Machine, Project, ToolLists } from "../core/types";
import { barLength, holdOn, setBarLength, setFace, setFarEnd, type AxisResult } from "./axis";
import { fitStock } from "./axisFit";
import { DEFAULT_MACHINE, emptyDesign, newProject } from "./model";
import { beginStartFace, startFaceNow, startFaceRefused } from "./startFace";
import { initial, reducer, type Action, type AppState } from "./store";

type Far = "chuck" | "tailstock" | "none";

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const drawing = (width: number, more: Partial<Design> = {}): Design => ({ ...emptyDesign(), width, height: 30, scale: 1, regions: [{ id: 0, outer: square(30, 10, 70, 20), holes: [] }], ...more });
const machine = (far: Far): Machine => ({ ...DEFAULT_MACHINE, axis: { farEnd: far } });

function board(far: Far, width = 100): Project {
  return { ...newProject("Bar"), machine: machine(far), base: { thickness: 30, material: "hardwood" }, design: drawing(width) };
}

/** A bar of `long` mm, said, its far end held where the machine has something. */
const bar = (far: Far = "chuck", long = 150): Project => ok(setBarLength(ok(setFarEnd(ok(holdOn(board(far), "axis")), far !== "none")), long));

const open = (project: Project): AppState => reducer({ ...initial, machine: project.machine }, { type: "openProject", project });
const run = (state: AppState, ...actions: Action[]): AppState => actions.reduce(reducer, state);
const said = (state: AppState) => [barLength(state.project), !!state.project.base.lengthNotSaid];

/** As the length's field writes it, and as the panel's other controls write what they do. */
const typed = (value: number): Action => ({ type: "editDrawing", saysLength: true, update: (p) => ok(setBarLength(p, value)) });
const edit = (change: (p: Project) => AxisResult): Action => ({ type: "updateProject", update: (p) => ok(change(p)) });
const machineHas = (far: Far): Action => ({ type: "setMachine", machine: machine(far) });
const undo: Action = { type: "undoDrawing" };
const redo: Action = { type: "redoDrawing" };

describe("undo and redo of a bar's length", () => {
  it("give it back as said within one set-up", () => {
    const back = run(open(bar()), typed(170), undo);
    expect(said(back)).toEqual([150, false]);
    expect(said(run(back, redo))).toEqual([170, false]);
  });

  it("do not after the machine and the bar went to a tailstock and back to the second chuck", () => {
    const again = run(open(bar()), typed(170), machineHas("tailstock"), edit((p) => setFarEnd(p, true)), machineHas("chuck"), edit((p) => setFarEnd(p, true)));
    expect(said(again)).toEqual([170, true]);
    expect(said(run(again, undo))).toEqual([150, true]);
  });

  it("do not give an earlier set-up's back after a length typed in the new one, at either undo", () => {
    const again = run(open(bar()), typed(170), machineHas("tailstock"), edit((p) => setFarEnd(p, true)), machineHas("chuck"), edit((p) => setFarEnd(p, true)), typed(160));
    const once = run(again, undo);
    expect(said(once)).toEqual([170, true]);
    expect(said(run(once, undo))).toEqual([150, true]);
    expect(said(run(once, redo))).toEqual([160, false]);
  });

  it("do not give a redo's back as said after the set-up ended", () => {
    const ended = run(open(bar("tailstock")), typed(170), undo, machineHas("chuck"), machineHas("tailstock"));
    expect(said(run(ended, redo))).toEqual([170, true]);
  });

  it("count a second chuck that came and went in the machine's settings alone", () => {
    expect(said(run(open(bar("tailstock")), typed(170), machineHas("chuck"), machineHas("tailstock"), undo))).toEqual([150, true]);
  });

  it("never take a board's width for a measured length", () => {
    const wide = run(open(board("none", 150)), { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 120 } }) }, edit((p) => holdOn(p, "axis")));
    expect(said(run(wide, undo))).toEqual([150, true]);
  });

  it("give the old length back as said after a drawing replaced by shapes added and after a scale", () => {
    const scaled = run(open(bar()), { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, scale: 1.2 } }) });
    expect(said(scaled)).toEqual([180, true]);
    expect(said(run(scaled, undo))).toEqual([150, false]);
  });

  it("clear no mark where the length stays", () => {
    const marked = run(open(bar()), { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, height: 40 } }) }, edit((p) => setBarLength(p, undefined)));
    expect(said(run(marked, undo))).toEqual([150, true]);
  });
});

describe("the jaws turned round", () => {
  it.each(["chuck", "tailstock", "none"] as const)("keep the length as said with the far end on a %s, both ways round, and move no shape", (far) => {
    const turned = ok(setFace(bar(far), "inner"));
    expect([turned.base.heldOn, turned.base.lengthNotSaid, turned.design]).toEqual(["inner", undefined, bar(far).design]);
    const back = ok(setFace(ok(setBarLength(turned, 167)), "tip"));
    expect([back.base.heldOn, back.base.lengthNotSaid, back.design!.width]).toEqual([undefined, undefined, 167]);
  });

  it("leave a length that is not said unsaid", () => {
    const turned = ok(setFace(ok(setBarLength(bar(), undefined)), "inner"));
    expect([turned.base.heldOn, turned.base.lengthNotSaid]).toEqual(["inner", true]);
  });

  it("are refused where the length kept, with what the jaws then take in, is more than the axis takes", () => {
    const inner = ok(setBarLength(ok(setFace(bar(), "inner")), 178));
    expect(setFace(inner, "tip")).toEqual({ refused: expect.stringContaining("The bar is 178 mm") });
    // The new length given with the face is what counts, not the one it takes the place of.
    const both = stocked(inner, { heldOn: "tip", width: 160 });
    expect([both.base.heldOn, both.base.lengthNotSaid, both.design!.width]).toEqual([undefined, undefined, 160]);
  });

  it("while the far end is free, has the length asked for once the bar goes on a tailstock, and no undo brings it back as said", () => {
    const start = run(open({ ...bar("tailstock"), base: { ...bar("tailstock").base, heldOn: "outer" } }), typed(163), edit((p) => setFarEnd(p, false)), typed(171.9));
    const held = run(start, edit((p) => setFace(p, "tip")), edit((p) => setFarEnd(p, true)));
    expect(said(held)).toEqual([171.9, true]);
    expect(said(run(held, undo))[1]).toBe(true);
  });

  it("changes nothing where the face is the one it has", () => {
    const made = bar();
    expect(ok(setFace(made, "tip"))).toBe(made);
    const inner = ok(setBarLength(ok(setFace(made, "inner")), 150));
    expect(ok(setFace(inner, "inner"))).toBe(inner);
  });

  const stocked = (project: Project, input: Record<string, unknown>): Project => ok(axisStock(project, input, {} as ToolLists));

  it("are turned the same by stock_set, with or without a width", () => {
    const one = bar();
    expect(stocked(one, { heldOn: "inner" })).toEqual(ok(setFace(one, "inner")));
    const both = stocked(bar(), { heldOn: "inner", width: 150 });
    expect([both.base.heldOn, both.base.lengthNotSaid, both.design!.width]).toEqual(["inner", undefined, 150]);
    expect(stocked(bar(), { heldOn: "tip" }).base.lengthNotSaid).toBeUndefined();
    expect(stocked(bar("tailstock"), { tailstock: false, heldOn: "inner" }).base.lengthNotSaid).toBeUndefined();
    expect(stocked(bar("none"), { tailstock: false, heldOn: "inner" }).base.lengthNotSaid).toBeUndefined();
  });

  it("never hold up an undo or redo: a length too long for the face now on the bar comes back to be typed", () => {
    const inner = open(ok(setFace(bar(), "inner")));
    const turned = run(inner, typed(170), typed(178), typed(160), edit((p) => setFace(p, "tip")));
    const once = run(turned, undo);
    expect([said(once), once.project.base.heldOn]).toEqual([[178, true], undefined]);
    expect(said(run(once, undo))).toEqual([170, false]);
    expect(said(run(once, undo, undo))).toEqual([150, false]);
    expect(said(run(once, redo))).toEqual([160, false]);
    // The same forward: 178 typed on the inner step, taken back, and the jaws turned.
    const ahead = run(inner, typed(178), undo, edit((p) => setFace(p, "tip")), redo);
    expect(said(ahead)).toEqual([178, true]);
    expect(said(run(ahead, undo))).toEqual([150, false]);
  });

  it("are turned by stock_set with a fit, whichever of the two lets the other be done", () => {
    const shaped = bar();
    const long = ok(setBarLength(ok(setFace(shaped, "inner")), 178));
    const fitted = stocked(long, { heldOn: "tip", fitToShapes: 5 });
    expect([fitted.base.heldOn, fitted.base.lengthNotSaid]).toEqual([undefined, undefined]);
    expect(fitted.design!.width).toBeLessThan(173);
    // Without the fit the same turn is refused, and so is one the fit does not make room for.
    expect(axisStock(long, { heldOn: "tip" }, {} as ToolLists)).toHaveProperty("refused");
    // Refused by the fit itself, nothing is turned.
    const bare = { ...long, design: { ...long.design!, regions: [] } };
    expect(axisStock(bare, { heldOn: "tip", fitToShapes: 5 }, {} as ToolLists)).toHaveProperty("refused");
  });

  it("goes on following the offer after a face the page went to put on was refused", () => {
    let project = ok(holdOn(board("chuck"), "axis"));
    beginStartFace(project.id);
    expect(startFaceNow(project, "outer")).toBe("outer");
    project = ok(setBarLength(ok(setFace(project, "outer")), 175));
    expect(startFaceNow(project, "tip")).toBe("tip");
    expect(setFace(project, "tip")).toHaveProperty("refused");
    startFaceRefused(project);
    expect(startFaceNow(project, "tip")).toBeNull();
    expect(startFaceNow(project, "inner")).toBe("inner");
    // A face someone else put on is still left alone.
    expect(startFaceNow(project, "outer")).toBeNull();
  });

  it("ask for nothing in the store, and end no set-up for undo and redo", () => {
    for (const far of ["chuck", "tailstock", "none"] as const) {
      const turned = run(open(bar(far)), typed(170), edit((p) => setFace(p, "inner")));
      expect([said(turned), turned.notice]).toEqual([[170, false], null]);
      const back = run(turned, undo);
      expect([said(back), back.project.base.heldOn]).toEqual([[150, false], "inner"]);
      expect(said(run(back, redo))).toEqual([170, false]);
    }
  });

  it("is not done by typing a length: the offer the page follows stands as it was", () => {
    let state = open(ok(holdOn(board("chuck"), "axis")));
    beginStartFace(state.project.id);
    const follow = (offered: HeldOn) => {
      const on = startFaceNow(state.project, offered);
      if (on !== null) state = run(state, edit((p) => setFace(p, on)));
      return on;
    };
    // A size typed changes the offer, and the page puts that face on; the length typed after it does not.
    expect(follow("inner")).toBe("inner");
    state = run(state, typed(150));
    expect(follow("inner")).toBeNull();
    expect(said(state)).toEqual([150, false]);
    // A size typed after the length turns the jaws again, and the length stays.
    expect(follow("outer")).toBe("outer");
    expect(said(state)).toEqual([150, false]);
  });
});

describe("a fit of the stock on a bar", () => {
  /** A bar of 100 whose shape reaches from 30 to `to`, fitted to 5 mm. */
  const fitted = (to: number, base: Partial<Project["base"]> = {}) => {
    const made = bar("chuck", 100);
    const project = { ...made, base: { ...made.base, ...base }, design: { ...made.design!, regions: [{ id: 0, outer: square(30, 10, to, 20), holes: [] }] } };
    const out = fitStock(project, 5);
    if ("refused" in out) throw new Error(out.refused);
    return { before: project, ...out };
  };

  it("leaves a length it makes longer to be typed, and says what the shapes need", () => {
    const { project, said: line } = fitted(180);
    expect(project.base.lengthNotSaid).toBe(true);
    expect(barLength(project)!).toBeGreaterThan(100);
    expect(line).toContain(`The shapes need ${barLength(project)} mm between the jaws: type the length.`);
  });

  it("keeps a length it shortens said, with its line", () => {
    const { project, said: line } = fitted(50);
    expect(project.base.lengthNotSaid).toBeUndefined();
    expect(line).toContain(`Between the jaws is now ${barLength(project)} mm`);
  });

  it("has one it shortens typed at a free end, where a facing comes in from past the bar's end, and leaves one it keeps", () => {
    const free = bar("none", 100);
    const shapes = (to: number): Project => ({ ...free, design: { ...free.design!, regions: [{ id: 0, outer: square(30, 10, to, 20), holes: [] }] } });
    const out = fitStock(shapes(50), 5);
    if ("refused" in out) throw new Error(out.refused);
    expect(barLength(out.project)!).toBeLessThan(100);
    expect(out.project.base.lengthNotSaid).toBe(true);
    expect(out.said).toContain(`The shapes need ${barLength(out.project)} mm out of the jaws: type the length.`);
    const typedIt = ok(setBarLength(out.project, barLength(out.project)!));
    const again = fitStock(typedIt, 5);
    expect("project" in again && again.project.base.lengthNotSaid).toBeUndefined();
  });

  it("leaves one not said as it is and gives what the shapes need, also where no size changes", () => {
    const first = fitted(50, { lengthNotSaid: true });
    expect(first.project.base.lengthNotSaid).toBe(true);
    const need = `The shapes need ${barLength(first.project)} mm between the jaws: type the length.`;
    expect(first.said).toContain(need);
    expect(fitStock(first.project, 5)).toMatchObject({ said: need });
  });

  it("is the same by stock_set", () => {
    const made = bar("chuck", 100);
    const project = { ...made, design: { ...made.design!, regions: [{ id: 0, outer: square(30, 10, 180, 20), holes: [] }] } };
    const out = fitStock(project, 5);
    if ("refused" in out) throw new Error(out.refused);
    expect(axisStock(project, { fitToShapes: 5 }, {} as ToolLists)).toEqual({ project: out.project, fit: out.said });
  });
});

describe("a bar's width across on a scaled drawing", () => {
  const scaled = (): Project => {
    const made = bar("none");
    return { ...made, design: { ...made.design!, scale: 2, width: 75, height: 20 } };
  };

  it("is given to stock_set in mm", () => {
    const made = axisStock(scaled(), { height: 30 }, {} as ToolLists);
    expect(ok(made).design!.height).toBe(15);
    expect(ok(made).base.lengthNotSaid).toBeUndefined();
  });

  it("is shown in mm in both panels, and a board on the bed stays in its drawing's units for stock_set", () => {
    const project = scaled();
    seen.project = project;
    const design = project.design!;
    for (const html of [
      renderToStaticMarkup(createElement(BarSizes, { design, onDesign: () => undefined, onThickness: () => undefined })),
      renderToStaticMarkup(createElement(ArrangePanel, { design })),
    ])
      expect(/>Width \(Y\)<\/label>.*?<input[^>]*value="([^"]*)"/.exec(html)?.[1]).toBe("40");
    const bed = { ...board("none"), design: drawing(100, { scale: 2 }) };
    expect(ok(axisStock(bed, { held: "bed", height: 30 }, {} as ToolLists)).design!.height).toBe(30);
  });
});

describe("the drawing's panel after the machine's far end changed", () => {
  const shown = (project: Project): string => {
    seen.project = project;
    return renderToStaticMarkup(createElement(ArrangePanel, { design: project.design! }));
  };

  it("has the line and the button of the bar's panel by the length, and neither where the bar is set up right", () => {
    const toTailstock = shown({ ...bar("chuck"), machine: machine("tailstock") });
    expect(toTailstock).toContain("The bar is set up in a second chuck, and the machine has a tailstock there.");
    expect(toTailstock).toContain("Put it on the tailstock, and type the length");
    expect(shown({ ...bar("tailstock"), machine: machine("chuck") })).toContain("Hold it in the second chuck, and type the length");
    expect(shown(bar("chuck"))).not.toContain("and the machine has");
  });
});
