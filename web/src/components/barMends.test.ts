// A bar on the 4th axis in the page: a size the bar cannot have is not kept, a file not given out is neither logged as run nor
// recorded as made, and the words of the bed are not said of the bar.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Built, Project, StepSide, TimelineStep } from "../core/types";
import { axisDrawingMark, axisOriginX, axisZero } from "../model/axisView";
import { sideSentence } from "../model/stockSides";
import { holdOn, largerStock, setBarShape, setBarLength, sized, type AxisResult } from "../state/axis";
import { stockSizeWords, stockThrough, turnOffer } from "../state/axisWords";
import { emptyDesign, newProject } from "../state/model";
import { runFiles, type RunSource } from "../state/runLog";
import { builtByOutput } from "../state/work";
import type { Output } from "../state/store";
import { dimensionMarks } from "./dimensions";
import { fileFacts } from "./fileStatus";
import { beforeAxisOf, splitBeforeAxis } from "./noteKinds";
import { commitNumber, NOT_TAKEN } from "./numberEntry";

const ok = (r: AxisResult): Project => {
  if ("refused" in r) throw new Error(r.refused);
  return r.project;
};
const board = (width = 120, height = 40, thickness = 40): Project => ({ ...newProject("Bar"), base: { thickness, material: "hardwood" }, design: { ...emptyDesign(), width, height } });
const bar = (): Project => ok(holdOn(board(), "axis"));
const round = (): Project => ok(setBarShape(bar(), "round"));

describe("a number taken when its field is left", () => {
  const show = (v: number | undefined) => (v === undefined ? "" : String(v));
  const take = (typed: string, leaving: boolean, refused: boolean, optional = false) => {
    const taken: (number | undefined)[] = [];
    const entry = commitNumber(typed, 40, { min: 0.1, optional }, show, (v) => (taken.push(v), refused ? NOT_TAKEN : undefined), leaving);
    return { ...entry, taken };
  };

  it("hands over the whole number, once, and no part of it", () => {
    expect(take("95", true, false)).toEqual({ text: "95", invalid: false, taken: [95] });
    expect(take("40", true, false).taken).toEqual([]);
    expect(take("abc", true, false)).toEqual({ text: "40", invalid: false, taken: [] });
  });

  it("marks a refused number on Enter and puts back what is kept when the field is left", () => {
    expect(take("95", false, true)).toMatchObject({ text: "95", invalid: true });
    expect(take("95", true, true)).toMatchObject({ text: "40", invalid: false });
  });

  it("takes an emptied field only where empty means something", () => {
    expect(take("", true, false, true).taken).toEqual([undefined]);
    expect(take("", true, false)).toEqual({ text: "40", invalid: false, taken: [] });
  });
});

describe("the sizes of a bar", () => {
  it("are refused whole with a line, and not made", () => {
    expect(ok(sized(bar(), { thickness: 95 })).base.thickness).toBe(95);
    expect(sized(bar(), { width: 250 })).toHaveProperty("refused");
    expect(ok(sized(bar(), { thickness: 92 })).base.thickness).toBe(92);
  });
});

describe("making the stock large enough", () => {
  it("is offered on the bed and for a rectangular bar that can hold the shapes", () => {
    expect(largerStock(board(), [0, 0, 150.5, 60])).toEqual({ size: { width: 151, height: 60 } });
    expect(largerStock(bar(), [0, 0, 100, 60])).toEqual({ size: { width: 120, height: 60 } });
  });

  it("says why for a round bar, whose page is as deep as its diameter", () => {
    expect(largerStock(round(), [0, 0, 100, 45])).toEqual({ why: "A round bar's page is as deep as its diameter." });
    // Longer is something a round bar can be.
    expect(largerStock(round(), [0, 0, 150, 30])).toEqual({ size: { width: 150, height: 40 } });
  });

  it("grows a bar past the width the module is said to take, and says why where it takes no longer one", () => {
    expect(largerStock(bar(), [0, 0, 100, 120])).toEqual({ size: { width: 120, height: 120 } });
    expect(largerStock(bar(), [0, 0, 250, 30])).toHaveProperty("why", expect.stringContaining("200 mm"));
  });
});

const HELD = "Not given out: a cut while the bar turns has not been tried on this machine.";
const preview = (built: Partial<Built>) => ({ built: { fileName: "Bar-01.cnc", stats: { perTool: [] }, ...built }, problems: [] }) as unknown as RunSource["parts"]["pocket"];
const step = { id: "d", name: "Drill 1", material: "hardwood", regionIds: [], task: { type: "drill", toolId: null, depth: null } } as unknown as Project["steps"][number];

