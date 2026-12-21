import { describe, expect, it } from "vitest";
import type { Face, StepSide, TimelineStep } from "../core/types";
import { lookChoices, lookLabel, seenFromNote } from "./lookFaces";

const side = (face: Face): StepSide => ({ stepId: "x", side: 1, sideName: "side 1", face, stretch: 0, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] });
const step = (face: Face, extra: Partial<TimelineStep> = {}): TimelineStep => ({ stepId: "s", byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array(0), side: side(face), ...extra });
const hand = (face: Face) => step(face, { byHand: true, file: null });

// Side 1 cut from above, the turn onto the front edge, a drilling on that edge, the turn back, a contour.
const list = [step("top"), hand("front"), step("front"), hand("top"), step("top")];

describe("what the stock can be looked at from", () => {
  it("is nothing but Above for a list with no turn, and while the face up is the only one cut from", () => {
    expect(lookChoices([step("top"), step("top")], 2)).toEqual([]);
    expect(lookChoices(list, 1)).toEqual([]);
  });

  it("has the face cut from once an edge has been, with the edge named as the faces are", () => {
    // Laid down again, the front edge is one the list cut from, and what the stock shows of it is not in the view from above.
    expect(lookChoices(list, 4)).toEqual([{ face: "front", label: "Front edge" }]);
    expect(lookChoices(list, 5)).toEqual([{ face: "front", label: "Front edge" }]);
  });

  it("offers the face first up while an edge is up, and not the face that is up", () => {
    expect(lookChoices(list, 3)).toEqual([{ face: "top", label: "Face first up" }]);
    expect(lookChoices(list, 3).map((c) => c.face)).not.toContain("front");
  });

  it("leaves out a step that cut nothing", () => {
    expect(lookChoices([step("top"), hand("front"), step("front", { suppressed: true }), hand("top")], 4)).toEqual([]);
    expect(lookChoices([step("top"), hand("front"), step("front", { errors: ["no"] }), hand("top")], 4)).toEqual([]);
    expect(lookChoices([step("top"), hand("front"), step("front", { file: null }), hand("top")], 4)).toEqual([]);
  });

  it("offers the top and the bottom only where an edge is up; with one of them up their own Above and Below are the camera's", () => {
    const under = [step("top"), hand("bottom"), step("bottom"), hand("top"), step("top")];
    expect(lookChoices(under, 3)).toEqual([]);
    expect(lookChoices(under, 5)).toEqual([]);
    const onEdge = [step("top"), hand("bottom"), step("bottom"), hand("front"), step("front")];
    expect(lookChoices(onEdge, 5)).toEqual([{ face: "top", label: "Face first up" }, { face: "bottom", label: "Face first underneath" }]);
  });

  it("names more than one in the order of the faces, and says from where it is seen", () => {
    const many = [step("top"), hand("left"), step("left"), hand("top"), hand("front"), step("front"), hand("top")];
    expect(lookChoices(many, 7).map((c) => c.label)).toEqual(["Front edge", "Left edge"]);
    expect(lookLabel("right")).toBe("Right edge");
    expect(seenFromNote("front")).toBe("Seen from the front edge, as it stood when that face was up.");
  });
});
