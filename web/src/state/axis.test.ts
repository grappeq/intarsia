// The bar on the 4th axis: the page's operations, the refusals, and, where the page's copy of the core is built (`npm run wasm`),
// that what they make is what the core reads.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { MaterialHeld, Project, Step, StepSide, TurnStep } from "../core/types";
import { FIRST_LIE, movesKey } from "../model/lie";
import { heldPicture } from "../components/barPicture";
import { fitStockOf } from "../components/useFit";
import { sidesNow } from "../model/sidesNow";
import { addedTurn, axisKept, axisRefusal, holdOn, newAxisTurn, setBarDiameter, setBarShape, setSticksOut, setTailstock, sticksOut, turnTo, type AxisResult } from "./axis";
import { barAngle, lieOfAngle } from "./axisTurn";
import { byHandWords } from "./exportSide";
import { HeldCache, heldAsked, heldKey } from "./heldCache";
import { DEFAULT_FAR_END } from "./axisFarEnd";
import { AXIS_DEFAULTS, axisDefault, readAxis, withAxisSize, JAWS_DEFAULT } from "./machineAxis";
import { DEFAULT_MACHINE, DEFAULT_SETUP, emptyDesign, newProject, newStep, readMachine, stepSummary, withMachineChange } from "./model";
import { initial, reducer, type AppState } from "./store";
import { sidesKey, turnedAbout, turnSaid } from "./turn";
import { turnInWords, turnLine } from "./turnLine";
import { lieAtIndex, withFields } from "./turnPanel";

/** A project on the bed with a 185 by 60 page, 30 thick. */
const board = (): Project => {
  const p = newProject("Bar");
  return { ...p, base: { thickness: 30, material: "hardwood" }, design: { ...emptyDesign(), width: 185, height: 60 } };
};

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};
const why = (r: AxisResult): string => ("refused" in r ? r.refused : "");

const bar = (): Project => ok(holdOn(board(), "axis"));
const turn = (id: string, task: Omit<TurnStep, "type">, extra: Partial<Step> = {}): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...task }, ...extra });

describe("holding the material", () => {
  it("goes to the axis as a rectangular bar with nothing said of the jaws", () => {
    expect(bar().base).toEqual({ thickness: 30, material: "hardwood", held: "axis" });
  });

  it("drops the bar's fields going back to the bed", () => {
    let p = ok(setBarShape(bar(), "round"));
    p = ok(setTailstock(ok(setSticksOut(p, 170)), true));
    const bed = ok(holdOn(p, "bed"));
    expect(bed.base).toEqual({ thickness: 30, material: "hardwood" });
    expect(bed.design!.height).toBe(30);
  });

  it("refuses the switch where a turn of the other kind is listed, suppressed or not", () => {
    const hand = { ...board(), steps: [turn("t", { about: "y", angle: 180 }, { suppressed: true })] };
    expect(why(holdOn(hand, "axis"))).toContain("turn by hand");
    const axis = { ...bar(), steps: [turn("t", { to: 90 })] };
    expect(why(holdOn(axis, "bed"))).toContain("turns the bar on the axis");
  });

  it("refuses a bar too long, and takes one wider than the module is said to take", () => {
    const p = board();
    expect(why(holdOn({ ...p, design: { ...p.design!, width: 201 } }, "axis"))).toContain("201 mm long");
    expect(ok(holdOn({ ...p, design: { ...p.design!, height: 150 } }, "axis")).base.held).toBe("axis");
    expect(ok(holdOn({ ...p, base: { ...p.base, thickness: 100 } }, "axis")).base.thickness).toBe(100);
  });

  it("keeps a round bar's page as deep as its diameter, the scale counted", () => {
    const p = bar();
    const round = ok(setBarShape({ ...p, design: { ...p.design!, scale: 2, width: 90 } }, "round"));
    expect(round.design!.height * round.design!.scale).toBeCloseTo(30);
    const wider = ok(setBarDiameter(round, 40));
    expect(wider.base.thickness).toBe(40);
    expect(wider.design!.height * 2).toBeCloseTo(40);
    expect(ok(setBarDiameter(round, 93)).base.thickness).toBe(93);
    expect(why(setBarDiameter(round, 0))).not.toBe("");
    expect(ok(setBarShape(wider, "rectangular")).base.bar).toBeUndefined();
    expect(why(setBarDiameter(bar(), 40))).toContain("round");
  });

  it("keeps what sticks out as inChuck, and not said as not said", () => {
    const p = bar();
    expect(sticksOut(p)).toBeNull();
    const said = ok(setSticksOut(p, 170));
    expect(said.base.inChuck).toBe(15);
    expect(sticksOut(said)).toBe(170);
    expect("inChuck" in ok(setSticksOut(said, undefined)).base).toBe(false);
    expect(ok(setSticksOut(p, 185)).base.inChuck).toBe(0);
    expect(why(setSticksOut(p, 186))).toContain("185 mm long");
    expect(why(setSticksOut(p, 0))).not.toBe("");
    expect(why(setSticksOut({ ...p, design: null }, 10))).toContain("no drawing");
    expect(why(setSticksOut(board(), 10))).toContain("bed");
    expect(why(setTailstock(board(), true))).toContain("bed");
    expect(why(setBarShape(board(), "round"))).toContain("bed");
    expect("tailstock" in ok(setTailstock(ok(setTailstock(p, true)), false)).base).toBe(false);
  });
});

