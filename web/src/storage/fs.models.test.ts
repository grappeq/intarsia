// The models kept in a folder on this computer, against a folder in memory:
// where their files go, that their bytes come back as they went, what is
// said to be lacking, and what a sweep takes away and keeps.

import { afterEach, describe, expect, it, vi } from "vitest";
import { MODEL_BACKUP_KEPT, openFolder, type Seen } from "./fs";
import { MemDir, MemFile } from "./memdir";

afterEach(() => vi.useRealTimers());

/** The SHA-256 of bytes as 64 hex digits: what the core's `modelFingerprint` gives. */
async function sha(bytes: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>));
  return [...digest].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** A model: bytes that are not text, under their fingerprint. */
async function model(seed: number, length = 300): Promise<{ fingerprint: string; name: string; bytes: Uint8Array }> {
  const bytes = new Uint8Array(length).map((_, i) => (i * 37 + seed * 101) % 256);
  // Bytes no text has: a lone continuation byte, a byte that never starts one, and a nought.
  bytes.set([0x80, 0xff, 0x00, 0xc3], 0);
  return { fingerprint: await sha(bytes), name: `part ${seed}.step`, bytes };
}

const project = (name: string, ...fingerprints: string[]) =>
  JSON.stringify({ version: 5, project: { name, steps: [], design: { regions: [], models: fingerprints.map((fingerprint, i) => ({ id: i + 1, fingerprint, name: `part ${i}.step` })) } } });

