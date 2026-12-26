import { describe, expect, it } from "vitest";
import type { Design, Step, Tool } from "../core/types";
import { RIDGE_DEFAULT } from "../components/ridge";
import { ESTIMATE, fileFacts, timeIsEstimate } from "../components/fileStatus";
import coreValues from "../core/core-values.json";
import { DEFAULT_SETUP, duplicateStep, missingFor, newStep, stepSummary, stepToolIds, withSuppressed, isSuppressed } from "../state/model";
import { ballOf, ridgeKept, ridgeLine, ridgeMost, stepoverLeast, stepoverTyping } from "./finish";
import { partShapesTaken } from "./partShapeKinds";
import { notMarked } from "../state/reachBands";
import { chooseShape, FINISH_PARTS_ONLY, isTied, withShapesChosen } from "./tie";
import { stepCutsShape } from "./tiedLook";

const ball = { id: "b", name: "Ø3 Ball", kind: "ball_end", diameter: 3, shankDiameter: 6, cutting: [] } as Tool;
const region = (id: number, feature?: object) => ({ id, layer: 0, outer: [], holes: [], ...(feature ? { feature: { model: 1, ...feature } } : {}) });
const design = {
  regions: [region(1, { kind: "outline", floor: 0 }), region(2, { kind: "surface", floor: 0 }), region(3)],
  models: [{ id: 1 }],
  layers: [],
} as unknown as Design;

const made = (ids: number[]): Step => newStep("finish", ids, [], DEFAULT_SETUP);

describe("a new step that finishes to the model", () => {
  it("is the step the page writes: along X, the default ridge, slopes only, tied and down to the part", () => {
    const step = made([1]);
    expect(step.name).toBe("Finish 1");
    expect(step.task).toEqual({ type: "finish", along: "x", ridge: RIDGE_DEFAULT, everything: false, toolId: null, fromModel: { toModel: {} } });
    expect(isTied(step)).toBe(true);
    expect(newStep("finish", [], [step], DEFAULT_SETUP).name).toBe("Finish 2");
  });

  it("waits for a ball end mill and for shapes, and then nothing is missing", () => {
    expect(missingFor(made([]), design)).toContain("Click shapes");
    expect(missingFor(made([1]), design)).toBe("Choose a ball end mill first.");
    const step = made([1]);
    if (step.task.type === "finish") step.task.toolId = "b";
    expect(missingFor(step, design)).toBeNull();
    expect(stepToolIds(step)).toEqual(["b"]);
  });

  it("is said in a line, duplicated with its shapes and suppressed as other steps are", () => {
    const step = made([1, 2]);
    expect(stepSummary(step, design)).toBe("Finish to the model, ridges 0.01 mm, along X, 2 shapes");
    if (step.task.type === "finish") Object.assign(step.task, { along: "y", everything: true, ridge: 0.025 });
    expect(stepSummary(step, design)).toBe("Finish to the model, ridges 0.025 mm, along Y, flats and walls too, 2 shapes");
    const copy = duplicateStep(step, [step])!;
    expect(copy.name).toBe("Finish 1 copy");
    expect(copy.regionIds).toEqual([1, 2]);
    expect(copy.task).toEqual(step.task);
    expect(isSuppressed(withSuppressed([step], step.id, true)[0], [step])).toBe(true);
  });

  it("takes a part's outline and slopes, after a turn too, and no drawn shape", () => {
    expect(coreValues.fromModel.cuts.finish).toEqual(["outline", "surface"]);
    expect(stepCutsShape("finish", { kind: "surface" })).toBe(true);
    expect(stepCutsShape("finish", { kind: "area" })).toBe(false);
    expect(partShapesTaken("finish", true)).toEqual({ ok: true });
    const chosen = chooseShape(made([]), design, 2);
    expect("step" in chosen && chosen.step.task.type === "finish" && chosen.step.task.fromModel).toEqual({ toModel: {} });
    expect(chooseShape(made([]), design, 3)).toEqual({ refused: FINISH_PARTS_ONLY });
    expect(chooseShape(made([1]), design, 3)).toEqual({ refused: FINISH_PARTS_ONLY });
    expect(withShapesChosen(made([3]), design)).toEqual({ refused: FINISH_PARTS_ONLY });
  });
});

