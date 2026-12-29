// The picked faces of a lathe profile (`LatheFaces`): what each face of a placed part comes to for picking, the entry kept of a picked
// one, and the switch of the step between all round and picked faces. A face that is alike another: `alikeFaces.ts`. Free of the window.

import type { LatheStep, PickedFace, PlacedModel, Project } from "../core/types";
import { faceAt, facesOfMesh } from "./pickFace";
import type { FaceKind, PartFace, ReadPart } from "./reader";

/** The ridge a step on picked faces starts with, and the one a step all round does (`defaultInlay`), mm. */
export const RIDGE_FACES = 0.005;
export const RIDGE_ALL_ROUND = 0.02;

/** Why a face is not picked: the core's own rule (`LEANS`), a normal within 1° of the bar's own direction. */
export const LOOKS_ALONG = "This face looks along the bar: no mill comes down on it with the bar turned.";
const LEANS = 0.0174;

/** What the core allows a picked face to be off by (`lathe/faces/picked.rs`): its middle, mm, and its area, so many mm² and such a share. */
const MIDDLE = 0.02;
const AREA = [0.01, 0.001] as const;

type P3 = [number, number, number];

/** A face of a part as it is placed, for picking. */
export interface BarFace {
  kind: FaceKind;
  /** Of its surface, mm², and its radii, mm, and a cone's half angle, radians, as the reader gave them. */
  surface: number;
  radius?: number;
  minor?: number;
  semiAngle?: number;
  reversed: boolean;
  /** How far the middle of its triangles lies from the bar's axis, mm. */
  off: number;
  /** It looks along the bar all over: not to be picked. */
  along: boolean;
  /** What the step keeps of it when it is picked. */
  pick: PickedFace;
}

export interface BarFacesInput {
  /** The body's faces and its triangles in the axes of the file at the size placed, as `facesOfMesh` gives them. */
  faces: readonly PartFace[];
  file: Float32Array;
  /** The same triangles as they are set in the stock, the bar as it first lay (`meshes`), and where that mesh stands. */
  mesh: Float32Array;
  at: readonly [number, number, number];
  /** The bar's axis, which runs along X: its Y and Z in the stock. */
  axis: readonly [number, number];
}

/** A run of triangles' area, mm², and its middle, each triangle's by its area. */
export function measured(triangles: Float32Array, first: number, count: number): { area: number; middle: P3 } {
  let area = 0;
  const sum: P3 = [0, 0, 0];
  for (let i = first; i < first + count; i++) {
    const t = i * 9;
    const u = [triangles[t + 3] - triangles[t], triangles[t + 4] - triangles[t + 1], triangles[t + 5] - triangles[t + 2]];
    const v = [triangles[t + 6] - triangles[t], triangles[t + 7] - triangles[t + 1], triangles[t + 8] - triangles[t + 2]];
    const own = Math.hypot(u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]) / 2;
    area += own;
    for (let k = 0; k < 3; k++) sum[k] += (own * (triangles[t + k] + triangles[t + 3 + k] + triangles[t + 6 + k])) / 3;
  }
  return { area, middle: area > 0 ? [sum[0] / area, sum[1] / area, sum[2] / area] : [0, 0, 0] };
}

/** Whether every triangle of a run looks along X, which no turn of the bar brings under the mill. */
function looksAlong(triangles: Float32Array, first: number, count: number): boolean {
  for (let i = first; i < first + count; i++) {
    const t = i * 9;
    const u = [triangles[t + 3] - triangles[t], triangles[t + 4] - triangles[t + 1], triangles[t + 5] - triangles[t + 2]];
    const v = [triangles[t + 6] - triangles[t], triangles[t + 7] - triangles[t + 1], triangles[t + 8] - triangles[t + 2]];
    const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    const long = Math.hypot(n[0], n[1], n[2]);
    if (long > 1e-12 && Math.hypot(n[1], n[2]) >= LEANS * long) return false;
  }
  return true;
}

/** Each face of a placed part, in the order of `faces`; none where the mesh is not of the same triangles as the file. */
export function barFaces({ faces, file, mesh, at, axis }: BarFacesInput): BarFace[] {
  if (mesh.length !== file.length) return [];
  return faces.map((face) => {
    const { first, count } = face;
    const placed = measured(mesh, first, count).middle;
    const own = measured(file, first, count);
    return {
      kind: face.kind,
      surface: face.area,
      radius: face.radius,
      minor: face.minor,
      semiAngle: face.semiAngle,
      reversed: face.reversed,
      off: Math.hypot(placed[1] + at[1] - axis[0], placed[2] + at[2] - axis[1]),
      along: looksAlong(mesh, first, count),
      pick: { first, count, area: own.area, middle: own.middle },
    };
  });
}

export const NO_FACES_STL = "A part from an STL file has no faces to pick.";
export const NO_FACES_READ = "This part's faces could not be read, so none can be picked.";

export interface BarFacesOfPart {
  /** Null while the part or its mesh is not at hand, and where it has no faces. */
  faces: BarFace[] | null;
  /** Why it has none, in a short line, or null. */
  why: string | null;
}

/** The faces of a placed model, from the part as read and the core's mesh of it as set in the stock: what the panel and an agent's commands both go by. */
export function barFacesOfPart(
  project: Pick<Project, "design" | "base">,
  model: Pick<PlacedModel, "name" | "body">,
  part: Pick<ReadPart, "triangles" | "starts" | "faces" | "facesSetAside">,
  mesh: { triangles: Float32Array; at: readonly [number, number, number] } | undefined,
): BarFacesOfPart {
  if (!part.faces) return { faces: null, why: noFacesWhy(model) ?? (part.facesSetAside ? NO_FACES_READ : NO_FACES_STL) };
  if (!mesh) return { faces: null, why: null };
  let of: ReturnType<typeof facesOfMesh>;
  try {
    of = facesOfMesh(part, model.body);
  } catch {
    return { faces: null, why: null };
  }
  const design = project.design;
  const deep = design ? design.height * design.scale : 0;
  return { faces: barFaces({ faces: of.faces!, file: of.file, mesh: mesh.triangles, at: mesh.at, axis: [deep / 2, project.base.thickness / 2] }), why: null };
}

