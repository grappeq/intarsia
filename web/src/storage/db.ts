// Browser storage (IndexedDB). Projects and the tool list are stored as the
// same file text that export writes, so data kept in the browser goes through
// the same version migration as an imported file when it is loaded.

import { allFolders, createFolderIn, deleteFolderIn, isFolderPath, renameFolderIn, resolveFolder } from "../state/folders";
import { isFingerprint, modelsOfText, type ModelStore } from "./modelFile";

// Kept as it was named before the rename, so that projects kept before it are still found.
export const DB_NAME = "wooden-inlays";
// 2: the store of models beside that of the projects.
// 3: the store of parts, what the reader made of the models, and the models listed by when they were kept.
const DB_VERSION = 3;
const PROJECTS = "projects";
const SETTINGS = "settings";
const MODELS = "models";
const PARTS = "parts";
/** The models by when they were kept, so that the sweep finds the old ones without reading their bytes. */
const BY_ADDED = "added";
/** The parts by the model they are of. */
const BY_MODEL = "fingerprint";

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

/**
 * What the reader made of a model, kept beside it so that the model need not be read again, nor the reader fetched, each time a
 * project that uses it is opened. It follows from the model and can be thrown away at any time: it is made anew when it is asked
 * for and not there.
 */
export interface StoredPart<T = unknown> {
  /** What it is kept under: the model's fingerprint, and with what and how it was read, so that another reader's part is not taken for it. */
  key: string;
  /** The model it is of. */
  fingerprint: string;
  /** When it was kept, milliseconds since 1970. */
  added: number;
  /** The part, as the reader gave it. */
  part: T;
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
      // The store of models as it is, or as it is made now: in the change of version that is under way.
      const models = db.objectStoreNames.contains(MODELS) ? request.transaction!.objectStore(MODELS) : db.createObjectStore(MODELS, { keyPath: "fingerprint" });
      if (!models.indexNames.contains(BY_ADDED)) models.createIndex(BY_ADDED, "added");
      if (!db.objectStoreNames.contains(PARTS)) db.createObjectStore(PARTS, { keyPath: "key" }).createIndex(BY_MODEL, "fingerprint");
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

/**
 * Keeps a model, unless it is kept already: a model's bytes and name are written once. Says whether it was written. One that is
 * kept already is noted as brought now, so that the sweep, which leaves alone what was kept within the day, leaves it alone while
 * it is on its way into a project again.
 */
export async function putModel(model: StoredModel): Promise<boolean> {
  if (!isFingerprint(model.fingerprint)) throw new Error("A model is kept under its fingerprint, which this is not.");
  // Its own copy of the bytes, taken now: what is kept must not change if the caller's array does before the browser gets to it.
  const mine: StoredModel = { ...model, bytes: model.bytes.slice() };
  let written = false;
  await change(MODELS, (store) => {
    const read = store.getKey(mine.fingerprint);
    read.onsuccess = () => {
      if (read.result === undefined) {
        store.put(mine);
        written = true;
        return;
      }
      const there = store.get(mine.fingerprint);
      there.onsuccess = () => {
        const kept = there.result as StoredModel | undefined;
        if (kept && !(kept.added >= mine.added)) store.put({ ...kept, added: mine.added });
      };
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
  // With what the reader made of it, which is nothing without it.
  await across([MODELS, PARTS], (tx) => {
    tx.objectStore(MODELS).delete(fingerprint);
    dropParts(tx.objectStore(PARTS), fingerprint);
  });
}

/**
 * What the key of kept notes begins with: they lie in the store of parts, of the model they are of, so that they go with it
 * (`model/keptNotes.ts`).
 */
export const NOTES = "notes|";

const isNotes = (key: IDBValidKey) => typeof key === "string" && key.startsWith(NOTES);

/** Takes away what is kept of a model, but for what `stays` says of its key. */
function dropParts(parts: IDBObjectStore, fingerprint: string, stays: (key: IDBValidKey) => boolean = () => false): void {
  const keys = parts.index(BY_MODEL).getAllKeys(fingerprint);
  keys.onsuccess = () => {
    for (const key of keys.result) if (!stays(key)) parts.delete(key);
  };
}

/** Keeps what the reader made of a model, in place of whatever was kept of that model before: one part to a model. Its notes stay. */
export async function putPart(part: StoredPart): Promise<void> {
  if (!isFingerprint(part.fingerprint)) throw new Error("A part is kept for a model, which is known by its fingerprint.");
  await across([PARTS], (tx) => {
    const parts = tx.objectStore(PARTS);
    dropParts(parts, part.fingerprint, (key) => key === part.key || isNotes(key));
    parts.put(part);
  });
}

/**
 * Keeps notes of a model, a model having several. Those of the model whose key does not begin with `same` are of another core or
 * reader, and go.
 */
export async function putNotes(notes: StoredPart, same: string): Promise<void> {
  if (!isFingerprint(notes.fingerprint)) throw new Error("Notes are kept for a model, which is known by its fingerprint.");
  await across([PARTS], (tx) => {
    const parts = tx.objectStore(PARTS);
    dropParts(parts, notes.fingerprint, (key) => !isNotes(key) || (key as string).startsWith(same));
    parts.put(notes);
  });
}

/** What is kept under a key of what the reader made of a model, or undefined. */
export function getPart<T>(key: string): Promise<StoredPart<T> | undefined> {
  return run<StoredPart<T> | undefined>(PARTS, "readonly", (s) => s.get(key));
}

/** Throws away everything the reader made of the models, and the notes: each is made anew when it is next wanted. Says how many parts were thrown away. */
export async function clearParts(): Promise<number> {
  let gone = 0;
  await across([PARTS], (tx) => {
    const parts = tx.objectStore(PARTS);
    const keys = parts.getAllKeys();
    keys.onsuccess = () => {
      gone = keys.result.filter((key) => !isNotes(key)).length;
      parts.clear();
    };
  });
  return gone;
}

/** One transaction over several stores, in which `work` may read and then write. */
async function across(stores: string[], work: (tx: IDBTransaction) => void): Promise<void> {
  const db = await open();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(stores, "readwrite");
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Browser storage failed"));
    tx.onabort = () => reject(tx.error ?? new Error("Browser storage failed"));
    work(tx);
  });
}

/**
 * Takes away the models that no project kept in this browser uses, but for those in `keep`, and with each what the reader made of
 * it. Gives the fingerprints of those taken away. With `before`, only models kept earlier than that are taken: one kept a moment ago
 * may be on its way into a project, in this tab or another.
 *
 * It knows only of the projects kept here. Whoever calls it gives in `keep` every other model that is still wanted: those of the
 * project that is open and of the states it can be taken back to, and those of projects kept elsewhere, in a folder or on a server,
 * while their models are kept here. It is for when the app starts, before anything is imported: not for when a project is deleted,
 * which may be undone, and not while a model is being brought in, which is kept a moment before the project that uses it.
 */
export async function sweepModels(keep: Iterable<string> = [], before = Infinity): Promise<string[]> {
  const used = new Set(keep);
  const gone: string[] = [];
  // All three stores in one go, so that a project kept meanwhile cannot lose its model.
  await across([PROJECTS, MODELS, PARTS], (tx) => {
    const projects = tx.objectStore(PROJECTS).getAll();
    projects.onsuccess = () => {
      for (const project of projects.result as StoredProject[]) for (const fingerprint of project.models ?? []) used.add(fingerprint);
      const models = tx.objectStore(MODELS);
      const parts = tx.objectStore(PARTS);
      /** Takes the unused among `keys` away, then whatever was made of a model that is no longer there at all. */
      const take = (keys: string[]) => {
        for (const key of keys) {
          if (used.has(key)) continue;
          models.delete(key);
          dropParts(parts, key);
          gone.push(key);
        }
        const kept = models.getAllKeys();
        kept.onsuccess = () => {
          const there = new Set(kept.result as string[]);
          const walk = parts.index(BY_MODEL).openKeyCursor();
          walk.onsuccess = () => {
            const at = walk.result;
            if (!at) return;
            if (!there.has(at.key as string)) parts.delete(at.primaryKey);
            at.continue();
          };
        };
      };
      if (!Number.isFinite(before)) {
        const keys = models.getAllKeys();
        keys.onsuccess = () => take(keys.result as string[]);
        return;
      }
      // The old ones, by when they were kept, earliest first: their keys alone, not their bytes.
      const old: string[] = [];
      const walk = models.index(BY_ADDED).openKeyCursor();
      walk.onsuccess = () => {
        const at = walk.result;
        if (!at || (at.key as number) >= before) return take(old);
        old.push(at.primaryKey as string);
        at.continue();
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
