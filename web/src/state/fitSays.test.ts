// What the Fit card says beside the list's glue-up, on made-up lists: when it says anything, and in what words.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Project, StockTimeline } from "../core/types";
import { fitAloneOnly, fitInList, fitRow, fitVerdict } from "./fitSays";

const project = { steps: [{ id: "a", task: { type: "vcarve" } }, { id: "g", task: { type: "glue", inlayId: "a" } }, { id: "h", task: { type: "glue", inlayId: "b" } }] } as unknown as Project;
const listOf = (seat: unknown, more: object = {}) => ({ project, result: { steps: [{ stepId: "h", seat: { proud: 9 } }, { stepId: "g", seat, ...more }] } as unknown as StockTimeline });
const seat = (proud: number) => ({ height: 0, above: 7, proud });

describe("what the list's glue-up says beside the fit", () => {
  it("is how much higher or lower than designed the plug of this inlay rests", () => {
    expect(fitInList(listOf(seat(1.2004)), project, "a")).toEqual({
      proud: 1.2004,
      line: "Stock, step by step: glued into the stock as the steps before leave it, the plug rests 1.2 mm higher than designed.",
    });
    expect(fitInList(listOf(seat(-0.4)), project, "a")?.line).toContain("0.4 mm lower than designed.");
    expect(fitInList(listOf(seat(0.02)), project, "a")?.line).toContain("0.02 mm higher");
  });

  it("is nothing where the plug rests as designed", () => {
    expect(fitInList(listOf(seat(0.019)), project, "a")).toBeNull();
    expect(fitInList(listOf(seat(-0.019)), project, "a")).toBeNull();
  });

  it("is nothing where the list is not known, or has no glue-up of the inlay that went", () => {
    expect(fitInList(null, project, "a")).toBeNull();
    expect(fitInList({ project, result: null }, project, "a")).toBeNull();
    expect(fitInList(listOf(seat(1)), { ...project }, "a")).toBeNull();
    expect(fitInList(listOf(null), project, "a")).toBeNull();
    expect(fitInList(listOf(seat(1), { suppressed: true }), project, "a")).toBeNull();
    expect(fitInList(listOf(seat(1)), project, "c")).toBeNull();
  });
});

describe("the card's verdict", () => {
  const list = { proud: 1, line: "" };

  it("is as it was where the list says nothing", () => {
    expect(fitVerdict("The plug seats as designed.", true, null)).toEqual({ text: "The plug seats as designed.", className: "ok" });
    expect(fitVerdict("The plug does not seat.", false, null).className).toBe("warn");
  });

  it("is said of the parts cut alone beside the list's line, and is no clean pass", () => {
    expect(fitVerdict("The plug seats as designed.", true, list)).toEqual({ text: "Cut alone: the plug seats as designed.", className: "" });
    expect(fitVerdict("The plug does not seat.", false, list).className).toBe("warn");
  });

  it("is said of the parts cut alone, still a pass, where the list is not known and may differ", () => {
    expect(fitVerdict("The plug seats as designed.", true, null, true)).toEqual({ text: "Cut alone: the plug seats as designed.", className: "ok" });
  });

  it("has its rows said of the parts cut alone beside the list's line only", () => {
    expect(fitRow("at the designed depth", list)).toBe("cut alone, at the designed depth");
    expect(fitRow("at the designed depth", null)).toBe("at the designed depth");
  });
});

describe("whether the fit may not be all of it", () => {
  const two = { steps: [{ id: "b", task: { type: "vcarve" } }, ...project.steps] } as unknown as Project;

  it("is so where the list is not of this project and a step stands before the glue-up", () => {
    expect(fitAloneOnly(null, two, "a")).toBe(true);
    // Out of date: worked out for another project.
    expect(fitAloneOnly(listOf(seat(1)), two, "a")).toBe(true);
    expect(fitAloneOnly({ project: two, result: null }, two, "a")).toBe(true);
  });

  it("is not so for a first inlay, whose own steps alone stand before its glue-up, or where the list is known", () => {
    expect(fitAloneOnly(null, project, "a")).toBe(false);
    expect(fitAloneOnly({ project: two, result: { steps: [] } as unknown as StockTimeline }, two, "a")).toBe(false);
  });

  it("counts no suppressed step, and with no glue-up the steps before the inlay", () => {
    const off = { steps: [{ id: "b", suppressed: true, task: { type: "vcarve" } }, ...project.steps] } as unknown as Project;
    expect(fitAloneOnly(null, off, "a")).toBe(false);
    const bare = { steps: [{ id: "b", task: { type: "vcarve" } }, { id: "a", task: { type: "vcarve" } }] } as unknown as Project;
    expect(fitAloneOnly(null, bare, "a")).toBe(true);
    expect(fitAloneOnly(null, bare, "b")).toBe(false);
  });
});
