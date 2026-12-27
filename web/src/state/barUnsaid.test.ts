// A bar's length is typed from a rule, and with a second chuck it keeps the bit off that chuck's jaws: a change that says no length
// leaves it to be said again. Through the store, which every change of a project passes, the page's and an agent's.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project } from "../core/types";
import { placeNew } from "../model/place";
import { barLength, holdOn, largerStock, setBarLength, setFarEnd, type AxisResult } from "./axis";
import { fitStock } from "./axisFit";
import { TYPE_AGAIN } from "./barWords";
import { DEFAULT_MACHINE, emptyDesign, newProject } from "./model";
import { initial, reducer, type Action, type AppState } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const region = (x1: number, y1 = 20) => ({ id: 0, outer: square(30, 10, x1, y1), holes: [] });
const drawing = (width: number, more: Partial<Design> = {}): Design => ({ ...emptyDesign(), width, height: 30, scale: 1, regions: [region(70)], ...more });

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};

/** A bar in two chucks, 100 between the jaws, said. */
function bar(more: Partial<Design> = {}): Project {
  const made = newProject("Bar");
  const onBed: Project = { ...made, machine: { ...DEFAULT_MACHINE, axis: { farEnd: "chuck" } }, base: { thickness: 30, material: "hardwood" }, design: drawing(100, more) };
  return ok(setBarLength(ok(holdOn(onBed, "axis")), 100));
}

const open = (project: Project): AppState => reducer({ ...initial, machine: project.machine }, { type: "openProject", project });
const after = (project: Project, ...actions: Action[]): AppState => actions.reduce(reducer, open(project));
const said = (state: AppState) => [barLength(state.project), !!state.project.base.lengthNotSaid];
const page = (change: (d: Design) => Partial<Design>): Action => ({ type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, ...change(p.design!) } }) });

describe("a change that says no length, on a bar", () => {
  it("asks again for it as a drawing of another width takes the drawing's place, and not for one as wide", () => {
    expect(said(after(bar(), { type: "addDrawing", design: drawing(150), replace: true }))).toEqual([150, true]);
    expect(said(after(bar(), { type: "addDrawing", design: drawing(100), replace: true }))).toEqual([100, false]);
  });

  it("asks again as the stock is made large enough along it, and not as it is only made deeper", () => {
    const grown = (x1: number, y1: number) => {
      const project = bar({ regions: [region(x1, y1)] });
      const larger = largerStock(project, [30, 10, x1, y1]);
      if ("why" in larger) throw new Error(larger.why);
      return after(project, page(() => larger.size));
    };
    const wider = grown(130, 20);
    expect(said(wider)).toEqual([130, true]);
    expect(wider.notice?.text).toBe(TYPE_AGAIN);
    const deeper = grown(70, 40);
    expect(said(deeper)).toEqual([100, false]);
    expect(deeper.notice?.text).not.toBe(TYPE_AGAIN);
  });

  it("asks again as the drawing's scale changes, whichever action changed it", () => {
    expect(said(after(bar(), page(() => ({ scale: 1.5 }))))).toEqual([150, true]);
    expect(said(after(bar(), { type: "updateProject", update: (p) => ({ ...p, design: { ...p.design!, scale: 0.5 } }) }))).toEqual([50, true]);
    expect(said(after(bar(), page(() => ({ scale: 1.000001 }))))[1]).toBe(false);
  });

  it("asks for it where a part is the first drawing of a bar and makes its page", () => {
    const { design: _none, ...rest } = bar();
    const bare: Project = { ...rest, design: null, base: { ...rest.base, lengthNotSaid: undefined } };
    const placed = after(bare, { type: "editDrawing", update: (p) => ({ ...p, design: placeNew({ fingerprint: "f", name: "a.step", size: [40, 20, 5] }, p.design).design }) });
    expect(said(placed)).toEqual([50, true]);
  });

  it("says nothing of a board, nor of a change that leaves the length", () => {
    const board: Project = { ...newProject("Board"), design: drawing(100) };
    expect(after(board, page(() => ({ width: 150 }))).project.base.lengthNotSaid).toBeUndefined();
    expect(said(after(bar(), page(() => ({ height: 50 }))))).toEqual([100, false]);
  });
});

describe("a change that says a length, on a bar", () => {
  const typed = (value: number): Action => ({ type: "editDrawing", saysLength: true, update: (p) => ok(setBarLength(p, value)) });

  it("is as it was: typed, fitted, undone, done again, and opened", () => {
    expect(said(after(bar(), typed(150)))).toEqual([150, false]);
    const fitted = after(bar(), {
      type: "editDrawing",
      saysLength: true,
      update: (p) => {
        const made = fitStock(p, 5);
        return "project" in made ? made.project : p;
      },
    });
    expect(said(fitted)[1]).toBe(false);
    expect(said(fitted)[0]).not.toBe(100);
    const back = after(bar(), typed(150), { type: "undoDrawing" });
    expect(said(back)).toEqual([100, false]);
    expect(said(reducer(back, { type: "redoDrawing" }))).toEqual([150, false]);
    expect(said(open(bar()))).toEqual([100, false]);
  });

  it("takes the mark away when it is typed after a change that set it, and an undo of that change gives the old length back", () => {
    const scaled = after(bar(), page(() => ({ scale: 2 })));
    expect(said(reducer(scaled, typed(120)))).toEqual([120, false]);
    const undone = reducer(scaled, { type: "undoDrawing" });
    expect(said(undone)).toEqual([100, false]);
    expect(said(reducer(undone, { type: "redoDrawing" }))).toEqual([200, true]);
  });

  it("leaves the mark while it stands, whatever else is changed", () => {
    const freed = ok(setFarEnd(bar(), false));
    expect(said(after(freed, page(() => ({ height: 40 }))))[1]).toBe(true);
  });
});
