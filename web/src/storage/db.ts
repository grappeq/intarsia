// Browser storage (IndexedDB). Projects and the tool list are stored as the
// same file text that export writes, so data kept in the browser goes through
// the same version migration as an imported file when it is loaded.

import { allFolders, createFolderIn, deleteFolderIn, isFolderPath, renameFolderIn, resolveFolder } from "../state/folders";
import { isFingerprint, modelsOfText, type ModelStore } from "./modelFile";

const DB_NAME = "wooden-inlays";
// 2: the store of models beside that of the projects.
const DB_VERSION = 2;
const PROJECTS = "projects";
const SETTINGS = "settings";
const MODELS = "models";

/** A small picture of a project's drawing: the stock is `w` by `h`, the shapes on it the SVG path `d`, Y down. */
export interface Thumb {
  w: number;
  h: number;
  d: string;
  /** The open lines, to stroke and not to fill. Missing for a drawing without any. */
  l?: string;
}

export interface StoredProject {
  id: string;
  name: string;
  /** Milliseconds since 1970. */
  modified: number;
  /** Project file text. */
  text: string;
  /** The folder it is filed in, with `/` between nested ones. Missing or empty: none. It is beside the text, not in it: filing a project does not change it. */
  folder?: string;
  /** How many steps it has, for the list of projects. Missing on one kept before folders were. */
  steps?: number;
  /** A picture of its drawing, for the list of projects: null for none. Missing on one kept before there were pictures, and on one put without it, which keeps the one it had. */
  thumb?: Thumb | null;
  /**
   * The fingerprints of the models it uses, so that a model no project uses can be found without reading every project's text. It is
   * worked out from `text` whenever the project is kept, whatever is given here: what is given counts only for a text that is no
   * project file, and a project kept before there were models has none.
   */
  models?: string[];
}

/** A 3D model kept beside the projects: a STEP file as it is, under the fingerprint of its bytes. It is written once and never changed: a file that has changed has another fingerprint and is another model. */
export interface StoredModel {
  /** The SHA-256 of `bytes` as 64 digits of 0 to 9 and a to f: what the core's `modelFingerprint` gives. */
  fingerprint: string;
  /** The name of the file it was read from. */
  name: string;
  /** When it was first kept, milliseconds since 1970. */
  added: number;
  bytes: Uint8Array;
}

/** A kept model without its bytes. */
export interface ModelSummary {
  fingerprint: string;
  name: string;
  added: number;
  /** Bytes. */
  size: number;
}

export type ProjectSummary = Omit<StoredProject, "text" | "folder"> & { folder: string };

/** The projects kept, last changed first, and the folders they are filed in. */
export interface Shelf {
  projects: ProjectSummary[];
  folders: string[];
}

let opening: Promise<IDBDatabase> | null = null;

function open(): Promise<IDBDatabase> {
  opening ??= new Promise<IDBDatabase>((resolve, reject) => {
    let refused = false;
    const request = indexedDB.open(DB_NAME, DB_VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(PROJECTS)) db.createObjectStore(PROJECTS, { keyPath: "id" });
      if (!db.objectStoreNames.contains(SETTINGS)) db.createObjectStore(SETTINGS);
      if (!db.objectStoreNames.contains(MODELS)) db.createObjectStore(MODELS, { keyPath: "fingerprint" });
    };
    request.onsuccess = () => {
      const db = request.result;
      // It opened after all, when no one was waiting any more: let go of it, and the next call opens afresh.
      if (refused) return db.close();
      // A newer version of the app, in another tab, wants to change the database: let it, and open afresh at the next call.
      db.onversionchange = () => {
        db.close();
        opening = null;
      };
      resolve(db);
    };
    request.onerror = () => reject(request.error ?? new Error("Browser storage is not available"));
    // Another tab holds the database as an older version of the app made it, and does not let go. Left alone, this would wait without a word for that tab to close.
    request.onblocked = () => {
      refused = true;
      reject(new Error("This app is open in another tab or window in an older version. Close it there, then reload this page."));
    };
  }).catch((error: unknown) => {
    // Not kept: the next call tries again.
    opening = null;
    throw error;
  });
  return opening;
}

async function run<T>(store: string, mode: IDBTransactionMode, work: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, mode);
    const request = work(tx.objectStore(store));
    tx.oncomplete = () => resolve(request.result);
    tx.onerror = () => reject(tx.error ?? new Error("Browser storage failed"));
    tx.onabort = () => reject(tx.error ?? new Error("Browser storage failed"));
  });
}

export async function listProjects(): Promise<ProjectSummary[]> {
  const all = await run<StoredProject[]>(PROJECTS, "readonly", (s) => s.getAll());
  return all.map(({ id, name, modified, folder, steps, thumb }) => ({ id, name, modified, folder: folder ?? "", steps, thumb })).sort((a, b) => b.modified - a.modified);
}

/** The folders as they were last written: the empty ones are only here. */
async function listedFolders(): Promise<string[]> {
  try {
    const value = JSON.parse((await getSetting("projectFolders")) ?? "[]");
    return Array.isArray(value) ? value.filter((path) => typeof path === "string") : [];
  } catch {
    return [];
  }
}

