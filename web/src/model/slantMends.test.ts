// What is said and filled in where a list turns a bar to a slant: no depth from a part, the core's angle, the next quarter, a turn
// that does not wait, the bar's own size on a file's card.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, FacingOp, PlacedModel, Project, Ring, Step, StepSide } from "../core/types";
import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import { turnFieldsOf } from "../agent/turnTask";
import { cardStock } from "../components/fileStatus";
import { newAxisTurn } from "../state/axis";
import { axisTurnWords, barAngle, nextQuarter } from "../state/axisTurn";
import { axisFacts } from "../state/axisTurnPanel";
import { newProject, newStepOn } from "../state/model";
import { atSlant, stepWhereNew } from "../state/stepWhere";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { facingDepthToPart } from "./facingDepth";
import { FIRST_LIE } from "./lie";
import { sidesNow } from "./sidesNow";
import { coreAngle, hasSlantTurn, isSlantAngle, slantRotation } from "./slant";
import { stepWaiting } from "./undersideWaits";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "1.step", up: "+z", at: [10, 10], size: [40, 30, 15] };
/** In a bar 120 × 80 × 40 a part 15 high with its outline (11): a facing over it in the first lie goes 25 down. */
const design: Design = {
  sourceName: "", width: 120, height: 80, scale: 1, mirror: false,
  layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "1.step", model: 1 }],
  regions: [{ id: 11, layer: 1, outer: square(10, 10, 50, 40), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } }],
  models: [part],
};
const turnTo = (to: number, id = "t"): Step => ({ id, name: "Turn " + id, material: "hardwood", regionIds: [], task: { type: "turn", to } });
const facing: Step = { id: "f", name: "Facing 1", material: "hardwood", regionIds: [], task: { type: "facing", above: 0, depth: 0.5, margin: 0, pattern: "raster", toolId: null } };
const project = (steps: Step[]): Project => {
  const made = newProject("Bar");
  return { ...made, base: { ...made.base, thickness: 40, held: "axis" }, design, steps };
};
const app = (p: Project): Host & { now(): AppState } => {
  let state: AppState = { ...initial, ready: true, project: p };
  return { now: () => state, state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
};
const depthOf = (step: Step) => (step.task as FacingOp).depth;

describe("a new facing with the bar at a slant", () => {
  it("has the usual depth, not one worked out from the part as the bar first lay", async () => {
    // The first lie's answer, which a slant must not get.
    expect(facingDepthToPart(facing, design, 40)).toBe(25);
    expect(facingDepthToPart(facing, design, 40, slantRotation(30) as never)).toBeNull();

    const slanted = project([turnTo(30)]);
    const where = stepWhereNew([], slanted.steps, {}, slanted);
    expect(atSlant(where)).toBe(true);
    const made = newStepOn("facing", [], design, slanted.steps, slanted.setup, where.thickness, {}, undefined, where.lie);
    expect("step" in made && depthOf(made.step)).toBe(0.5);

    const host = app(slanted);
    await runCommand("step_add", { type: "facing" }, host);
    const added = () => host.now().project.steps[1];
    expect(depthOf(added())).toBe(0.5);
    await runCommand("step_update", { id: added().id, task: { margin: 60 } }, host);
    expect(depthOf(added())).toBe(0.5);
  });

  it("keeps that depth as shapes are clicked", () => {
    const state: AppState = { ...initial, ready: true, project: project([turnTo(30), facing]), activeStepId: "f", stage: "drawing" };
    const next = reducer(state, { type: "clickRegion", id: 11 });
    expect(next.project.steps[1].regionIds).toEqual([11]);
    expect(depthOf(next.project.steps[1])).toBe(0.5);
  });

  it("is not told from a slant at a quarter angle", () => {
    const quarter = project([turnTo(359.9996)]);
    expect(atSlant(stepWhereNew([], quarter.steps, {}, quarter))).toBe(false);
  });
});

describe("an angle of a turn", () => {
  it("is the core's: within one turn, to a thousandth", () => {
    expect([359.9996, -0.0004, 90.0004, 90.001, 360 / 7, -90, 90.00099999999998].map(coreAngle)).toEqual([0, 0, 90, 90.001, 51.429, 270, 90.001]);
    expect([359.9996, -0.0004, 90.0004].filter(isSlantAngle)).toEqual([]);
    expect([90.001, 360 / 7].every(isSlantAngle)).toBe(true);
  });

  it("is classed, written and shown as the core's", () => {
    expect(hasSlantTurn({ steps: [turnTo(359.9996), turnTo(90.0004)] })).toBe(false);
    expect(turnFieldsOf({ to: 359.9996 }, FIRST_LIE)).toEqual({ to: 0 });
    expect(turnFieldsOf({ to: -0.0004 }, FIRST_LIE)).toEqual({ to: 0 });
    expect(axisTurnWords(90.00099999999998)).toBe("On the axis, to 90.001°");
    expect(barAngle([turnTo(90.0004)])).toBe(90);
    const worked = sidesNow([], [turnTo(90.0004), facing]);
    expect(worked[1]).toMatchObject({ face: "back" });
    const drawn = { regions: [{ id: 0, outer: [], holes: [] }] } as never;
    expect(stepWaiting({ id: "f", regionIds: [0] }, drawn, sidesNow([], [turnTo(359.9996), facing]), [turnTo(359.9996), facing])).toBeNull();
  });

  it("keeps the core's side where the list says more digits than the core", () => {
    const said = (stepId: string): StepSide => ({ stepId, side: 2, sideName: "side 2", face: null, stretch: 1, lie: "the core's words", rotation: slantRotation(51.429), angle: 51.429 });
    const sides = [said("t"), said("f")];
    expect(sidesNow(sides, [turnTo(360 / 7), facing])).toBe(sides);
  });
});

describe("a new turn from a slant", () => {
  it("goes to the next quarter above, on the page and by an agent", async () => {
    expect([0, 30, 90, 270, 300].map(nextQuarter)).toEqual([90, 90, 180, 0, 0]);
    expect(newAxisTurn([turnTo(30)]).task).toEqual({ type: "turn", to: 90 });
    expect(newAxisTurn([turnTo(300)]).task).toEqual({ type: "turn", to: 0 });

    const host = app(project([turnTo(30)]));
    await runCommand("step_add", { type: "turn" }, host);
    expect(host.now().project.steps[1].task).toEqual({ type: "turn", to: 90 });
  });
});

describe("a turn that carries shape ids, at a slant", () => {
  it("is not said to wait: it cuts nothing", () => {
    const steps = [{ ...turnTo(30), regionIds: [0] }];
    const drawn = { regions: [{ id: 0, outer: [], holes: [] }] } as never;
    expect(stepWaiting(steps[0], drawn, sidesNow([], steps), steps)).toBeNull();
    expect(stepWaiting({ id: "t", regionIds: [0] }, drawn, sidesNow([], steps), steps)?.line).toBe("Drawn shapes cannot be cut here");
  });
});

describe("the stock a single step's file is said to be cut from", () => {
  const box = { width: 120, height: 89.28, thickness: 74.64, through: 0 };
  it("is the bar's own size at a slant, and as built else", () => {
    expect(cardStock(project([turnTo(30), facing]), "f", box)).toEqual({ width: 120, height: 80, thickness: 40, through: 0 });
    expect(cardStock(project([turnTo(90), facing]), "f", box)).toBe(box);
    expect(cardStock(project([facing, turnTo(30)]), "f", box)).toBe(box);
  });
});

describe("the panel of a turn to a slant", () => {
  it("says what it is turned to, and names no face as up", () => {
    expect(axisFacts(30, "rectangular", null, false, false)[1]).toEqual({ label: "Up", text: "between the face first up and the back face" });
    expect(axisFacts(90, "rectangular", null, false, false)[1]).toEqual({ label: "Up", text: "the back face" });
  });
});
