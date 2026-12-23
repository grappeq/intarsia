// What a turn's panel works out: how the material lies before the step and after it, the step a click on an arrow writes, the facts
// under the picture, and the name a new turn gets. Free of the window. The words of a turn (where it ends up, its moves) are the
// core's own (`StepSide.ends`, `StepSide.moves`); nothing here makes up a sentence for them.

import type { Material, Step, StepSide, TurnStep } from "../core/types";
import { after, afterArrow, changeOfTask, changeTo, FIRST_LIE, sizeLying, turnFields, type Arrow, type Rot } from "../model/lie";
import { isAxisTurn, lieOfAngle } from "./axisTurn";
import { fmt, newId } from "./model";
import { originShort, type Origin } from "./origin";
import { heightWord, sizeFact, sizeOnSide } from "./sideWords";
import { isTurn } from "./turn";

/** What the button under "By hand" calls a new turn: "Turn 1", then "Turn 2", by the first number no step has used. */
export function newTurnName(existing: readonly Step[]): string {
  let n = 1;
  while (existing.some((step) => step.name === `Turn ${n}`)) n++;
  return `Turn ${n}`;
}

/** A new turn for the button: a turn over about Y, which the panel opens on, named "Turn 1", "Turn 2"... It has the stock's material. */
export function newTurn(existing: readonly Step[], material: Material = "hardwood"): Step {
  return { id: newId(), name: newTurnName(existing), material, regionIds: [], task: { type: "turn", about: "y", angle: 180 } };
}

/** How the material lies after a turn from `before`: a turn on the 4th axis says the angle, whatever it was; a turn by hand changes it. */
const lieTurned = (before: Rot, task: TurnStep): Rot => (isAxisTurn(task) ? lieOfAngle(task.to) : after(before, changeOfTask(task)));

/** How the material lies once the first `index` steps of the list are done: the turns among them that count (a suppressed turn turns nothing). */
export function lieAtIndex(steps: readonly Step[], index: number): Rot {
  let lie: Rot = FIRST_LIE;
  for (const step of steps.slice(0, Math.max(0, index))) if (isTurn(step.task) && !step.suppressed) lie = lieTurned(lie, step.task);
  return lie;
}

/** How the material lies just before a step: the lie the arrows of that step's panel start from. The first lie for a step that is not in the list. */
export function lieBefore(steps: readonly Step[], stepId: string): Rot {
  const at = steps.findIndex((step) => step.id === stepId);
  return at < 0 ? FIRST_LIE : lieAtIndex(steps, at);
}

/** How the material lies after a turn step: as it lay before it for a step that is suppressed. */
export const lieAfterStep = (before: Rot, step: Step & { task: TurnStep }): Rot => (step.suppressed ? before : lieTurned(before, step.task));

/** The fields a click on an arrow gives the turn: its fewest moves to the lie that comes of the quarter turn from the lie it has now. */
export function arrowFields(before: Rot, now: Rot, arrow: Arrow): Pick<TurnStep, "about" | "angle" | "moves"> {
  return turnFields(changeTo(before, afterArrow(now, arrow)));
}

/** The fields of a turn that does nothing: the material lies as it lay before the step. */
export const asItLayFields = (): Pick<TurnStep, "about" | "angle" | "moves"> => turnFields(changeTo(FIRST_LIE, FIRST_LIE));

/** The turn's fields as a task of a turn step, in place of its moves. A turn on the 4th axis has none, and is left as it is. */
export const withFields = (step: Step, fields: Pick<TurnStep, "about" | "angle" | "moves">): Step => (isTurn(step.task) && !isAxisTurn(step.task) ? { ...step, task: { type: "turn", ...fields } } : step);

/** What a visit to the panel keeps for Undo: the fields before each arrow, the last on top. Plain data, so that a test reads it. */
export type Visit = readonly Pick<TurnStep, "about" | "angle" | "moves">[];

/** The visit after one more change, from the fields the step had. */
export const visitAfter = (visit: Visit, was: Pick<TurnStep, "about" | "angle" | "moves">): Visit => [...visit, was];

/** The fields of a step as the visit keeps them. */
export const fieldsOf = (task: TurnStep): Pick<TurnStep, "about" | "angle" | "moves"> => (task.moves !== undefined ? { moves: task.moves } : { about: task.about, angle: task.angle });

/** The core's words for where the material ends up, or null before it has answered: never a guess. */
export const endsLine = (side: Pick<StepSide, "ends"> | undefined): string | null => (side?.ends ? side.ends : null);

/** The core's words for each move, in order: empty before it has answered, and for a turn of no change. */
export const movesWords = (side: Pick<StepSide, "moves"> | undefined): string[] => (side?.moves ?? []).map((m) => m.words);

/** How large the material is as it lies: from the stock's size as it first lay where that is known, else the core's own. */
export function sizeNow(side: Pick<StepSide, "size"> | undefined, lie: Rot, stock: readonly [number, number, number]): [number, number, number] {
  return sizeOnSide(side, lie, stock) ?? sizeLying(lie, stock);
}

/** What a turn's panel says of depths after it: only where the origin's Z0 is on the top face. Null where it is on the bed. */
export function depthsFact(origin: Origin, size: readonly [number, number, number], lie: Rot): string | null {
  return origin.z === "top" ? `count on the material being ${fmt(size[2])} mm ${heightWord(lie)}` : null;
}

/** Where a turn step takes the material from where it lies before it, whether the step counts or is suppressed: what its picture draws. */
export const lieWouldBe = (before: Rot, step: Step & { task: TurnStep }): Rot => lieTurned(before, step.task);

/**
 * The facts a turn's panel lists, each a short line. A suppressed turn turns nothing: what it would make of the size, the origin and the
 * depths is not a fact of the material as it lies, so it lists only that the step is done by hand.
 */
export function panelFacts(origin: Origin, size: readonly [number, number, number], lie: Rot, suppressed = false): { label: string; text: string }[] {
  if (suppressed) return [{ label: "Done", text: "by hand, with no file" }];
  const depths = depthsFact(origin, size, lie);
  return [
    { label: "Done", text: "by hand, with no file" },
    { label: "As it lies", text: sizeFact(size, lie) },
    { label: "Origin after it", text: `${originShort(origin)}, on the material as it then lies` },
    ...(depths ? [{ label: "Depths after it", text: depths }] : []),
  ];
}
