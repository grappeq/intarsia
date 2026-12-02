// Browser storage, against an IndexedDB in memory: what is kept of a
// project's folder, and what filing, renaming and deleting do to it.

import { IDBFactory } from "fake-indexeddb";
import { beforeEach, describe, expect, it, vi } from "vitest";

// A storage of its own for every test: the module holds its connection.
beforeEach(() => {
  globalThis.indexedDB = new IDBFactory();
  vi.resetModules();
});
const load = () => import("./db");

const stored = (id: string, folder?: string, modified = 100) => ({ id, name: `Project ${id}`, modified, text: `text of ${id}`, steps: 2, folder });

describe("a project kept in a browser", () => {
  it("goes to the folder named when it is new, and the folder is listed with the ones it is in", async () => {
    const db = await load();
    await db.putProject(stored("a", "Gifts/Christmas"));
    await db.putProject(stored("b"));
    const shelf = await db.readShelf();
    expect(shelf.folders).toEqual(["Gifts", "Gifts/Christmas"]);
    expect(shelf.projects.map((p) => [p.id, p.folder, p.steps])).toEqual([
      ["a", "Gifts/Christmas", 2],
      ["b", "", 2],
    ]);
  });

  it("stays in its folder when it is saved again, whatever folder the save names", async () => {
    const db = await load();
    await db.putProject(stored("a", "Gifts"));
    await db.putProject({ ...stored("a", "Orders", 200), text: "changed" });
    await db.putProject({ id: "a", name: "Renamed", modified: 300, text: "again" });
    const shelf = await db.readShelf();
    expect(shelf.folders).toEqual(["Gifts"]);
    expect(shelf.projects).toEqual([{ id: "a", name: "Renamed", modified: 300, folder: "Gifts", steps: 2 }]);
    expect((await db.getProject("a"))?.text).toBe("again");
  });

  it("is in no folder when the folder named could not be one, or was kept before folders were", async () => {
    const db = await load();
    await db.putProject(stored("a", "../x"));
    // As a version of the app from before folders wrote it: no folder, no steps.
    await db.putProject({ id: "old", name: "Old", modified: 50, text: "old" });
    const shelf = await db.readShelf();
    expect(shelf.folders).toEqual([]);
    expect(shelf.projects.map((p) => [p.id, p.folder, p.steps])).toEqual([
      ["a", "", 2],
      ["old", "", undefined],
    ]);
  });

  it("goes to a folder as that one is spelt already", async () => {
    const db = await load();
    await db.createFolder("Gifts");
    await db.putProject(stored("a", "gifts/Christmas"));
    expect((await db.readShelf()).projects[0].folder).toBe("Gifts/Christmas");
  });
});

describe("filing a project in a browser", () => {
  it("changes its folder and nothing else", async () => {
    const db = await load();
    await db.putProject(stored("a", "Gifts", 123));
    expect(await db.moveProject("a", "Orders/2026")).toBe("Orders/2026");
    expect(await db.getProject("a")).toEqual({ ...stored("a", "Orders/2026", 123) });
    // The folder it left stays, empty.
    expect((await db.readShelf()).folders).toEqual(["Gifts", "Orders", "Orders/2026"]);
    expect(await db.moveProject("a", "")).toBe("");
    expect((await db.readShelf()).projects[0].folder).toBe("");
    expect(await db.moveProject("a", "gifts")).toBe("Gifts");
  });

  it("refuses a project that is not kept and a folder that cannot be one", async () => {
    const db = await load();
    await db.putProject(stored("a"));
    await expect(db.moveProject("zz", "Gifts")).rejects.toThrow(/no longer kept/);
    await expect(db.moveProject("a", "a/../b")).rejects.toThrow(/cannot be a folder/);
    // Neither made a folder.
    expect((await db.readShelf()).folders).toEqual([]);
  });
});

