// A step that waits is marked in Export, with why it has no file; one that does not is as it was.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Step, StockTimeline, TimelineStep } from "../core/types";
import type { Waiting } from "../model/undersideWaits";
import { rowsOf } from "./Export";

const stepOf = (id: string): TimelineStep => ({ stepId: id, suppressed: false, byHand: false, file: 0, errors: [], problems: [], warnings: [], stats: { minutes: 3 }, path: new Float32Array(0) }) as unknown as TimelineStep;
const steps = [
  { id: "a", name: "Pocket 1", task: { type: "pocket" } },
  { id: "b", name: "Pocket 2", task: { type: "pocket" } },
] as unknown as Step[];
const result = { steps: [stepOf("a"), stepOf("b")], parts: [], files: [] } as unknown as StockTimeline;
const waiting: Waiting = { faces: ["bottom"], sides: [2], line: "Shapes are on side 2", detail: "Its shapes are on side 2. No file until you drag it back or pick shapes of side 1." };

describe("Export with a step that waits", () => {
  it("says it cannot be made and why, with the mark, and gives it no time", () => {
    const rows = rowsOf(result, steps, (step) => (step.id === "b" ? waiting : null));
    expect(rows[1]).toMatchObject({ kind: "cut", errors: ["its shapes are on side 2."], stats: null });
    expect(rows[1]).toMatchObject({ marks: [{ text: "!", title: waiting.detail }] });
    expect(rows[0]).toMatchObject({ errors: [], marks: [] });
    expect(rows[0]).not.toMatchObject({ stats: null });
  });

  it("is as it was where none waits", () => {
    expect(rowsOf(result, steps).map((r) => (r.kind === "cut" ? r.errors : null))).toEqual([[], []]);
  });
});
