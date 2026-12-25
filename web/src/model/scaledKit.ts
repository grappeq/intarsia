// For tests only: a STEP part made by the reader's own modelling calls at any size, read as the app reads it, and a project with it
// in the page's own store, over the core. The tests that use it load the core and hand it in.

import type { OcctKernel, ShapeHandle } from "occt-wasm";
import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import type { Face, FoundShape, PlacedModel, Project, Step, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { anglesAsked, withAnglesFound } from "./angleShapes";
import { bodyRange, rangeOf } from "./bodies";
import { facesAsked } from "./facesUp";
import { partInRange } from "./faces";
import { withFeatures } from "./features";
import type { Found } from "./notes";
import { createParts, MissingModel } from "./parts";
import type { ReadPart } from "./reader";
import { ANGLE } from "./reader";
import { readStep } from "./readStep";
import { readScaled, type PartOf } from "./scaledPart";
import type { Scaling } from "./scalePart";
import { faceOfShape } from "./shapeFaces";
import { projectForFaces, withFacesFound } from "./undersides";

export type Wasm = typeof import("../wasm/inlay_wasm");

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 0.8, stepdown: 3 };
export const TOOLS = [
  { id: "m", name: "2 mm", kind: "flat_end", diameter: 2, shankDiameter: 2, flutes: 2, fluteLength: 60, cutting: [row] },
  { id: "l", name: "6 mm", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, fluteLength: 60, cutting: [{ ...row, stepover: 3, stepdown: 6 }] },
  { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 60, cutting: [row] },
  { id: "v", name: "V 90", kind: "v_bit", diameter: 12, tipDiameter: 0, tipAngle: 90, shankDiameter: 6, flutes: 2, fluteLength: 12, cutting: [row] },
] as unknown as Tool[];

/**
 * The part drawn `s` times as large, each of its lengths so many times as long: a plate 40 by 30 and 10 thick, away from the file's
 * origin, with a pocket whose corners are round, a drill's hole 4 wide with a pointed bottom, a counterbored hole right through, a
 * round recess with a slanted wall, a bevel along one top edge and a rounding along another, and a pocket in its underside. With
 * `two`, a second body beside it, a smaller plate with a hole.
 */
export function partFile(k: OcctKernel, s: number, two = false): Uint8Array {
  const [x0, y0, z0] = [7, -3, 5];
  const box = (a: number, b: number, c: number, d: number, e: number, f: number) => k.makeBoxFromCorners({ x: (a + x0) * s, y: (b + y0) * s, z: (c + z0) * s }, { x: (d + x0) * s, y: (e + y0) * s, z: (f + z0) * s });
  const at = (shape: ShapeHandle, x: number, y: number, z: number) => k.translate(shape, (x + x0) * s, (y + y0) * s, (z + z0) * s);
  const cyl = (x: number, y: number, from: number, to: number, r: number) => at(k.makeCylinder(r * s, (to - from) * s), x, y, from);
  const solid = (shape: ShapeHandle) => k.getSubShapes(shape, "solid")[0];
  const near = (a: number, b: number) => Math.abs(a - b) < 1e-6 * s;
  const edges = (of: ShapeHandle, test: (p: { x: number; y: number; z: number }) => boolean) =>
    k.getSubShapes(of, "edge").filter((edge) => {
      const ends = k.getSubShapes(edge, "vertex").map((v) => k.vertexPosition(v));
      return ends.length > 1 && ends.every((p) => test({ x: p.x / s - x0, y: p.y / s - y0, z: p.z / s - z0 }));
    });
  let part = box(0, 0, 0, 40, 30, 10);
  let pocket = solid(box(5, 14, 6, 21, 25, 12));
  pocket = solid(k.fillet(pocket, edges(pocket, (p) => (near(p.x * s, 5 * s) || near(p.x * s, 21 * s)) && true).filter((e) => k.getSubShapes(e, "vertex").map((v) => k.vertexPosition(v)).every((p, _i, all) => near(p.x, all[0].x) && near(p.y, all[0].y))), 2.5 * s));
  part = solid(k.cut(part, pocket));
  const point = 2 / Math.tan((59 * Math.PI) / 180);
  part = solid(k.cut(part, cyl(12, 7, 4, 12, 2)));
  part = solid(k.cut(part, at(k.makeCone(0, 2 * s, point * s), 12, 7, 4 - point)));
  part = solid(k.cut(part, cyl(30, 8, 7, 12, 3.5)));
  part = solid(k.cut(part, cyl(30, 8, -1, 12, 1.5)));
  part = solid(k.cut(part, at(k.makeCone(3 * s, 5 * s, 4 * s), 30, 21, 6)));
  part = solid(k.cut(part, box(20, 12, -1, 27, 24, 2.5)));
  part = solid(k.chamfer(part, edges(part, (p) => near(p.z * s, 10 * s) && near(p.y * s, 0)), 1.5 * s));
  part = solid(k.fillet(part, edges(part, (p) => near(p.z * s, 10 * s) && near(p.x * s, 40 * s)), 2 * s));
  if (two) part = k.makeCompound([part, solid(k.cut(box(46, 2, 1, 62, 24, 9), cyl(54, 11, 4, 12, 2)))]);
  const step = k.exportStep(part);
  k.releaseAll();
  return new TextEncoder().encode(step);
}

