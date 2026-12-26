// What a box dragged with Shift over the drawing picks while shapes are picked: which of the shapes in it join the selection or the
// step open, and the line that says which were left out. It puts in what a click on each would, and takes nothing out; but a pocket's
// box leaves out the slopes it could not clear down to the part.

import type { Design, Step } from "../core/types";
import { isTurningType } from "./turningNew";
import { pickable } from "../state/layers";
import { isByHand, isInlay } from "../state/model";
import { stepPicked, withLevels, type Picked } from "./levels";
import { MIXED, canTie, downToPartShapes, shapeKinds, withShapesChosen } from "./tie";
import { clearsOf } from "./downToPart";
import type { ShownFace } from "./shapeFaces";
import { givesWay, onOtherFace, shapeHidden } from "./tiedLook";

/** Why a shape in the box is left out, in the order it is said. */
const REASONS = {
  line: ["open line", "open lines"],
  owned: ["shape of another inlay", "shapes of another inlay"],
  part: ["shape of a part", "shapes of a part"],
  drawn: ["drawn shape", "drawn shapes"],
  lost: ["shape lost from its part", "shapes lost from their part"],
  uncut: ["shape this step does not cut", "shapes this step does not cut"],
  slope: ["slope (cut down to the part only)", "slopes (cut down to the part only)"],
} as const;
type Reason = keyof typeof REASONS;

const leftWords = (left: ReadonlyMap<Reason, number>): string | null => {
  const said = (Object.keys(REASONS) as Reason[]).flatMap((why) => {
    const n = left.get(why) ?? 0;
    return n === 0 ? [] : [`${n} ${REASONS[why][n === 1 ? 0 : 1]}`];
  });
  return said.length === 0 ? null : `Left out: ${said.join(", ")}.`;
};

/** These outlines picked whole: their entries go from the levels picked. */
const whole = (levels: Picked["levels"], ids: ReadonlySet<number>): Picked["levels"] => Object.fromEntries(Object.entries(levels).filter(([id]) => !ids.has(Number(id))));

/**
 * What is picked, with no step open, once the shapes `ids` were in the box: they join it, a part's outline with all its levels. Not
 * those on a hidden layer or not shown, nor, which is said, those lost from their part.
 */
export function boxIntoSelection(picked: Picked, design: Design, ids: readonly number[], face: ShownFace = "top"): { picked: Picked; left: string | null } {
  const boxed = new Set(ids);
  const can = pickable(design, false);
  const kind = shapeKinds(design);
  const found: number[] = [];
  let lost = 0;
  for (const region of design.regions) {
    if (!boxed.has(region.id) || !can(region.id) || shapeHidden(region.feature, null, false, face) || onOtherFace(region.feature, face)) continue;
    if (region.feature?.lost || kind(region) === "orphan") lost += 1;
    else found.push(region.id);
  }
  return {
    picked: { ids: [...new Set([...picked.ids, ...found])], levels: whole(picked.levels, new Set(found)) },
    left: leftWords(new Map([["lost", lost]])),
  };
}

/**
 * The step open once the shapes `ids` were in the box: those it takes are put in, as a click on each would, a part's outline with all
 * its levels; those it has stay. `owners` are the inlays the shapes belong to. What it does not take is said, but a part's shapes
 * that this type of step does not cut only where nothing else came of the box: round a part, they are the rule. A box that holds
 * both a part's shapes and drawn ones puts in those of the kind the step has, and nothing where it has none of either. The step itself
 * where nothing changes.
 */
export function boxIntoStep(step: Step, design: Design, ids: readonly number[], owners: ReadonlyMap<number, Pick<Step, "id">>, face: ShownFace = "top"): { step: Step; left: string | null } {
  if (isByHand(step.task) || isTurningType(step.task.type)) return { step, left: null };
  const boxed = new Set(ids);
  const has = new Set(step.regionIds);
  const can = pickable(design, false);
  const kind = shapeKinds(design);
  const left = new Map<Reason, number>();
  const leave = (why: Reason, n = 1) => left.set(why, (left.get(why) ?? 0) + n);
  const open = { type: step.task.type, regionIds: step.regionIds };
  const found = { model: [] as number[], drawn: [] as number[] };
  let uncut = 0;
  for (const region of design.regions) {
    if (!boxed.has(region.id) || has.has(region.id) || !can(region.id) || shapeHidden(region.feature, open, false, face) || onOtherFace(region.feature, face)) continue;
    const is = kind(region);
    const owner = owners.get(region.id);
    if (is === "orphan" || region.feature?.lost) leave("lost");
    else if (region.open && step.task.type !== "contour") leave("line");
    else if (isInlay(step.task) && is === "model") leave("part");
    else if (isInlay(step.task) && owner && owner.id !== step.id) leave("owned");
    else if (givesWay(region, open, false, face)) uncut += 1;
    else found[is].push(region.id);
  }
  if (canTie(step.task) && found.model.length > 0 && found.drawn.length > 0) {
    const held = design.regions.filter((region) => has.has(region.id)).map(kind);
    const keeps = held.includes("model") ? "model" : held.includes("drawn") ? "drawn" : null;
    if (keeps === null) return { step, left: MIXED };
    const other = keeps === "model" ? "drawn" : "model";
    leave(other === "model" ? "part" : "drawn", found[other].length);
    found[other] = [];
  }
  // A slope is cut down to the part only: a pocket's box leaves its slopes out unless the step is down to the part and would hold
  // nothing it cannot, or would hold slopes and nothing else (and is then put down to the part), so that a box round a part on its
  // flat levels takes them as it did before slopes were found, as a click does (`slopesYield`).
  if (step.task.type === "pocket") {
    const slope = (id: number) => design.regions.find((r) => r.id === id)?.feature?.kind === "surface";
    const slopes = found.model.filter(slope);
    const all = [...step.regionIds, ...found.model];
    const keeps = clearsOf(step) === "part" ? downToPartShapes({ regionIds: all }, design) : all.every(slope);
    if (slopes.length > 0 && !keeps) {
      leave("slope", slopes.length);
      found.model = found.model.filter((id) => !slopes.includes(id));
    }
  }
  const added = [...found.model, ...found.drawn];
  // An outline the step has in part, its levels picked one by one, is made whole, as by a click with Shift on its line.
  const { levels } = stepPicked(step);
  const made = Object.keys(levels).map(Number).filter((id) => boxed.has(id) && can(id) && has.has(id));
  if (added.length === 0 && made.length === 0) {
    if (left.size === 0 && uncut > 0) leave("uncut", uncut);
    return { step, left: leftWords(left) };
  }
  const chosen = added.length === 0 ? { step } : withShapesChosen({ ...step, regionIds: [...step.regionIds, ...added] }, design, step);
  if ("refused" in chosen) return { step, left: chosen.refused };
  return { step: made.length === 0 ? chosen.step : withLevels(chosen.step, whole(levels, new Set(made))), left: leftWords(left) };
}
