// Where the app keeps things: the tool list, projects, the machine, the
// toolpath defaults and what the screens remember. It is one place at a time,
// never a mix: this browser, a folder on this computer, or the server the
// page came from (places.ts says which, and how it is chosen). The other
// places are there to sync with, under Settings, Storage.
//
// The tool list on a server has its own two calls in server.ts, since its
// writes are checked against the version they changed. In a browser and in
// a folder it is the setting `tools`.
//
// A project kept in a folder or on a server has its models kept there too
// (placeModels.ts): after it is put, and when it is opened, the models the
// place lacks are put there from the browser's store; and a model the
// browser does not have is fetched from the place when it is wanted.

import * as db from "./db";
import { modelsOfText, type ModelStore } from "./modelFile";
import { createFetching, createSettling } from "./placeModels";
import { findHome, folderStore, home, keptWhere, storeOf, type Home } from "./places";
import * as server from "./server";

export type { ProjectSummary, Shelf, StoredProject, Thumb } from "./db";
export type { Home } from "./places";
export { findHome, home };
/** What is kept besides tools and projects. `tools` is the tool list in a browser and in a folder; `view` what the screens remember on a server. */
export type SettingKey = db.SettingKey | "view";

/** The place in use, where it is not the server: the two keep things through the same calls. */
async function local(): Promise<typeof db | ReturnType<typeof folderStore> | null> {
  const at: Home = await findHome();
  return at === "server" ? null : at === "folder" ? folderStore() : db;
}

/** The projects kept, last changed first, and the folders they are filed in, empty ones too. */
export async function readShelf(): Promise<db.Shelf> {
  return (await local())?.readShelf() ?? server.readShelf();
}

export async function listProjects(): Promise<db.ProjectSummary[]> {
  return (await readShelf()).projects;
}

/** Files a project in another folder, or in none (the empty path). Neither its text nor the time it was changed is touched. Gives the folder as it is spelt. */
export async function moveProject(id: string, folder: string): Promise<string> {
  return (await local())?.moveProject(id, folder) ?? server.moveProject(id, folder);
}

/** Makes a folder, and the ones it is in. Gives its path as it is spelt. */
export async function createFolder(path: string): Promise<string> {
  return (await local())?.createFolder(path) ?? server.createFolder(path);
}

/** Renames a folder, or moves it into another: `to` is its whole new path. What is in it goes along. */
export async function renameFolder(from: string, to: string): Promise<string> {
  return (await local())?.renameFolder(from, to) ?? server.renameFolder(from, to);
}

/** Takes a folder away, and the folders in it. Their projects stay, in no folder. Gives how many were moved out. */
export async function deleteFolder(path: string): Promise<number> {
  return (await local())?.deleteFolder(path) ?? server.deleteFolder(path);
}

/** A kept project. On a server, `token` names the version read. */
export async function getProject(id: string): Promise<(db.StoredProject & { token?: string }) | undefined> {
  const at = await local();
  return at ? at.getProject(id) : server.getProject(id);
}

/**
 * Keeps a project. On a server, `basedOn` is the token of the version this
 * page read: the write is refused with "conflict" when the project was
 * saved from elsewhere since. Gives the token of the version kept, on a server.
 * `project.folder` is where a project that is not kept yet goes; one that
 * is kept stays in the folder it is in.
 */
export async function putProject(project: db.StoredProject, basedOn?: string): Promise<string | undefined | "conflict"> {
  const at = await local();
  if (!at) {
    const put = await server.keepProject(project.id, project.text, basedOn, project.folder);
    if (put === "conflict") return put;
    // Not waited for: the project is kept, and its token is this page's, whatever becomes of its models.
    void settling.settle(modelsOfText(project.text) ?? [], put.lacking);
    return put.token;
  }
  await at.putProject(project);
  if (at !== db) void settling.settle(modelsOfText(project.text) ?? []);
  return undefined;
}

/** The place in use, where it is not the browser, as far as its models go. */
async function modelPlace() {
  const at = await findHome();
  return at === "browser" ? null : storeOf(at);
}

const told = new Set<(text: string) => void>();

/** Tells `listen` when a model could not be kept in the place in use: once, until all that was owed has been kept. */
export function subscribeModelTrouble(listen: (text: string) => void): () => void {
  told.add(listen);
  return () => void told.delete(listen);
}

const settling = createSettling({
  place: modelPlace,
  browser: db.modelStore,
  failed: (fingerprints, refused) => {
    const what = fingerprints.length === 1 ? "A 3D model" : `${fingerprints.length} 3D models`;
    const text = refused !== undefined ? `${what} could not be kept ${keptWhere(home())}: ${refused}` : `${what} could not be kept ${keptWhere(home())}. It is tried again later.`;
    for (const listen of told) listen(text);
  },
});

// What is owed to the server is tried again once it answers.
server.subscribeReach(() => {
  if (server.getReach() === "reachable") void settling.retry();
});

/** A project opened from the place in use: the models it names that the place lacks are put there, as for one kept before models were. */
export function settleOpened(text: string): void {
  if (home() !== "browser") void settling.settle(modelsOfText(text) ?? []);
}

/** The name of the part placed of a model in the open project, where the page says: see `nameModelsBy`. */
let placedName: (fingerprint: string) => string | undefined = () => undefined;

/** How a model fetched from the place is named in the browser: by the part placed of it in the open project. */
export function nameModelsBy(name: (fingerprint: string) => string | undefined): void {
  placedName = name;
}

/**
 * The models as the page reads them: from the browser's store, and a model it has not got from the place in use, checked and kept
 * in the browser. Where the browser is the place, its store alone.
 */
export const models: ModelStore = createFetching({ browser: db.modelStore, place: modelPlace, nameOf: (fingerprint) => placedName(fingerprint) });

/** Where models are kept, to end a sentence with: "in this browser", "on the server". */
export function modelsWhere(): string {
  return keptWhere(home());
}

/** Takes away the models no project in the folder or on the server in use names: see `ModelPlace.sweepModels`. Nothing where the browser is in use. */
export async function sweepPlaceModels(keep: string[], before: number): Promise<string[]> {
  const place = await modelPlace();
  return place ? place.sweepModels(keep, before) : [];
}

/** Gives a project kept in this browser or in a folder the picture it was kept without. A server makes its own. */
export async function fillThumb(id: string, thumb: db.Thumb | null, modified: number): Promise<void> {
  await (await local())?.setThumb(id, thumb, modified);
}

export async function deleteProject(id: string): Promise<void> {
  return (await local())?.deleteProject(id) ?? server.deleteProject(id);
}

export async function getSetting(key: SettingKey): Promise<string | undefined> {
  const at = await local();
  if (!at) return server.getSetting(key);
  return key === "view" ? undefined : at.getSetting(key);
}

export async function putSetting(key: SettingKey, value: string): Promise<void> {
  const at = await local();
  if (!at) return server.putSetting(key, value);
  if (key !== "view") return at.putSetting(key, value);
}
