// Which place the page starts on, and how a browser's storage and the
// record of a sync are used as places.

import { IDBFactory } from "fake-indexeddb";
import { beforeEach, describe, expect, it, vi } from "vitest";

beforeEach(() => {
  globalThis.indexedDB = new IDBFactory();
  vi.resetModules();
});
const load = () => import("./places");

describe("whether the browser is the only place projects are kept in", () => {
  it("is so when the page started on the browser, with no server and no folder known, chosen or ever used", async () => {
    const { onlyHere } = await load();
    expect(onlyHere("browser", false, false, null, false)).toBe(true);
    expect(onlyHere("browser", false, false, "browser", false)).toBe(true);
  });

  it("is not so wherever projects may be kept elsewhere, also when the page is on the browser for this visit", async () => {
    const { onlyHere } = await load();
    // Started on a server or in a folder.
    expect(onlyHere("server", true, false, null, true)).toBe(false);
    expect(onlyHere("folder", false, true, "folder", true)).toBe(false);
    // On the browser by choice, with a server there all the same.
    expect(onlyHere("browser", true, false, "browser", false)).toBe(false);
    // On the browser because the folder was not allowed again, or is no longer known.
    expect(onlyHere("browser", false, true, "folder", false)).toBe(false);
    expect(onlyHere("browser", false, false, "folder", false)).toBe(false);
    // A folder known though the browser was chosen since.
    expect(onlyHere("browser", false, true, "browser", false)).toBe(false);
  });

  it("is not so when the server its projects are on does not answer at this start", async () => {
    const { onlyHere } = await load();
    // The server was chosen, and is not found now.
    expect(onlyHere("browser", false, false, "server", false)).toBe(false);
    // Nothing was chosen: the server was simply there, and this browser kept things on it before.
    expect(onlyHere("browser", false, false, null, true)).toBe(false);
    expect(onlyHere("browser", false, false, "browser", true)).toBe(false);
  });

  it("is not so when it cannot be told whether the browser ever kept things elsewhere", async () => {
    const { onlyHere } = await load();
    expect(onlyHere("browser", false, false, null, null)).toBe(false);
  });
});

describe("what a browser remembers of having kept things elsewhere", () => {
  /** A `localStorage` for the test, and a server that is there or not. */
  function world(server: boolean, choice?: string) {
    const kept = new Map<string, string>(choice ? [["inlay.place", choice]] : []);
    vi.stubGlobal("localStorage", { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value), removeItem: (key: string) => void kept.delete(key) });
    vi.stubGlobal("fetch", async () => {
      if (!server) throw new Error("no server");
      return new Response(JSON.stringify({ app: "wooden-inlays", api: 1 }), { status: 200, headers: { "Content-Type": "application/json" } });
    });
    return kept;
  }

  it("is nothing on a browser that has only ever kept things itself, which is then the only place", async () => {
    const kept = world(false);
    const places = await load();
    expect(await places.findHome()).toBe("browser");
    expect(kept.has("inlay.elsewhere")).toBe(false);
    expect(places.keepsOnlyHere()).toBe(true);
    vi.unstubAllGlobals();
  });

  it("is kept for good once a server was chosen, so that a start at which the server does not answer is not taken for a browser alone", async () => {
    // The server was chosen on an earlier visit, and does not answer now.
    const kept = world(false, "server");
    const places = await load();
    expect(await places.findHome()).toBe("browser");
    expect(places.keepsOnlyHere()).toBe(false);
    expect(kept.get("inlay.elsewhere")).toBe("1");
    // A later start, with the choice gone: the word is still there.
    kept.delete("inlay.place");
    vi.resetModules();
    const later = await load();
    expect(await later.findHome()).toBe("browser");
    expect(later.keepsOnlyHere()).toBe(false);
    vi.unstubAllGlobals();
  });

  it("is not the only place when the browser keeps no words at all", async () => {
    vi.stubGlobal("localStorage", {
      getItem: () => {
        throw new Error("no storage");
      },
      setItem: () => {
        throw new Error("no storage");
      },
    });
    vi.stubGlobal("fetch", async () => {
      throw new Error("no server");
    });
    const places = await load();
    expect(await places.findHome()).toBe("browser");
    expect(places.keepsOnlyHere()).toBe(false);
    vi.unstubAllGlobals();
  });
});

