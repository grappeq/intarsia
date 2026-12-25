// The lines shown by the fields of a value that is missing on the axis, held against the core where the page's copy of it is built
// (`npm run wasm`), and the marks of the module's sizes.

import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { newProject } from "../state/model";
import { lineProbe, type MissingValue } from "./axisProbe";
import { notMeasured, SIZE_ROWS, sizeSaid } from "./axisSettingsRows";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

const onAxis = (): Project => {
  const project = newProject();
  return { ...project, base: { ...project.base, held: "axis" } };
};

describe("what the core is asked for the line of a missing value", () => {
  it("is nothing on the bed, or where the value is there", () => {
    expect(lineProbe(newProject(), "inChuck")).toBeNull();
    const project = onAxis();
    expect(lineProbe({ ...project, base: { ...project.base, inChuck: 0 } }, "inChuck")).toBeNull();
    // The collet, the back and the jaws have defaults.
    for (const missing of ["holder", "backY", "sweep", "farSweep"] as const) expect(lineProbe(project, missing)).toBeNull();
    expect(lineProbe({ ...project, machine: { ...project.machine, axis: { axisBelowTop: 90 } } }, "axisBelowTop")).toBeNull();
  });
});

describe.skipIf(!existsSync(wasmFile))("the lines against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const line = (project: Project, missing: MissingValue): string => {
    const probe = lineProbe(project, missing)!;
    return JSON.parse(wasm.stepCuts(JSON.stringify(probe.project), probe.stepId)!).refused[0];
  };

  it("says the line of the value asked about where the back and the collet are left out too", () => {
    const project = onAxis();
    const bare = { ...project, machine: { ...project.machine, holderDiameter: undefined, holderHeight: undefined, spindleDiameter: undefined, axis: undefined } };
    const typed = { ...bare, machine: { ...bare.machine, axis: { axisBelowTop: 90 } } };
    expect(line(typed, "inChuck")).toContain("how far the bar sticks out");
  });

  it("says of each missing value its own line, with both missing", () => {
    const project = onAxis();
    const machine = { ...project.machine };
    delete machine.holderDiameter;
    const bare = { ...project, machine };
    expect(line(bare, "axisBelowTop")).toContain("with Z fully up, is not known");
    expect(line(bare, "inChuck")).toContain("how far the bar sticks out");
  });
});

describe("the module's sizes", () => {
  it("marks a default as not measured, and not what was typed or what is empty", () => {
    expect(sizeSaid(undefined, "jawsFace")).toEqual({ value: 39.4, typed: false, standard: 39.4 });
    expect(notMeasured(undefined, "jawsFace")).toBe(true);
    expect(notMeasured({ jawsFace: 44 }, "jawsFace")).toBe(false);
    expect(notMeasured(undefined, "aSign")).toBe(true);
    expect(sizeSaid(undefined, "axisBelowTop").value).toBeUndefined();
    expect(notMeasured(undefined, "axisBelowTop")).toBe(false);
  });

  it("says where the axis is measured from: the collet", () => {
    expect(SIZE_ROWS.find((r) => r.size === "axisBelowTop")).toMatchObject({
      label: "Axis below the collet, Z fully up",
      spot: "From the flat bottom of the collet, where the tool comes out.",
    });
  });
});
