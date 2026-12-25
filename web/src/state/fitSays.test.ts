// What the Fit card says beside the list's glue-up, on made-up lists: when it says anything, and in what words.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Project, StockTimeline } from "../core/types";
import { fitInList, fitVerdict } from "./fitSays";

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
});
