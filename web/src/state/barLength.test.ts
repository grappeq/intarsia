// The one length of a bar on the 4th axis: the same field in both panels, what is said of an older project as it opens, the line
// before a run, and "Fit stock to shapes" at each kind of end. With made-up shapes, and against the core where the page's copy of
// it is built (`npm run wasm`).

import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

const seen = vi.hoisted(() => ({ project: undefined as unknown }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
vi.mock("../state/store", async (actual) => ({
  ...(await actual<typeof import("./store")>()),
  useApp: () => ({ project: seen.project, machine: (seen.project as { machine: unknown }).machine, selection: [], selectedParts: [], drawTool: null }),
  useDispatch: () => () => undefined,
}));
vi.mock("../state/useJawsOnBar", () => ({ useJawsOnBar: () => null }));
vi.mock("../state/useMaterialHeld", () => ({ useMaterialHeld: () => undefined, useAxisEdit: () => () => null }));

import { ArrangePanel } from "../components/ArrangePanel";
import { BarSizes } from "../components/BarFields";
import type { BarClearances, MaterialHeld, Project, Tool } from "../core/types";
import { barLength, holdOn, setBarLength, setFarEnd, type AxisResult } from "./axis";
import { endRoom, fitDesign, fitStock } from "./axisFit";
import { isRecounted, readFrom, recountedFrom } from "./barRecounted";
import { lengthLine, RECOUNTED } from "./barWords";
import { DEFAULT_MACHINE, emptyDesign, newProject } from "./model";
import { initial, reducer } from "./store";

const square = (x0: number, y0: number, x1: number, y1: number): [number, number][] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};

type Far = "chuck" | "tailstock" | "none";

/** A bar with one shape on it from x 30 to 70 of a page 100 long, its length said, the far end held where the machine has something. */
function bar(far: Far, more: Partial<Project> = {}): Project {
  const made = newProject("Bar");
  const onBed: Project = {
    ...made,
    machine: { ...DEFAULT_MACHINE, axis: { farEnd: far } },
    base: { thickness: 30, material: "hardwood" },
    design: { ...emptyDesign(), width: 100, height: 30, scale: 1, regions: [{ id: 0, outer: square(30, 10, 70, 20), holes: [] }] },
    ...more,
  };
  return ok(setBarLength(ok(setFarEnd(ok(holdOn(onBed, "axis")), far !== "none")), 100));
}

const NAMES: Record<Far, string> = { chuck: "Between the jaws", tailstock: "Jaws to tailstock", none: "Out of the jaws" };

const field = (html: string): string[] => {
  const [, label, value] = />([^<>]*\(X\))<\/label>.*?<input[^>]*value="([^"]*)"/.exec(html) ?? [];
  return [label, value];
};

const panels = (project: Project): string[][] => {
  seen.project = project;
  const design = project.design!;
  return [
    field(renderToStaticMarkup(createElement(BarSizes, { design, onDesign: () => undefined, onThickness: () => undefined }))),
    field(renderToStaticMarkup(createElement(ArrangePanel, { design }))),
  ];
};

describe("the one length in both panels", () => {
  it("is the same field, under the same name, with the number typed into either", () => {
    for (const far of ["chuck", "tailstock", "none"] as const) {
      // Both panels' field writes it with `setBarLength`.
      const typed = ok(setBarLength(bar(far), 123.4));
      expect(typed.design!.width).toBe(123.4);
      const both = [`${NAMES[far]} (X)`, "123.4"];
      expect(panels(typed)).toEqual([both, both]);
      expect(panels(ok(setBarLength(typed, undefined)))).toEqual([[both[0], ""], [both[0], ""]]);
      expect(lengthLine(typed)).toBe(`${NAMES[far]}: 123.4 mm`);
      expect(lengthLine(ok(setBarLength(typed, undefined)))).toBeNull();
    }
    expect(lengthLine(newProject())).toBeNull();
  });

  it("is asked again where a second chuck comes or goes, where a free end is put on the tailstock, and stays from the tailstock to a free end", () => {
    const tail = bar("tailstock");
    const free = ok(setFarEnd(tail, false));
    expect([free.base.lengthNotSaid, barLength(free)]).toEqual([undefined, 100]);
    const back = ok(setFarEnd(free, true));
    expect([back.base.lengthNotSaid, barLength(back)]).toEqual([true, 100]);
    const machine = (p: Project, far: Far): Project => ({ ...p, machine: { ...p.machine, axis: { farEnd: far } } });
    const came = ok(setFarEnd(machine(tail, "chuck"), true));
    expect([came.base.farEnd, came.base.lengthNotSaid, barLength(came)]).toEqual(["chuck", true, 100]);
    const went = ok(setFarEnd(machine(bar("chuck"), "tailstock"), false));
    expect([went.base.farEnd, went.base.lengthNotSaid]).toEqual([undefined, true]);
  });
});

const BIT = { diameter: 6 } as Tool;

