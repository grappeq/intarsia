import { describe, expect, it } from "vitest";
import type { Design, Step, StepSide } from "../core/types";
import { missingFor } from "../state/model";
import { sidesAskedKey } from "../state/sidesAsked";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { slantRotation } from "./slant";
import { bottomShapes, feature, pocket, project, square, topShapes, turn } from "./testParts";
import { underGenerate } from "./underGenerate";
import { heldFor, SIDES_NOT_KNOWN, waitingOf } from "./undersideWaits";

const all = [...topShapes(), ...bottomShapes()];
const standing = { text: "Makes the file for this operation and simulates it.", warn: false };

/** What the panel says under Generate for a step, and whether the button is greyed. */
function bar(p: ReturnType<typeof project>, at = 0, made = false) {
  const step = p.steps[at];
  const missing = missingFor(step, p.design, undefined, 12, heldFor(p, step));
  return { greyed: missing !== null, line: underGenerate(missing, waitingOf(p, step), made, standing) };
}

/** A project once the core has said its sides, each `[face, angle]` in the order of its steps. */
async function answered(id: string, steps: Step[], regions: Design["regions"], sides: [StepSide["face"], number?][]) {
  const base = project(steps);
  const p = { ...base, id, design: { ...base.design!, regions } };
  sidesCache.ask(id, sidesAskedKey(p), async () =>
    sides.map(([face, angle], i): StepSide => ({ stepId: steps[i].id, side: 2, sideName: "side 2", face, angle, stretch: 1, lie: null, rotation: angle === undefined ? [] : slantRotation(angle) })),
  );
  await Promise.resolve();
  return p;
}

const turnTo = (to: number): Step => turn("t", { task: { type: "turn", to } });
const ofAngle = (angle: number, lost?: boolean) => ({ id: 0, outer: square(14, 14, 18, 18), holes: [], feature: feature(`a${angle}:area@1.00,2.00,3.00`, { lost }) });
const tipAway = turn("t", { task: { type: "turn", about: "x", angle: 270 } });
const drawn = { id: 0, outer: square(0, 0, 10, 10), holes: [] };

describe("the line under Generate", () => {
  it("is not there while the step waits, and the button is greyed", () => {
    const p = project([pocket("a", [3])], all);
    expect(waitingOf(p, p.steps[0])?.detail).toContain("underneath");
    expect(bar(p)).toEqual({ greyed: true, line: null });
  });

  it("says why the step waits where files were made earlier, the callout being out of view, and the button stays greyed", () => {
    const p = project([pocket("a", [3])], all);
    const detail = waitingOf(p, p.steps[0])!.detail;
    expect(bar(p, 0, true)).toEqual({ greyed: true, line: { text: detail, warn: true } });
    expect(bar(p, 0, false)).toEqual({ greyed: true, line: null });
  });

  it.each([
    ["Shapes are seen at 45°", () => answered("seen", [turnTo(30), pocket("a", [0])], [ofAngle(45)], [[null, 30], [null, 30]])],
    ["Shapes are lost", () => answered("lost", [turnTo(30), pocket("a", [0])], [ofAngle(30, true)], [[null, 30], [null, 30]])],
    ["Drawn shapes cannot be cut here", () => answered("edge", [tipAway, pocket("a", [0])], [drawn], [["front"], ["front"]])],
  ])("does the same of a step that waits because: %s", async (line, make) => {
    const p = await make();
    const waiting = waitingOf(p, p.steps[1])!;
    expect(waiting.line).toBe(line);
    expect(bar(p, 1)).toEqual({ greyed: true, line: null });
    expect(bar(p, 1, true)).toEqual({ greyed: true, line: { text: waiting.detail, warn: true } });
  });

  it("says what else is missing as before", () => {
    const step = pocket("a", [0]);
    const p = project([{ ...step, task: { ...step.task, clearingToolIds: [] } as typeof step.task }], all);
    expect(bar(p)).toEqual({ greyed: true, line: { text: "Choose an end mill first.", warn: true } });
    const none = project([pocket("a", [])], all);
    expect(bar(none).line?.text).toContain("Click shapes in the drawing");
  });

  it("says nothing of a missing tool while the step also waits, as the wait was said first", () => {
    const step = pocket("a", [3]);
    const p = project([{ ...step, task: { ...step.task, clearingToolIds: [] } as typeof step.task }], all);
    expect(bar(p)).toEqual({ greyed: true, line: null });
  });

  it("says that the sides are not known yet, which the detail does not, until they are", () => {
    const p = { ...project([pocket("a", [3]), turn()], all), id: "under-generate" };
    expect(waitingOf(p, p.steps[0])).toBeNull();
    expect(bar(p)).toEqual({ greyed: true, line: { text: SIDES_NOT_KNOWN, warn: true } });
    sidesCache.ask(p.id, sidesKey(p.steps), async () => [
      { stepId: "a", side: 1, sideName: "side 1", face: "top", stretch: 0, lie: null, rotation: [] },
      { stepId: p.steps[1].id, side: 2, sideName: "side 2", face: "bottom", stretch: 1, lie: null, rotation: [] },
    ]);
    return Promise.resolve().then(() => expect(bar(p)).toEqual({ greyed: true, line: null }));
  });

  it("is the usual line when nothing is missing", () => {
    expect(underGenerate(null, null, false, standing)).toBe(standing);
    expect(underGenerate(null, null, true, standing)).toBe(standing);
  });
});
