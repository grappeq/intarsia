// What a part's detail says of each side once a turn over brings its underside up: what is still to cut of the shapes of each face, and
// what the other side brings up that the first does not. The core judges the shapes of the face first up only (`toCutLine`); the
// underside's shapes are counted here from the drawing: those no step holds. Free of the window and of the core, so that it can be tested.

import type { Design, Step, StepSide } from "../core/types";
import { isPlainEdge, undersideOf } from "./features";
import { fromOtherSides, recessLevels, seenOnly } from "./otherSides";
import type { CardLine } from "./partCard";
import { faceUpAt, keyWithoutFace, sidesWithFace } from "./shapeFaces";
import { tieOf } from "./tie";
import { sidesWords } from "./undersideWaits";

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "Side 2", "Sides 2 and 4". */
const sideHead = (sides: readonly number[]): string => sidesWords(sides).replace(/^./, (c) => c.toUpperCase());

/**
 * The ids of the underside's shapes that the steps of a side that has it up hold: the shapes a step picked, and for a pocket on the
 * underside's outline its levels, the recesses the outline keeps (all of them, or those the step picked). A step of a side that has the
 * face first up holds none: it waits for them.
 */
export function heldFromBelow(design: Pick<Design, "regions">, modelId: number, sides: readonly StepSide[], steps: readonly Pick<Step, "id" | "regionIds" | "task">[]): Set<number> {
  const held = new Set<number>();
  const under = undersideOf(design as Design, modelId);
  for (const step of steps) {
    if (faceUpAt(sides, step.id, steps) !== "bottom") continue;
    for (const id of step.regionIds) held.add(id);
    if (step.task.type !== "pocket") continue;
    for (const outline of under) {
      if (outline.feature!.kind !== "outline" || !step.regionIds.includes(outline.id)) continue;
      const areas = (outline.feature!.areas ?? []).map((area) => area.key).filter((key): key is string => key !== undefined);
      const asked = tieOf(step)?.levels?.[String(outline.id)];
      const cleared = new Set((asked ?? areas).map(keyWithoutFace));
      for (const region of under) {
        if (region.feature!.kind === "area" && !region.feature!.hole && cleared.has(keyWithoutFace(region.feature!.key))) held.add(region.id);
      }
    }
  }
  return held;
}

/**
 * The line of what is still to cut of the underside's shapes, "Side 2 · To cut: the outline and 3 shapes": the shapes of that face
 * that no step holds, the outline said apart as the first side's is. The core judges the first side's shapes by what the cuts left; the underside's
 * are counted by what no step of a side that has it up holds (see `heldFromBelow`), not by what the stock still shows. A click lights them with the view turned to that side. Null where
 * every one is held, or the part has none.
 */
export function undersideToCut(design: Pick<Design, "regions">, modelId: number, sides: readonly StepSide[], steps: readonly Pick<Step, "id" | "regionIds" | "task">[]): CardLine | null {
  const where = sidesWithFace(sides, "bottom");
  if (where.length === 0) return null;
  const held = heldFromBelow(design, modelId, sides, steps);
  const free = undersideOf(design as Design, modelId).filter((region) => !region.feature!.lost && !isPlainEdge(region.feature) && !held.has(region.id));
  const outline = free.filter((region) => region.feature!.kind === "outline");
  const rest = free.filter((region) => region.feature!.kind !== "outline");
  if (outline.length + rest.length === 0) return null;
  const head = sideHead(where);
  const words = rest.length === 0 ? "Outline not cut yet" : `To cut: ${[outline.length > 0 ? "the outline" : "", plural(rest.length, "shape", "shapes")].filter(Boolean).join(" and ")}`;
  return {
    key: "tocut-under",
    tone: "plain",
    text: `${head} · ${words}`,
    title: `The shapes of the part as ${sidesWords(where)} sees it that no step holds yet. What the stock leaves of them is not judged yet.`,
    go: { to: "shapes", ids: free.map((region) => region.id), side: where[0] },
  };
}

/**
 * The line of what the other side brings up, "From side 2: a recess and 2 holes": plain, no warning. A click turns the view to that
 * side and marks those shapes. Null where no side brings the underside up, or it shows nothing more.
 */
export function fromSideLine(design: Pick<Design, "regions">, modelId: number, sides: readonly StepSide[]): CardLine | null {
  const from = fromOtherSides(design, modelId, sides);
  if (!from) return null;
  return {
    key: "from-side",
    tone: "plain",
    text: from.text,
    title: `Only a tool from ${sidesWords(from.sides)} reaches these: the first side does not see them.`,
    // A level of an outline cannot be lit on its own: the outline that keeps the recesses is marked with the shapes.
    go: { to: "shapes", ids: [...seenOnly(design, modelId, "bottom"), ...recessLevels(design, modelId, "bottom").map((r) => r.outline)].map((region) => region.id), side: from.sides[0] },
  };
}
