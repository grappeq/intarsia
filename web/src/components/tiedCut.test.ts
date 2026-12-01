// A step tied to the model that cuts into a part is a check among the step's warnings (crates/inlay-core/src/timeline.rs); a drawn
// step's cut is carried in `against` and says nothing. These follow the sentence through the channels the page has for checks: the
// mark on the step in "Stock, step by step", its line in Export, and the count in a file's status.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Step, StockTimeline, TimelineStep } from "../core/types";
import { rowsOf } from "./Export";
import { cleanStatus, fileChecks } from "./fileStatus";
import { CHECKS, OTHER_CHECK, byKind, checkCount, kindOf } from "./noteKinds";
import { summary, troubled } from "./Timeline";

const SAID = 'Cuts into the part "Block": up to 0.2 mm deep, the deepest at X 35.1 Y 13.2 mm, over about 12.29 mm².';

const stepOf = (change: Partial<TimelineStep> = {}): TimelineStep =>
  ({ stepId: "a", suppressed: false, byHand: false, file: 0, errors: [], problems: [], warnings: [], stats: null, path: new Float32Array(0), ...change }) as unknown as TimelineStep;

const tied = stepOf({ stepId: "a", tied: true, warnings: [SAID], against: [{ model: 1, held: { left: null, leftSloped: null, cutInto: null }, cutInto: { most: 0.2, at: [35.1, 13.2], area: 12.29, cells: 30 } }] });
const drawn = stepOf({ stepId: "b", tied: false, against: [{ model: 1, held: { left: null, leftSloped: null, cutInto: null }, cutInto: { most: 1, at: [5, 5], area: 40, cells: 90 } }] });
const steps = [
  { id: "a", name: "Block pocket", task: { type: "flat" } },
  { id: "b", name: "Engrave", task: { type: "flat" } },
] as unknown as Step[];

describe("a tied step's cut into a part", () => {
  it("is a check of its own kind, counted once", () => {
    expect(kindOf(SAID, CHECKS, OTHER_CHECK).title).toBe("Cut into the part");
    expect(checkCount([SAID])).toBe(1);
    expect(byKind([SAID, SAID.replace("0.2", "0.3")], CHECKS, OTHER_CHECK, true)).toHaveLength(1);
  });

  it("marks the step in the list with a ! and says so", () => {
    expect(troubled(tied)).toBe(true);
    expect(summary(tied)).toBe("a warning");
  });

  it("is a check on the step's line in Export, with the point of the list to show", () => {
    const result = { steps: [tied, drawn], parts: [], files: [] } as unknown as StockTimeline;
    const rows = rowsOf(result, steps);
    expect(rows.map((r) => r.warnings)).toEqual([[SAID], []]);
    expect(rows[0]).toMatchObject({ kind: "cut", at: 1 });
  });

  it("counts in the file's status: one thing to check, and not a file without problems", () => {
    const status = cleanStatus(checkCount(fileChecks([SAID], [])));
    expect(status.className).toBe("status-line to-check");
    expect(status.text).toBe("▲ 1 thing to check. The simulation found no problems.");
    expect(cleanStatus(checkCount(fileChecks([SAID, "It rests 0.4 mm higher than designed: something on the stock holds it up."], []))).text).toContain("2 things to check");
  });
});

describe("a drawn step's cut into a part", () => {
  it("shows no check, no mark and no line, though the core carries the cut", () => {
    expect(drawn.against?.[0].cutInto?.most).toBe(1);
    expect(troubled(drawn)).toBe(false);
    expect(summary(drawn)).toBe("");
    const result = { steps: [tied, drawn], parts: [], files: [] } as unknown as StockTimeline;
    expect(rowsOf(result, steps)[1].warnings).toEqual([]);
    expect(checkCount(drawn.warnings)).toBe(0);
    expect(cleanStatus(checkCount(fileChecks(drawn.warnings, []))).text).toBe("Simulated without problems.");
  });
});
