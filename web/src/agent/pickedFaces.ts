// What an agent's commands know of a lathe profile on picked faces: the list of a part's faces (`model_faces`), `task.faces` by
// their ids in step_add and step_update, and the ids read back. A face's id is its place in the list; what the step keeps of it is
// the page's (`barFacesOfPart`), and an agent never gives it. The switch, the ridge and adding those alike are the panel's own.

import type { LatheFaces, LatheStep, PlacedModel, Project, Step } from "../core/types";
import { lastPicked, withAllAlike } from "../model/alikeFaces";
import { barFacesOfPart, cutChanged, faceOfPick, facesWords, type BarFace } from "../model/latheFaces";
import { grooveLists, meshes, partOf, pegLists } from "../model/live";
import { NEEDS_THE_AXIS, partRefused } from "../model/turningNew";
import type { Command } from "./commands";
import { groovesGiven, grooveRows, withPickedGrooves } from "./grooves";
import { barThreadGiven, pegsAndThreads, withBarThread } from "./barThread";
import { object } from "./schema";

type Refuse = (code: "not_found" | "invalid_input" | "failed", text: string) => Error;

const r3 = (n: number) => Math.round(n * 1000) / 1000 + 0;
const r1 = (n: number) => Math.round(n * 10) / 10 + 0;

interface Read {
  faces: BarFace[];
  /** The part's triangles as set in the stock. */
  mesh: Float32Array;
}

/** A placed part's faces, or in one line why there are none. */
async function read(project: Project, model: PlacedModel): Promise<Read | { why: string }> {
  try {
    const part = await partOf(model);
    await meshes.ask(model);
    const known = meshes.get(model);
    const mesh = known && "outlines" in known ? known.outlines : undefined;
    const got = barFacesOfPart(project, model, part, mesh && { triangles: mesh, at: [model.at[0], model.at[1], model.lift ?? 0] });
    if (got.faces && got.faces.length > 0) return { faces: got.faces, mesh: mesh! };
    return { why: got.why ?? `The faces of "${model.name}" could not be worked out.` };
  } catch (e) {
    return { why: `The faces of "${model.name}" could not be read: ${e instanceof Error ? e.message : String(e)}` };
  }
}

/** An angle from 0 to 360, a hair under 0 as 0: beside it on both sides are triangles that look the same way. */
const withinATurn = (angle: number): number => (angle < 0 ? (angle > -0.01 ? 0 : angle + 360) : angle);

/**
 * Which way a run of triangles looks, about the bar's axis, degrees: 0 up, 90 towards +Y, as the core counts it. One angle of a
 * flat face, from where to where of a curved one (going up in angle), "all round", or null where it looks along the bar.
 */
export function looks(mesh: Float32Array, first: number, count: number): { at: number } | { from: number; to: number } | "all round" | null {
  const angles: number[] = [];
  for (let i = first; i < first + count; i++) {
    const t = i * 9;
    const u = [mesh[t + 3] - mesh[t], mesh[t + 4] - mesh[t + 1], mesh[t + 5] - mesh[t + 2]];
    const v = [mesh[t + 6] - mesh[t], mesh[t + 7] - mesh[t + 1], mesh[t + 8] - mesh[t + 2]];
    const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    const long = Math.hypot(n[0], n[1], n[2]);
    if (long > 1e-12 && Math.hypot(n[1], n[2]) >= 0.0174 * long) angles.push(withinATurn((Math.atan2(n[1], n[2]) * 180) / Math.PI));
  }
  if (angles.length === 0) return null;
  angles.sort((a, b) => a - b);
  const apart = angles.filter((angle, i) => i === 0 || angle - angles[i - 1] > 0.01);
  // The face goes the other way round from the widest gap between its angles.
  const gaps = apart.map((angle, i) => (i > 0 ? angle - apart[i - 1] : 360 - apart[apart.length - 1] + angle));
  const after = gaps.reduce((widest, gap, i) => (gap > gaps[widest] ? i : widest), 0);
  const gap = gaps[after];
  // All round where that is no wider than those beside it, as the core takes it (`span_of`).
  const beside = (gaps[(after + 1) % gaps.length] + gaps[(after + gaps.length - 1) % gaps.length]) / 2;
  if (gaps.length > 2 && gap <= 1.5 * beside) return "all round";
  const from = apart[after];
  const turns = 360 - gap;
  return turns <= 0.05 ? { at: r1(from) % 360 } : { from: r1(from) % 360, to: r1((from + turns) % 360) };
}

