// The notes of parts kept from one visit to the next, against a store in memory
// and against the browser's (in memory too).

import { IDBFactory } from "fake-indexeddb";
import { describe, expect, it, vi } from "vitest";
import type { PlacedModel } from "../core/types";
import type { StoredPart } from "../storage/db";
import { createKeptNotes, type NotesPlace } from "./keptNotes";
import { createFeatureNotes, standingKey, type Found } from "./notes";
import { withFacesFound } from "./undersides";
import { withAnglesFound } from "./angleShapes";
import point from "./fixtures/found-point-118.json";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ ...(point.placed as PlacedModel), ...extra });
const found: Found = { shapes: [], notes: ["A note."], unreached: 4 };

function memory() {
  const all = new Map<string, StoredPart>();
  const place: NotesPlace = { get: async (key) => all.get(key), put: async (notes) => void all.set(notes.key, notes) };
  return { all, place };
}

/** A visit: its own notes over the same store. */
const visit = (place: NotesPlace, madeBy = "reader@1|core-a") => {
  const search = vi.fn(async () => found);
  return { search, notes: createFeatureNotes(search, createKeptNotes(place, madeBy)) };
};

describe("notes kept between visits", () => {
  it("are read back in the next visit, and nothing is searched", async () => {
    const { place } = memory();
    const first = visit(place);
    await first.notes.ask(part());
    expect(first.search).toHaveBeenCalledTimes(1);

    const next = visit(place);
    await next.notes.ask(part());
    expect(next.search).not.toHaveBeenCalled();
    expect(next.notes.get(part())).toEqual(first.notes.get(part()));
    expect(await next.notes.kept(part())).toBe(true);
  });

  it("leave out what went wrong this once: the next visit does not say that a face's or an angle's shapes could not be found", async () => {
    const { place } = memory();
    const fails = async (): Promise<Found> => {
      throw new Error("out of memory");
    };
    const wrong = await withAnglesFound(await withFacesFound(found, [["bottom", fails]]), [[30, fails]]);
    const now = visit(place);
    now.notes.put(part(), wrong);
    expect(now.notes.get(part())!.notes).toHaveLength(3);
    await vi.waitFor(async () => expect(await visit(place).notes.kept(part())).toBe(true));
    const next = visit(place);
    await next.notes.ask(part());
    expect(next.notes.get(part())!.notes).toEqual(["A note."]);
    expect(next.search).not.toHaveBeenCalled();
  });

  it("are not taken for another core or reader, another size, body, side up or tilt", async () => {
    const { place } = memory();
    await visit(place).notes.ask(part());
    for (const [model, madeBy] of [
      [part(), "reader@1|core-b"],
      [part(), "reader@2|core-a"],
      [part({ scale: 2 }), "reader@1|core-a"],
      [part({ body: 1 }), "reader@1|core-a"],
      [part({ up: "-z" }), "reader@1|core-a"],
      [part({ tilt: [10, 0] }), "reader@1|core-a"],
    ] as const) {
      const next = visit(place, madeBy);
      expect(await next.notes.kept(model)).toBe(false);
      await next.notes.ask(model);
      expect(next.search, `${madeBy} ${standingKey(model)}`).toHaveBeenCalledTimes(1);
    }
  });

  it("are not kept at all where the core is not known", async () => {
    const { all, place } = memory();
    await visit(place, "").notes.ask(part());
    expect(all.size).toBe(0);
  });

  it("count as none where the entry is broken, or the store fails", async () => {
    const { all, place } = memory();
    await visit(place).notes.ask(part());
    const [key, entry] = [...all][0];
    const good = entry.part as Record<string, unknown>;
    for (const broken of [null, "x", {}, { ...good, notes: [1] }, { ...good, holes: undefined }, { ...good, placed: { fingerprint: "x" } }, { ...good, placed: part({ up: "-z" }) }, { ...good, unreached: "4" }]) {
      all.set(key, { ...entry, part: broken });
      const next = visit(place);
      await next.notes.ask(part());
      expect(next.search, JSON.stringify(broken)).toHaveBeenCalledTimes(1);
    }
    const failing: NotesPlace = { get: () => Promise.reject(new Error("no")), put: () => Promise.reject(new Error("no")) };
    const next = visit(failing);
    await next.notes.ask(part());
    expect(next.notes.get(part())?.notes).toEqual(["A note."]);
    expect(() => next.notes.put(part(), found)).not.toThrow();
  });

  it("do not replace what is put while the store is read", async () => {
    const { place } = memory();
    await visit(place).notes.ask(part());
    const next = visit(place);
    const asked = next.notes.ask(part());
    next.notes.put(part(), { shapes: [], notes: ["Newer."] });
    await asked;
    expect(next.notes.get(part())?.notes).toEqual(["Newer."]);
    expect(next.search).not.toHaveBeenCalled();
  });
});

describe("notes in the browser's store", () => {
  const load = async () => {
    globalThis.indexedDB = new IDBFactory();
    vi.resetModules();
    return import("../storage/db");
  };
  const AA = "a".repeat(64);
  const reading = (key: string): StoredPart => ({ key, fingerprint: AA, added: 1, part: { triangles: 1 } });

  it("stay when the part is kept, and a model has several", async () => {
    const db = await load();
    const notes = createKeptNotes({ get: db.getPart, put: db.putNotes }, "core-a");
    const kept = { placed: part({ fingerprint: AA }), notes: ["n"], holes: [], plain: [] };
    const under = { ...kept, placed: part({ fingerprint: AA, up: "-z" }) };
    await db.putPart(reading("r1"));
    await notes.put(kept.placed, kept);
    await notes.put(under.placed, under);
    await db.putPart(reading("r2"));
    expect(await db.getPart("r1")).toBeUndefined();
    expect(await db.getPart("r2")).toBeDefined();
    expect(await notes.get(kept.placed)).toEqual(kept);
    expect(await notes.get(under.placed)).toEqual(under);
    // The count is of parts.
    expect(await db.clearParts()).toBe(1);
    expect(await notes.get(kept.placed)).toBeUndefined();
  });

  it("of another core go when new ones are written, and all go with the model", async () => {
    const db = await load();
    const old = createKeptNotes({ get: db.getPart, put: db.putNotes }, "core-a");
    const now = createKeptNotes({ get: db.getPart, put: db.putNotes }, "core-b");
    const kept = { placed: part({ fingerprint: AA }), notes: ["n"], holes: [], plain: [] };
    await db.putPart(reading("r1"));
    await old.put(kept.placed, kept);
    await now.put(kept.placed, kept);
    expect(await old.get(kept.placed)).toBeUndefined();
    expect(await now.get(kept.placed)).toEqual(kept);
    expect(await db.getPart("r1")).toBeDefined();
    await db.deleteModel(AA);
    expect(await now.get(kept.placed)).toBeUndefined();
    await now.put(kept.placed, kept);
    // No model of it is kept: the sweep takes the notes too.
    await db.sweepModels();
    expect(await now.get(kept.placed)).toBeUndefined();
  });
});
