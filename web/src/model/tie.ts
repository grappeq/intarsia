// A step tied to the model: a pocket, contour, chamfer or drilling on a
// part's shapes, which cuts each from the top to the floor the model gives
// it. What is chosen into a step decides whether it is tied: a part's
// shapes tie it, drawn shapes untie it, and the two are never in one step;
// an inlay is for drawn shapes. Free of the window and the core, so that it
// can be tested.

import type { Design, DesignRegion, FromModel, Step, Task } from "../core/types";
import coreValues from "../core/core-values.json";
import { heldByPart } from "../state/arrange";

/** The kinds of step that can take their heights from the model. */
export const TIEABLE = ["pocket", "contour", "chamfer", "drill", "thread", "finish"] as const;
type Tieable = Extract<Task, { type: (typeof TIEABLE)[number] }>;

/** True for a pocket, a contour, a chamfer or a drilling: the steps that can take their heights from the model. */
export function canTie(task: Task): task is Tieable {
  return (TIEABLE as readonly string[]).includes(task.type);
}

/** How the step takes its heights from the model, or undefined for a step cut to its own numbers. */
export function tieOf(step: Pick<Step, "task">): FromModel | undefined {
  return canTie(step.task) ? step.task.fromModel : undefined;
}

/** True for a step tied to the model. */
export const isTied = (step: Pick<Step, "task">): boolean => tieOf(step) !== undefined;

/** How far round a part's outline a Pocket on it clears when the step says nothing, mm: `FromModel::MARGIN` in the core. */
export const MARGIN: number = coreValues.fromModel.margin.default;

/**
 * True for a tied step that takes a margin: a Pocket on a part's outline, and a Pocket or a Contour on an area open to the side
 * written before version 8, which a margin of 0 keeps within the part.
 */
export function takesMargin(step: Pick<Step, "task" | "regionIds">, design: Design | null | undefined): boolean {
  if (!isTied(step) || (step.task.type !== "pocket" && step.task.type !== "contour")) return false;
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  return step.regionIds.some((id) => {
    const feature = regions.get(id)?.feature;
    return (step.task.type === "pocket" && feature?.kind === "outline") || feature?.open !== undefined;
  });
}

/** The step tied to the model with these settings, or cut to its own numbers again with none. Only a step that can be tied is. */
export function withTie(step: Step, tie: FromModel | undefined): Step {
  if (!canTie(step.task)) return step;
  const { fromModel: _was, ...task } = step.task;
  return { ...step, task: (tie ? { ...task, fromModel: tie } : task) as Task };
}

/** What a shape is, to a step: a part's, one of a part that is gone, which no step cuts, or drawn. */
export type ShapeIs = "model" | "orphan" | "drawn";

/** Tells what each shape of the drawing is. */
export function shapeKinds(design: Design): (region: DesignRegion) => ShapeIs {
  const held = heldByPart(design);
  return (region) => (held(region) ? "model" : region.feature !== undefined ? "orphan" : "drawn");
}

/** What is said when a part's shapes and drawn shapes would be in one step. */
export const MIXED = "The part's shapes and drawn shapes: not in one operation.";

/** What is said when a drawn shape would go into a step that finishes to the model: the core's words. */
export const FINISH_PARTS_ONLY = "Finishing to the model goes over a part's shapes: choose the part's outline, or its sloped or curved faces.";

/** A shape chosen into a step: the step as it then is, or why it is not taken, in a line. */
export type Chosen = { step: Step } | { refused: string };

/**
 * A click on shape `id` while `step` is open: a shape the step has is taken out, and any other is put in. A part's shape put into
 * an empty pocket, contour, chamfer or drilling ties it to the model; a drawn shape put into a tied step that is empty unties it.
 * Refused: a part's shape and a drawn shape in one step, either way; a part's shape in an inlay; a shape that is lost from its
 * part, or of a part that is no longer in the drawing. A step that is tied stays tied when its last shape is taken out, with its
 * settings, until the next shape chosen says otherwise. A step made before this that holds a part's shapes and is not tied stays
 * untied: it is offered to be tied (`tieOffered`).
 */
