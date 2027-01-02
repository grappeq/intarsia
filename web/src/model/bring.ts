// Bringing a STEP file into the open project: read, kept, and its part
// placed. Free of the window, the reader, the store and the core, which it
// is given, so that it can be tested.

import { Cancelled, isCancelled } from "../core/calls";
import type { Design, FoundShape, ModelCheck, PlacedModel, Project } from "../core/types";
import { normaliseDesign } from "../state/model";
import { modelsOf, MOST_MODEL_BYTES } from "../storage/modelFile";
import { bodyCount } from "./bodies";
import { movedFound, withFeatures } from "./features";
import { placeNew, type NewModel } from "./place";
import type { ReadPart, ReadProgress, ReadWatch } from "./reader";
import type { ShapesWatch } from "./shapesRun";
import type { PartOf } from "./scaledPart";

/** The least and the most a part may measure along any axis, mm: what the core takes in a project, `PlacedModel::validate`. */
export const LEAST_SIZE = 0.001;
export const MOST_SIZE = 100_000;

/** Why a part of this size cannot be placed, or null for one that can. A project with such a part in it could not be written. */
export function sizeFault(size: readonly number[]): string | null {
  if (size.some((mm) => !Number.isFinite(mm))) return "its size cannot be told";
  if (size.some((mm) => mm < LEAST_SIZE)) return "it is flat, a surface without a thickness, which is no part to cut";
  if (size.some((mm) => mm > MOST_SIZE)) return `it is more than ${MOST_SIZE / 1000} m long`;
  return null;
}

export { MOST_MODEL_BYTES };

/** Why a STEP file of this many bytes cannot be brought in, or null for one that can. */
export function bytesFault(bytes: number): string | null {
  return bytes > MOST_MODEL_BYTES ? `it is larger than ${MOST_MODEL_BYTES / 1024 / 1024} MB, the most a model may be` : null;
}

/** True for a file that is a 3D model by its name. */
export const isModelName = (name: string): boolean => /\.(step|stp)$/i.test(name);
/** True for a file that is a drawing by its name. */
export const isDrawingName = (name: string): boolean => /\.(svg|dxf)$/i.test(name);

/**
 * Files brought in together, in the order they are taken: first what is neither drawing nor model, such as a project, which what
 * follows is then added to; then the drawings, which make the stock when there is none; and last the models, which are placed on it.
 */
export function inOrder<F extends { name: string }>(files: F[]): { others: F[]; drawings: F[]; models: F[] } {
  return {
    others: files.filter((file) => !isDrawingName(file.name) && !isModelName(file.name)),
    drawings: files.filter((file) => isDrawingName(file.name)),
    models: files.filter((file) => isModelName(file.name)),
  };
}

/** What bringing a model works with. */
export interface Bringing {
  /** The core's fingerprint of a file's bytes. */
  fingerprintOf(bytes: Uint8Array): Promise<string>;
  /** The part of a STEP file, read from its bytes. */
  read(of: PartOf, bytes: Uint8Array, watch?: ReadWatch): Promise<ReadPart>;
  /** Whether the store keeps a model. */
  has(fingerprint: string): Promise<boolean>;
  /** Keeps a model in the store. */
  keep(model: { fingerprint: string; name: string; bytes: Uint8Array }): Promise<unknown>;
  /** The open project as it is now, not as it was when the file came. */
  project(): Project;
  /** Changes the open project as one step of its drawing, and answers with the open project as it then is. */
  change(update: (project: Project) => Project): Promise<Project>;
  /** What the core says of how a project's parts sit in its stock. */
  checks(project: Project): Promise<ModelCheck[]>;
  /** The core's shapes of a part read, placed as `placed` says, with the margin of the user's tool list. */
  features(part: ReadPart, placed: PlacedModel, watch?: ShapesWatch): Promise<FoundShape[]>;
}

/** Who watches a model being brought: told how far it is, and able to call it off. */
export interface BringWatch {
  signal?: AbortSignal;
  /** How far the file's reading is. */
  onRead?: (progress: ReadProgress) => void;
  /** The finding of its shapes: null when it begins, then how far it is, 0 to 1, where that is known. */
  onShapes?: (part: number | null) => void;
  /** The part is being placed: from here it cannot be called off. */
  onPlacing?: () => void;
}

/** What came of bringing a model, and what is to be said of it. */
export type Brought =
  /** Its part is placed in the project. */
  | { how: "placed"; placed: PlacedModel; text: string }
  /** A part of the project was waiting for this file: it is kept, and nothing more is placed. */
  | { how: "awaited"; fingerprint: string; text: string }
  /** Another project was opened while the file was read: it is kept, and placed nowhere. */
  | { how: "kept"; text: string };

const mm = (size: readonly number[]) => size.map((n) => +n.toFixed(2)).join(" by ");

