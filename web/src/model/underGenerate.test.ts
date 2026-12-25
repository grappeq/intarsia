import { describe, expect, it } from "vitest";
import { missingFor } from "../state/model";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { bottomShapes, pocket, project, topShapes, turn } from "./testParts";
import { underGenerate } from "./underGenerate";
import { heldFor, SIDES_NOT_KNOWN, waitingOf } from "./undersideWaits";

const all = [...topShapes(), ...bottomShapes()];
const standing = { text: "Makes the file for this operation and simulates it.", warn: false };

/** What the panel says under Generate for a step, and whether the button is greyed. */
function bar(p: ReturnType<typeof project>, at = 0) {
  const step = p.steps[at];
  const missing = missingFor(step, p.design, undefined, 12, heldFor(p, step));
  return { greyed: missing !== null, line: underGenerate(missing, waitingOf(p, step), standing) };
}

describe("the line under Generate", () => {
  it("is not there while the step waits, and the button is greyed", () => {
    const p = project([pocket("a", [3])], all);
    expect(waitingOf(p, p.steps[0])?.detail).toContain("underneath");
    expect(bar(p)).toEqual({ greyed: true, line: null });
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
    expect(underGenerate(null, null, standing)).toBe(standing);
  });
});