/** Each face as model_faces lists it. `low` is the part's low end along the bar, in the mesh's own X. */
export function faceRows({ faces, mesh }: Read) {
  let low = Infinity;
  for (let i = 0; i < mesh.length; i += 3) low = Math.min(low, mesh[i]);
  return faces.map((face, id) => {
    const { first, count } = face.pick;
    let [from, to] = [Infinity, -Infinity];
    for (let i = first * 9; i < (first + count) * 9; i += 3) [from, to] = [Math.min(from, mesh[i]), Math.max(to, mesh[i])];
    const angle = face.along ? null : looks(mesh, first, count);
    return {
      id,
      kind: face.kind,
      area: r3(face.surface),
      ...(face.radius === undefined ? {} : { radius: r3(face.radius) }),
      ...(face.minor === undefined ? {} : { minorRadius: r3(face.minor) }),
      ...(face.reversed && face.kind !== "plane" ? { hollow: true } : {}),
      from: r3(from - low),
      to: r3(to - low),
      offAxis: r3(face.off),
      ...(angle === null ? { alongBar: true } : { looks: angle }),
    };
  });
}

const FACES_MOST = 400;

export function facesCommand(refuse: Refuse): Command {
  return {
    name: "model_faces",
    title: "List a part's faces, grooves, pegs and threads",
    description: `The faces, grooves, pegs and drawn threads of a part of a 3D model, to choose which a lathe profile (task.faces.picked), grooves (task.picked) or a thread on the bar (task.peg, task.drawn) cut in step_add or step_update, for a bar on the 4th axis. Each face: id (its place in this list), kind (plane, cylinder, cone, sphere, torus or other), area, mm², radius (and minorRadius of a torus) where it has one, hollow, from and to (where along the bar, mm from the part's low end, the one by the chuck), offAxis (how far the middle of the face lies from the bar's axis, mm; 0 for one round about it), looks (which way it looks about the axis with the bar as it first lay, degrees: 0 up, 90 towards +Y; { at } of a flat face, { from, to } of a curved one, going up in angle, or "all round"), or in its place alongBar true: it looks along the bar and cannot be picked. grooves: the grooves that wind round the part, each id (its place in that list), from and to, length, width, depth, mm, and kind: one step holds grooves of one kind. That list may not be complete, and may offer flats of a twisted bar. A groove with looksLikeThread true is one of a thread in threads. pegs: the stretches that are round and of one thickness, for a thread by its numbers: id, from, to, across, mm, and threads, the nearest thread of each table that has one; pegsRefused in place of pegs where they cannot be listed. threads: the threads drawn on the part: id, name where it is one of a table's, across, root, pitch, lead, mm, starts, hand, from, to, and grooves, the ids of its grooves. notCut: hollows that are not cut, and why; groovesRefused in place of grooves where they cannot be listed. A part from an STL file has no faces (noFaces says so) but may have grooves. At most ${FACES_MOST} faces are listed at a time: start gives the id to list from, and faceCount how many there are. Changes nothing.`,
    inputSchema: object({
      model: { type: "integer", description: "The part's model id, from project_get. Default: the only part of the drawing." },
      start: { type: "integer", minimum: 0, description: "The first id listed. Default 0." },
    }),
    readOnly: true,
    run: async (input, host) => {
      const project = host.state().project;
      if (project.base.held !== "axis") throw refuse("invalid_input", NEEDS_THE_AXIS);
      const models = project.design?.models ?? [];
      const model = input.model === undefined && models.length === 1 ? models[0] : models.find((one) => one.id === input.model);
      if (!model) throw refuse("not_found", input.model === undefined ? "Name the part in model: project_get lists the models." : `There is no model ${input.model}. project_get lists the models.`);
      const got = await read(project, model);
      const answer = await grooveLists.ask(project, model);
      const pegs = await pegLists.ask(project, model);
      if ("why" in got && "refused" in answer && "refused" in pegs) throw refuse("failed", got.why);
      const start = (input.start as number | undefined) ?? 0;
      return {
        model: model.id,
        name: model.name,
        ...("why" in got ? { faceCount: 0, faces: [], noFaces: got.why } : { faceCount: got.faces.length, faces: faceRows(got).slice(start, start + FACES_MOST) }),
        ...("list" in answer ? grooveRows(answer.list) : { groovesRefused: answer.refused }),
        ...pegsAndThreads(answer, pegs),
      };
    },
  };
}

type StepInput = { task?: Record<string, unknown> };

/**
 * A step_add's or step_update's input with its `task.faces`, given by ids, made what the step keeps, and with it the ridge the
 * panel's switch of **Cut** would set, unless the call names one. Any other input is as it was. `step` is the step before the call.
 */