export function chooseShape(step: Step, design: Design, id: number): Chosen {
  const region = design.regions.find((r) => r.id === id);
  if (!region) return { step };
  if (step.regionIds.includes(id)) return { step: withSlopesGone({ ...step, regionIds: step.regionIds.filter((r) => r !== id) }, design, step.regionIds) };
  const kind = shapeKinds(design);
  const is = kind(region);
  if (is === "orphan") return { refused: `Shape ${id}: its part is no longer in the drawing.` };
  const others = design.regions.filter((r) => step.regionIds.includes(r.id)).map(kind);
  const regionIds = [...step.regionIds, id];
  if (is === "model") {
    if (region.feature?.lost) return { refused: `Shape ${id} is lost: the part as it stands has no such shape.` };
    if (isInlayTask(step.task)) return { refused: `Shape ${id} is the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock.` };
    if (!canTie(step.task)) return { step: { ...step, regionIds } };
    if (others.includes("drawn")) return { refused: MIXED };
    // The first shape ties the step; one made before this, on a part's shapes and not tied, stays as it is.
    const tie = tieOf(step) ?? (others.includes("model") ? undefined : {});
    return { step: withSlopesDown(withTie({ ...step, regionIds }, tie), design, step.regionIds) };
  }
  if (step.task.type === "finish") return { refused: FINISH_PARTS_ONLY };
  if (canTie(step.task) && others.includes("model")) return { refused: MIXED };
  // A drawn shape unties a tied step that has no shapes.
  return { step: withTie({ ...step, regionIds }, undefined) };
}

/**
 * A step made, or given its shapes, from shapes chosen all at once, as from the shapes selected or by an agent: tied to the model
 * when they are a part's, keeping the settings it has; untied when they are drawn; as it is when it has none. Refused as
 * `chooseShape` refuses. By the same rule as `chooseShape`: a step made before this, `was`, that holds a part's shapes and is not
 * tied stays untied, and is offered to be tied.
 */
export function withShapesChosen(step: Step, design: Design | null, was?: Step): Chosen {
  if (!design) return { step };
  const kind = shapeKinds(design);
  const regions = design.regions.filter((r) => step.regionIds.includes(r.id));
  const ids = (is: ShapeIs) => regions.filter((r) => kind(r) === is).map((r) => r.id);
  const [models, orphans, drawn] = [ids("model"), ids("orphan"), ids("drawn")];
  if (orphans.length > 0) return { refused: `${named(orphans)}: ${orphans.length === 1 ? "its" : "their"} part is no longer in the drawing.` };
  const lost = regions.filter((r) => kind(r) === "model" && r.feature?.lost).map((r) => r.id);
  if (lost.length > 0) return { refused: `${named(lost)} ${lost.length === 1 ? "is" : "are"} lost: the part as it stands has no such shape.` };
  if (models.length > 0 && isInlayTask(step.task)) return { refused: `${named(models)} ${models.length === 1 ? "is" : "are"} the part's: an inlay is for drawn shapes. Draw it over the part, as on any stock.` };
  if (!canTie(step.task)) return { step };
  if (step.task.type === "finish" && drawn.length > 0) return { refused: FINISH_PARTS_ONLY };
  if (models.length > 0 && drawn.length > 0) return { refused: MIXED };
  const before = was && design ? design.regions.filter((r) => was.regionIds.includes(r.id)) : [];
  const untiedOnPart = was !== undefined && !isTied(was) && before.some((r) => kind(r) === "model");
  if (models.length > 0) return { step: withSlopesDown(withTie(step, tieOf(step) ?? (untiedOnPart ? undefined : {})), design, was?.regionIds ?? []) };
  if (drawn.length > 0) return { step: withTie(step, undefined) };
  return { step };
}

/** The kinds of a part's shape a pocket clears down to the part: its outline and its slopes (kind `surface`). */
const DOWN_TO_PART: readonly string[] = ["outline", "surface"];

/** Whether a step has shapes, every one of them a part's outline or one of its slopes: what a pocket clears down to the part. */
export function downToPartShapes(step: Pick<Step, "regionIds">, design: Pick<Design, "regions"> | null | undefined): boolean {
  if (step.regionIds.length === 0) return false;
  const regions = new Map((design?.regions ?? []).map((r) => [r.id, r]));
  return step.regionIds.every((id) => DOWN_TO_PART.includes(regions.get(id)?.feature?.kind ?? ""));
}

/**
 * A pocket tied to a part as it is once shapes are put in, `had` being the shapes it held before: cleared down to the part
 * (`toModel: {}`) where a slope was just put in, it was not yet, and it holds slopes and nothing else, for a slope is cut down to the
 * part only. A pocket that holds anything on its flat levels is never switched by it: there a slope gives way to what is under it
 * (`givesWay`), and the user chooses "Down to the part" first. Any other step as it is.
 */
export function withSlopesDown(step: Step, design: Pick<Design, "regions">, had: readonly number[]): Step {
  const tie = tieOf(step);
  if (step.task.type !== "pocket" || !tie || tie.toModel !== undefined) return step;
  const slope = (id: number) => design.regions.find((r) => r.id === id)?.feature?.kind === "surface";
  if (!step.regionIds.some((id) => !had.includes(id) && slope(id)) || !step.regionIds.every(slope)) return step;
  return withTie(step, { ...tie, toModel: {} });
}

/**
 * A pocket as it is once shapes are taken out, `had` being those it held: where its last slope went and it holds no outline, its
 * "down to the part" goes too if it has none of its numbers (`toModel: {}`, as `withSlopesDown` sets it), so that an area clicked
 * in next is not refused for it. One with numbers typed, or with an outline left, keeps it. Any other step as it is.
 */
