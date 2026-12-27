// The bar on the 4th axis: the page's operations, the refusals, and, where the page's copy of the core is built (`npm run wasm`),
// that what they make is what the core reads.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { MaterialHeld, Project, Step, StepSide, TurnStep } from "../core/types";
import { FIRST_LIE, movesKey } from "../model/lie";
import { heldPicture } from "../components/barPicture";
import { fitStockOf } from "../components/useFit";
import { sidesNow } from "../model/sidesNow";
import { addedTurn, axisKept, axisRefusal, barLength, holdOn, newAxisTurn, setBarDiameter, setBarLength, setBarShape, setFace, setFarEnd, turnTo, type AxisResult } from "./axis";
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
    expect(bar().base).toEqual({ thickness: 30, material: "hardwood", held: "axis", lengthNotSaid: true });
    // With a second chuck on the machine the far end is in it.
    const two = { ...board(), machine: { ...DEFAULT_MACHINE, axis: { farEnd: "chuck" as const } } };
    expect(ok(holdOn(two, "axis")).base).toEqual({ thickness: 30, material: "hardwood", held: "axis", lengthNotSaid: true, farEnd: "chuck" });
  });

  it("drops the bar's fields going back to the bed", () => {
    let p = ok(setBarShape(bar(), "round"));
    p = ok(setFace(ok(setBarLength(ok(setFarEnd(p, true)), 170)), "inner"));
    expect(p.base).toMatchObject({ farEnd: "tailstock", heldOn: "inner" });
    const bed = ok(holdOn(p, "bed"));
    expect(bed.base).toEqual({ thickness: 30, material: "hardwood" });
    expect(bed.design!.height).toBe(30);
    // And what is said of a length not typed.
    expect(ok(holdOn(bar(), "bed")).base).toEqual({ thickness: 30, material: "hardwood" });
  });

  it("refuses the switch where a turn of the other kind is listed, suppressed or not", () => {
    const hand = { ...board(), steps: [turn("t", { about: "y", angle: 180 }, { suppressed: true })] };
    expect(why(holdOn(hand, "axis"))).toContain("turn by hand");
    const axis = { ...bar(), steps: [turn("t", { to: 90 })] };
    expect(why(holdOn(axis, "bed"))).toContain("turns the bar on the axis");
  });

  it("refuses a bar too long, and takes one wider than the module is said to take", () => {
    const p = board();
    expect(why(holdOn({ ...p, design: { ...p.design!, width: 201 } }, "axis"))).toContain("201 mm out of the jaws");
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

  it("keeps the length between the jaws as the page's width, and not said as not said", () => {
    const p = bar();
    expect(p.base.lengthNotSaid).toBe(true);
    const said = ok(setBarLength(p, 170));
    expect([said.design!.width, barLength(said)]).toEqual([170, 170]);
    expect("lengthNotSaid" in said.base).toBe(false);
    // The scale counted.
    expect(ok(setBarLength({ ...p, design: { ...p.design!, scale: 2 } }, 170)).design!.width).toBe(85);
    const unsaid = ok(setBarLength(said, undefined));
    expect([unsaid.base.lengthNotSaid, unsaid.design!.width]).toEqual([true, 170]);
    expect(why(setBarLength(p, 201))).toContain("201 mm out of the jaws");
    expect(why(setBarLength(p, 0))).not.toBe("");
    expect(why(setBarLength({ ...p, design: null }, 10))).toContain("no drawing");
    expect(why(setBarLength(board(), 10))).toContain("bed");
    expect(why(setFarEnd(board(), true))).toContain("bed");
    expect(why(setFace(board(), "inner"))).toContain("bed");
    expect(why(setBarShape(board(), "round"))).toContain("bed");
    expect("farEnd" in ok(setFarEnd(ok(setFarEnd(p, true)), false)).base).toBe(false);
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
    const made = withAxisSize(DEFAULT_MACHINE, "clearance", 3);
    if ("refused" in made) throw new Error(made.refused);
    expect(made.machine.axis).toEqual({ clearance: 3 });
    const back = withAxisSize(made.machine, "clearance", undefined);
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
    const state = open(ok(setBarLength(bar(), 170)));
    const short = reducer(state, { type: "editDrawing", update: (p) => ({ ...p, design: { ...p.design!, width: 201 } }) });
    expect(short.project).toBe(state.project);
    expect(short.notice?.text).toContain("4th axis takes 200 mm");
    const hand = change(state, (p) => ({ ...p, steps: [turn("t", { about: "y", angle: 180 })] }));
    expect(hand.project).toBe(state.project);
    const narrow = reducer(state, { type: "setMachine", machine: { ...state.machine, axis: { longestBar: 100 } } });
    expect(narrow.machine).toBe(state.machine);
  });

  it("keeps the far end through undo and redo of the drawing", () => {
    const machine = { ...DEFAULT_MACHINE, axis: { farEnd: "chuck" as const } };
    const state = open(ok(setBarLength(ok(holdOn({ ...board(), machine }, "axis")), 150)));
    // Typed, as the field dispatches it: a change of the length that says none would leave it to be said.
    const moved = reducer(state, { type: "editDrawing", saysLength: true, update: (p) => ok(setBarLength(p, 160)) });
    expect(moved.project.base.farEnd).toBe("chuck");
    const undone = reducer(moved, { type: "undoDrawing" });
    expect(undone.project.design!.width).toBe(150);
    expect([undone.project.base.farEnd, undone.project.base.lengthNotSaid]).toEqual(["chuck", undefined]);
    const redone = reducer(undone, { type: "redoDrawing" });
    expect(redone.project.design!.width).toBe(160);
    expect([redone.project.base.farEnd, redone.project.base.lengthNotSaid]).toEqual(["chuck", undefined]);
  });

  it("never makes a page's width a measured length by undoing the one typed, and redo brings the typed one back", () => {
    const state = open(bar());
    const typed = reducer(state, { type: "editDrawing", saysLength: true, update: (p) => ok(setBarLength(p, 150)) });
    expect([typed.project.design!.width, typed.project.base.lengthNotSaid]).toEqual([150, undefined]);
    const undone = reducer(typed, { type: "undoDrawing" });
    expect([undone.project.design!.width, undone.project.base.lengthNotSaid]).toEqual([185, true]);
    const redone = reducer(undone, { type: "redoDrawing" });
    expect([redone.project.design!.width, redone.project.base.lengthNotSaid]).toEqual([150, undefined]);
  });

  it("asks the length anew where an undo brings back one measured before a second chuck came", () => {
    const machine = { ...DEFAULT_MACHINE, axis: { farEnd: "chuck" as const } };
    // Said with the far end free, then held in the second chuck and typed again.
    const free = ok(setBarLength(ok(holdOn(board(), "axis")), 150));
    const state = open({ ...free, machine });
    const typed = reducer(state, { type: "editDrawing", saysLength: true, update: (p) => ok(setBarLength(p, 140)) });
    expect(typed.project.base.farEnd).toBe("chuck");
    const undone = reducer(typed, { type: "undoDrawing" });
    expect([undone.project.design!.width, undone.project.base.lengthNotSaid]).toEqual([150, true]);
  });

  it("lets a project that was refused already be changed", () => {
    const bad = { ...bar(), steps: [turn("t", { about: "y", angle: 180 })] };
    expect("project" in axisKept(bad, { ...bad, name: "n" })).toBe(true);
  });
});

