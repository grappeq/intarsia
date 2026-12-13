import { describe, expect, it } from "vitest";
import type { Tool } from "../core/types";
import { neckMax, threadTeethAfterKind, threadTeethShown, tipFlatMax, withChange } from "./toolSheetTexts";
import { threadEnd } from "./toolProfile";

const tool = (rest: Partial<Tool> = {}) => ({ id: "t", name: "T", kind: "thread_mill", diameter: 3, shankDiameter: 3.175, ...rest }) as Tool;
const fmt = (v: number) => String(v);

describe("the thread mill's three measures on the sheet", () => {
  it("show rows as 1 and the others as a dash where not given", () => {
    expect(threadTeethShown(tool(), fmt)).toEqual({ rows: "1", flat: "–", neck: "–" });
    expect(threadTeethShown(tool({ teethRows: 3, tipFlat: 0.05, neckDiameter: 2 }), fmt)).toEqual({ rows: "3", flat: "0.05 mm", neck: "Ø2 mm" });
  });

  it("limit the flat to an eighth of the tool's own pitch", () => {
    expect(tipFlatMax({ pitch: 0.8 })).toBe(0.1);
    expect(tipFlatMax({})).toBeUndefined();
  });

  it("go with the thread mill kind only", () => {
    const saved = tool({ teethRows: 2, tipFlat: 0.04 });
    expect(threadTeethAfterKind("flat_end", saved)).toEqual({ teethRows: undefined, tipFlat: undefined, neckDiameter: undefined });
    expect(threadTeethAfterKind("thread_mill", saved)).toEqual({ teethRows: 2, tipFlat: 0.04, neckDiameter: undefined });
    expect(threadTeethAfterKind("thread_mill", tool({ ...saved, kind: "flat_end" }))).toEqual({});
  });
});

describe("the thread mill's cutting end in the picture", () => {
  const tops = (pts: [number, number][], r: number) => pts.filter(([, y]) => y === r);

  it("draws a single ring of teeth where rows are not given, and as many as given", () => {
    expect(tops(threadEnd(9, 1.5, 0.7, 1, 0, 0).pts, 1.5)).toHaveLength(1);
    expect(tops(threadEnd(9, 1.5, 0.7, 3, 0, 0).pts, 1.5)).toHaveLength(3);
    // Never more than the cutting length holds.
    expect(tops(threadEnd(1.5, 1.5, 0.7, 9, 0, 0).pts, 1.5)).toHaveLength(2);
  });

  it("draws the flat on a tooth's point where one is given", () => {
    const sharp = threadEnd(9, 1.5, 0.7, 1, 0, 0).pts;
    const flat = threadEnd(9, 1.5, 0.7, 1, 0.1, 0).pts;
    expect(flat.length).toBe(sharp.length + 1);
    const [a, b] = tops(flat, 1.5);
    expect(b[0] - a[0]).toBeCloseTo(0.1);
  });

  it("draws the neck at its width where given, else as deep as the roots", () => {
    expect(threadEnd(9, 1.5, 0.7, 1, 0, 0).pts[0][1]).toBeCloseTo(1.5 - 0.866 * 0.7);
    const wide = threadEnd(9, 1.5, 0.7, 1, 0, 2.4);
    expect(wide.pts[0][1]).toBe(1.2);
    expect(wide.radiusAt(0)).toBe(1.2);
    expect(wide.radiusAt(9 - 0.35)).toBeCloseTo(1.5);
  });
});

describe("the neck and the cleared fields", () => {
  it("allows a neck strictly under the diameter, as the core does", () => {
    expect(neckMax(tool({ diameter: 3 }))).toBe(2.999);
    expect(neckMax(tool({ diameter: 2.42 }))).toBe(2.419);
  });

  it("leaves a key out of the tool where its field is cleared, and keeps the others", () => {
    const t = tool({ teethRows: 3, tipFlat: 0.05, neckDiameter: 2 });
    const cleared = withChange(t, { teethRows: undefined });
    expect("teethRows" in cleared).toBe(false);
    expect(cleared).toMatchObject({ tipFlat: 0.05, neckDiameter: 2 });
    expect("neckDiameter" in withChange(t, { neckDiameter: undefined })).toBe(false);
    expect(withChange(t, { tipFlat: 0.02 }).tipFlat).toBe(0.02);
    expect(t.teethRows).toBe(3);
  });
});