describe("fit stock to shapes on a bar", () => {
  const spans = (p: Project): number[] => {
    const xs = p.design!.regions[0].outer.map(([x]) => x);
    return [Math.min(...xs), p.design!.width - Math.max(...xs)];
  };
  const fitted = (p: Project, margin: number): number[] => {
    const made = fitStock(p, margin);
    if ("refused" in made) throw new Error(made.refused);
    return spans(made.project);
  };

  it("leaves what the widest bit needs at a jaw or a tailstock, the margin where that is more, and the margin alone at a free end", () => {
    const tools = [{ diameter: 3 } as Tool, BIT];
    // The default 16 mm collet: 8 to the tool's middle, 2 kept off, half the 6 mm bit, and what a contour leaves to finish, 0.1.
    expect(endRoom(bar("chuck", { tools }))).toBe(13.1);
    expect(endRoom(bar("chuck", { tools: [] }))).toBe(10);
    const setup = { ...bar("chuck").setup, finishAllowance: 0 };
    expect(endRoom(bar("chuck", { tools, setup }))).toBe(13);
    for (const far of ["chuck", "tailstock"] as const) {
      expect(fitted(bar(far, { tools, setup }), 5), far).toEqual([13, 13]);
      expect(fitted(bar(far, { tools }), 20), far).toEqual([20, 20]);
    }
    expect(fitted(bar("none", { tools, setup }), 5)).toEqual([13, 5]);
    expect(fitted(bar("none", { tools }), 20)).toEqual([20, 20]);
    // A bit wider than the collet is what keeps the middle off.
    expect(endRoom(bar("chuck", { tools: [{ diameter: 20 } as Tool], setup }))).toBe(22);
  });

  it("fits a round bar's length and never its diameter", () => {
    const chuck = bar("chuck", { tools: [BIT] });
    const round = { ...chuck, setup: { ...chuck.setup, finishAllowance: 0 } };
    const made = fitDesign({ ...round, base: { ...round.base, bar: "round" } }, round.design!, 5);
    expect([made.width, made.height]).toEqual([66, 30]);
    expect(made.regions[0].outer).toEqual(square(13, 10, 53, 20));
  });
});

/** The file of `project` as a version before 32 wrote it, `inChuck` mm of the bar in the chuck. */
const older = (project: object, inChuck: number): string => JSON.stringify({ formatVersion: 31, project: { ...project, base: { thickness: 30, material: "hardwood", held: "axis", inChuck } } });

describe("a bar of an older project", () => {
  const axis = older(newProject("Old"), 15);

  it("is said once, as it opens, to be counted between the jaws now; a board's project says nothing", () => {
    expect(recountedFrom(axis)).toBe(true);
    expect(recountedFrom(JSON.stringify({ formatVersion: 31, project: newProject() }))).toBe(false);
    expect(recountedFrom(JSON.stringify({ formatVersion: 32, project: { base: { held: "axis" } } }))).toBe(false);
    expect(recountedFrom("not a file")).toBe(false);
    const marked = readFrom(axis, bar("none"));
    expect(isRecounted(marked)).toBe(true);
    const opened = reducer(initial, { type: "openProject", project: marked });
    expect(opened.notice).toEqual({ kind: "info", text: RECOUNTED });
    expect(reducer(initial, { type: "openProject", project: bar("none") }).notice?.text).not.toBe(RECOUNTED);
  });
});

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  it("leaves at a jaw what the core's own collet and clearance make it, not sizes of the page's", () => {
    for (const machine of [{}, { holderDiameter: 24, axis: { clearance: 5 } }]) {
      const project = { ...bar("none", { tools: [] }), tools: [BIT] };
      const made = { ...project, machine: { ...project.machine, ...machine } };
      const said: MaterialHeld = JSON.parse(wasm.materialHeld(JSON.stringify({ ...made, tools: [] })));
      expect(endRoom(made)).toBe(Math.max(said.collet!.diameter.value, 6) / 2 + said.module.clearance.value + 3 + made.setup.finishAllowance);
    }
  });

  it("leaves at a jaw just where the core's clearances say a part fits", () => {
    for (const [diameter, finishAllowance] of [[6, 0.1], [3.175, 0.25], [20, 0]]) {
      const made = bar("chuck", { tools: [{ id: "t", name: "Ø", kind: "flat_end", diameter, shankDiameter: diameter, flutes: 2, cutting: [] } as unknown as Tool] });
      const project = { ...made, setup: { ...made.setup, finishAllowance } };
      const said: BarClearances = JSON.parse(wasm.clearancesOnBar(JSON.stringify(project), JSON.stringify({ tool: "t" })));
      expect(said.part!.from).toBeCloseTo(endRoom(project), 3);
      expect(said.part!.to).toBeCloseTo(100 - endRoom(project), 3);
    }
  });

  it("opens an older file counted from the jaws' tips, and marks it", () => {
    const old = { ...newProject("Old"), design: { ...emptyDesign(), width: 185, height: 30 } };
    const file = JSON.parse(wasm.projectToFile(JSON.stringify(old)));
    file.formatVersion = 31;
    file.project.base = { ...file.project.base, held: "axis", inChuck: 15 };
    const text = JSON.stringify(file);
    const read = readFrom(text, JSON.parse(wasm.projectFromFile(text)));
    expect([read.design!.width, isRecounted(read)]).toEqual([170, true]);
    expect(recountedFrom(wasm.projectToFile(JSON.stringify(read)))).toBe(false);
  });
});