describe("the line of a fit", () => {
  it("stands only while what is said of the far end, the length and the bits is the same", () => {
    const p = bar();
    const changed = [
      { ...p, base: { ...p.base, farEnd: "tailstock" as const } },
      { ...p, base: { ...p.base, lengthNotSaid: undefined } },
      { ...p, machine: { ...p.machine, axis: { farEnd: "chuck" as const } } },
      { ...p, machine: { ...p.machine, axis: { clearance: 3 } } },
      { ...p, machine: { ...p.machine, holderDiameter: 20 } },
      { ...p, tools: [{ diameter: 30 } as Project["tools"][number]] },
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
    expect(heldKey(p)).not.toBe(heldKey(ok(setFarEnd(p, true))));
    expect(heldKey(p)).not.toBe(heldKey(ok(setBarLength(p, 185))));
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
    p = ok(setBarLength(ok(setFarEnd(ok(setBarDiameter(p, 40)), true)), 170));
    const first = newAxisTurn(p.steps);
    p = { ...p, steps: [first] };
    p = ok(turnTo(p, first.id, 180));
    const machine = withAxisSize(p.machine, "clearance", 3);
    if ("refused" in machine) throw new Error(machine.refused);
    return { ...p, machine: machine.machine };
  };

  it("is read, written and read back with every field as it was", () => {
    const p = made();
    const back = read(p);
    expect(back.base).toEqual(p.base);
    expect(back.machine.axis).toEqual({ clearance: 3 });
    expect(back.steps[0].task).toEqual({ type: "turn", to: 180 });
  });

  const inTwoChucks = (): Project => {
    const p = made();
    const chuck = { ...p, machine: { ...p.machine, axis: { ...p.machine.axis, farEnd: "chuck" as const } } };
    return ok(setBarLength(ok(setFarEnd(chuck, true)), 150));
  };

  it("keeps a far end in the second chuck, and a length not said, through a save and a load", () => {
    const p = inTwoChucks();
    expect(read(p).base).toEqual(p.base);
    expect(read(p).base.farEnd).toBe("chuck");
    const unsaid = ok(setBarLength(p, undefined));
    expect(read(unsaid).base).toEqual(unsaid.base);
    expect(read(unsaid).base.lengthNotSaid).toBe(true);
  });

  it("refuses the steps of a file with a second chuck, opened where the browser's machine has none", () => {
    const step = newStep("pocket", [], [], DEFAULT_SETUP);
    const file = read({ ...inTwoChucks(), steps: [step] });
    expect(file.machine.axis?.farEnd).toBe("chuck");
    const mine = { ...DEFAULT_MACHINE, holderDiameter: 30, holderHeight: 20, spindleDiameter: 50, axis: { backY: -20 } };
    const opened = reducer({ ...initial, machine: mine }, { type: "openProject", project: file }).project;
    expect(opened.machine.axis).toEqual({ backY: -20 });
    expect(opened.base.farEnd).toBe("chuck");
    const answer = JSON.parse(wasm.stepCuts(JSON.stringify(opened), step.id)!);
    expect(answer.refused[0]).toContain("tailstock");
  });

  it("is drawn with the second chuck and the grey ends, as the core says them", () => {
    const said = held(inTwoChucks());
    const picture = heldPicture(said, 40, "Between the jaws")!;
    expect(picture.tailstock).toBeNull();
    // The usual way in the default jaws take the bar 13.4 past their tips, at both ends alike.
    expect(said.jawsGrip).toEqual({ chuck: 13.4, secondChuck: 13.4 });
    expect(picture.held!.width).toBeCloseTo((13.4 / 150) * 200);
    expect(picture.secondChuck!.held!.width).toBeCloseTo((13.4 / 150) * 200);
    expect(heldPicture(held(made()), 40, "Jaws to tailstock")!.secondChuck).toBeNull();
    expect(heldPicture(held(board()), 30, "Out of the jaws")).toBeNull();
  });

  it("is answered for", () => {
    const said = held(made());
    expect(said).toMatchObject({ held: "axis", bar: "round", diameter: 40, length: 170, farEnd: "tailstock", jawsGrip: { chuck: 13.4, secondChuck: null } });
    expect(said.noToolGoes).toMatchObject({ chuck: { reachesTo: 0 }, tailstock: { beginsAt: 170 } });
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
      // The longest bar counts what the jaws take in, once the length is said: 13.4 the usual way in, 10.1 and 4.9 reversed.
      ...([["tip", 13.4], ["inner", 10.1], ["outer", 4.9], ["outermost", 0]] as const).flatMap(([heldOn, grip]) =>
        [200 - grip, 200 - grip + 0.01].flatMap((width) => {
          const one = size(based(bar(), { lengthNotSaid: undefined, heldOn: heldOn === "tip" ? undefined : heldOn }), { width });
          const two = { ...based(one, { farEnd: "chuck" }), machine: { ...DEFAULT_MACHINE, axis: { farEnd: "chuck" as const } } };
          return [one, two, size(two, { width: width - grip })];
        }),
      ),
      // Said held in a second chuck on a machine that has none: only the first chuck's jaws are counted.
      size(based(bar(), { lengthNotSaid: undefined, farEnd: "chuck" }), { width: 186.6 }),
      size(based(bar(), { lengthNotSaid: undefined, farEnd: "tailstock" }), { width: 186.61 }),
      { ...size(based(bar(), { lengthNotSaid: undefined }), { width: 191 }), machine: { ...DEFAULT_MACHINE, axis: { jaws: "none" } } },
      // A jaw typed, its own steps counted.
      ...[180, 181].map((width) => ({ ...size(based(bar(), { lengthNotSaid: undefined }), { width }), machine: { ...DEFAULT_MACHINE, axis: { jaws: { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }], thick: 10 } } } })),
      { ...bar(), design: null },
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