/** A stock with a little of it round and over the part drawn `s` times as large, and where the part lies in it. */
export const stockOf = (s: number): [number, number, number] => [40 * s + 30, 30 * s + 30, 10 * s + 8];
export const AT: [number, number] = [15, 15];

/** The steps of the part drawn `s` times as large: a pocket of its outline, its drill's hole, round it, its bevel, and a pocket of its underside. */
export async function cutSteps(app: Opened, s: number) {
  const mill = s > 2 ? "l" : "m";
  const regions = () => app.regions().filter((r) => r.feature && !r.feature.lost);
  const outline = (face: Face) => regions().find((r) => r.feature!.kind === "outline" && faceOfShape(r.feature!) === face)!.id;
  await app.add("pocket", "pocket", [outline("top")], { clearingToolIds: [mill] });
  await app.add("drill", "drill", [regions().find((r) => typeof r.feature!.hole?.tip === "number")!.id], { toolId: "d" });
  await app.add("contour", "contour", [outline("top")], { toolId: mill });
  await app.add("bevel", "chamfer", [regions().find((r) => r.feature!.edge?.angle)!.id], { toolId: "v" });
  await app.turnOver();
  await app.add("under", "pocket", [outline("bottom")], { clearingToolIds: [mill] });
}

/** How near two numbers of a drawing are the same, mm: a key is of hundredths. */
export const NEAR = 0.011;

/** The two texts with the numbers in them apart: what else they say must be the same, and each number within `within` of the other's. */
export function textsApart(a: string, b: string, within: number): string | null {
  const [mine, theirs] = [a.split("\n"), b.split("\n")];
  if (mine.length !== theirs.length) return `${mine.length} lines, not ${theirs.length}`;
  const number = /-?\d+(\.\d+)?/g;
  for (const [i, line] of mine.entries()) {
    if (line === theirs[i]) continue;
    const [m, t] = [line.match(number) ?? [], theirs[i].match(number) ?? []];
    if (line.replace(number, "?") !== theirs[i].replace(number, "?") || m.some((v, j) => !(Math.abs(Number(v) - Number(t[j])) <= within))) return `line ${i + 1}: ${line} | ${theirs[i]}`;
  }
  return null;
}

/** Where a file's fed moves go: the least and the most of X, Y and Z, and how long they are together, its arcs by their chords, mm. */
export function movesOf(gcode: string): { box: number[]; length: number } {
  const [box, at] = [[Infinity, Infinity, Infinity, -Infinity, -Infinity, -Infinity], [0, 0, 0]];
  let [mode, length] = [0, 0];
  for (const line of gcode.split("\n")) {
    const words = line.replace(/\(.*?\)|;.*/g, "");
    const g = words.match(/\bG0?([0-3])\b/);
    if (g) mode = Number(g[1]);
    const was = [...at];
    ["X", "Y", "Z"].forEach((axis, i) => {
      const said = words.match(new RegExp(`${axis}(-?[\\d.]+)`));
      if (said) at[i] = Number(said[1]);
    });
    if (mode === 0 || at.every((v, i) => v === was[i])) continue;
    length += Math.hypot(...at.map((v, i) => v - was[i]));
    at.forEach((v, i) => ([box[i], box[i + 3]] = [Math.min(box[i], v), Math.max(box[i + 3], v)]));
  }
  return { box, length };
}

/** How two files differ in how far their moves go, or null. Where a ring begins hangs on how the file was drawn, so not their order. */
export function movesApart(a: string, b: string): string | null {
  const [mine, theirs] = [movesOf(a), movesOf(b)];
  const off = Math.max(...mine.box.map((v, i) => Math.abs(v - theirs.box[i])));
  if (!(off < 0.0021)) return `the moves reach ${mine.box}, not ${theirs.box}`;
  return Math.abs(mine.length / theirs.length - 1) < 0.002 ? null : `the moves are ${mine.length} mm long, not ${theirs.length}`;
}