describe("the place the page starts on", () => {
  it("is the server where there is one and the browser where there is not, unless one was chosen", async () => {
    const { placeToStart } = await load();
    expect(placeToStart(null, true, "none")).toBe("server");
    expect(placeToStart(null, false, "none")).toBe("browser");
    expect(placeToStart("browser", true, "granted")).toBe("browser");
    expect(placeToStart("server", true, "granted")).toBe("server");
  });

  it("is the folder that was chosen, asked for first when the browser wants that", async () => {
    const { placeToStart } = await load();
    expect(placeToStart("folder", true, "granted")).toBe("folder");
    expect(placeToStart("folder", true, "ask")).toBe("ask");
  });

  it("is not a place that is gone: a server that does not answer, a folder that was never picked here", async () => {
    const { placeToStart } = await load();
    expect(placeToStart("server", false, "none")).toBe("browser");
    expect(placeToStart("folder", false, "none")).toBe("browser");
    expect(placeToStart("folder", true, "none")).toBe("server");
  });
});

describe("a browser's storage as a place to sync with", () => {
  it("does not keep the picture of a drawing a project no longer has", async () => {
    const { storeOf } = await load();
    const db = await import("./db");
    const browser = storeOf("browser");
    await db.putProject({ id: "a", name: "A", modified: 1, text: "old", folder: "Gifts", thumb: { w: 1, h: 1, d: "M0 0" } });
    await browser.putProject({ id: "a", name: "A", modified: 2, text: "new", folder: "Elsewhere" });
    const kept = (await db.readShelf()).projects[0];
    expect(kept.thumb).toBeUndefined();
    // Still where it was filed: a kept project stays in its folder.
    expect(kept.folder).toBe("Gifts");
    expect((await db.getProject("a"))?.text).toBe("new");
    await browser.putProject({ id: "a", name: "A", modified: 3, text: "newer", thumb: null });
    expect((await db.readShelf()).projects[0].thumb).toBeNull();
  });

  it("refuses to be a folder while none was chosen", async () => {
    const { storeOf } = await load();
    expect(() => storeOf("folder")).toThrow(/No folder/);
  });
});

describe("how two places stood when last synced", () => {
  it("is remembered for the pair, whichever is named first", async () => {
    const { readBase, writeBase } = await load();
    await writeBase("server", "browser", { tools: { a: "s", b: "b" } });
    expect(await readBase("server", "browser")).toEqual({ tools: { a: "s", b: "b" } });
    expect(await readBase("browser", "server")).toEqual({ tools: { a: "b", b: "s" } });
    expect(await readBase("browser", "folder")).toEqual({});
  });
});

describe("the browser as a place for models", () => {
  it("has all four calls of a place, and keeps, finds, lacks and sweeps models as the browser's store does", async () => {
    const { storeOf } = await load();
    const browser = storeOf("browser");
    for (const call of ["lackingModels", "getModel", "putModel", "sweepModels"] as const) expect(typeof browser[call], call).toBe("function");
    const [a, b] = ["a".repeat(64), "b".repeat(64)];
    const bytes = new Uint8Array([0x80, 0xff, 0x00]);
    await browser.putModel({ fingerprint: a, name: "lid.step", bytes });
    expect(await browser.getModel(a)).toMatchObject({ name: "lid.step", bytes });
    expect(await browser.getModel(b)).toBeUndefined();
    expect(await browser.lackingModels([a, b, b])).toEqual([b]);
    // Kept a moment ago: not swept before then.
    expect(await browser.sweepModels([], 0)).toEqual([]);
    expect(await browser.sweepModels([], Infinity)).toEqual([a]);
    expect(await browser.lackingModels([a])).toEqual([a]);
  });
});