describe("folders in a browser", () => {
  it("are kept when they are empty, and not made twice", async () => {
    const db = await load();
    expect(await db.createFolder("Gifts/Christmas")).toBe("Gifts/Christmas");
    await expect(db.createFolder("gifts")).rejects.toThrow(/already/);
    await expect(db.createFolder("a:b")).rejects.toThrow(/cannot be a folder/);
    expect((await db.readShelf()).folders).toEqual(["Gifts", "Gifts/Christmas"]);
    // Read again as by another visit to the page.
    vi.resetModules();
    expect((await (await load()).readShelf()).folders).toEqual(["Gifts", "Gifts/Christmas"]);
  });

  it("take their projects along when they are renamed or moved", async () => {
    const db = await load();
    await db.putProject(stored("a", "Gifts", 1));
    await db.putProject(stored("b", "Gifts/Christmas", 2));
    await db.putProject(stored("c", "Gifts 2", 3));
    await db.createFolder("Orders");
    expect(await db.renameFolder("Gifts", "orders/Presents")).toBe("Orders/Presents");
    const shelf = await db.readShelf();
    expect(shelf.folders).toEqual(["Gifts 2", "Orders", "Orders/Presents", "Orders/Presents/Christmas"]);
    expect(Object.fromEntries(shelf.projects.map((p) => [p.id, p.folder]))).toEqual({ a: "Orders/Presents", b: "Orders/Presents/Christmas", c: "Gifts 2" });
    // Their text and the time they were changed are as they were.
    expect(await db.getProject("b")).toEqual(stored("b", "Orders/Presents/Christmas", 2));
    await expect(db.renameFolder("Orders", "Orders/Presents/Orders")).rejects.toThrow(/into itself/);
    await expect(db.renameFolder("Nothing", "X")).rejects.toThrow(/no folder/);
  });

  it("leave their projects in no folder when they are taken away", async () => {
    const db = await load();
    await db.putProject(stored("a", "Gifts", 1));
    await db.putProject(stored("b", "Gifts/Christmas", 2));
    await db.putProject(stored("c", "Orders", 3));
    expect(await db.deleteFolder("gifts")).toBe(2);
    const shelf = await db.readShelf();
    expect(shelf.folders).toEqual(["Orders"]);
    expect(Object.fromEntries(shelf.projects.map((p) => [p.id, p.folder]))).toEqual({ a: "", b: "", c: "Orders" });
    expect((await db.getProject("b"))?.text).toBe("text of b");
    await expect(db.deleteFolder("Gifts")).rejects.toThrow(/no folder/);
  });

  it("are not brought back by a list that is not one", async () => {
    const db = await load();
    await db.putSetting("projectFolders", "{not json");
    await db.putProject(stored("a", "Gifts"));
    expect((await db.readShelf()).folders).toEqual(["Gifts"]);
    await db.putSetting("projectFolders", JSON.stringify(["Orders", 7, "../x"]));
    expect((await db.readShelf()).folders).toEqual(["Gifts", "Orders"]);
  });
});

describe("the picture of a project kept in a browser", () => {
  const thumb = { w: 100, h: 50, d: "M0 0L10 0L10 10Z" };

  it("is listed, and kept by a save that brings none, as a rename", async () => {
    const db = await load();
    await db.putProject({ ...stored("a"), thumb });
    await db.putProject({ id: "a", name: "Renamed", modified: 300, text: "again" });
    expect((await db.listProjects())[0].thumb).toEqual(thumb);
    // A drawing taken away takes it away.
    await db.putProject({ id: "a", name: "Renamed", modified: 400, text: "blank", thumb: null });
    expect((await db.listProjects())[0].thumb).toBeNull();
  });

  it("is given to one kept without, unless it was changed since it was read", async () => {
    const db = await load();
    await db.putProject(stored("a", "", 100));
    expect((await db.listProjects())[0].thumb).toBeUndefined();
    await db.setThumb("a", thumb, 99);
    expect((await db.listProjects())[0].thumb).toBeUndefined();
    await db.setThumb("a", thumb, 100);
    expect((await db.listProjects())[0].thumb).toEqual(thumb);
    // Its folder and the rest stay as they were; a project that is gone is not made again.
    expect((await db.getProject("a"))?.text).toBe("text of a");
    await db.setThumb("gone", thumb, 100);
    expect(await db.getProject("gone")).toBeUndefined();
  });
});

