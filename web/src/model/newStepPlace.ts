// Where a new step on a part's shapes goes once a turn over counts in the list: to the side the switch is on, at the end of that side's
// stretch, and what that side can take. Free of the window, so that it can be tested.

import type { Design, Step, StepSide } from "../core/types";
import { insertionIndex, newStepSide } from "./pickingFace";
import { sidesNow } from "./sidesNow";
import { partShapesTaken, type Takes } from "./partShapeKinds";
import type { StepType } from "../core/types";
import { faceOfShape, isEdgeFace, isEdgeShape, isOtherFace, sidesWithFace } from "./shapeFaces";

/** Where a new step goes and what it is cut from. */
export interface NewStepPlace {
  /** The side it goes to, or null where it goes to the end of the list as ever: no part's shape is picked, or no turn brings another side up. */
  side: number | null;
  /** It stands after a turn: its shapes are those of a side that is not the first. */
  afterTurn: boolean;
  /** Where in the list it goes. */
  index: (steps: readonly Step[]) => number;
  /** Whether a step of a kind can take the part's shapes picked, where it goes: the kinds the core refuses after a turn are not. */
  takes: (type: StepType) => Takes;
}

/** The list with `step` put in at `index`; at the end for an index past it. */
export function insertAt(steps: readonly Step[], index: number, step: Step): Step[] {
  const at = Math.max(0, Math.min(index, steps.length));
  return [...steps.slice(0, at), step, ...steps.slice(at)];
}

/**
 * Where a new step of `type` that would go to `index` goes instead: a list that ends in a parting off takes a step of any other kind
 * just above it, since nothing cuts a part after it. A parting off at a part's far end, of the part `farOf`, goes above the one by the
 * chuck of the same part: the far end is parted first. A place the user or an agent named is not asked of this.
 */
export function abovePartOff(steps: readonly Step[], type: StepType, index: number, farOf?: number): number {
  if (type === "part_off") {
    const chuck = farOf === undefined ? -1 : steps.findIndex((s) => s.task?.type === "part_off" && s.task.model === farOf && s.task.end !== "far");
    return chuck < 0 ? index : Math.min(index, chuck);
  }
  let first = steps.length;
  while (first > 0 && steps[first - 1].task?.type === "part_off") first--;
  return Math.min(index, first);
}

/** The part whose far end `task` parts off, else undefined. */
export const farPartOf = (task: Step["task"] | undefined): number | undefined => (task?.type === "part_off" && task.end === "far" ? task.model : undefined);

/** `step` put after the step `afterId`; with no such step, last, or above the parting off the list ends in. */
export function insertNew(steps: readonly Step[], afterId: string | undefined, step: Step): Step[] {
  const after = steps.findIndex((one) => one.id === afterId);
  return insertAt(steps, after >= 0 ? after + 1 : abovePartOff(steps, step.task.type, steps.length, farPartOf(step.task)), step);
}

/** True where a part's shape is among the shapes picked. */
export const partShapesPicked = (design: Pick<Design, "regions">, selection: readonly number[]): boolean => design.regions.some((region) => region.feature !== undefined && selection.includes(region.id));

/**
 * Where a new step goes. With a part's shapes picked and a turn that brings another side up, it goes to the side the switch is on
 * (`choice`), or, for shapes of an edge, to the first side that has that edge up: after that side's last step, which for the first side is before the turn. Otherwise at the end of the list, as it has
 * always gone, and the kinds that take a part's shapes are those of a list with no turn.
 */
export function newStepPlace(said: readonly StepSide[], choice: number | null, design: Pick<Design, "regions">, selection: readonly number[], list?: readonly Step[]): NewStepPlace {
  // With the list given, the sides of it as it is now: what the core said may be of the list before the last change.
  const sides = sidesNow(said, list);
  // Shapes of an edge go to the side that has that edge up, whatever side the switch is on: the switch offers the sides a drawing is cut on.
  const edge = design.regions.find((region) => selection.includes(region.id) && isEdgeShape(region.feature));
  const edgeSide = edge ? (sidesWithFace(sides, faceOfShape(edge.feature)!)[0] ?? null) : null;
  const side = partShapesPicked(design, selection) ? (edgeSide ?? newStepSide(sides, choice)) : null;
  // Shapes of the underside picked stand for a side after a turn however the picking came about, as a selection kept from another view.
  const below = design.regions.some((region) => selection.includes(region.id) && isOtherFace(region.feature));
  const afterTurn = side !== null && (side > 1 || below);
  // Standing on an edge: the side the step goes to has one up, or the shapes picked are of one.
  const onEdge = (side !== null && sides.some((one) => one.side === side && isEdgeFace(one.face))) || design.regions.some((region) => selection.includes(region.id) && isEdgeShape(region.feature));
  return {
    side,
    afterTurn,
    index: (steps) => (side === null ? steps.length : insertionIndex(steps, sides, side)),
    takes: (type) => (partShapesPicked(design, selection) ? partShapesTaken(type, afterTurn || below, onEdge) : { ok: true }),
  };
}
