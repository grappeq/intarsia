// What an agent's commands know of a step of grooves: the list of a part's grooves (`model_faces`), `task.picked` by their places in
// that list in step_add and step_update, and those places read back. A step keeps a point of each groove, never an id. What a pick and
// "all alike" do is the page's (`clickGroove`, `withAllGrooves`).

import type { GrooveList, GroovesStep, PlacedModel, Project, Step } from "../core/types";
import { along, clickGroove, grooveRow, groovesWords, noGrooveWords, pickedGrooves, withAllGrooves, type P3 } from "../model/grooves";
import { grooveLists } from "../model/live";
import { NEEDS_THE_AXIS, partRefused } from "../model/turningNew";

type Refuse = (code: "not_found" | "invalid_input" | "failed", text: string) => Error;

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;

/** The grooves of a part as model_faces says them, beside its faces. */
export function grooveRows(list: GrooveList) {
  return {
    grooves: list.grooves.map((g, id) => ({ id, from: r3(g.from), to: r3(g.to), length: r3(g.length), width: r3(g.width), depth: r3(g.depth), kind: g.alike, ...(list.threads.some((t) => t.grooves.includes(id)) ? { looksLikeThread: true } : {}) })),
    ...(list.cannot.length > 0 ? { notCut: list.cannot.map((one) => ({ from: r3(one.from), to: r3(one.to), why: one.why })) } : {}),
  };
}

type StepInput = { task?: Record<string, unknown> };

/**
 * A step_add's or step_update's input for a step of grooves with `task.picked`, given by ids, made what the step keeps, and
 * `task.addAllAlike` done. A new step with none picked of a part with no groove is refused, as by the page's button. `step` is the
 * step before the call.
 */
export async function groovesGiven<I extends StepInput>(input: I, step: Step, project: Project, refuse: Refuse): Promise<I> {
  const task = step.task as GroovesStep;
  const added = !project.steps.some((one) => one.id === step.id);
  const { picked, addAllAlike, ...rest } = input.task ?? {};
  // Off is said by leaving it out, as the page keeps it.
  if (rest.twice === false) rest.twice = null;
  if (picked !== undefined && !(Array.isArray(picked) && picked.every((id) => Number.isInteger(id))))
    throw refuse("invalid_input", "task.picked is a list of groove ids, as model_faces lists them.");
  if (addAllAlike !== undefined && typeof addAllAlike !== "boolean") throw refuse("invalid_input", "task.addAllAlike is true or false.");
  const asked = picked !== undefined || addAllAlike === true;
  const same = { ...input, ...(input.task ? { task: rest } : {}) };
  if (!asked && !added) return same;

  if (project.base.held !== "axis") throw refuse("invalid_input", NEEDS_THE_AXIS);
  const of = rest.model ?? task.model;
  const gone = partRefused(project, of);
  if (gone) throw refuse("invalid_input", gone);
  const model = project.design!.models!.find((one) => one.id === of)!;
  const answer = await grooveLists.ask(project, model);
  if ("refused" in answer) {
    if (asked) throw refuse("invalid_input", answer.refused);
    return same;
  }
  const { list } = answer;
  if (!asked) {
    if (list.grooves.length === 0) throw refuse("invalid_input", noGrooveWords(project, model, list));
    return same;
  }

  // Picked grooves are the part's own: another part starts with none.
  let next: P3[] = model.id === task.model ? task.picked : [];
  if (picked !== undefined) {
    const ids = [...new Set(picked as number[])];
    next = [];
    for (const id of ids) {
      if (!list.grooves[id])
        throw refuse("invalid_input", `${id} is no groove of "${model.name}", ${list.grooves.length === 0 ? "which has none" : `whose grooves are 0 to ${list.grooves.length - 1}`}: model_faces lists them.`);
      const clicked = clickGroove(list, next, id);
      if ("refused" in clicked) throw refuse("invalid_input", `Grooves ${ids[0]} and ${id} are of two kinds, and one step holds one kind: add a step for each.`);
      next = clicked.picked;
    }
  }
  if (addAllAlike) {
    if (pickedGrooves(list, next).length === 0)
      throw refuse("invalid_input", next.length === 0 ? "addAllAlike goes by the groove picked last, and none is picked: give task.picked with it." : "No picked groove is there as the part is read now: give task.picked anew.");
    next = withAllGrooves(list, next);
  }
  return { ...input, task: { ...rest, picked: next } };
}

/** A step as an agent is told of it, a step of grooves with its picked grooves by their ids; `stale` where some are gone. */
export async function withPickedGrooves<D extends { id: string }>(described: D, project: Project): Promise<D> {
  const task = project.steps.find((one) => one.id === described.id)?.task;
  if (task?.type !== "grooves") return described;
  const model: PlacedModel | undefined = project.design?.models?.find((one) => one.id === task.model);
  const answer = model ? await grooveLists.ask(project, model) : { refused: "The part of this step is not in the drawing." };
  let said: object;
  if ("refused" in answer) said = { picked: undefined, pickedCount: task.picked.length, stale: answer.refused };
  else {
    const { count, gone, from, to } = grooveRow(answer.list, task.picked);
    said = {
      picked: pickedGrooves(answer.list, task.picked),
      ...(count > 0 ? { said: `${groovesWords(count)}, from ${along(from!)} to ${along(to!)} mm` } : {}),
      ...(gone > 0 ? { stale: `${gone === 1 ? "1 picked groove is" : `${gone} picked grooves are`} not there any more: pick the grooves again.` } : {}),
    };
  }
  return { ...described, task: { ...(described as unknown as { task: object }).task, ...said } };
}
