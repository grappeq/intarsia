// Keeping a project on a server or in a folder, with its models: the
// project's token is what the server gave, whatever becomes of the models,
// and a model that could not be kept is said, and put once it can be.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const fp = (digit: string) => digit.repeat(64);
const world = vi.hoisted(() => ({
  home: "server" as "server" | "folder" | "browser",
  put: [] as string[],
  asked: [] as string[][],
  failing: true,
  folder: { putProject: async () => undefined },
}));

vi.mock("./db", () => ({
  modelStore: { get: async (fingerprint: string) => ({ fingerprint, name: "lid.step", bytes: new Uint8Array([1, 2, 3]) }), put: async () => true, has: async () => true },
}));
vi.mock("./places", () => ({
  findHome: async () => world.home,
  home: () => world.home,
  folderStore: () => world.folder,
  keptWhere: (id: string) => (id === "server" ? "on the server" : id === "folder" ? "in the folder Inlays" : "in this browser"),
  storeOf: () => ({
    lackingModels: async (fingerprints: string[]) => {
      world.asked.push(fingerprints);
      return fingerprints;
    },
    putModel: async (model: { fingerprint: string }) => {
      if (world.failing) throw new Error("the server is out of reach");
      world.put.push(model.fingerprint);
    },
  }),
}));

const text = (...fingerprints: string[]) => JSON.stringify({ version: 5, project: { name: "P", design: { models: fingerprints.map((fingerprint) => ({ fingerprint, name: "lid.step" })) } } });

beforeEach(() => {
  vi.resetModules();
  Object.assign(world, { home: "server", put: [], asked: [], failing: true });
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.useRealTimers();
});

// A wait for something bound to happen: far past any pause of a busy machine.
const GIVE_UP = { timeout: 20_000 };

describe("a project kept on a server", () => {
  it("gives the server's token though its model could not be kept there, says so once, and puts the model at the next save", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(1_000_000);
    vi.stubGlobal("fetch", async () => new Response(JSON.stringify({ ok: true, token: "t1", lacking: [fp("a")] }), { status: 200 }));
    const home = await import("./home");
    const said: string[] = [];
    home.subscribeModelTrouble((text) => said.push(text));
    expect(await home.putProject({ id: "p", name: "P", modified: 1, text: text(fp("a")) })).toBe("t1");
    await vi.waitFor(() => expect(said).toEqual(["A 3D model could not be kept on the server. It is tried again later."]), GIVE_UP);
    world.failing = false;
    // A minute later: tried again.
    vi.setSystemTime(1_000_000 + 60_000);
    vi.stubGlobal("fetch", async () => new Response(JSON.stringify({ ok: true, token: "t2", lacking: [fp("a")] }), { status: 200 }));
    expect(await home.putProject({ id: "p", name: "P", modified: 2, text: text(fp("a")) })).toBe("t2");
    await vi.waitFor(() => expect(world.put).toEqual([fp("a")]), GIVE_UP);
    // The server said what it lacks: it is not asked.
    expect(world.asked).toEqual([]);
    expect(said).toHaveLength(1);
  });

  it("is a conflict as before, and nothing is put", async () => {
    vi.stubGlobal("fetch", async () => new Response(JSON.stringify({ error: { code: "conflict", message: "Changed elsewhere." } }), { status: 409 }));
    const home = await import("./home");
    expect(await home.putProject({ id: "p", name: "P", modified: 1, text: text(fp("a")) }, "t0")).toBe("conflict");
    await new Promise((resolve) => setTimeout(resolve, 10));
    expect(world.asked).toEqual([]);
  });
});

describe("a project kept in a folder", () => {
  it("has the folder asked which of its models it lacks, and those put there", async () => {
    world.home = "folder";
    world.failing = false;
    const home = await import("./home");
    expect(await home.putProject({ id: "p", name: "P", modified: 1, text: text(fp("a"), fp("b")) })).toBeUndefined();
    await vi.waitFor(() => expect(world.put).toEqual([fp("a"), fp("b")]), GIVE_UP);
    expect(world.asked).toEqual([[fp("a"), fp("b")]]);
  });

  it("opened, has its models put there, as one kept before models were", async () => {
    world.home = "folder";
    world.failing = false;
    const home = await import("./home");
    home.settleOpened(text(fp("c")));
    await vi.waitFor(() => expect(world.put).toEqual([fp("c")]), GIVE_UP);
  });
});
