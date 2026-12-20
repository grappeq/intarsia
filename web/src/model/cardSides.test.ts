// What the card says of a part once a turn brings its underside up: a line for each side, and what the other side brings up.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { PartChecked, ShapeJudged, StepSide, StockTimeline } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { cardOf } from "./partCard";
import { shapeMarks } from "./partRow";
import { bottomShapes, pocket, project, topShapes, turn } from "./testParts";

const side = (stepId: string, n: number, face: "top" | "bottom"): StepSide => ({ stepId, side: n, sideName: `side ${n}`, face, stretch: n - 1, lie: null, rotation: face === "top" ? [[1, 0, 0], [0, 1, 0], [0, 0, 1]] : [[-1, 0, 0], [0, 1, 0], [0, 0, -1]] });
const steps = [pocket("a", []), turn(), pocket("b", [])];
const p = project(steps, [...topShapes(), ...bottomShapes()]);
const judged = (shape: number, kind: ShapeJudged["kind"]): ShapeJudged => ({ shape, kind, verdict: "notCut", cells: 10, share: 1, shareInside: null, most: null, wall: null });
const part = { model: 1, name: "plate.step", unchecked: null, why: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, shapes: [judged(0, "outline"), judged(1, "area"), judged(2, "hole")] } as unknown as PartChecked;
const timeline = { project: p, result: { steps: steps.map((s) => ({ stepId: s.id })), models: [part], smallest: 0.05, snapshots: [] } as unknown as StockTimeline };
const lines = () => {
  const card = cardOf(timeline, p, p.design!.models![0]);
  if (card.state !== "checked") throw new Error(card.state);
  return card.lines;
};

describe("the card of a part with no turn that counts", () => {
  it("says what it said: To cut, with no side before it", () => {
    expect(lines().map((l) => l.text)).toEqual(["To cut: the outline and 2 shapes"]);
  });
});

describe("the card of a part once a turn brings the underside up", () => {
  it("has a line for each side, and what the other side brings up", async () => {
    sidesCache.ask(p.id, sidesKey(p.steps), async () => [side("a", 1, "top"), side("t1", 2, "bottom"), side("b", 2, "bottom")]);
    await Promise.resolve();
    const said = lines();
    expect(said.map((l) => l.text)).toEqual(["Side 1 · To cut: the outline and 2 shapes", "Side 2 · To cut: the outline and 2 shapes", "From side 2: a recess"]);
    expect(said[0].go).toMatchObject({ to: "shapes", side: 1 });
    expect(said[1].go).toMatchObject({ to: "shapes", side: 2 });
    expect(said[2].tone).toBe("plain");
  });

  it("drops the marks of what is not reached from above: the plain line says it", () => {
    const notes = ["1257 mm² of the part's faces are not reached from above.", "The round hole at (5, 6) is not cut from above: it opens downward."];
    const noted = { notes, holes: [] };
    expect(shapeMarks(p.design!, { id: 1 }, noted, false).map((m) => m.text)).toEqual(["1257 mm² not reached", "1 hole not reached"]);
    expect(shapeMarks(p.design!, { id: 1 }, noted, true).map((m) => m.text)).toEqual([]);
  });
});