describe("a file that is not given out", () => {
  const made = (built: Partial<Built>) => ({ stepId: "d", project: { ...bar(), steps: [step] }, parts: { pocket: preview(built) }, errors: [] }) as unknown as Output;

  it("is not one a run can be logged of, in the core's line", () => {
    const [file] = runFiles(step, made({ notGivenOut: HELD }), []);
    expect([file.refused, file.rows]).toEqual([HELD, []]);
    expect(runFiles(step, made({}), [])[0].refused).toBeNull();
  });

  it("records nothing of what its step cuts", () => {
    expect(builtByOutput(made({ notGivenOut: HELD }))).toEqual([]);
    expect(builtByOutput(made({}))).toEqual(["d"]);
  });
});

describe("the words for a bar", () => {
  const side = (n: number, angle: number): StepSide => ({ stepId: `s${n}`, side: n, stretch: n - 1, lie: "stood on an edge", rotation: [], angle }) as unknown as StepSide;
  const steps = [side(1, 0), side(2, 90), side(3, 180)].map((s) => ({ stepId: s.stepId, side: s }) as unknown as TimelineStep);

  it("say a side as the list's headings do", () => {
    expect(steps.map((s) => sideSentence(steps, s, "rectangular"))).toEqual(["Side 1, as it first lay.", "Side 2, back face up.", "Side 3, face first underneath up."]);
    expect(sideSentence(steps, steps[1], "round")).toBe("Side 2, at 90°.");
  });

  it("say a round bar across, never thick", () => {
    expect(stockSizeWords(round(), 40)).toBe("120 mm long, 40 mm across");
    expect(stockSizeWords(bar(), 40)).toBe("120 × 40 mm, 40 mm thick");
    expect(stockThrough(round(), 40)).toBe("the bar is 40 mm across");
    expect(stockThrough(board(), 40)).toBe("the stock is 40 mm thick");
    const stock = { width: 120, height: 40, thickness: 40, through: 0 } as Built["stock"];
    const stats = { toolChanges: 0, toolChangeMinutes: 0, minutes: 1, perTool: [] } as unknown as Built["stats"];
    expect(fileFacts(stock, stats, true)).toMatch(/^120 mm long, 40 mm across · /);
    expect(fileFacts(stock, stats)).toMatch(/^120 × 40 × 40 mm · /);
  });

  it("do not call a turn on the axis one by hand", () => {
    expect(turnOffer(board()).group).toBe("By hand");
    expect(turnOffer(bar()).group).toBe("By the machine, in the file");
    expect(turnOffer(bar()).about).not.toContain("by hand");
  });

  it("say A0 of a round bar without a face", () => {
    const text = "Have A0 set with the bar as it first lay, the face first up level.";
    expect(splitBeforeAxis([text], [], true).lines.map((l) => l.kind.title)).toEqual(["A0 set"]);
    expect(splitBeforeAxis([text]).lines[0].kind.title).toContain("A rectangular bar");
    expect(beforeAxisOf(true)).toHaveLength(beforeAxisOf(false).length);
  });

  it("say a round bar's size once on the drawing", () => {
    const built = { stock: { width: 120, height: 40, thickness: 40 }, part: "pocket" } as unknown as Built;
    expect(dimensionMarks(built, true).marks.map((m) => m.text)).toEqual(["X 120", "40 across"]);
    expect(dimensionMarks(built).marks.map((m) => m.text)).toEqual(["X 120", "Y 40", "40 thick"]);
  });
});

describe("the origin of a bar on the axis", () => {
  const held = (): Project => ok(setBarLength(bar(), 100));

  it("is on the axis, by the headstock", () => {
    // The jaws' tips are at the stock's x 0, and X0 39.4 before them by default.
    expect(axisOriginX(held())).toBe(-39.4);
    expect(axisZero(held(), 40, 40)).toEqual([-39.4, 20, -20]);
    expect(axisDrawingMark(held(), 40)).toEqual([-39.4, 20]);
  });

  it("is not shown where the bar's length is not said, and is never a corner", () => {
    expect(axisZero(bar(), 40, 40)).toBeNull();
    expect(axisDrawingMark(bar(), 40)).toBeNull();
  });

  it("is left to the stock on the bed", () => {
    expect(axisZero(board(), 40, 40)).toBeUndefined();
    expect(axisDrawingMark(board(), 40)).toBeUndefined();
  });
});
