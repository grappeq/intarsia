// Syncing two places whose projects name 3D models: a project copied to a
// side takes along the models the side lacks, from the other side or from
// the browser, and is copied all the same when they cannot be had.

import { describe, expect, it } from "vitest";
import { openFolder } from "./fs";
import { MemDir } from "./memdir";
import type { Model } from "./modelFile";
import { checkedPlace, RefusedModel } from "./placeModels";
import { apply, compare, snapshot, type Action, type Duplicate, type Row, type Store } from "./sync";

async function sha(bytes: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>));
  return [...digest].map((b) => b.toString(16).padStart(2, "0")).join("");
}
async function model(seed: number): Promise<Model> {
  const bytes = new Uint8Array([0x80, 0xff, 0x00, seed]);
  return { fingerprint: await sha(bytes), name: `part ${seed}.step`, bytes };
}
const file = (name: string, ...models: Model[]) => JSON.stringify({ version: 5, project: { name, steps: [], design: { regions: [], models: models.map((m, i) => ({ id: i + 1, fingerprint: m.fingerprint, name: m.name })) } } });

/** A folder as a place, its models checked as `storeOf` checks them. */
function folder() {
  const root = new MemDir();
  return { root, store: checkedPlace(openFolder(root, undefined, sha), sha) as Store };
}
const has = (root: MemDir, m: Model) => root.file(`models/${m.fingerprint}.step`)?.bytes;
const all = (rows: Row[], to?: Record<string, Action>) => rows.map((row) => ({ row, action: to?.[row.key] ?? row.action }));
const duplicate: Duplicate = async (text, taken) => {
  const name = `${JSON.parse(text).project.name} copy`;
  if (taken.includes(name)) throw new Error("that name is taken");
  return { id: "copy-1", name, text: text.replace(/"name":"[^"]*"/, `"name":"${name}"`) };
};
const look = async (a: Store, b: Store) => compare(await snapshot(a), await snapshot(b), {});

describe("syncing the models of projects", () => {
  it("copies the models a project names with it, from either side", async () => {
    const [x, y] = [folder(), folder()];
    const [a, b] = [await model(1), await model(2)];
    await x.store.putModel!(a);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    await y.store.putModel!(b);
    await y.store.putProject({ id: "q", name: "Q", modified: 1, text: file("Q", b) });
    const first = await look(x.store, y.store);
    const done = await apply(all(first.rows), x.store, y.store, first.base, duplicate);
    expect(done).toMatchObject({ done: 2, failed: [], modelsMissed: [] });
    expect(has(y.root, a)).toEqual(a.bytes);
    expect(has(x.root, b)).toEqual(b.bytes);
  });

  it("takes a model from the browser when the side it is copied from lacks it", async () => {
    const [x, y] = [folder(), folder()];
    const a = await model(1);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    const browser = { get: async (f: string) => (f === a.fingerprint ? a : undefined) };
    const first = await look(x.store, y.store);
    const done = await apply(all(first.rows), x.store, y.store, first.base, duplicate, undefined, browser);
    expect(done.modelsMissed).toEqual([]);
    expect(has(y.root, a)).toEqual(a.bytes);
  });

  it("copies the project all the same when a model is nowhere, and says which", async () => {
    const [x, y] = [folder(), folder()];
    const [a, b] = [await model(1), await model(2)];
    await x.store.putModel!(a);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a, b) });
    const first = await look(x.store, y.store);
    const done = await apply(all(first.rows), x.store, y.store, first.base, duplicate, undefined, { get: async () => undefined });
    expect(done).toMatchObject({ done: 1, failed: [], modelsMissed: [b.fingerprint] });
    expect(y.root.read("projects/p.json")).toBe(file("P", a, b));
    expect(has(y.root, a)).toEqual(a.bytes);
  });

  it("does not copy a model whose bytes on the other side are not what it says", async () => {
    const [x, y] = [folder(), folder()];
    const a = await model(1);
    x.root.put(`models/${a.fingerprint}.step`, new Uint8Array([9, 9]));
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    const first = await look(x.store, y.store);
    const missed = await apply(all(first.rows), x.store, y.store, first.base, duplicate);
    expect(missed.modelsMissed).toEqual([a.fingerprint]);
    expect(has(y.root, a)).toBeUndefined();
  });

  it("leaves a model the side has as it is", async () => {
    const [x, y] = [folder(), folder()];
    const a = await model(1);
    await x.store.putModel!(a);
    await y.store.putModel!(a);
    const written = y.root.file(`models/${a.fingerprint}.step`)!.lastModified;
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    const first = await look(x.store, y.store);
    await apply(all(first.rows), x.store, y.store, first.base, duplicate);
    expect(y.root.file(`models/${a.fingerprint}.step`)!.lastModified).toBe(written);
  });

  it("copies the models to both sides when both versions are kept", async () => {
    const [x, y] = [folder(), folder()];
    const [a, b] = [await model(1), await model(2)];
    await x.store.putModel!(a);
    await y.store.putModel!(b);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P") });
    await y.store.putProject({ id: "p", name: "P", modified: 1, text: file("P") });
    const first = await look(x.store, y.store);
    const base = (await apply(all(first.rows), x.store, y.store, first.base, duplicate)).base;
    // Changed in both since: one names a, the other b.
    await x.store.putProject({ id: "p", name: "P", modified: 2, text: file("P", a) });
    await y.store.putProject({ id: "p", name: "P", modified: 3, text: file("P", b) });
    const second = compare(await snapshot(x.store), await snapshot(y.store), base);
    const done = await apply(all(second.rows, { "project:p": "keepBoth" }), x.store, y.store, second.base, duplicate);
    expect(done).toMatchObject({ done: 1, failed: [], modelsMissed: [] });
    expect(has(x.root, b)).toEqual(b.bytes);
    expect(has(y.root, a)).toEqual(a.bytes);
  });

  it("copies the project all the same when the side cannot say which models it lacks, and counts them as not copied", async () => {
    const [x, y] = [folder(), folder()];
    const a = await model(1);
    await x.store.putModel!(a);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    const blind: Store = { ...y.store, lackingModels: () => Promise.reject(new Error("the server is out of reach")) };
    const first = await look(x.store, blind);
    const done = await apply(all(first.rows), x.store, blind, first.base, duplicate);
    expect(done).toMatchObject({ done: 1, failed: [], modelsMissed: [a.fingerprint] });
    expect(y.root.read("projects/p.json")).toBe(file("P", a));
  });

  it("copies the project all the same when the side refuses a model for good, and counts it as not copied", async () => {
    const [x, y] = [folder(), folder()];
    const [a, b] = [await model(1), await model(2)];
    await x.store.putModel!(a);
    await x.store.putModel!(b);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a, b) });
    const refusing: Store = { ...y.store, putModel: (m) => (m.fingerprint === a.fingerprint ? Promise.reject(new RefusedModel("The model is too large.")) : y.store.putModel!(m)) };
    const first = await look(x.store, refusing);
    const done = await apply(all(first.rows), x.store, refusing, first.base, duplicate);
    expect(done).toMatchObject({ done: 1, failed: [], modelsMissed: [a.fingerprint] });
    expect(has(y.root, b)).toEqual(b.bytes);
    expect(y.root.read("projects/p.json")).toBe(file("P", a, b));
  });

  it("takes no models to a place that keeps none", async () => {
    const x = folder();
    const a = await model(1);
    await x.store.putModel!(a);
    await x.store.putProject({ id: "p", name: "P", modified: 1, text: file("P", a) });
    const kept = new Map<string, string>();
    const plain: Store = {
      readShelf: async () => ({ projects: [...kept.keys()].map((id) => ({ id, name: "P", modified: 1, folder: "" })), folders: [] }),
      getProject: async (id) => (kept.has(id) ? { text: kept.get(id)! } : undefined),
      putProject: async (p) => void kept.set(p.id, p.text),
      moveProject: async () => "",
      deleteProject: async () => undefined,
      getSetting: async () => undefined,
      putSetting: async () => undefined,
    };
    const first = await look(x.store, plain);
    const done = await apply(all(first.rows), x.store, plain, first.base, duplicate);
    expect(done).toMatchObject({ done: 1, failed: [], modelsMissed: [] });
  });
});
