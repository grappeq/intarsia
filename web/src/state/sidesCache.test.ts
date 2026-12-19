import { describe, expect, it } from "vitest";
import type { StepSide } from "../core/types";
import { NO_SIDES, SidesCache } from "./sidesCache";

const said = (id: string, n = 2): StepSide[] => [{ stepId: id, side: n, sideName: `side ${n}`, face: "top", stretch: 1, lie: null, rotation: [] }];

/** A call the test answers by hand. */
function later() {
  let ok!: (s: StepSide[]) => void;
  let no!: (e: unknown) => void;
  const promise = new Promise<StepSide[]>((a, b) => ((ok = a), (no = b)));
  return { promise, ok, no };
}
const tick = () => new Promise((r) => setTimeout(r, 0));

describe("the sides kept for everyone who asks", () => {
  it("makes one call for a list, however many ask", async () => {
    const cache = new SidesCache();
    let calls = 0;
    const call = () => (calls++, Promise.resolve(said("a")));
    for (let i = 0; i < 4; i++) cache.ask("p", "k1", call);
    await tick();
    cache.ask("p", "k1", call);
    expect(calls).toBe(1);
    expect(cache.peek("p", "k1")).toEqual(said("a"));
  });

  it("asks nothing and shows nothing for a list that needs no answer", () => {
    const cache = new SidesCache();
    let calls = 0;
    cache.ask("p", "", () => (calls++, Promise.resolve(said("a"))));
    expect(calls).toBe(0);
    expect(cache.peek("p", "")).toBe(NO_SIDES);
  });

  it("keeps the earlier answer of the same project while a new list is out, and never shows another project's", async () => {
    const cache = new SidesCache();
    cache.ask("p", "k1", () => Promise.resolve(said("a")));
    await tick();
    const out = later();
    cache.ask("p", "k2", () => out.promise);
    expect(cache.peek("p", "k2")).toEqual(said("a"));
    expect(cache.peek("q", "k2")).toBe(NO_SIDES);
    out.ok(said("b"));
    await tick();
    expect(cache.peek("p", "k2")).toEqual(said("b"));
  });

  it("does not let a late answer to an older list replace the newer one", async () => {
    const cache = new SidesCache();
    const old = later();
    const fresh = later();
    cache.ask("p", "k1", () => old.promise);
    cache.ask("p", "k2", () => fresh.promise);
    fresh.ok(said("new"));
    await tick();
    old.ok(said("old"));
    await tick();
    expect(cache.peek("p", "k2")).toEqual(said("new"));
    // The older list still has its own answer, and a third list shows the newest answer, not the late one.
    expect(cache.peek("p", "k1")).toEqual(said("old"));
    expect(cache.peek("p", "k3")).toEqual(said("new"));
  });

  it("shows no sides when the core fails, in the place of the old ones", async () => {
    const cache = new SidesCache();
    cache.ask("p", "k1", () => Promise.resolve(said("a")));
    await tick();
    const out = later();
    cache.ask("p", "k2", () => out.promise);
    out.no(new Error("core"));
    await tick();
    expect(cache.peek("p", "k2")).toEqual([]);
    cache.ask("p", "k3", () => {
      throw new Error("at once");
    });
    expect(cache.peek("p", "k3")).toEqual([]);
  });

  it("tells those who watch when an answer comes", async () => {
    const cache = new SidesCache();
    let n = 0;
    const off = cache.subscribe(() => n++);
    cache.ask("p", "k1", () => Promise.resolve(said("a")));
    await tick();
    expect(n).toBe(1);
    off();
    cache.ask("p", "k2", () => Promise.resolve(said("a")));
    await tick();
    expect(n).toBe(1);
  });

  it("keeps a few answers only", async () => {
    const cache = new SidesCache();
    for (let i = 0; i < 12; i++) cache.ask("p", `k${i}`, () => Promise.resolve(said(`s${i}`)));
    await tick();
    expect(cache.peek("p", "k11")).toEqual(said("s11"));
  });
});