export function withSlopesGone(step: Step, design: Pick<Design, "regions">, had: readonly number[]): Step {
  const tie = tieOf(step);
  if (step.task.type !== "pocket" || !tie?.toModel || Object.keys(tie.toModel).length > 0) return step;
  const kind = (id: number) => design.regions.find((r) => r.id === id)?.feature?.kind;
  if (!had.some((id) => kind(id) === "surface") || step.regionIds.some((id) => kind(id) === "surface" || kind(id) === "outline")) return step;
  const { toModel: _gone, ...rest } = tie;
  return withTie(step, rest);
}

/** True for a step made before steps were tied that holds only a part's shapes, cut to its typed numbers: it is offered to take its heights from the model. */
export function tieOffered(step: Step, design: Design | null): boolean {
  if (!design || !canTie(step.task) || isTied(step) || step.regionIds.length === 0) return false;
  const kind = shapeKinds(design);
  const regions = design.regions.filter((r) => step.regionIds.includes(r.id));
  return regions.length === step.regionIds.length && regions.every((r) => kind(r) === "model" && !r.feature?.lost);
}

/** The ids of the step's shapes that are lost from their part, in the step's order. */
export function lostShapes(step: Pick<Step, "regionIds">, design: Design | null): number[] {
  const lost = new Set((design?.regions ?? []).filter((r) => r.feature?.lost).map((r) => r.id));
  return step.regionIds.filter((id) => lost.has(id));
}

/** The step without its lost shapes. */
export function withoutLost(step: Step, design: Design | null): Step {
  const lost = new Set(lostShapes(step, design));
  return lost.size === 0 ? step : { ...step, regionIds: step.regionIds.filter((id) => !lost.has(id)) };
}

const named = (list: number[]) => (list.length === 1 ? `Shape ${list[0]}` : `Shapes ${list.join(", ")}`);

/**
 * The step's shapes of a part that go right through the stock: its outline and ways through, where the part stands on the bottom.
 * With the stock's `thickness`, a shape with a depth typed goes through where that depth is at the thickness or past it, whatever
 * the part has.
 */
export function throughShapes(step: Pick<Step, "regionIds" | "task">, design: Design | null, thickness?: number): number[] {
  if (!design) return [];
  const kind = shapeKinds(design);
  const typed = thickness === undefined ? {} : (tieOf(step)?.depths ?? {});
  const through = new Set(
    design.regions
      .filter((r) => kind(r) === "model")
      .filter((r) => {
        const depth = typed[String(r.id)];
        return depth !== undefined ? depth >= thickness! - 1e-6 : r.feature!.floor <= 1e-6;
      })
      .map((r) => r.id),
  );
  return step.regionIds.filter((id) => through.has(id));
}

/** What a contour's tool is called where it is one that cuts a groove to a depth and no way through the stock: a V-bit or a ball end mill. */
const GROOVERS: Record<string, string> = { v_bit: "a V-bit", ball_end: "a ball end mill" };

/**
 * Why a contour tied to the model cannot be cut with `tool`, in words, or null: a V-bit and a ball end mill do not cut right through
 * the stock, and a tied contour has no depth to give it instead. (The name keeps the V-bit it was made for.)
 */
export function vbitProblem(step: Step, design: Design | null, tool: { kind: string } | undefined, thickness?: number): string | null {
  const what = tool === undefined ? undefined : GROOVERS[tool.kind];
  if (step.task.type !== "contour" || !isTied(step) || what === undefined) return null;
  const through = throughShapes(step, design, thickness);
  if (through.length === 0) return null;
  const one = through.length === 1;
  return `${named(through)} ${one ? "goes" : "go"} right through the stock, which ${what} does not cut: choose an end mill, or take ${one ? "it" : "them"} out.`;
}

/** What keeps a step from being cut, as far as the drawing says it, in a line, or null: shapes lost from their part, and shapes of a part that is gone. */
export function shapesProblem(step: Pick<Step, "regionIds">, design: Design | null): string | null {
  if (!design) return null;
  const kind = shapeKinds(design);
  const regions = design.regions.filter((r) => step.regionIds.includes(r.id));
  const orphans = regions.filter((r) => kind(r) === "orphan").map((r) => r.id);
  if (orphans.length > 0) return `${named(orphans)}: ${orphans.length === 1 ? "its" : "their"} part is no longer in the drawing. Take ${orphans.length === 1 ? "it" : "them"} out first.`;
  const lost = lostShapes(step, design);
  if (lost.length > 0) return `${named(lost)} ${lost.length === 1 ? "is" : "are"} lost from the part. Take ${lost.length === 1 ? "it" : "them"} out first.`;
  return null;
}

function isInlayTask(task: Task): boolean {
  return task.type === "vcarve" || task.type === "flat";
}
