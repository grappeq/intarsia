import { describe, expect, it } from "vitest";
import type { Project, Step, StockFile, StockTimeline } from "../core/types";
import { axisLineKept } from "./axisLineKept";

const step = (id: string, task: object, more: object = {}) => ({ id, name: id, task, ...more }) as unknown as Step;
const steps = [step("a", { type: "pocket" }), step("t", { type: "turn", to: 90 }), step("b", { type: "drill" })];
const project = (more: object = {}, base: object = {}) => ({ id: "p", name: "Bar", base: { held: "axis", ...base }, steps, ...more }) as unknown as Project;

const file = (stepIds: string[], name = "Bar-01-stock.cnc") => ({ stepIds, built: { fileName: name }, complete: true, errors: [] }) as unknown as StockFile;
const result = (files: StockFile[] = [file(["a", "t", "b"])]) =>
  ({
    files,
    steps: [
      { stepId: "a", file: 0, stats: {}, side: { side: 1 } },
      { stepId: "t", file: 0, stats: null, side: { side: 1 } },
      { stepId: "b", file: 0, stats: {}, side: { side: 2 } },
    ],
  }) as unknown as StockTimeline;

const LINE = "One file for both sides: Bar-01-stock.cnc";
const made = project();
const kept = (now: Project, r = result()) => axisLineKept({ project: made, result: r }, now);

describe("the one-file line under the list", () => {
  it("stands for the list as it was worked out", () => {
    expect(kept(made)).toEqual({ text: LINE, stale: false });
  });

  it("stays through an edit that changes neither the sides nor the name, told as of the last working out", () => {
    const edited = project({ steps: [step("a", { type: "pocket", depth: 4 }), steps[1], steps[2]] });
    expect(kept(edited)).toEqual({ text: LINE, stale: true });
    expect(kept(project({}, { farEnd: "tailstock" }))).toEqual({ text: LINE, stale: true });
  });

  it("keeps the line through a step's new name where the file is not called after one", () => {
    expect(kept(project({ steps: [step("a", { type: "pocket" }, { name: "Slot" }), steps[1], steps[2]] }))?.text).toBe(LINE);
  });

  it("drops a name that a step's new name changes", () => {
    const two = result([file(["a"], "Bar-01-a.cnc"), file(["b"], "Bar-03-b.cnc")]);
    expect(kept(made, two)?.text).toBe("2 files for both sides: Bar-01-a.cnc, Bar-03-b.cnc");
    expect(kept(project({ steps: [step("a", { type: "pocket" }, { name: "Slot" }), steps[1], steps[2]] }), two)).toBeNull();
  });

  it("goes where a name or a count may no longer be true", () => {
    expect(kept(project({ name: "Rod" }))).toBeNull();
    expect(kept(project({ id: "q" }))).toBeNull();
    expect(kept(project({}, { held: "bed" }))).toBeNull();
    expect(kept(project({ steps: [...steps, step("c", { type: "drill" })] }))).toBeNull();
    expect(kept(project({ steps: steps.slice(0, 2) }))).toBeNull();
    expect(kept(project({ steps: [steps[2], steps[1], steps[0]] }))).toBeNull();
    expect(kept(project({ steps: [steps[0], step("t", { type: "turn", to: 180 }), steps[2]] }))).toBeNull();
    expect(kept(project({ steps: [steps[0], steps[1], step("b", { type: "drill" }, { suppressed: true })] }))).toBeNull();
  });

  it("says nothing before the list was ever worked out, or where it could not be", () => {
    expect(axisLineKept(null, made)).toBeNull();
    expect(axisLineKept({ project: made, result: null }, made)).toBeNull();
  });
});