/** What is another way for a part the app makes itself (addMade.ts) than for a file brought in. */
export interface BringAs {
  /**
   * The drawing with the part placed in it, and the part. `project` is the open project as it is when asked, its drawing normalised.
   * The part may be given another name than the file's.
   */
  place(model: NewModel, project: Project): { design: Design; placed: PlacedModel };
  /** What the notice says first. */
  said(placed: PlacedModel): string;
  /** What is said where another project was opened meanwhile. */
  elsewhere: string;
  /** What of the core's checks the notice leaves out. */
  quiet: readonly ModelCheck["kind"][];
  /** A part of the project waiting for this file is not what was asked for: the new one is placed all the same. */
  again: true;
}

/**
 * Brings a STEP file into the open project: it is read, kept beside the projects under the fingerprint of its bytes, and its part
 * placed in the stock, stood on its thinnest side in the middle of the page. A project without a drawing gets its page from the
 * part. Fails for a file that cannot be read, and for a part that is no part to place. Called off by `watch.signal` before the
 * part is placed, it fails as `Cancelled` and the project is as it was.
 */
export async function bringModel(file: { name: string; bytes: Uint8Array }, to: Bringing, watch?: BringWatch, as?: BringAs): Promise<Brought> {
  const stopped = () => {
    if (watch?.signal?.aborted) throw new Cancelled();
  };
  // Before it is read or kept: a larger one could not be kept on a server.
  const tooLarge = bytesFault(file.bytes.length);
  if (tooLarge) throw new Error(`${file.name} cannot be brought in: ${tooLarge}.`);
  const into = to.project().id;
  const fingerprint = await to.fingerprintOf(file.bytes);
  let part: ReadPart;
  try {
    part = await to.read({ fingerprint }, file.bytes, watch && { signal: watch.signal, onProgress: watch.onRead });
  } catch (error) {
    if (isCancelled(error)) throw error;
    // Without the name of the reader's own function, which says nothing to who brought the file.
    const why = (error instanceof Error ? error.message : String(error)).replace(/^importStep:\s*/, "");
    throw new Error(`${file.name} could not be read as a STEP file: ${why}`);
  }
  stopped();
  const fault = sizeFault(part.size);
  if (fault) throw new Error(`${file.name} cannot be placed: ${fault}.`);

  // Kept before it is placed: a project must not name a model that is nowhere.
  const had = await to.has(fingerprint);
  await to.keep({ fingerprint, name: file.name, bytes: file.bytes });

  // Reading takes a while: the project is looked at as it is now.
  const elsewhere: Brought = { how: "kept", text: as ? as.elsewhere : `${file.name} was read, but another project was opened meanwhile: it is not placed. Bring it again to place it.` };
  const now = to.project();
  if (now.id !== into) return elsewhere;
  if (!as?.again && !had && modelsOf(now).includes(fingerprint)) {
    // The file of a part that is placed already and was not kept here: it is what was asked for, and is not placed again.
    return { how: "awaited", fingerprint, text: `${file.name} is the STEP file this project's part was waiting for. It is kept now.` };
  }

  const model = { fingerprint, name: file.name, size: part.size };
  // Its shapes, worked out for where it is to go before it is placed, so that it comes in with them in one step. When the drawing
  // changed meanwhile and it goes elsewhere, they are carried there. When they cannot be worked out, it is placed without, and
  // that is said.
  const drawing = (project: Project) => project.design && normaliseDesign(project.design);
  const place = (project: Project) => (as ? as.place(model, { ...project, design: drawing(project) }) : placeNew(model, drawing(project)));
  const asked = place(now).placed;
  let found: FoundShape[] = [];
  let unfound: string | null = null;
  try {
    stopped();
    watch?.onShapes?.(null);
    found = await to.features(part, asked, watch && { signal: watch.signal, onProgress: watch.onShapes });
  } catch (error) {
    if (isCancelled(error)) throw error;
    unfound = error instanceof Error ? error.message : String(error);
  }
  stopped();
  watch?.onPlacing?.();
  const after = await to.change((project) => {
    if (project.id !== into) return project;
    const { design, placed } = place(project);
    return { ...project, design: withFeatures(design, placed.id, movedFound(found, asked, placed), project.steps) };
  });
  // The part just placed: the last of this model in the drawing.
  const placed = after.id === into ? (after.design?.models ?? []).filter((one) => one.fingerprint === fingerprint).at(-1) : undefined;
  if (!placed) return elsewhere;

  const said = [as ? as.said(placed) : `${file.name}: a part ${mm(placed.size)} mm, stood on its thinnest side.`];
  if (unfound) said.push(`Its shapes were not written: ${unfound}`);
  // As many as can be chosen from: those the reader told apart.
  const bodies = bodyCount(part);
  if (bodies > 1) said.push(`The file has ${bodies} bodies, taken together: one of them can be chosen under Its file, with the part selected in Edit.`);
  try {
    said.push(...(await to.checks(after)).filter((check) => check.model === placed.id && !as?.quiet.includes(check.kind)).map((check) => check.text));
  } catch (error) {
    // Said or not, the part is placed; but that nothing could be said is said.
    said.push(`How it sits in the stock could not be worked out: ${error instanceof Error ? error.message : String(error)}`);
  }
  return { how: "placed", placed, text: said.join(" ") };
}