/** How many numbers of two lists of as many are apart by more than `within`, nothing being only as nothing. */
export function apart(a: ArrayLike<number>, b: ArrayLike<number>, within = 0): number {
  if (a.length !== b.length) return Infinity;
  let count = 0;
  for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i]) && !(Math.abs(a[i] - b[i]) <= within)) count++;
  return count;
}

/** An app with STEP files at hand, by the digit their fingerprints are made of. `files` and `parts`, those read already, may be added to. */
export function makeWorld(wasm: Wasm, k: OcctKernel, files: Record<string, Uint8Array>, parts: Record<string, ReadPart> = {}) {
  const buffer = (bytes: Uint8Array) => bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  const read = readScaled(async (bytes, deflection) => {
    const part = readStep(k, buffer(bytes), { deflection, angle: ANGLE });
    k.releaseAll();
    return part;
  });
  const kept = createParts(read, async (fingerprint) => files[fingerprint[0]]);
  const partOf = async (of: PartOf): Promise<ReadPart> => parts[of.fingerprint[0]] ?? kept(of);
  const faceOf = (part: ReadPart, model: PlacedModel, project: Project, face: Face): Found => {
    const handed = partInRange(part, bodyRange(part, model.body)).part;
    return JSON.parse(wasm.modelFeaturesOfFace(handed.triangles, JSON.stringify(model), JSON.stringify(handed.faces ?? null), JSON.stringify(projectForFaces(project)), face));
  };
  const angleOf = (part: ReadPart, model: PlacedModel, project: Project, angle: number): Found => {
    const handed = partInRange(part, bodyRange(part, model.body)).part;
    return JSON.parse(wasm.modelFeaturesOfAngle(handed.triangles, JSON.stringify(model), JSON.stringify(handed.faces ?? null), JSON.stringify(projectForFaces(project)), angle));
  };
  /** The shapes the app has of a part of `project`, of each face and angle its list asks for, as `featuresBoth` in live.ts. */
  const find = async (part: ReadPart, model: PlacedModel, project: Project): Promise<Found> => {
    const faces = await withFacesFound(faceOf(part, model, project, "top"), facesAsked(project).map((face) => [face, async () => faceOf(part, model, project, face)] as const), project.base.held === "axis");
    return withAnglesFound(faces, anglesAsked(project).map((angle) => [angle, async () => angleOf(part, model, project, angle)] as const));
  };

  /** The core with every part the project is built from and checked against, each of its size, as the worker gives them. */
  const give = async (project: Project) => {
    const text = JSON.stringify(project);
    const models = project.design?.models ?? [];
    const mine = async (of: PlacedModel) => {
      const part = await partOf(of);
      return rangeOf(part.triangles, bodyRange(part, of.body));
    };
    for (const id of JSON.parse(wasm.buildPartsLacking(text)) as number[]) wasm.buildPartKeep(await mine(models.find((m) => m.id === id)!), JSON.stringify(models.find((m) => m.id === id)));
    for (const id of JSON.parse(wasm.modelMapsLacking(text)) as number[]) wasm.modelMap(await mine(models.find((m) => m.id === id)!), JSON.stringify(models.find((m) => m.id === id)), text);
  };
  /** The files of the steps of a project, built twice: the same each time, or it throws. Null and why for a step without a file. */
  const built = async (project: Project): Promise<Record<string, string | { none: string }>> => {
    await give(project);
    const once = (id: string): string | { none: string } => {
      try {
        return JSON.parse(wasm.exportSteps(JSON.stringify(project), JSON.stringify([id]))).gcode;
      } catch (error) {
        return { none: String((error as { message?: string }).message ?? error) };
      }
    };
    const out: Record<string, string | { none: string }> = {};
    for (const step of project.steps.filter((s) => s.task.type !== "turn")) {
      out[step.name] = once(step.id);
      if (JSON.stringify(once(step.id)) !== JSON.stringify(out[step.name])) throw new Error(`"${step.name}" is another file the second time`);
    }
    return out;
  };
  /** What the stock is after each step, and how far it is from the part, as the worker works it out. */
  const timeline = async (project: Project) => {
    await give(project);
    const line = wasm.stockTimeline(JSON.stringify(project));
    try {
      // The steps' ids are made anew for each project: their names say the same.
      const info = project.steps.reduce((text, step) => text.replaceAll(step.id, step.name), line.info);
      return { info, heights: project.steps.map((_, i) => line.heights(i + 1)), against: project.steps.map((_, i) => line.against(i + 1)), kinds: project.steps.map((_, i) => line.againstKinds(i + 1)) };
    } finally {
      line.free();
    }
  };

  /** A project with a part of file `digit` placed as `extra` says, its shapes in the drawing, in the page's own store. */
  async function open(digit: string, extra: Partial<PlacedModel> = {}, stock: [number, number, number] = [260, 220, 60]) {
    const of: PartOf = { fingerprint: digit.repeat(64), scale: extra.scale };
    const part = await partOf(of);
    const first: PlacedModel = { id: 1, fingerprint: of.fingerprint, name: "plate.step", up: "+z", at: [60, 50], size: part.size, ...extra };
    const triangles = rangeOf(part.triangles, bodyRange(part, first.body));
    // Its size as it stands, by the core.
    const model: PlacedModel = JSON.parse(wasm.modelRefitted(JSON.stringify(first), triangles, triangles));
    let project: Project = { ...newProject("Scaled"), base: { thickness: stock[2], material: "hardwood" }, design: { sourceName: "", width: stock[0], height: stock[1], scale: 1, mirror: false, regions: [], models: [model] } };
    project = { ...project, design: withFeatures(project.design!, 1, (await find(part, model, project)).shapes, []) };
    let state: AppState = { ...initial, ready: true, tools: TOOLS, machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP, project };
    const send = (action: Action) => void (state = reducer(state, action));
    const host: Host = { state: () => state, preview: (action) => reducer(state, action), apply: async (action) => (send(action), state) };
    const written = { changes: 0 };
    const change = async (update: (p: Project) => Project) => {
      const was = state.project;
      send({ type: "editDrawing", update });
      if (state.project !== was) written.changes++;
      return state.project;
    };
    const to: Scaling = {
      partOf: (one) => partOf(one).catch((error: unknown) => {
        if (error instanceof MissingModel) return undefined;
        throw error;
      }),
      scaled: async (placed, before, after, scale, about, stands) =>
        JSON.parse(wasm.modelScaled(rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, placed.body)), JSON.stringify(placed), scale, JSON.stringify(about), stands)),
      features: (one, placed) => find(one, placed, state.project),
      match: async (p, old, found, before, after, from, till) =>
        JSON.parse(wasm.matchScaled(JSON.stringify(projectForFaces(p)), JSON.stringify(old), JSON.stringify(found), JSON.stringify(before), JSON.stringify(after), JSON.stringify(from), JSON.stringify(till))),
      project: () => state.project,
      change,
    };
    return {
      to,
      written,
      send,
      now: () => state.project,
      model: () => state.project.design!.models![0],
      regions: () => state.project.design!.regions,
      /** Adds a step on the shapes, as an agent does; gives its name. */
      add: async (name: string, type: string, shapes: number[], task: object) => {
        const had = new Set(state.project.steps.map((s) => s.id));
        await runCommand("step_add", { type, shapeIds: shapes, task }, host);
        const id = state.project.steps.find((s) => !had.has(s.id))!.id;
        send({ type: "updateProject", update: (p) => ({ ...p, steps: p.steps.map((s) => (s.id === id ? { ...s, name } : s)) }) });
      },
      /** Turns the material over, and has the part's underside in the drawing. */
      turnOver: async () => {
        send({ type: "updateProject", update: (p) => ({ ...p, steps: [...p.steps, { id: "over", name: "over", material: "hardwood", regionIds: [], task: { type: "turn", about: "x", angle: 180 } } as Step] }) });
        const [mine] = state.project.design!.models!;
        const { shapes } = await find(await partOf(mine), mine, state.project);
        send({ type: "updateProject", update: (p) => ({ ...p, design: withFeatures(p.design!, 1, shapes, p.steps) }) });
      },
      /** The shapes the core finds now of the part, for the project as it is. */
      anew: async (): Promise<FoundShape[]> => (await find(await partOf(state.project.design!.models![0]), state.project.design!.models![0], state.project)).shapes,
      undo: () => send({ type: "undoDrawing" }),
    };
  }
  return { partOf, find, open, built, timeline, faceOf };
}
export type Opened = Awaited<ReturnType<ReturnType<typeof makeWorld>["open"]>>;