describe("the reach bands of a bar", () => {
  it("do not mark a finishing step", () => {
    expect(notMarked(made([1]).task, 0)).toBe("Finishing is not marked.");
  });
});

describe("the limits of the ridge and the stepover", () => {
  it("are a ball's alone", () => {
    expect(ballOf(ball)).toBe(ball);
    expect(ballOf({ ...ball, kind: "flat_end" })).toBeUndefined();
    expect(ballOf(undefined)).toBeUndefined();
    expect(ridgeMost(ball)).toBe(1.5);
    // Ø3: the passes that leave 0.001 mm are 0.10952 apart.
    expect(stepoverLeast(ball)).toBe(0.11);
  });

  it("keep a worked-out ridge only where it is one", () => {
    expect(ridgeKept(0.0210000000000001)).toBe(0.021);
    for (const none of [null, undefined, 0, -1, NaN, Infinity]) expect(ridgeKept(none), String(none)).toBeNull();
  });

  it("say what to choose while there is no ball, and no number", () => {
    expect(ridgeLine(0.01, undefined, false)).toBe("Choose a ball end mill to see the stepover.");
    expect(ridgeLine(0.01, 0.3458, true)).toBe("Ridges 0.01 mm high between passes 0.346 mm apart. Drawn higher than they are.");
  });
});

describe("the time of a file that finishes", () => {
  const stats = { minutes: 9, toolChangeMinutes: 0, toolChanges: 1, perTool: [] } as never;
  const stock = { width: 10, height: 10, thickness: 5, through: 0 } as never;

  it("is said to be an estimate, and no other step's is", () => {
    expect(timeIsEstimate(["pocket", "finish"])).toBe(true);
    expect(timeIsEstimate(["pocket", "contour"])).toBe(false);
    expect(fileFacts(stock, stats, false, true)).toContain(`about 9 min${ESTIMATE}, plus loading the tool`);
    expect(fileFacts(stock, stats)).toContain("about 9 min, plus loading the tool");
  });
});

describe("a typed stepover, answered by the core a moment later", () => {
  const ball = { id: "b", name: "Ball", kind: "ball_end", diameter: 3, shankDiameter: 6, cutting: [] } as Tool;
  const task = { type: "finish", along: "x", ridge: 0.01, everything: false, toolId: "b", fromModel: { toModel: {} } } as const;
  /** Types stepovers on a step whose answers are given by hand, in any order. */
  const typing = () => {
    const answers: ((height: number) => void)[] = [];
    const type = stepoverTyping(() => new Promise<number>((answer) => answers.push(answer)));
    const step = { task: { ...task } as Parameters<Parameters<Parameters<typeof type>[3]>[0]>[0] };
    const typed = (stepover: number) => type(ball, step.task, stepover, (change) => (step.task = change(step.task)));
    return { answers, step, typed };
  };

  it("is written as the ridge the step had when it was typed", async () => {
    const { answers, step, typed } = typing();
    const done = typed(1);
    answers[0](0.086);
    await done;
    expect(step.task.ridge).toBe(0.086);
  });

  it("is dropped where the ball or the ridge was changed before the answer came", async () => {
    for (const change of [{ toolId: "w" }, { ridge: 0.2 }]) {
      const { answers, step, typed } = typing();
      const done = typed(1);
      step.task = { ...step.task, ...change };
      answers[0](0.086);
      await done;
      expect(step.task).toEqual({ ...task, ...change });
    }
  });

  it("gives way to a stepover typed after it, whichever answer comes first", async () => {
    for (const order of [[0, 1], [1, 0]]) {
      const { answers, step, typed } = typing();
      const done = [typed(1), typed(2)];
      for (const i of order) answers[i](i === 0 ? 0.086 : 0.382);
      await Promise.all(done);
      expect(step.task.ridge, order.join()).toBe(0.382);
    }
  });
});