export async function readShelf(): Promise<Shelf> {
  const projects = await listProjects();
  return { projects, folders: allFolders(await listedFolders(), projects) };
}

export function getProject(id: string): Promise<StoredProject | undefined> {
  return run<StoredProject | undefined>(PROJECTS, "readonly", (s) => s.get(id));
}

/** Keeps a project. One that is kept already stays in the folder it is in, whatever `folder` says: that is where a new one goes. */
export async function putProject(project: StoredProject): Promise<void> {
  // A folder that could not be one is no folder: the project is kept all the same.
  const asked = project.folder && isFolderPath(project.folder) ? project.folder : "";
  const folders = asked ? await folderList() : [];
  await change(PROJECTS, (store) => {
    const read = store.get(project.id);
    read.onsuccess = () => {
      const kept = read.result as StoredProject | undefined;
      const folder = kept ? (kept.folder ?? "") : resolveFolder(folders, asked);
      store.put({ ...project, folder, steps: project.steps ?? kept?.steps, thumb: project.thumb !== undefined ? project.thumb : kept?.thumb, models: modelsOfText(project.text) ?? project.models ?? kept?.models });
    };
  });
  // A folder first named by a project is listed, so that it stays when the project leaves it.
  if (asked) await keepFolders(await folderList());
}

/** Gives a kept project its picture, unless it was changed since `modified`: the picture would be of a drawing it no longer has. */
export async function setThumb(id: string, thumb: Thumb | null, modified: number): Promise<void> {
  await change(PROJECTS, (store) => {
    const read = store.get(id);
    read.onsuccess = () => {
      const kept = read.result as StoredProject | undefined;
      if (kept && kept.modified === modified) store.put({ ...kept, thumb });
    };
  });
}

/** Takes a kept project's picture away, so that it is drawn again: the one it has is of a drawing it no longer has. */
export async function clearThumb(id: string): Promise<void> {
  await change(PROJECTS, (store) => {
    const read = store.get(id);
    read.onsuccess = () => {
      const kept = read.result as StoredProject | undefined;
      if (!kept || kept.thumb === undefined) return;
      const { thumb: _gone, ...rest } = kept;
      store.put(rest);
    };
  });
}

export async function deleteProject(id: string): Promise<void> {
  // Its models stay: a deleted project may be put back, and would want them. `sweepModels` takes away those nothing uses.
  await run(PROJECTS, "readwrite", (s) => s.delete(id));
}

/** Keeps a model, unless it is kept already: a model is written once. Says whether it was written. */
export async function putModel(model: StoredModel): Promise<boolean> {
  if (!isFingerprint(model.fingerprint)) throw new Error("A model is kept under its fingerprint, which this is not.");
  // Its own copy of the bytes, taken now: what is kept must not change if the caller's array does before the browser gets to it.
  const mine: StoredModel = { ...model, bytes: model.bytes.slice() };
  let written = false;
  await change(MODELS, (store) => {
    const read = store.getKey(mine.fingerprint);
    read.onsuccess = () => {
      if (read.result !== undefined) return;
      store.put(mine);
      written = true;
    };
  });
  return written;
}

export async function getModel(fingerprint: string): Promise<StoredModel | undefined> {
  const kept = await run<StoredModel | undefined>(MODELS, "readonly", (s) => s.get(fingerprint));
  // A browser may hand the bytes back as a plain buffer.
  return kept && { ...kept, bytes: new Uint8Array(kept.bytes) };
}

export async function hasModel(fingerprint: string): Promise<boolean> {
  return (await run<IDBValidKey | undefined>(MODELS, "readonly", (s) => s.getKey(fingerprint))) !== undefined;
}

/** The store of models as writing and opening a project file ask for it. */
export const modelStore: ModelStore = {
  get: getModel,
  put: (model) => putModel({ ...model, added: Date.now() }),
  has: hasModel,
};

/** The models kept, without their bytes, the last one kept first. The browser reads the bytes to tell their size: models are STEP files of some hundreds of kilobytes, and this is for a page of settings, not for every screen. */
export async function listModels(): Promise<ModelSummary[]> {
  const all = await run<StoredModel[]>(MODELS, "readonly", (s) => s.getAll());
  return all.map(({ fingerprint, name, added, bytes }) => ({ fingerprint, name, added, size: bytes.byteLength })).sort((a, b) => b.added - a.added);
}

export async function deleteModel(fingerprint: string): Promise<void> {
  await run(MODELS, "readwrite", (s) => s.delete(fingerprint));
}

/**
 * Takes away the models that no project kept in this browser uses, but for those in `keep`. Gives the fingerprints of those taken away.
 *
 * It knows only of the projects kept here. Whoever calls it gives in `keep` every other model that is still wanted: those of the
 * project that is open and of the states it can be taken back to, and those of projects kept elsewhere, in a folder or on a server,
 * while their models are kept here. It is for when the app starts, before anything is imported: not for when a project is deleted,
 * which may be undone, and not while a model is being brought in, which is kept a moment before the project that uses it.
 */