/** Why a part has no faces to pick, as far as its file's name says: an STL file holds triangles alone. */
export const noFacesWhy = (model: Pick<PlacedModel, "name"> | undefined): string | undefined => (model && /\.stl$/i.test(model.name) ? NO_FACES_STL : undefined);

/** The face a picked entry is of, by its place in `faces`, as the core would take it; -1 where the part was read otherwise since. */
export function faceOfPick(faces: readonly BarFace[], picked: PickedFace): number {
  return faces.findIndex(({ pick }) => stillIs(pick, picked));
}

/** Whether a picked entry is of the face `now`, as the core would take it. */
const stillIs = (now: PickedFace, picked: PickedFace): boolean =>
  now.first === picked.first &&
  now.count === picked.count &&
  Math.abs(now.area - picked.area) <= AREA[0] + AREA[1] * now.area &&
  Math.hypot(...now.middle.map((v, k) => v - picked.middle[k])) <= MIDDLE;

/**
 * `picked` with the face added at the end, or taken out where it is in. Entries that are none of the part's `faces` as it is read
 * now, those of its file before another version of it, go: the step would be refused for them.
 */
export function toggledFace(faces: readonly BarFace[], picked: readonly PickedFace[], face: PickedFace): PickedFace[] {
  const still = picked.filter((one) => faceOfPick(faces, one) >= 0);
  const rest = still.filter((one) => !stillIs(face, one));
  return rest.length < still.length ? rest : [...rest, face];
}

const counted = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** How many faces are picked, by what they are; an entry that is no face of the part now is a face only. */
export function facesWords(faces: readonly BarFace[] | null, picked: readonly PickedFace[]): string {
  if (picked.length === 0) return "Click faces on the part";
  let [flat, curved, other] = [0, 0, 0];
  for (const one of picked) {
    const at = faces ? faceOfPick(faces, one) : -1;
    if (at < 0) other++;
    else if (faces![at].kind === "plane") flat++;
    else curved++;
  }
  return [flat && counted(flat, "flat face", "flat faces"), curved && counted(curved, "curved face", "curved faces"), other && counted(other, "face", "faces")].filter(Boolean).join(", ");
}

/**
 * What changes where the step's **Cut** is switched. To picked faces: none picked yet, the mill along the bar, and the ridge of
 * picked faces in place of the one all round starts with. Back to all round: no `faces`, and the ridge given back where it was still
 * the one picked faces start with. A ridge that was typed stays.
 */
export function cutChanged(task: Pick<LatheStep, "faces" | "ridge">, picked: boolean): Partial<LatheStep> {
  if (picked === !!task.faces) return {};
  if (picked) return { faces: { moves: "along", picked: [] }, ...(task.ridge === RIDGE_ALL_ROUND ? { ridge: RIDGE_FACES } : {}) };
  return { faces: undefined, ...(task.ridge === RIDGE_FACES ? { ridge: RIDGE_ALL_ROUND } : {}) };
}

/** How far the bar turns, from a made file's `barTurns`: the most of any place, and at how many places where more than one. */
export function turnWords(barTurns: readonly number[] | undefined): string {
  if (!barTurns || barTurns.length === 0) return "–";
  const most = Math.round(Math.max(...barTurns) * 10) / 10;
  if (most >= 360) return "all the way round";
  const far = most > 0 ? `${most}°` : "held still";
  return barTurns.length > 1 ? `${far}, at ${barTurns.length} places` : far;
}

/** The open step's picking in the 3D view: of which part, its faces and why it has none, and what is picked. */
export interface FacePicking {
  model: number;
  faces: BarFace[] | null;
  why: string | null;
  picked: readonly PickedFace[];
}

/**
 * Whether what holds the bar takes the pointer from the part: only while it is drawn, and only where it is the nearer. The distances
 * are from the eye; `holding` is undefined where the pointer is on no part of the holding.
 */
export const holdingInFront = (drawn: boolean, holding: number | undefined, part: number): boolean => drawn && holding !== undefined && holding < part;

/**
 * What is under the pointer while faces are picked: a face by its place in `faces`, why nothing is picked there, or null off the
 * step's part. `part` is the model under the pointer, `triangle` the one of its mesh.
 */
export function faceHit(picking: FacePicking, part: number | null, triangle: number): { face: number } | { reason: string } | null {
  if (part !== picking.model) return null;
  if (!picking.faces) return picking.why ? { reason: picking.why } : null;
  const at = faceAt(picking.faces.map((face) => face.pick), triangle);
  if (at < 0) return null;
  return picking.faces[at].along ? { reason: LOOKS_ALONG } : { face: at };
}

/** By triangle of the part's mesh, of `count`, how each is lit while faces are picked: 1 picked, 2 pointed at, 0 neither. */
export function faceLooks(picking: FacePicking, part: number, count: number, hot: number): Uint8Array {
  const looks = new Uint8Array(count);
  const { faces } = picking;
  if (part !== picking.model || !faces) return looks;
  const light = (at: number, as: number) => {
    const face = faces[at]?.pick;
    if (face) looks.fill(as, face.first, face.first + face.count);
  };
  for (const one of picking.picked) light(faceOfPick(faces, one), 1);
  light(hot, 2);
  return looks;
}
