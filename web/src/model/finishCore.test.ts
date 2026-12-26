// A step that finishes to the model against the core, where the page's copy of it is built (`npm run wasm`): the project file
// takes and gives back the step the page writes, and the ridge and the stepover are each other's inverse.

import { describe, expect, it } from "vitest";
import type { Project, Tool } from "../core/types";
import { DEFAULT_SETUP, newProject, newStep } from "../state/model";
import { ridgeKept } from "./finish";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("a finishing step in the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  it("is saved and opened again as it was set", () => {
    const step = newStep("finish", [], [], DEFAULT_SETUP);
    if (step.task.type === "finish") Object.assign(step.task, { along: "y", everything: true, ridge: 0.02 });
    const project: Project = { ...newProject(), steps: [step] };
    const read = JSON.parse(wasm.projectFromFile(wasm.projectToFile(JSON.stringify(project)))) as Project;
    expect(read.steps[0].task).toEqual(step.task);
    expect(read.steps[0].name).toBe("Finish 1");
  });

  it("gives back a typed stepover from the ridge it makes", () => {
    const ball = JSON.stringify({ id: "b", name: "Ball", kind: "ball_end", diameter: 3, shankDiameter: 6, cutting: [] } satisfies Tool);
    for (const typed of [0.11, 0.35, 1, 2.5, 3]) {
      const ridge = ridgeKept(wasm.scallopHeight(ball, typed))!;
      expect(wasm.stepoverForScallop(ball, ridge)!).toBeCloseTo(typed, 9);
    }
  });
});