export async function sweepModels(keep: Iterable<string> = []): Promise<string[]> {
  const db = await open();
  const used = new Set(keep);
  const gone: string[] = [];
  await new Promise<void>((resolve, reject) => {
    // Both stores in one go, so that a project kept meanwhile cannot lose its model.
    const tx = db.transaction([PROJECTS, MODELS], "readwrite");
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Browser storage failed"));
    tx.onabort = () => reject(tx.error ?? new Error("Browser storage failed"));
    const projects = tx.objectStore(PROJECTS).getAll();
    projects.onsuccess = () => {
      for (const project of projects.result as StoredProject[]) for (const fingerprint of project.models ?? []) used.add(fingerprint);
      const models = tx.objectStore(MODELS);
      const keys = models.getAllKeys();
      keys.onsuccess = () => {
        for (const key of keys.result as string[]) {
          if (used.has(key)) continue;
          models.delete(key);
          gone.push(key);
        }
      };
    };
  });
  return gone;
}

/** One transaction over a store, in which `work` may read and then write. */
async function change(store: string, work: (s: IDBObjectStore) => void): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, "readwrite");
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Browser storage failed"));
    tx.onabort = () => reject(tx.error ?? new Error("Browser storage failed"));
    work(tx.objectStore(store));
  });
}

/** Sets the folder of every project `to` gives another one for. */
async function refile(to: (folder: string) => string): Promise<number> {
  let moved = 0;
  await change(PROJECTS, (store) => {
    const walk = store.openCursor();
    walk.onsuccess = () => {
      const at = walk.result;
      if (!at) return;
      const kept = at.value as StoredProject;
      const folder = to(kept.folder ?? "");
      if (folder !== (kept.folder ?? "")) {
        at.update({ ...kept, folder });
        moved++;
      }
      at.continue();
    };
  });
  return moved;
}

async function folderList(): Promise<string[]> {
  return (await readShelf()).folders;
}

async function keepFolders(folders: string[]): Promise<void> {
  await putSetting("projectFolders", JSON.stringify(folders));
}

/** Files a project in another folder, or in none. Its text and the time it was changed stay. Gives the folder as it is spelt. */
export async function moveProject(id: string, folder: string): Promise<string> {
  if (folder && !isFolderPath(folder)) throw new Error(`"${folder}" cannot be a folder.`);
  const folders = await folderList();
  const to = resolveFolder(folders, folder);
  let found = false;
  await change(PROJECTS, (store) => {
    const read = store.get(id);
    read.onsuccess = () => {
      const kept = read.result as StoredProject | undefined;
      if (!kept) return;
      found = true;
      if ((kept.folder ?? "") !== to) store.put({ ...kept, folder: to });
    };
  });
  if (!found) throw new Error("That project is no longer kept.");
  await keepFolders(allFolders([...folders, to]));
  return to;
}

export async function createFolder(path: string): Promise<string> {
  const made = createFolderIn(await folderList(), path);
  await keepFolders(made.folders);
  return made.folder;
}

/** Renames a folder, or moves it into another: `to` is its whole new path. The projects in it go along. */
export async function renameFolder(from: string, to: string): Promise<string> {
  const renamed = renameFolderIn(await folderList(), from, to);
  await refile(renamed.move);
  await keepFolders(renamed.folders);
  return renamed.folder;
}

/** Takes a folder away, and the folders in it. Their projects stay, in no folder. Gives how many were moved out. */
export async function deleteFolder(path: string): Promise<number> {
  const gone = deleteFolderIn(await folderList(), path);
  const moved = await refile((folder) => (folder && gone.held(folder) ? "" : folder));
  await keepFolders(gone.folders);
  return moved;
}

export type SettingKey = "tools" | "lastProjectId" | "machine" | "inlayDefaults" | "projectFolders";

export function getSetting(key: SettingKey): Promise<string | undefined> {
  return run<string | undefined>(SETTINGS, "readonly", (s) => s.get(key));
}

/** The settings whose last change is dated, each under `saved:<key>`: the ones synced between places. */
const DATED: SettingKey[] = ["tools", "machine", "inlayDefaults"];

/** Keeps a setting. `at`: when it was changed where it is copied from, to date it as there; now, without. */
export async function putSetting(key: SettingKey, value: string, at?: number): Promise<void> {
  await run(SETTINGS, "readwrite", (s) => {
    if (DATED.includes(key)) {
      // Kept again as it is, it is not changed: its date stays.
      const had = s.get(key);
      had.onsuccess = () => {
        if (had.result !== value) s.put(at ?? Date.now(), `saved:${key}`);
      };
    }
    return s.put(value, key);
  });
}

/** When a synced setting was last changed here. Nothing of one kept before its changes were dated. */
export async function settingSaved(key: SettingKey): Promise<number | undefined> {
  const at = await run<unknown>(SETTINGS, "readonly", (s) => s.get(`saved:${key}`));
  return typeof at === "number" ? at : undefined;
}