describe("turns on the axis", () => {
  it("go to the next quarter from where the bar is", () => {
    const steps = [turn("a", { to: 270 }), turn("b", { to: 90 }, { suppressed: true })];
    expect(barAngle(steps)).toBe(270);
    expect(newAxisTurn([]).task).toEqual({ type: "turn", to: 90 });
    expect(newAxisTurn(steps).task).toEqual({ type: "turn", to: 0 });
  });

  it("are what a new turn is on the axis, and by hand on the bed", () => {
    expect(addedTurn(bar()).task).toEqual({ type: "turn", to: 90 });
    expect(addedTurn(board()).task).toEqual({ type: "turn", about: "y", angle: 180 });
  });

  it("take any angle, kept as the core keeps it", () => {
    const p = { ...bar(), steps: [turn("t", { to: 90 }), newStep("pocket", [], [], DEFAULT_SETUP)] };
    expect(ok(turnTo(p, "t", 180)).steps[0].task).toEqual({ type: "turn", to: 180 });
    for (const [to, kept] of [[30, 30], [22.5, 22.5], [360, 0], [-90, 270], [359.9996, 0], [30.00049, 30]]) expect(ok(turnTo(p, "t", to)).steps[0].task).toEqual({ type: "turn", to: kept });
    for (const to of [NaN, Infinity]) expect(why(turnTo(p, "t", to))).toContain("number of degrees");
    expect(why(turnTo(p, p.steps[1].id, 90))).toContain("no turn");
    expect(why(turnTo(board(), "t", 90))).toContain("bed");
  });

  it("are said on the axis, never by hand", () => {
    const task: TurnStep = { type: "turn", to: 90 };
    const side: StepSide = { stepId: "t", side: 2, sideName: "side 2", face: "back", up: "back", stretch: 1, lie: null, rotation: lieOfAngle(90) as number[][], turn: "turned to 90°", ends: "Up: the back edge." };
    expect(turnLine(task)).toBe("On the axis, to 90°");
    expect(turnLine(task, side)).toBe("On the axis, to 90°");
    expect(stepSummary(turn("t", { to: 90 }), null, side)).toBe("On the axis, to 90°");
    expect(byHandWords(task, side)).toBe("on the axis, to 90°");
    expect(turnInWords(task)).toBe("turned to 90°");
    expect(turnInWords(task, side)).toBe("turned to 90°");
    expect(turnSaid(task, side)).toBe("Up: the back edge.");
    expect(turnSaid(task, undefined)).toBe("On the axis, to 90°");
  });

  it("are not made into turns by hand", () => {
    const step = turn("t", { to: 90 });
    expect(turnedAbout(step, "x")).toBe(step);
    expect(withFields(step, { about: "y", angle: 180 })).toBe(step);
  });

  it("lie where the angle says, whatever stands above", () => {
    const steps = [turn("a", { to: 90 }), turn("b", { to: 90 }), turn("c", { to: 0 })];
    expect(lieAtIndex(steps, 2)).toEqual(lieOfAngle(90));
    expect(lieAtIndex(steps, 3)).toEqual(FIRST_LIE);
    // A turn to where the bar lies already starts no side.
    expect(sidesNow([], steps).map((s) => s.side)).toEqual([2, 2, 3]);
  });

  it("change what is asked of the sides when their angle changes", () => {
    expect(movesKey({ to: 90 })).not.toBe(movesKey({ to: 180 }));
    expect(sidesKey([turn("t", { to: 90 })])).not.toBe(sidesKey([turn("t", { to: 180 })]));
  });
});