describe("when a setting kept in a browser was last changed", () => {
  it("is the day it changed, not the day it was kept again as it was", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    try {
      const db = await load();
      expect(await db.settingSaved("machine")).toBeUndefined();
      vi.setSystemTime(5000);
      await Promise.all([db.putSetting("machine", "m"), db.putSetting("tools", "{t}"), db.putSetting("lastProjectId", "a")]);
      vi.setSystemTime(9000);
      await db.putSetting("machine", "m");
      await db.putSetting("tools", "{t2}");
      expect(await db.settingSaved("machine")).toBe(5000);
      expect(await db.settingSaved("tools")).toBe(9000);
      // What is not synced is not dated.
      expect(await db.settingSaved("lastProjectId")).toBeUndefined();
      expect(await db.getSetting("machine")).toBe("m");
      // Copied from another place, it is dated as it is there.
      await db.putSetting("machine", "m3", 7000);
      expect(await db.settingSaved("machine")).toBe(7000);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("a model kept in a browser", () => {
  const bytes = (...values: number[]) => new Uint8Array(values);
  /** A fingerprint for the test: one digit, 64 times. */
  const fp = (digit: string) => digit.repeat(64);
  const [AA, BB, CC, DD] = [fp("a"), fp("b"), fp("c"), fp("d")];
  const model = (fingerprint: string, added = 100, ...values: number[]) => ({ fingerprint, name: `${fingerprint[0]}.step`, added, bytes: bytes(...(values.length ? values : [1, 2, 3])) });
  /** A project file's text, of a project that uses these models. */
  const using = (...fingerprints: string[]) => JSON.stringify({ app: "wooden-inlays", kind: "project", formatVersion: 5, project: { id: "p", name: "n", design: { models: fingerprints.map((fingerprint, id) => ({ id, fingerprint })) } } });

  it("is kept with its bytes as they were, and found by its fingerprint", async () => {
    const db = await load();
    expect(await db.hasModel(AA)).toBe(false);
    expect(await db.getModel(AA)).toBeUndefined();
    expect(await db.putModel(model(AA, 100, 0, 255, 7))).toBe(true);
    expect(await db.hasModel(AA)).toBe(true);
    const kept = await db.getModel(AA);
    expect(kept?.name).toBe("a.step");
    expect(Array.from(kept!.bytes)).toEqual([0, 255, 7]);
  });

  it("is written once: the same fingerprint again changes neither its bytes nor its name", async () => {
    const db = await load();
    await db.putModel(model(AA, 100, 1, 2, 3));
    expect(await db.putModel({ ...model(AA, 999, 9, 9), name: "other.step" })).toBe(false);
    const kept = await db.getModel(AA);
    // It is noted as brought now, and is otherwise as it was.
    expect([kept?.name, kept?.added, Array.from(kept!.bytes)]).toEqual(["a.step", 999, [1, 2, 3]]);
    // Brought again with an earlier time, as from a clock that is behind, it keeps the later.
    await db.putModel(model(AA, 500, 7));
    expect((await db.getModel(AA))?.added).toBe(999);
    // Asked for many times at once, it is still written once.
    const written = await Promise.all(Array.from({ length: 8 }, () => db.putModel(model(BB))));
    expect(written.filter(Boolean).length).toBe(1);
  });

  it("is kept as it was when it was given, though the array changes before the browser gets to it", async () => {
    const db = await load();
    const given = model(AA, 100, 1, 2, 3);
    // Changed at once, while the keeping has only begun.
    const keeping = db.putModel(given);
    given.bytes[0] = 99;
    await keeping;
    expect(Array.from((await db.getModel(AA))!.bytes)).toEqual([1, 2, 3]);
  });

  it("is refused under what is no fingerprint", async () => {
    const db = await load();
    for (const bad of ["", "aa", fp("A"), fp("g"), fp("a") + "a"]) await expect(db.putModel(model(bad))).rejects.toThrow("fingerprint");
    expect(await db.listModels()).toEqual([]);
  });

  it("is listed without its bytes, the last one kept first", async () => {
    const db = await load();
    await db.putModel(model(AA, 100, 1));
    await db.putModel(model(BB, 300, 1, 2, 3, 4));
    await db.putModel(model(CC, 200, 1, 2));
    expect(await db.listModels()).toEqual([
      { fingerprint: BB, name: "b.step", added: 300, size: 4 },
      { fingerprint: CC, name: "c.step", added: 200, size: 2 },
      { fingerprint: AA, name: "a.step", added: 100, size: 1 },
    ]);
    await db.deleteModel(CC);
    expect((await db.listModels()).map((m) => m.fingerprint)).toEqual([BB, AA]);
  });

  it("stays when a project that uses it is deleted, and goes when the models nothing uses are swept", async () => {
    const db = await load();
    for (const fingerprint of [AA, BB, CC, DD]) await db.putModel(model(fingerprint));
    await db.putProject({ ...stored("p1"), text: using(AA, BB) });
    await db.putProject({ ...stored("p2"), text: using(BB) });
    await db.deleteProject("p1");
    // Deleting may be undone: nothing has gone yet.
    expect((await db.listModels()).length).toBe(4);
    // CC is what the project that is open still wants.
    expect((await db.sweepModels([CC])).sort()).toEqual([AA, DD]);
    expect((await db.listModels()).map((m) => m.fingerprint).sort()).toEqual([BB, CC]);
    expect(await db.sweepModels()).toEqual([CC]);
    expect(await db.sweepModels()).toEqual([]);
  });

  it("is known to be used from the project's own text, whatever the one who keeps the project says", async () => {
    const db = await load();
    await db.putModel(model(AA));
    await db.putModel(model(BB));
    // Kept as the app keeps a project today: with its text, and no word of its models.
    await db.putProject({ id: "p1", name: "One", modified: 100, text: using(AA) });
    expect((await db.getProject("p1"))?.models).toEqual([AA]);
    expect(await db.sweepModels()).toEqual([BB]);
    // Said wrongly, the text is believed.
    await db.putProject({ id: "p1", name: "One", modified: 200, text: using(AA), models: [] });
    expect(await db.sweepModels()).toEqual([]);
    // The last model taken out of the project: it is used no more.
    await db.putProject({ id: "p1", name: "One", modified: 300, text: using() });
    expect((await db.getProject("p1"))?.models).toEqual([]);
    expect(await db.sweepModels()).toEqual([AA]);
  });

  it("is used as the keeper says, and as before when the keeper says nothing, when the text is no project file", async () => {
    const db = await load();
    await db.putModel(model(AA));
    await db.putProject({ ...stored("p1"), models: [AA] });
    await db.putProject({ id: "p1", name: "Renamed", modified: 300, text: "again" });
    expect((await db.getProject("p1"))?.models).toEqual([AA]);
    expect(await db.sweepModels()).toEqual([]);
  });

  it("has its store added to a browser that kept projects before there were models", async () => {
    // A database as version 1 of the app made it.
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.open("wooden-inlays", 1);
      request.onupgradeneeded = () => {
        request.result.createObjectStore("projects", { keyPath: "id" });
        request.result.createObjectStore("settings");
      };
      request.onsuccess = () => {
        const tx = request.result.transaction("projects", "readwrite");
        tx.objectStore("projects").put(stored("old"));
        tx.oncomplete = () => {
          request.result.close();
          resolve();
        };
      };
      request.onerror = () => reject(request.error);
    });
    const db = await load();
    expect((await db.getProject("old"))?.text).toBe("text of old");
    expect(await db.listModels()).toEqual([]);
    expect(await db.putModel(model(AA))).toBe(true);
    // A project kept before there were models uses none.
    expect(await db.sweepModels()).toEqual([AA]);
  });
});

describe("what the reader made of a model, kept in a browser", () => {
  const fp = (digit: string) => digit.repeat(64);
  const [AA, BB] = [fp("a"), fp("b")];
  const bytes = (...values: number[]) => new Uint8Array(values);
  const model = (fingerprint: string, added = 100) => ({ fingerprint, name: `${fingerprint[0]}.step`, added, bytes: bytes(1, 2, 3) });
  const part = (fingerprint: string, reader = "r1", ...numbers: number[]) => ({
    key: `${fingerprint}|${reader}`,
    fingerprint,
    added: 100,
    part: { triangles: new Float32Array(numbers.length ? numbers : [0, 0, 0, 1, 0, 0, 0, 1, 0]), size: [1, 1, 0.5], bodies: 1 },
  });
  const using = (...fingerprints: string[]) => JSON.stringify({ app: "wooden-inlays", kind: "project", formatVersion: 5, project: { id: "p", name: "n", design: { models: fingerprints.map((fingerprint, id) => ({ id, fingerprint })) } } });

  it("comes back as it was kept, its numbers as numbers, and is not there under another key", async () => {
    const db = await load();
    await db.putPart(part(AA, "r1", 1.5, 2.5, 3.5));
    const kept = await db.getPart<{ triangles: Float32Array; size: number[]; bodies: number }>(`${AA}|r1`);
    expect(Array.from(kept!.part.triangles)).toEqual([1.5, 2.5, 3.5]);
    expect(kept!.part.triangles).toBeInstanceOf(Float32Array);
    expect([kept!.part.size, kept!.part.bodies, kept!.fingerprint]).toEqual([[1, 1, 0.5], 1, AA]);
    expect(await db.getPart(`${AA}|r2`)).toBeUndefined();
    expect(await db.getPart(`${BB}|r1`)).toBeUndefined();
  });

  it("is one to a model: a part from another reader takes the place of the one before", async () => {
    const db = await load();
    await db.putPart(part(AA, "r1"));
    await db.putPart(part(BB, "r1"));
    await db.putPart(part(AA, "r2", 9, 9, 9));
    expect(await db.getPart(`${AA}|r1`)).toBeUndefined();
    expect(Array.from((await db.getPart<{ triangles: Float32Array }>(`${AA}|r2`))!.part.triangles)).toEqual([9, 9, 9]);
    // Another model's part is left alone.
    expect(await db.getPart(`${BB}|r1`)).toBeDefined();
    // Kept again under the same key, it is written over.
    await db.putPart(part(AA, "r2", 7));
    expect(Array.from((await db.getPart<{ triangles: Float32Array }>(`${AA}|r2`))!.part.triangles)).toEqual([7]);
  });

  it("is refused for what is no model's fingerprint", async () => {
    const db = await load();
    await expect(db.putPart({ ...part(AA), fingerprint: "aa" })).rejects.toThrow("fingerprint");
  });

  it("goes with its model, when the model is deleted and when it is swept", async () => {
    const db = await load();
    for (const fingerprint of [AA, BB]) {
      await db.putModel(model(fingerprint));
      await db.putPart(part(fingerprint));
    }
    await db.deleteModel(AA);
    expect(await db.getPart(`${AA}|r1`)).toBeUndefined();
    expect(await db.getPart(`${BB}|r1`)).toBeDefined();
    expect(await db.sweepModels()).toEqual([BB]);
    expect(await db.getPart(`${BB}|r1`)).toBeUndefined();
  });

  it("stays with a model that is used, and goes when its model is not there at all", async () => {
    const db = await load();
    await db.putModel(model(AA));
    await db.putPart(part(AA));
    // A part whose model was never kept, or went some other way.
    await db.putPart(part(BB));
    await db.putProject({ id: "p1", name: "One", modified: 100, text: using(AA) });
    expect(await db.sweepModels()).toEqual([]);
    expect(await db.getPart(`${AA}|r1`)).toBeDefined();
    expect(await db.getPart(`${BB}|r1`)).toBeUndefined();
  });

  it("can all be thrown away, and the models stay", async () => {
    const db = await load();
    await db.putModel(model(AA));
    await db.putPart(part(AA));
    await db.putPart(part(BB));
    expect(await db.clearParts()).toBe(2);
    expect(await db.clearParts()).toBe(0);
    expect(await db.getPart(`${AA}|r1`)).toBeUndefined();
    expect((await db.listModels()).length).toBe(1);
  });
});

describe("the sweep of models nothing uses", () => {
  const fp = (digit: string) => digit.repeat(64);
  const [AA, BB, CC] = [fp("a"), fp("b"), fp("c")];
  const model = (fingerprint: string, added: number) => ({ fingerprint, name: `${fingerprint[0]}.step`, added, bytes: new Uint8Array([1, 2, 3]) });

  it("leaves a model kept a moment ago, which may be on its way into a project", async () => {
    const db = await load();
    await db.putModel(model(AA, 1000));
    await db.putModel(model(BB, 5000));
    await db.putModel(model(CC, 9000));
    // Only what was kept before 5000: the one kept at 5000 itself is not before it.
    expect(await db.sweepModels([], 5000)).toEqual([AA]);
    expect((await db.listModels()).map((m) => m.fingerprint).sort()).toEqual([BB, CC]);
    expect(await db.sweepModels([CC], 10_000)).toEqual([BB]);
    // With no time named, whatever nothing uses goes.
    expect(await db.sweepModels()).toEqual([CC]);
  });

  it("leaves a model that was kept long ago and is brought again now, on its way into another project", async () => {
    const db = await load();
    await db.putModel(model(AA, 1000));
    await db.putModel(model(BB, 1000));
    // The same file dropped again, days later: no project uses it yet.
    await db.putModel(model(AA, 90_000));
    expect(await db.sweepModels([], 50_000)).toEqual([BB]);
    expect((await db.listModels()).map((m) => m.fingerprint)).toEqual([AA]);
  });

  it("works in a browser whose store of models was made before models were listed by when they were kept", async () => {
    // A database as version 2 of the app made it, with a model in it.
    await new Promise<void>((resolve, reject) => {
      const request = indexedDB.open("wooden-inlays", 2);
      request.onupgradeneeded = () => {
        request.result.createObjectStore("projects", { keyPath: "id" });
        request.result.createObjectStore("settings");
        request.result.createObjectStore("models", { keyPath: "fingerprint" });
      };
      request.onsuccess = () => {
        const tx = request.result.transaction("models", "readwrite");
        tx.objectStore("models").put(model(AA, 1000));
        tx.oncomplete = () => {
          request.result.close();
          resolve();
        };
      };
      request.onerror = () => reject(request.error);
    });
    const db = await load();
    // The model kept by the older version is still there, and is found by when it was kept.
    expect((await db.listModels()).map((m) => m.fingerprint)).toEqual([AA]);
    await db.putModel(model(BB, 9000));
    await db.putPart({ key: `${AA}|r1`, fingerprint: AA, added: 1, part: {} });
    expect(await db.sweepModels([], 5000)).toEqual([AA]);
    expect(await db.getPart(`${AA}|r1`)).toBeUndefined();
  });
});

describe("the browser's storage when another tab has it open", () => {
  /** A connection as another tab of the app holds it, made by `version` of the app. */
  const otherTab = (version: number, letGo: boolean) =>
    new Promise<IDBDatabase>((resolve, reject) => {
      const request = indexedDB.open("wooden-inlays", version);
      request.onupgradeneeded = () => {
        for (const name of ["projects", "settings", "models"]) if (!request.result.objectStoreNames.contains(name)) request.result.createObjectStore(name, name === "settings" ? undefined : { keyPath: name === "models" ? "fingerprint" : "id" });
      };
      request.onsuccess = () => {
        if (letGo) request.result.onversionchange = () => request.result.close();
        resolve(request.result);
      };
      request.onerror = () => reject(request.error);
    });

  it("says so, and does not wait without a word, when that tab is an older version that does not let go", async () => {
    const old = await otherTab(1, false);
    const db = await load();
    await expect(db.listProjects()).rejects.toThrow("older version");
    // Once the other tab is closed it works, without a reload of the module.
    old.close();
    expect(await db.listProjects()).toEqual([]);
  });

  it("lets go when a newer version of the app wants to change it, and opens afresh afterwards", async () => {
    const db = await load();
    await db.putProject(stored("a"));
    // A newer version of the app, in another tab, raises the database's version.
    const newer = await otherTab(99, true);
    newer.close();
    // This tab, still the older version, now cannot open it: that is said, not waited on.
    await expect(db.listProjects()).rejects.toBeTruthy();
  });
});