/** A stamp as backups are named by, of a time. */
function stampOf(ms: number): string {
  const at = new Date(ms);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${at.getUTCFullYear()}${two(at.getUTCMonth() + 1)}${two(at.getUTCDate())}-${two(at.getUTCHours())}${two(at.getUTCMinutes())}${two(at.getUTCSeconds())}-${String(at.getUTCMilliseconds()).padStart(3, "0")}`;
}

describe("a model kept in a folder", () => {
  it("is a file named by its fingerprint under models/, whose bytes come back exactly, those that are no text too", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    expect(await store.putModel(a)).toBe(true);
    expect(root.paths()).toEqual([`models/${a.fingerprint}.step`]);
    expect(root.file(`models/${a.fingerprint}.step`)!.bytes).toEqual(a.bytes);
    const back = await store.getModel(a.fingerprint);
    expect(back?.bytes).toEqual(a.bytes);
    expect(await sha(back!.bytes)).toBe(a.fingerprint);
    // A model has no name in a folder.
    expect(back).not.toHaveProperty("name");
  });

  it("is written once: putting it again writes nothing", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    await store.putModel(a);
    const written = root.file(`models/${a.fingerprint}.step`)!.lastModified;
    expect(await store.putModel(a)).toBe(false);
    expect(root.file(`models/${a.fingerprint}.step`)!.lastModified).toBe(written);
  });

  it("keeps its own copy of the bytes, whatever becomes of the caller's", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    const mine = a.bytes.slice();
    await store.putModel({ ...a, bytes: mine });
    mine.fill(7);
    expect((await store.getModel(a.fingerprint))?.bytes).toEqual(a.bytes);
  });

  it("is not there when the folder has none, and is said to be lacking", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const [a, b] = [await model(1), await model(2)];
    expect(await store.getModel(a.fingerprint)).toBeUndefined();
    expect(await store.lackingModels([a.fingerprint, b.fingerprint, a.fingerprint])).toEqual([a.fingerprint, b.fingerprint]);
    await store.putModel(b);
    expect(await store.lackingModels([a.fingerprint, b.fingerprint])).toEqual([a.fingerprint]);
    // What is no fingerprint cannot be kept, and is not asked about.
    expect(await store.lackingModels(["../tools"])).toEqual([]);
    expect(await store.getModel("../tools")).toBeUndefined();
    await expect(store.putModel({ ...a, fingerprint: "../tools" })).rejects.toThrow("fingerprint");
  });

  it("is lacking when its file is not what its name says, and a good copy is put over it", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    // Changed by a hand, or cut short.
    root.put(`models/${a.fingerprint}.step`, a.bytes.slice(0, 100));
    expect(await store.lackingModels([a.fingerprint])).toEqual([a.fingerprint]);
    // Read as it is: whoever trusts it checks it.
    expect((await store.getModel(a.fingerprint))?.bytes).toEqual(a.bytes.slice(0, 100));
    expect(await store.putModel(a)).toBe(true);
    expect(root.file(`models/${a.fingerprint}.step`)!.bytes).toEqual(a.bytes);
    expect(await store.lackingModels([a.fingerprint])).toEqual([]);
  });

  it("is lacking when its file is empty, even without a fingerprint to check it by", async () => {
    const root = new MemDir();
    const store = openFolder(root);
    const a = await model(1);
    root.put(`models/${a.fingerprint}.step`, new Uint8Array());
    expect(await store.lackingModels([a.fingerprint])).toEqual([a.fingerprint]);
    root.put(`models/${a.fingerprint}.step`, a.bytes);
    expect(await store.lackingModels([a.fingerprint])).toEqual([]);
  });

  it("is checked once while its file stays as it is, and again when the file changes", async () => {
    const root = new MemDir();
    const checks: string[] = [];
    const store = openFolder(root, undefined, async (bytes) => {
      const fingerprint = await sha(bytes);
      checks.push(fingerprint);
      return fingerprint;
    });
    const a = await model(1);
    root.put(`models/${a.fingerprint}.step`, a.bytes);
    await store.lackingModels([a.fingerprint]);
    await store.lackingModels([a.fingerprint]);
    expect(checks).toHaveLength(1);
    root.put(`models/${a.fingerprint}.step`, a.bytes.slice(1));
    expect(await store.lackingModels([a.fingerprint])).toEqual([a.fingerprint]);
    expect(checks).toHaveLength(2);
  });

  it("does not hold the folder while its bytes are checked: a project is kept meanwhile, also when the check never ends", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, () => new Promise<string>(() => undefined));
    const a = await model(1);
    root.put(`models/${a.fingerprint}.step`, a.bytes);
    let answered = false;
    void store.lackingModels([a.fingerprint]).then(() => (answered = true));
    void store.putModel(a);
    await store.putProject({ id: "p", name: "P", modified: 1, text: project("P", a.fingerprint) });
    expect((await store.readShelf()).projects.map((p) => p.id)).toEqual(["p"]);
    expect(answered).toBe(false);
  });

  it("leaves no file behind when its write fails half way", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    const models = await root.getDirectoryHandle("models", { create: true });
    const real = models.getFileHandle.bind(models);
    models.getFileHandle = async (name: string, options?: { create?: boolean }): Promise<MemFile> => {
      const file = await real(name, options);
      file.failing = new Error("the disk is full");
      return file;
    };
    await expect(store.putModel(a)).rejects.toThrow("the disk is full");
    expect(root.paths()).toEqual([]);
    models.getFileHandle = real;
    expect(await store.lackingModels([a.fingerprint])).toEqual([a.fingerprint]);
    expect(await store.putModel(a)).toBe(true);
    expect(await store.lackingModels([a.fingerprint])).toEqual([]);
  });
});

describe("sweeping the models of a folder", () => {
  it("keeps what a project names, what it is told to keep and what is newer than `before`, and moves the rest to backups/", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(Date.UTC(2026, 10, 29, 12, 0, 0, 5));
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const [named, nested, kept, unused, fresh] = await Promise.all([1, 2, 3, 4, 5].map((seed) => model(seed)));
    for (const m of [named, nested, kept, unused]) await store.putModel(m);
    root.put("projects/a.json", project("A", named.fingerprint));
    root.put("projects/Gifts/b.json", project("B", nested.fingerprint));
    // A project in backups/ does not count.
    root.put(`backups/project-20261101-000000-000-c.json`, project("C", unused.fingerprint));
    const before = root.file(`models/${unused.fingerprint}.step`)!.lastModified + 1;
    await store.putModel(fresh);

    expect(await store.sweepModels([kept.fingerprint], before)).toEqual([unused.fingerprint]);
    expect(root.paths().filter((path) => path.startsWith("models/"))).toEqual([named, nested, kept, fresh].map((m) => `models/${m.fingerprint}.step`).sort());
    expect(root.file(`backups/model-20261129-120000-005-${unused.fingerprint}.step`)!.bytes).toEqual(unused.bytes);
    // Nothing more to take.
    expect(await store.sweepModels([kept.fingerprint], before)).toEqual([]);
    // Not told to keep it, and older than `before`: it goes.
    expect(await store.sweepModels([], before)).toEqual([kept.fingerprint]);
  });

  it("passes over what is no model in models/", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    root.put("models/notes.txt", "mine");
    root.put(`models/${"A".repeat(64)}.step`, "not lower case");
    root.put("models/desktop.ini", "x");
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    expect(root.paths()).toEqual([`models/${"A".repeat(64)}.step`, "models/desktop.ini", "models/notes.txt"]);
  });

  it("drops the models it took away more than 60 days ago, and no other backups", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const now = Date.UTC(2026, 10, 29, 12, 0, 0, 0);
    vi.setSystemTime(now);
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const fp = "a".repeat(64);
    const old = `backups/model-${stampOf(now - MODEL_BACKUP_KEPT - 1000)}-${fp}.step`;
    const young = `backups/model-${stampOf(now - MODEL_BACKUP_KEPT + 60_000)}-${fp}.step`;
    root.put(old, "old");
    root.put(young, "young");
    root.put("backups/project-20200101-000000-000-a.json", "{}");
    root.put("backups/tools-20200101-000000-000.json", "{}");
    root.put("backups/model-notes.txt", "mine");
    await store.sweepModels([], 0);
    expect(root.paths()).toEqual(["backups/model-notes.txt", young, "backups/project-20200101-000000-000-a.json", "backups/tools-20200101-000000-000.json"].sort());
  });

  it("takes nothing, and drops nothing, when a project cannot be read", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    const now = Date.UTC(2026, 10, 29, 12, 0, 0, 0);
    vi.setSystemTime(now);
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    await store.putModel(a);
    const old = `backups/model-${stampOf(now - 2 * MODEL_BACKUP_KEPT)}-${a.fingerprint}.step`;
    root.put(old, "old");
    root.put("projects/a.json", "{ not a project");
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    expect(root.paths()).toEqual([old, `models/${a.fingerprint}.step`].sort().concat("projects/a.json").sort());
    // Mended, it no longer stops the sweep.
    root.put("projects/a.json", project("A"));
    expect(await store.sweepModels([], Infinity)).toEqual([a.fingerprint]);
  });

  it("takes nothing when a folder of projects cannot be read: what is in it is not known", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    await store.putModel(a);
    root.put("projects/Gifts/b.json", project("B", a.fingerprint));
    (await (await root.getDirectoryHandle("projects")).getDirectoryHandle("Gifts")).unreadable = true;
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    expect(root.paths()).toContain(`models/${a.fingerprint}.step`);
  });

  it("counts a project file the list of projects leaves out: a second file of one id", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const [a, b, c] = [await model(1), await model(2), await model(3)];
    for (const m of [a, b, c]) await store.putModel(m);
    root.put("projects/p1.json", project("P1", a.fingerprint));
    root.put("projects/Gifts/p1.json", project("P1 again", b.fingerprint));
    expect((await store.readShelf()).projects.map((p) => p.id)).toEqual(["p1"]);
    expect(await store.sweepModels([], Infinity)).toEqual([c.fingerprint]);
    expect(root.paths()).toContain(`models/${a.fingerprint}.step`);
    expect(root.paths()).toContain(`models/${b.fingerprint}.step`);
  });

  it("counts a project file in a folder too deep for the list, or with a name the app would not give", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const [a, b, c] = [await model(1), await model(2), await model(3)];
    for (const m of [a, b, c]) await store.putModel(m);
    root.put("projects/A/B/C/D/E/F/deep.json", project("Deep", a.fingerprint));
    root.put("projects/ odd. /odd.json", project("Odd", b.fingerprint));
    root.put("projects/notes.JSON", project("Upper", c.fingerprint));
    expect((await store.readShelf()).projects).toEqual([]);
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    expect(root.paths().filter((path) => path.startsWith("models/"))).toHaveLength(3);
  });

  it("takes nothing when a folder of projects cannot be listed, however deep or oddly named", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    await store.putModel(a);
    root.put("projects/A/B/C/D/E/F/deep.json", project("Deep"));
    let dir = await root.getDirectoryHandle("projects");
    for (const name of ["A", "B", "C", "D", "E", "F"]) dir = await dir.getDirectoryHandle(name);
    dir.unreadable = true;
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    dir.unreadable = false;
    expect(await store.sweepModels([], Infinity)).toEqual([a.fingerprint]);
  });

  it("takes nothing when a project file the list leaves out is no project", async () => {
    const root = new MemDir();
    const store = openFolder(root, undefined, sha);
    const a = await model(1);
    await store.putModel(a);
    root.put("projects/ odd. /broken.json", "{ half a file");
    expect(await store.sweepModels([], Infinity)).toEqual([]);
  });

  it("reads a project's file only when it has changed since it was last read, also on another visit", async () => {
    const root = new MemDir();
    const seen: { kept?: Record<string, Seen> } = {};
    const memo = { read: async () => seen.kept, write: async (all: Record<string, Seen>) => void (seen.kept = structuredClone(all)) };
    const [a, b] = [await model(1), await model(2)];
    const store = openFolder(root, memo, sha);
    await store.putModel(a);
    await store.putModel(b);
    await store.putProject({ id: "p", name: "P", modified: 1, text: project("P", a.fingerprint) });
    const file = root.file("projects/p.json")!;
    const reads = file.reads;
    // Noted as it was kept: the sweep need not read it.
    expect(await store.sweepModels([], Infinity)).toEqual([b.fingerprint]);
    expect(file.reads).toBe(reads);
    const again = openFolder(root, memo, sha);
    expect(await again.sweepModels([], Infinity)).toEqual([]);
    expect(file.reads).toBe(reads);
    // Changed by a hand: read again.
    root.put("projects/p.json", project("P"));
    expect(await again.sweepModels([], Infinity)).toEqual([a.fingerprint]);
  });

  it("reads a project's file when what was remembered of it is from before models were noted", async () => {
    const root = new MemDir();
    const a = await model(1);
    const file = root.put("projects/p.json", project("P", a.fingerprint));
    // As a memo was written before: no models in it.
    const seen: { kept?: Record<string, Seen> } = { kept: { p: { modified: file.lastModified, size: file.bytes.length, name: "P", steps: 0 } } };
    const memo = { read: async () => seen.kept, write: async (all: Record<string, Seen>) => void (seen.kept = structuredClone(all)) };
    const store = openFolder(root, memo, sha);
    await store.putModel(a);
    expect(await store.sweepModels([], Infinity)).toEqual([]);
    expect(file.reads).toBe(1);
    expect(seen.kept!.p.models).toEqual([a.fingerprint]);
    // What else was remembered stays.
    expect(seen.kept!.p.name).toBe("P");
  });
});