export async function picksGiven<I extends StepInput>(input: I, step: Step, project: Project, refuse: Refuse): Promise<I> {
  // Grooves are picked by ids too.
  if (step.task.type === "grooves") return groovesGiven(input, step, project, refuse);
  if (step.task.type === "bar_thread") return barThreadGiven(input, step, project, refuse);
  const given = input.task?.faces;
  if (given === undefined || step.task.type !== "lathe") return input;
  const task = step.task;
  const switched = (picked: boolean) => (input.task!.ridge === undefined ? { ridge: cutChanged(task, picked).ridge } : {});
  const made = (faces: LatheFaces | null) => {
    const { ridge } = switched(faces !== null);
    return { ...input, task: { ...input.task, faces, ...(ridge === undefined ? {} : { ridge }) } };
  };
  if (given === null) return made(null);
  const said = 'task.faces is { moves, picked, addAllAlike }, or null for all round.';
  if (typeof given !== "object" || Array.isArray(given)) throw refuse("invalid_input", said);
  const { moves, picked, addAllAlike, ...other } = given as Record<string, unknown>;
  if (Object.keys(other).length > 0) throw refuse("invalid_input", `task.faces.${Object.keys(other)[0]} is not a setting. ${said}`);
  if (moves !== undefined && moves !== "along" && moves !== "round") throw refuse("invalid_input", 'task.faces.moves is "along" or "round".');
  if (picked !== undefined && !(Array.isArray(picked) && picked.every((id) => Number.isInteger(id))))
    throw refuse("invalid_input", "task.faces.picked is a list of face ids, as model_faces lists them.");
  if (addAllAlike !== undefined && typeof addAllAlike !== "boolean") throw refuse("invalid_input", "task.faces.addAllAlike is true or false.");

  const of = input.task!.model ?? task.model;
  const gone = partRefused(project, of);
  if (gone) throw refuse("invalid_input", gone);
  const model = project.design!.models!.find((one) => one.id === of)!;
  const got = await read(project, model);
  if ("why" in got) throw refuse("invalid_input", got.why);

  // Picked faces are the part's own: another part starts with none.
  let next = model.id === task.model ? (task.faces?.picked ?? []) : [];
  if (picked !== undefined)
    next = [...new Set(picked as number[])].map((id) => {
      const face = got.faces[id];
      if (!face) throw refuse("invalid_input", `${id} is no face of "${model.name}", whose faces are 0 to ${got.faces.length - 1}: model_faces lists them.`);
      if (face.along) throw refuse("invalid_input", `Face ${id} looks along the bar: no mill comes down on it with the bar turned.`);
      return face.pick;
    });
  if (addAllAlike) {
    if (lastPicked(got.faces, next) < 0)
      throw refuse("invalid_input", next.length === 0 ? "addAllAlike goes by the face picked last, and none is picked: give task.faces.picked with it." : "No picked face is as the part is read now: give task.faces.picked anew.");
    next = withAllAlike(got.faces, next);
  }
  return made({ moves: (moves as LatheFaces["moves"] | undefined) ?? task.faces?.moves ?? "along", picked: next });
}

/**
 * A step as an agent is told of it, with a lathe profile's picked faces by their ids in place of what the step keeps of them;
 * `stale` where one is not as the part is read now. Any other step is as it was.
 */
export async function withPicks<D extends { id: string }>(described: D, project: Project): Promise<D> {
  const task = project.steps.find((one) => one.id === described.id)?.task as LatheStep | undefined;
  if (task?.type !== "lathe" || !task.faces) return withBarThread(await withPickedGrooves(described, project), project);
  const { moves, picked } = task.faces;
  const model = project.design?.models?.find((one) => one.id === task.model);
  const got = model ? await read(project, model) : { why: "The part of this step is not in the drawing." };
  let faces: object;
  if ("why" in got) faces = { moves, pickedCount: picked.length, stale: got.why };
  else {
    const ids = picked.map((one) => faceOfPick(got.faces, one));
    const lost = ids.filter((id) => id < 0).length;
    faces = {
      moves,
      picked: ids.filter((id) => id >= 0),
      ...(picked.length > 0 ? { said: facesWords(got.faces, picked) } : {}),
      ...(lost > 0 ? { stale: `${lost === 1 ? "1 picked face is" : `${lost} picked faces are`} not as the part is read now: pick the faces again.` } : {}),
    };
  }
  return { ...described, task: { ...(described as unknown as { task: object }).task, faces } };
}
