// What a part's detail says of each side once a turn brings another face up: what is still to cut of the shapes of each face, and
// what the other side brings up that the first does not. The core judges the shapes of the face first up only (`toCutLine`); the
// shapes of any other face, the underside's or an edge's, are counted here from the drawing: those no step holds. Free of the window and
// of the core, so that it can be tested.

import type { Design, DesignRegion, Face, Step, StepSide } from "../core/types";
import { isPlainEdge, shapesOfFace } from "./features";
import { faceShort, lieKey } from "./lie";
import { lieOf } from "./lying";
import { fromOtherSides, recessLevels, seenOnly } from "./otherSides";
import type { CardLine } from "./partCard";
import { faceUpOn, isEdgeFace, keyWithoutFace } from "./shapeFaces";
import { tieOf } from "./tie";
import { sidesWords } from "./undersideWaits";

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "Side 2", "Sides 2 and 4". */
const sideHead = (sides: readonly number[]): string => sidesWords(sides).replace(/^./, (c) => c.toUpperCase());

/**
 * The ids of the shapes of `face` that the steps of a side that has that face up hold: the shapes a step picked, and for a pocket on
 * the face's outline its levels, the recesses the outline keeps (all of them, or those the step picked). A step of a side that has another
 * face up holds none of them: it waits for them.
 */
export function heldFromFace(design: Pick<Design, "regions">, modelId: number, face: Face, sides: readonly StepSide[], steps: readonly Pick<Step, "id" | "regionIds" | "task">[]): Set<number> {
  const held = new Set<number>();
  const of = shapesOfFace(design as Design, modelId, face);
  for (const step of steps) {
    if (faceUpOn(sides, step.id, steps) !== face) continue;
    for (const id of step.regionIds) held.add(id);
    if (step.task.type !== "pocket") continue;
    for (const outline of of) {
      if (outline.feature!.kind !== "outline" || !step.regionIds.includes(outline.id)) continue;
      const areas = (outline.feature!.areas ?? []).map((area) => area.key).filter((key): key is string => key !== undefined);
      const asked = tieOf(step)?.levels?.[String(outline.id)];
      const cleared = new Set((asked ?? areas).map(keyWithoutFace));
      for (const region of of) {
        if (region.feature!.kind === "area" && !region.feature!.hole && cleared.has(keyWithoutFace(region.feature!.key))) held.add(region.id);
      }
    }
  }
  return held;
}

/** What is still to cut of a face's shapes: those no step holds, the outline apart from the rest. */
export function stillToCut(design: Pick<Design, "regions">, modelId: number, face: Face, sides: readonly StepSide[], steps: readonly Pick<Step, "id" | "regionIds" | "task">[]): { free: DesignRegion[]; outline: number; rest: number } {
  const held = heldFromFace(design, modelId, face, sides, steps);
  const free = shapesOfFace(design as Design, modelId, face).filter((region) => !region.feature!.lost && !isPlainEdge(region.feature) && !held.has(region.id));
  const outline = free.filter((region) => region.feature!.kind === "outline").length;
  return { free, outline, rest: free.length - outline };
}

/** "To cut: the outline and 2 shapes", "Outline not cut yet": what a face still has to cut, in words. Null where nothing. */
export function toCutWords(left: { outline: number; rest: number }): string | null {
  if (left.outline + left.rest === 0) return null;
  return left.rest === 0 ? "Outline not cut yet" : `To cut: ${toCutValue(left)}`;
}

/** "the outline and 2 shapes": what follows "To cut". */
function toCutValue({ outline, rest }: { outline: number; rest: number }): string {
  return [outline > 0 ? "the outline" : "", plural(rest, "shape", "shapes")].filter(Boolean).join(" and ");
}

/** The most sides the part's detail gives a line each: the rest are one line. */
export const MOST_SIDE_LINES = 6;

/**
 * A line for each side of the list but the first, as the part's detail has them: "Side 2 · front edge · To cut: 1 shape", "Side 3 · as
 * side 1 · To cut: the outline". A side that has the face an earlier side has, the material lying as it did there, says "as side N" and
 * what that face still has to cut. The face first up's own is what the core judged of the first side's shapes (`first`, its line as the
 * card has it, without the side). Sides with nothing to cut say nothing. Up to six sides, then one line for the rest.
 */
export function sideToCutLines(design: Pick<Design, "regions">, modelId: number, sides: readonly StepSide[], steps: readonly Pick<Step, "id" | "regionIds" | "task">[], first: CardLine | null): CardLine[] {
  const each = new Map<number, StepSide>();
  for (const side of sides) if (!each.has(side.side)) each.set(side.side, side);
  // A list that opens with a turn has no step on side 1, which still lies as the material first lay.
  if (!each.has(1)) each.set(1, { stepId: "", side: 1, sideName: "side 1", face: "top", stretch: 0, lie: null, rotation: [] } as StepSide);
  const numbers = [...each.keys()].sort((a, b) => a - b);
  const out: CardLine[] = [];
  for (const n of numbers) {
    if (n === 1) continue;
    const here = each.get(n)!;
    // At a slant there is no face, and no page of shapes to count: the side's heading says its angle.
    if (here.face === null) continue;
    if (out.length >= MOST_SIDE_LINES - 1) {
      out.push({ key: "sides-more", tone: "quiet", text: `${numbers.length - numbers.indexOf(n)} more sides: see the list` });
      break;
    }
    const earlier = numbers.find((m) => m < n && each.get(m)!.face === here.face && lieKey(lieOf(each.get(m)!.rotation)) === lieKey(lieOf(here.rotation)));
    const edge = isEdgeFace(here.face) ? `${faceShort(here.face)}` : "";
    const head = [sideHead([n]), edge, earlier !== undefined ? `as side ${earlier}` : ""].filter(Boolean).join(" · ");
    if (here.face === "top") {
      if (!first) continue;
      out.push({ key: `tocut-side${n}`, tone: "plain", text: `${head} · ${first.text}`, row: first.row && { ...first.row, label: `${head} · ${first.row.label}` }, title: first.title, go: first.go && first.go.to === "shapes" ? { ...first.go, side: n } : first.go });
      continue;
    }
    const left = stillToCut(design, modelId, here.face, sides, steps);
    const words = toCutWords(left);
    if (words === null) continue;
    out.push({
      key: `tocut-side${n}`,
      tone: "plain",
      text: `${head} · ${words}`,
      row: left.rest > 0 ? { label: `${head} · To cut`, value: toCutValue(left) } : undefined,
      title: `The shapes of the part as ${sidesWords([n])} sees it that no step holds yet. What the stock leaves of them is not judged yet.`,
      go: { to: "shapes", ids: left.free.map((region) => region.id), side: n },
    });
  }
  return out;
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
