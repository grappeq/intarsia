// A new Facing after a turn over takes its depth from the part as it then lies, on the page and for an agent: the material over
// the part, and its usual 0.5 mm where none lies over it, as a new facing has over a part that reaches the stock's top in the first lie. Needs the
// page's copy of the core (`npm run wasm`) for the sides of the list.

import { describe, expect, it, vi } from "vitest";

const held = vi.hoisted(() => ({ wasm: null as null | Record<string, (...args: string[]) => string> }));
vi.mock("../core/client", () => ({
  core: {
    call: async (name: string, project: unknown, ...rest: string[]) => {
      const fn = held.wasm![name];
      if (!fn) throw new Error(`not in the test: ${name}`);
      const answer = fn(JSON.stringify(project), ...rest);
      return answer === undefined || answer === null ? null : typeof answer === "string" ? JSON.parse(answer) : answer;
    },
  },
}));

import type { FacingOp, PlacedModel, Project, Step, StepSide, TurnStep } from "../core/types";
import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import { newStepOn } from "../state/model";
import { stepWhereNew } from "../state/stepWhere";
import { initial, reducer, type Action, type AppState } from "../state/store";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("a new facing after a turn over", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  held.wasm = wasm as unknown as Record<string, (...args: string[]) => string>;
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const endMill = read.tools.find((t) => t.kind === "flat_end")!;

// A block 40 by 30 and 6 high in a stock 110 by 70 and 10 thick.
  const setUp = (lift: number, about: "x" | "y"): { project: Project } => {
    const model: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "block", up: "+z", at: [20, 20], size: [40, 30, 6], ...(lift ? { lift } : {}) };
    const turn: Step = { id: "t", name: "Turn 1", material: "hardwood", regionIds: [], task: { type: "turn", about, angle: 180 } as TurnStep };
    const project: Project = {
      ...read,
      base: { ...read.base, thickness: 10 },
      tools: [endMill],
      steps: [turn],
      design: { ...read.design!, width: 110, height: 70, scale: 1, mirror: false, regions: [], layers: [{ id: 0, name: "Layer 1" }, { id: 1, name: "block", locked: true, model: 1 }], models: [model] },
    };
    return { project };
  };

  const onThePage = (project: Project): Project => {
    const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(project)));
    const goesTo = stepWhereNew(sides, project.steps, { index: project.steps.length }, project);
    const made = newStepOn("facing", [], project.design!, project.steps, project.setup, goesTo.thickness, {}, undefined, goesTo.lie);
    if (!("step" in made)) throw new Error(made.refused);
    const step = { ...made.step, task: { ...made.step.task, toolId: endMill.id } as FacingOp };
    return { ...project, steps: [...project.steps, step] };
  };

  const byAgent = async (project: Project): Promise<Project> => {
    let state: AppState = { ...initial, ready: true, project, tools: [endMill] };
    const host: Host = { state: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
    await runCommand("step_add", { type: "facing" }, host);
    return state.project;
  };

  const depthOf = (project: Project) => (project.steps[project.steps.length - 1].task as FacingOp).depth;

  // lift 0: the part's bottom on the stock's bottom (4 over it first, 0 after the turn). lift 4: its top at the stock's top.
  for (const about of ["x", "y"] as const)
    for (const [lift, overAfter] of [[0, 0], [4, 4]] as const)
      for (const [how, add] of [["on the page", async (p: Project) => onThePage(p)], ["by an agent", byAgent]] as const) {
        it(`lift ${lift}, turned about ${about}, added ${how}: ${overAfter > 0 ? "goes down to the part" : "has the usual depth, not what lay over the part before the turn"}`, async () => {
          const { project } = setUp(lift, about);
          const made = await add(project);
          // Over the part: nothing lies over it to take (overAfter 0), so a facing has the usual depth; else down to its top.
          expect(depthOf(made)).toBe(overAfter > 0 ? overAfter : 0.5);
        });
      }

});
