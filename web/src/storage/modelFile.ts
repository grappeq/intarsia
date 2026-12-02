// Models in a project file. A project that is kept holds only the
// fingerprints of its models, which are kept beside it. A project written to
// a file to be passed on carries them inside it, in a section of the file
// beside the project, and they are taken out again when the file is opened.
// Free of the window and of the storage, so that it can be tested.

import type { Project } from "../core/types";

/** A model as the app holds it: a STEP file's bytes, under the fingerprint of them. */
export interface Model {
  fingerprint: string;
  /** The name of the file it was read from. */
  name: string;
  bytes: Uint8Array;
}

/** A model as it is written in a project file. */
interface FileModel {
  fingerprint: string;
  name: string;
  /** The file's bytes in base64. */
  step: string;
}

/**
 * The most bytes a model may have: 64 MiB. A larger STEP file is not brought in, and a larger model is not sent to a server, which
 * refuses one (413 `too_large`). It and `MAX_MODEL_BODY` in crates/inlay-server/src/api.rs belong together: change both.
 */
export const MOST_MODEL_BYTES = 64 * 1024 * 1024;

/** True for text that a fingerprint can be: 64 digits of 0 to 9 and a to f, as the core's `is_fingerprint` has it. */
export function isFingerprint(text: unknown): text is string {
  return typeof text === "string" && /^[0-9a-f]{64}$/.test(text);
}

/** The fingerprints of the models a project uses, each once, in the order they are placed. */
export function modelsOf(project: Pick<Project, "design">): string[] {
  const models: unknown = project.design?.models;
  if (!Array.isArray(models)) return [];
  return [...new Set(models.map((model: { fingerprint?: unknown } | null) => model?.fingerprint).filter((fingerprint): fingerprint is string => typeof fingerprint === "string"))];
}

/** The fingerprints of the models that the project in a project file's text uses, or undefined for text that is no project file. */
export function modelsOfText(text: string): string[] | undefined {
  try {
    const file = JSON.parse(text) as { project?: unknown } | null;
    if (file === null || typeof file !== "object" || file.project === null || typeof file.project !== "object") return undefined;
    return modelsOf(file.project as Pick<Project, "design">);
  } catch {
    return undefined;
  }
}

/** Bytes as base64. In pieces, so that a large file does not overrun what one call takes. */
export function toBase64(bytes: Uint8Array): string {
  const PIECE = 0x6000;
  let text = "";
  for (let i = 0; i < bytes.length; i += PIECE) text += btoa(String.fromCharCode(...bytes.subarray(i, i + PIECE)));
  return text;
}

/** The bytes that base64 text stands for, or null for text that is not base64. Spaces and line breaks in it, which a file that passed through a mail program or an editor may have got, are passed over. */
export function fromBase64(wrapped: string): Uint8Array | null {
  const text = wrapped.replace(/\s+/g, "");
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(text) || text.length % 4 !== 0) return null;
  try {
    const binary = atob(text);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes;
  } catch {
    return null;
  }
}

/**
 * A project file's text with `models` put into it, as a section beside the project. What the file says of the project is left as it
 * is, to the letter; the file ends with a line feed whether it did or not. With no models the text is given back as it came.
 */
export function withModels(text: string, models: Model[]): string {
  if (models.length === 0) return text;
  let file: unknown;
  try {
    file = JSON.parse(text);
  } catch {
    file = null;
  }
  if (file === null || typeof file !== "object" || Array.isArray(file)) throw new Error("This is not a project file.");
  if ("models" in file) throw new Error("This project file has its models in it already.");
  const section: FileModel[] = models.map(({ fingerprint, name, bytes }) => ({ fingerprint, name, step: toBase64(bytes) }));
  // Written as the rest of the file is: two spaces to a level.
  const written = JSON.stringify(section, null, 2).replace(/\n/g, "\n  ");
  // Before the brace that ends the file, after a comma unless nothing stands before it.
  const before = text.slice(0, text.lastIndexOf("}")).trimEnd();
  return `${before}${Object.keys(file).length ? "," : ""}\n  "models": ${written}\n}\n`;
}

/**
 * The models a project file carries, as they are written in it: not yet checked against their fingerprints, which is `checked`'s to do.
 * A file without the section has none. The file's text is left to the core to read, which takes no notice of the section; what is
 * kept of the project is what the core then writes, which has none.
 */
export function modelsIn(text: string): Model[] {
  const file = JSON.parse(text) as { models?: unknown };
  // No section, or one that says nothing, as the core reads it: no models.
  if (file === null || typeof file !== "object" || file.models === undefined || file.models === null) return [];
  if (!Array.isArray(file.models)) throw new Error("The models of this project file are not a list.");
  const models: Model[] = [];
  file.models.forEach((entry: Partial<FileModel> | null, i) => {
    const bytes = typeof entry?.step === "string" ? fromBase64(entry.step) : null;
    if (!entry || !isFingerprint(entry.fingerprint) || typeof entry.name !== "string" || bytes === null)
      throw new Error(`Model ${i + 1} of this project file cannot be read.`);
    // The same model twice is the same model: the first is taken.
    if (!models.some((model) => model.fingerprint === entry.fingerprint)) models.push({ fingerprint: entry.fingerprint, name: entry.name, bytes });
  });
  return models;
}

/**
 * Sorts models read from a file into those whose bytes are what their fingerprint says, and the names of those that are not: a file
 * that was changed by hand, or damaged on its way. `fingerprintOf` is the core's; if it fails, so does this, for a core that cannot
 * tell a fingerprint says nothing of any model.
 */