describe("the module's sizes", () => {
  it("are set and cleared one by one", () => {
    const made = withAxisSize(DEFAULT_MACHINE, "axisBelowTop", 81);
    if ("refused" in made) throw new Error(made.refused);
    expect(made.machine.axis).toEqual({ axisBelowTop: 81 });
    const back = withAxisSize(made.machine, "axisBelowTop", undefined);
    expect("machine" in back && "axis" in back.machine).toBe(false);
    expect(why2(withAxisSize(DEFAULT_MACHINE, "clearance", 0))).toContain("more than 0");
    expect(why2(withAxisSize(DEFAULT_MACHINE, "turnRate", 100_001))).toContain("degrees a minute");
    expect(why2(withAxisSize(DEFAULT_MACHINE, "aSign", 2))).toContain("1 or -1");
  });

  it("take where the back is from -1000 to 0", () => {
    for (const backY of [0, -20, -1000]) expect(readAxis({ backY })).toEqual({ backY });
    for (const backY of [1, -1001, NaN, "-20"]) expect(readAxis({ backY })).toBeUndefined();
    expect(why2(withAxisSize(DEFAULT_MACHINE, "backY", 1))).toContain("from -1000 to 0 mm");
    expect(axisDefault(undefined, "backY")).toBe(-21);
    expect(readMachine(JSON.stringify({ ...DEFAULT_MACHINE, axis: { backY: -20 } })).axis).toEqual({ backY: -20 });
  });

  it("are kept with the machine as it is stored, what cannot be left out", () => {
    const stored = JSON.stringify({ ...DEFAULT_MACHINE, axis: { jawsFace: 43.5, aSign: -1, clearance: -1, other: 5 } });
    expect(readMachine(stored).axis).toEqual({ jawsFace: 43.5, aSign: -1 });
    expect("axis" in readMachine(JSON.stringify(DEFAULT_MACHINE))).toBe(false);
    expect(readAxis("x")).toBeUndefined();
    expect(withMachineChange({ ...DEFAULT_MACHINE, axis: { jawsFace: 40 } }, { maxRpm: 1 }).axis).toEqual({ jawsFace: 40 });
    expect("axis" in withMachineChange(DEFAULT_MACHINE, { axis: {} })).toBe(false);
  });
});

function why2(r: { refused: string } | object): string {
  return "refused" in r ? r.refused : "";
}

describe("the store on the axis", () => {
  const open = (project: Project): AppState => ({ ...initial, project, machine: project.machine });
  const change = (state: AppState, update: (p: Project) => Project) => reducer(state, { type: "updateProject", update });

  it("keeps a round bar's page to the diameter however either is changed", () => {
    const state = open(ok(setBarShape(bar(), "round")));
    const thicker = change(state, (p) => ({ ...p, base: { ...p.base, thickness: 25 } }));
    expect(thicker.project.design!.height).toBe(25);
    const deeper = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, height: 80 } }) });
    expect(deeper.project.design!.height).toBe(30);
  });

  it("does not make a change that the core would refuse, and says why", () => {
    const state = open(ok(setSticksOut(bar(), 170)));
    const short = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 10 } }) });
    expect(short.project).toBe(state.project);
    expect(short.notice?.text).toContain("Nothing of the bar");
    const hand = change(state, (p) => ({ ...p, steps: [turn("t", { about: "y", angle: 180 })] }));
    expect(hand.project).toBe(state.project);
    const narrow = reducer(state, { type: "setMachine", machine: { ...state.machine, axis: { longestBar: 100 } } });
    expect(narrow.machine).toBe(state.machine);
  });

  it("keeps how much is in the second chuck through undo and redo of the drawing", () => {
    const state = open({ ...bar(), base: { ...bar().base, tailstock: true, inFarChuck: 20 } });
    const moved = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 190 } }) });
    expect(moved.project.base.inFarChuck).toBe(20);
    const undone = reducer(moved, { type: "undoDrawing" });
    expect(undone.project.design!.width).toBe(185);
    expect(undone.project.base.inFarChuck).toBe(20);
    const redone = reducer(undone, { type: "redoDrawing" });
    expect(redone.project.design!.width).toBe(190);
    expect(redone.project.base.inFarChuck).toBe(20);
  });

  it("lets a project that was refused already be changed", () => {
    const bad = { ...bar(), steps: [turn("t", { about: "y", angle: 180 })] };
    expect("project" in axisKept(bad, { ...bad, name: "n" })).toBe(true);
  });
});

