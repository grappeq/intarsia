// The lines shown by the fields of a value that is missing on the axis, held against the core where the page's copy of it is built
// (`npm run wasm`), and the marks of the module's sizes.

import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { newProject } from "../state/model";
import { lineProbe, type MissingValue } from "./axisProbe";
import { defaultMark, housingMark, MAKER_MARK, MEASURED_MARK, overSaid, sizeSaid } from "./axisSettingsRows";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

const onAxis = (): Project => {
  const project = newProject();
  return { ...project, base: { ...project.base, held: "axis" } };
};

/** A bar whose length between the jaws is still to be said. */
const unsaid = (): Project => {
  const project = onAxis();
  return { ...project, base: { ...project.base, lengthNotSaid: true } };
};

describe("what the core is asked for the line of a missing value", () => {
  it("is nothing on the bed, or where the value is there", () => {
    expect(lineProbe(newProject(), "length")).toBeNull();
    const project = onAxis();
    expect(lineProbe(project, "length")).toBeNull();
    expect(lineProbe(unsaid(), "length")).not.toBeNull();
    // The jaws have a default: nothing of a sweep is missing.
    for (const missing of ["sweep", "farSweep"] as const) expect(lineProbe(project, missing)).toBeNull();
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
    const project = unsaid();
    const bare = { ...project, machine: { ...project.machine, holderDiameter: undefined, holderHeight: undefined, spindleDiameter: undefined, axis: undefined } };
    expect(line(bare, "length")).toContain("between the jaws is not said");
  });
});

describe("the module's sizes", () => {
  it("marks a default with where it comes from, and not what was typed or is only a choice", () => {
    expect(sizeSaid(undefined, "jawsFace")).toEqual({ value: 39.4, typed: false, standard: 39.4 });
    for (const size of ["jawsFace", "tailstockDiameter", "backY"] as const) expect(defaultMark(undefined, size)).toBe(MEASURED_MARK);
    for (const size of ["longestBar", "widestBar", "turnRate"] as const) expect(defaultMark(undefined, size)).toBe(MAKER_MARK);
    for (const size of ["clearance", "aSign", "chuckDiameter"] as const) expect(defaultMark(undefined, size)).toBeNull();
    expect(defaultMark({ jawsFace: 44 }, "jawsFace")).toBeNull();
  });

  it("shows the collet and the housing with their defaults until they are typed", () => {
    const bare = { ...newProject().machine, holderDiameter: undefined, holderHeight: undefined, spindleDiameter: undefined };
    expect(overSaid(bare, "holderDiameter")).toEqual({ value: 16, typed: false, standard: 16, mark: MEASURED_MARK });
    expect(overSaid(bare, "holderHeight")).toEqual({ value: 20, typed: false, standard: 20, mark: MEASURED_MARK });
    expect(overSaid({ ...bare, holderDiameter: 17 }, "holderDiameter")).toEqual({ value: 17, typed: true, standard: 16, mark: null });
    expect([overSaid(bare, "spindleLeft").value, overSaid(bare, "spindleRight").value]).toEqual([35, 45]);
    const wide = { ...bare, holderHeight: 30, spindleDiameter: 60 };
    expect(overSaid(wide, "spindleRight")).toMatchObject({ value: 30, typed: false, mark: "half the housing width" });
    expect(housingMark(bare)).toBe(MEASURED_MARK);
    expect(housingMark({ ...bare, spindleLeft: 30 })).toBe(MEASURED_MARK);
    expect(housingMark({ ...bare, spindleLeft: 30, spindleRight: 40 })).toBeNull();
  });
});