export async function checked(models: Model[], fingerprintOf: (bytes: Uint8Array) => Promise<string> | string): Promise<{ good: Model[]; bad: string[] }> {
  const good: Model[] = [];
  const bad: string[] = [];
  for (const model of models) {
    if ((await fingerprintOf(model.bytes)) === model.fingerprint) good.push(model);
    else bad.push(model.name);
  }
  return { good, bad };
}

/** The fingerprints a project uses that are not among `have`: the models it lacks. */
export function missingModels(project: Pick<Project, "design">, have: Iterable<string>): string[] {
  const there = new Set(have);
  return modelsOf(project).filter((fingerprint) => !there.has(fingerprint));
}

/** Where models are kept, as far as writing and opening project files ask of it. */
export interface ModelStore {
  /** The model kept under a fingerprint, or undefined. */
  get(fingerprint: string): Promise<Model | undefined>;
  /** Keeps a model. One kept already is left as it is. */
  put(model: Model): Promise<unknown>;
  has(fingerprint: string): Promise<boolean>;
}

/** The names of the placed models of a project whose fingerprints are among `fingerprints`, each once. */
function namesOf(project: Pick<Project, "design">, fingerprints: string[]): string[] {
  const placed = project.design?.models ?? [];
  return [...new Set(fingerprints.map((fingerprint) => placed.find((model) => model.fingerprint === fingerprint)?.name ?? fingerprint.slice(0, 12)))];
}

/**
 * A project file's text as it is written to be passed on: with the models its project uses inside it, taken from the store.
 * `lacking` are the names of the models the store does not have, which the file then goes without: whoever opens it is asked for them.
 * A model the store cannot give, as when it is to be fetched from a server out of reach, is lacking as one it does not have.
 */
export async function packed(text: string, store: Pick<ModelStore, "get">): Promise<{ text: string; lacking: string[] }> {
  const used = modelsOfText(text) ?? [];
  if (used.length === 0) return { text, lacking: [] };
  const project = (JSON.parse(text) as { project: Pick<Project, "design"> }).project;
  const models: Model[] = [];
  const lacking: string[] = [];
  for (const fingerprint of used) {
    const model = await store.get(fingerprint).catch(() => undefined);
    if (model) models.push({ fingerprint, name: model.name, bytes: model.bytes });
    else lacking.push(fingerprint);
  }
  return { text: withModels(text, models), lacking: namesOf(project, lacking) };
}

/** What came of taking the models out of an opened project file. */
export interface Unpacked {
  /** The fingerprints of the models the file carried and the store now has. */
  taken: string[];
  /** The names of the models whose bytes are not what their fingerprint says. They are not kept. */
  bad: string[];
  /** The names of the models the project uses that neither the file nor the store has. */
  lacking: string[];
  /** Why the file's models could not be read or kept at all, when they could not. The project is opened all the same. */
  failed?: string;
}

/**
 * Takes the models out of an opened project file's text and keeps them: each is checked against its fingerprint first, and one that
 * is not what it says is left out. `project` is the project the core read from the file. Nothing here throws for what is wrong with
 * the models: a project whose models cannot be had is still a project, and is opened with that said.
 */
export async function unpacked(
  text: string,
  project: Pick<Project, "design">,
  store: Pick<ModelStore, "put" | "has">,
  fingerprintOf: (bytes: Uint8Array) => Promise<string> | string,
): Promise<Unpacked> {
  const taken: string[] = [];
  let bad: string[] = [];
  let failed: string | undefined;
  try {
    const sorted = await checked(modelsIn(text), fingerprintOf);
    bad = sorted.bad;
    for (const model of sorted.good) {
      await store.put(model);
      taken.push(model.fingerprint);
    }
  } catch (error) {
    failed = error instanceof Error ? error.message : String(error);
  }
  const lacking: string[] = [];
  for (const fingerprint of modelsOf(project)) {
    let there = taken.includes(fingerprint);
    try {
      there ||= await store.has(fingerprint);
    } catch (error) {
      failed ??= error instanceof Error ? error.message : String(error);
    }
    if (!there) lacking.push(fingerprint);
  }
  return { taken, bad, lacking: namesOf(project, lacking), ...(failed === undefined ? {} : { failed }) };
}

const listed = (names: string[]) => (names.length === 1 ? names[0] : `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`);

/** What is said of the models when a project file has been opened, or nothing when there is nothing to say. `where` ends "not kept ...": where models are kept. */
export function unpackedText(report: Unpacked, where = "in this browser"): string {
  const said: string[] = [];
  if (report.failed !== undefined) said.push(`Its 3D models could not be taken from the file: ${report.failed}`);
  if (report.bad.length > 0)
    said.push(`${listed(report.bad)} in the file ${report.bad.length === 1 ? "is" : "are"} not the STEP file${report.bad.length === 1 ? "" : "s"} the project names, and ${report.bad.length === 1 ? "was" : "were"} left out.`);
  if (report.lacking.length > 0)
    said.push(`The project uses ${listed(report.lacking)}, which ${report.lacking.length === 1 ? "is" : "are"} not kept ${where}: drop the STEP file${report.lacking.length === 1 ? "" : "s"} here to bring ${report.lacking.length === 1 ? "it" : "them"}.`);
  return said.join(" ");
}

/** What is said when a project file is written without some of its models, or nothing when it has them all. `where` as for `unpackedText`. */
export function packedText(name: string, lacking: string[], where = "in this browser"): string {
  if (lacking.length === 0) return "";
  return `${name} was written without ${listed(lacking)}, which ${lacking.length === 1 ? "is" : "are"} not kept ${where}.`;
}
