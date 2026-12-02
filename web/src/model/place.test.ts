import { describe, expect, it } from "vitest";
import type { Design, Up } from "../core/types";
import { PAGE_MARGIN, placeNew, stoodSize } from "./place";
import { TURN, UPS } from "./turn";

const FP = "a".repeat(64);
const drawing = (extra: Partial<Design> = {}): Design => ({ sourceName: "plate.svg", width: 200, height: 150, scale: 1, mirror: false, regions: [], ...extra });

describe("the size of a model as it stands", () => {
  it("is its size along the file's axes, with the axis that is up as its height", () => {
    expect(stoodSize([80, 60, 12], "+z")).toEqual([80, 60, 12]);
    expect(stoodSize([80, 60, 12], "-z")).toEqual([80, 60, 12]);
    expect(stoodSize([80, 60, 12], "+y")).toEqual([80, 12, 60]);
    expect(stoodSize([80, 60, 12], "-y")).toEqual([80, 12, 60]);
    expect(stoodSize([80, 60, 12], "+x")).toEqual([12, 60, 80]);
    expect(stoodSize([80, 60, 12], "-x")).toEqual([12, 60, 80]);
  });

  it("is what turning the corners of the model's box gives, for every side", () => {
    // A box from the origin to (7, 3, 2), turned as `turn.ts` turns points: its extent must be what `stoodSize` says.
    const corners = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => ({ x: i & 1 ? 7 : 0, y: i & 2 ? 3 : 0, z: i & 4 ? 2 : 0 }));
    for (const up of UPS as readonly Up[]) {
      const turned = corners.map(TURN[up]);
      const span = (axis: "x" | "y" | "z") => Math.max(...turned.map((p) => p[axis])) - Math.min(...turned.map((p) => p[axis]));
      expect([span("x"), span("y"), span("z")], up).toEqual(stoodSize([7, 3, 2], up));
    }
  });
});

describe("a model placed for the first time", () => {
  it("stands on its thinnest side, on the stock's bottom, in the middle of the page", () => {
    const { design, placed } = placeNew({ fingerprint: FP, name: "bracket.step", size: [53.75, 3, 85.5] }, drawing());
    expect(placed).toEqual({ id: 1, fingerprint: FP, name: "bracket.step", up: "+y", at: [(200 - 53.75) / 2, (150 - 85.5) / 2], size: [53.75, 85.5, 3] });
    // Neither turned nor lifted, which the file then leaves out.
    expect("turn" in placed || "lift" in placed || "body" in placed).toBe(false);
    expect(design.models).toEqual([placed]);
    expect([design.width, design.height, design.sourceName]).toEqual([200, 150, "plate.svg"]);
  });

  it("gets a number of its own, and leaves the models that are there as they are", () => {
    const first = placeNew({ fingerprint: FP, name: "a.step", size: [10, 10, 2] }, drawing()).design;
    const second = placeNew({ fingerprint: FP, name: "b.step", size: [20, 10, 2] }, first);
    expect(second.placed.id).toBe(2);
    expect(second.design.models!.map((m) => [m.id, m.name])).toEqual([[1, "a.step"], [2, "b.step"]]);
    expect(first.models!.length).toBe(1);
    // A number that was given up is not taken again while a higher one is in use.
    const gap = placeNew({ fingerprint: FP, name: "c.step", size: [1, 1, 1] }, { ...first, models: [{ ...first.models![0], id: 7 }] });
    expect(gap.placed.id).toBe(8);
  });

  it("makes the page from the part, with a margin round it, when there is no drawing", () => {
    const { design, placed } = placeNew({ fingerprint: FP, name: "plate.step", size: [110, 10, 110] }, null);
    expect(placed.up).toBe("+y");
    expect(placed.size).toEqual([110, 110, 10]);
    expect([design.width, design.height]).toEqual([110 + 2 * PAGE_MARGIN, 110 + 2 * PAGE_MARGIN]);
    expect(placed.at).toEqual([PAGE_MARGIN, PAGE_MARGIN]);
    expect([design.sourceName, design.regions, design.scale, design.mirror]).toEqual(["plate.step", [], 1, false]);
  });

  it("is put in the middle of the stock as it is placed, whatever the drawing's scale", () => {
    const { placed } = placeNew({ fingerprint: FP, name: "a.step", size: [20, 10, 2] }, drawing({ scale: 2 }));
    expect(placed.at).toEqual([(400 - 20) / 2, (300 - 10) / 2]);
  });

  it("hangs over the page evenly when it is larger than the page", () => {
    const { placed } = placeNew({ fingerprint: FP, name: "big.step", size: [300, 200, 5] }, drawing());
    expect(placed.at).toEqual([-50, -25]);
  });
});