describe("the line of a fit", () => {
  it("stands only while what is said of the far end is the same", () => {
    const p = bar();
    const changed = [
      { ...p, base: { ...p.base, tailstock: true } },
      { ...p, base: { ...p.base, inFarChuck: 0 } },
      { ...p, machine: { ...p.machine, axis: { farEnd: "chuck" as const } } },
    ];
    for (const other of changed) expect(fitStockOf(other)).not.toBe(fitStockOf(p));
    expect(fitStockOf({ ...p, name: "other" })).toBe(fitStockOf(p));
  });
});

describe("how the material is held, asked", () => {
  const answer = { held: "bed" } as MaterialHeld;

  it("asks once for the same, and keeps the last answer while a new one is out", async () => {
    const cache = new HeldCache();
    let calls = 0;
    cache.ask("p", "a", () => (calls++, Promise.resolve(answer)));
    cache.ask("p", "a", () => (calls++, Promise.resolve(answer)));
    await new Promise((r) => setTimeout(r, 0));
    expect(calls).toBe(1);
    expect(cache.peek("p", "b")).toBe(answer);
    expect(cache.peek("q", "b")).toBeUndefined();
  });

  it("is asked anew for what it reads alone", () => {
    const p = bar();
    expect(heldKey(p)).not.toBe(heldKey(ok(setTailstock(p, true))));
    expect(heldKey(p)).toBe(heldKey({ ...p, name: "other", steps: [turn("t", { to: 90 })] }));
    expect(heldAsked(p).design!.width).toBe(185);
  });
});

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("what the operations make, against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const held = (p: Project): MaterialHeld => JSON.parse(wasm.materialHeld(JSON.stringify(heldAsked(p))));
  const read = (p: Project): Project => JSON.parse(wasm.projectFromFile(wasm.projectToFile(JSON.stringify(p))));

  const made = (): Project => {
    let p = ok(setBarShape(bar(), "round"));
    p = ok(setTailstock(ok(setSticksOut(ok(setBarDiameter(p, 40)), 170)), true));
    const first = newAxisTurn(p.steps);
    p = { ...p, steps: [first] };
    p = ok(turnTo(p, first.id, 180));
    const machine = withAxisSize(p.machine, "axisBelowTop", 81);
    if ("refused" in machine) throw new Error(machine.refused);
    return { ...p, machine: machine.machine };
  };

  it("is read, written and read back with every field as it was", () => {
    const p = made();
    const back = read(p);
    expect(back.base).toEqual(p.base);
    // But for the axis's height, which the core reads past and does not write.
    expect(back.machine.axis).toEqual({});
    expect(back.steps[0].task).toEqual({ type: "turn", to: 180 });
  });

  const inTwoChucks = (): Project => {
    const p = made();
    return { ...p, base: { ...p.base, inFarChuck: 20 }, machine: { ...p.machine, axis: { ...p.machine.axis, farEnd: "chuck" } } };
  };

  it("keeps how much is in the second chuck through a save and a load", () => {
    const p = inTwoChucks();
    expect(read(p).base).toEqual(p.base);
    expect(read(p).base.inFarChuck).toBe(20);
    expect(read({ ...p, base: { ...p.base, inFarChuck: 0 } }).base.inFarChuck).toBe(0);
  });

  it("refuses the steps of a file with a second chuck, opened where the browser's machine has none", () => {
    const step = newStep("pocket", [], [], DEFAULT_SETUP);
    const file = read({ ...inTwoChucks(), steps: [step] });
    expect(file.machine.axis?.farEnd).toBe("chuck");
    const mine = { ...DEFAULT_MACHINE, holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { axisBelowTop: 81, backY: -20 } };
    const opened = reducer({ ...initial, machine: mine }, { type: "openProject", project: file }).project;
    expect(opened.machine.axis).toEqual({ axisBelowTop: 81, backY: -20 });
    expect(opened.base.inFarChuck).toBe(20);
    const answer = JSON.parse(wasm.stepCuts(JSON.stringify(opened), step.id)!);
    expect(answer.refused[0]).toContain("the machine's settings have a tailstock at the far end");
  });

  it("is drawn with the second chuck and the stretch it holds, as the core says it", () => {
    const picture = heldPicture(held(inTwoChucks()), 40)!;
    expect(picture.tailstock).toBeNull();
    expect(picture.secondChuck?.held?.width).toBeCloseTo((20 / 185) * 200);
    expect(heldPicture(held(made()), 40)!.secondChuck).toBeNull();
    expect(heldPicture(held(board()), 30)).toBeNull();
  });

  it("is answered for", () => {
    const said = held(made());
    expect(said).toMatchObject({ held: "axis", bar: "round", diameter: 40, length: 185, inChuck: 15, sticksOut: 170, tailstock: true });
    expect(said.noToolGoes).toMatchObject({ chuck: { reachesTo: 15 }, tailstock: { beginsAt: 185 } });
    expect(said.module).not.toHaveProperty("axisBelowTop");
    const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(made())));
    expect(sides[0]).toMatchObject({ angle: 180, turnsOnAxis: true, turnsTo: 180, turn: "turned to 180°" });
  });

  it("has the module's defaults the page has", () => {
    const said = held(bar()).module;
    for (const [size, value] of Object.entries(AXIS_DEFAULTS)) expect(said[size as keyof typeof AXIS_DEFAULTS]).toEqual({ value, typed: false });
    expect(said.jaws).toEqual({ value: JAWS_DEFAULT, typed: false });
    expect(held({ ...bar(), machine: { ...DEFAULT_MACHINE, axis: { jaws: "none" } } }).module.jaws).toEqual({ value: null, typed: true });
    // The collet is of the machine and not of the module, and has a default for the axis.
    expect(held(bar()).collet).toEqual({ diameter: { value: 16, typed: false }, height: { value: 20, typed: false } });
    expect(held({ ...bar(), machine: { ...DEFAULT_MACHINE, holderDiameter: 18 } }).collet).toMatchObject({ diameter: { value: 18, typed: true }, height: { typed: false } });
    expect(held(board()).held).toBe("bed");
  });

  it("has the far end's defaults the page has", () => {
    const said = held(bar()).module;
    expect(said.farEnd).toEqual({ value: DEFAULT_FAR_END, typed: false });
    for (const chuckDiameter of [undefined, 64]) {
      const machine = { ...DEFAULT_MACHINE, axis: chuckDiameter ? { chuckDiameter } : undefined };
      expect(held({ ...bar(), machine }).module.farChuckDiameter).toEqual({ value: axisDefault(machine.axis, "farChuckDiameter"), typed: false });
    }
  });

  it("is refused by the page exactly where the core refuses it", () => {
    const round = ok(setBarShape(bar(), "round"));
    const size = (p: Project, change: Partial<Project["design"]>): Project => ({ ...p, design: { ...p.design!, ...change } });
    const based = (p: Project, change: Partial<Project["base"]>): Project => ({ ...p, base: { ...p.base, ...change } });
    const cases: Project[] = [
      board(),
      bar(),
      round,
      size(bar(), { width: 200 }),
      size(bar(), { width: 200.01 }),
      size(bar(), { height: 92 }),
      size(bar(), { height: 93 }),
      based(bar(), { thickness: 93 }),
      size(round, { height: 31 }),
      based(bar(), { inChuck: 184 }),
      based(bar(), { inChuck: 185 }),
      based(bar(), { inChuck: -1 }),
      { ...bar(), steps: [turn("t", { about: "y", angle: 180 })] },
      { ...board(), steps: [turn("t", { to: 90 })] },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { longestBar: 100 } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { clearance: 1001 } } },
      size(bar(), { height: 150 }),
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { widestBar: 10 } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { jaws: "none" } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { jaws: "some" as "none" } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { farEnd: "chuck", farChuckDiameter: 60 } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { farEnd: "vice" as "chuck" } } },
      { ...bar(), machine: { ...DEFAULT_MACHINE, axis: { farChuckDiameter: 1001 } } },
      based(bar(), { inFarChuck: 0 }),
      based(bar(), { inFarChuck: -1 }),
      based(bar(), { inFarChuck: 500 }),
      based(bar(), { tailstock: true, inChuck: 15, inFarChuck: 170 }),
      based(bar(), { tailstock: true, inChuck: 15, inFarChuck: 171 }),
      based(bar(), { tailstock: true, inFarChuck: 186 }),
      { ...bar(), design: null, base: { ...bar().base, inFarChuck: -1 } },
      ...(["chuck", "tailstock", "none"] as const).flatMap((farEnd) =>
        [170, 171, 186].map((inFarChuck) => ({ ...based(bar(), { tailstock: true, inChuck: 15, inFarChuck }), machine: { ...DEFAULT_MACHINE, axis: { farEnd } } })),
      ),
    ];
    cases.forEach((p, i) => {
      let core = true;
      try {
        wasm.projectToFile(JSON.stringify(p));
      } catch {
        core = false;
      }
      expect(axisRefusal(p) === null, `case ${i}: ${axisRefusal(p)}`).toBe(core);
    });
  });
});
