import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { SWEEP_AFTER, sweepAtStart } from "./sweep";

const fp = (digit: string) => digit.repeat(64);
const using = (...fingerprints: string[]): Pick<Project, "design"> => ({
  design: {
    sourceName: "",
    width: 100,
    height: 80,
    scale: 1,
    mirror: false,
    regions: [],
    models: fingerprints.map((fingerprint, i) => ({ id: i + 1, fingerprint, name: "part.step", up: "+z" as const, at: [0, 0] as [number, number], size: [1, 1, 1] as [number, number, number] })),
  },
});

/** A storage for the test, which says what it was asked. */
function storage(gone: string[] = []) {
  const asked: { keep: string[]; before: number }[] = [];
  return {
    asked,
    sweep: async (keep: string[], before: number) => {
      asked.push({ keep, before });
      return gone;
    },
  };
}

describe("the sweep when the app starts", () => {
  it("keeps the models of the open project, and leaves alone what was kept within the last day", async () => {
    const store = storage([fp("x")]);
    const now = 1_700_000_000_000;
    expect(await sweepAtStart({ onlyHere: true, open: using(fp("a"), fp("b"), fp("a")), now }, store.sweep)).toEqual([fp("x")]);
    expect(store.asked).toEqual([{ keep: [fp("a"), fp("b")], before: now - SWEEP_AFTER }]);
    expect(SWEEP_AFTER).toBe(86_400_000);
  });

  it("sweeps for a project without a drawing or without models, keeping nothing more than the kept projects use", async () => {
    const store = storage();
    await sweepAtStart({ onlyHere: true, open: { design: null }, now: 5 * SWEEP_AFTER }, store.sweep);
    await sweepAtStart({ onlyHere: true, open: using(), now: 5 * SWEEP_AFTER }, store.sweep);
    expect(store.asked.map((a) => a.keep)).toEqual([[], []]);
  });

  it("sweeps nothing where projects may be kept in a folder or on a server, whose models are here and not known to be used", async () => {
    const store = storage([fp("x")]);
    expect(await sweepAtStart({ onlyHere: false, open: using(fp("a")), now: 5 * SWEEP_AFTER }, store.sweep)).toEqual([]);
    expect(store.asked).toEqual([]);
  });

  it("fails as the storage does, for whoever called it to pass over", async () => {
    await expect(sweepAtStart({ onlyHere: true, open: using(), now: 0 }, () => Promise.reject(new Error("the database is gone")))).rejects.toThrow("the database is gone");
  });

  it("sweeps the folder or the server in use, and leaves the browser's store as it is", async () => {
    const browser = storage([fp("x")]);
    const place = storage([fp("y")]);
    const now = 1_700_000_000_000;
    for (const where of ["folder", "server"] as const) {
      expect(await sweepAtStart({ onlyHere: false, place: where, open: using(fp("a"), fp("a")), now }, browser.sweep, place.sweep)).toEqual([fp("y")]);
    }
    expect(place.asked).toEqual([
      { keep: [fp("a")], before: now - SWEEP_AFTER },
      { keep: [fp("a")], before: now - SWEEP_AFTER },
    ]);
    expect(browser.asked).toEqual([]);
  });

  it("sweeps nothing in a folder or on a server it is given no sweep for", async () => {
    const browser = storage([fp("x")]);
    expect(await sweepAtStart({ onlyHere: true, place: "folder", open: using(), now: 0 }, browser.sweep)).toEqual([]);
    expect(browser.asked).toEqual([]);
  });

  it("sweeps the browser's store, not the place's, where the browser is in use", async () => {
    const browser = storage([fp("x")]);
    const place = storage([fp("y")]);
    expect(await sweepAtStart({ onlyHere: true, place: "browser", open: using(), now: 5 * SWEEP_AFTER }, browser.sweep, place.sweep)).toEqual([fp("x")]);
    expect(await sweepAtStart({ onlyHere: false, place: "browser", open: using(), now: 5 * SWEEP_AFTER }, browser.sweep, place.sweep)).toEqual([]);
    expect(place.asked).toEqual([]);
    expect(browser.asked).toHaveLength(1);
  });

  it("fails as the place's sweep does, for whoever called it to pass over", async () => {
    await expect(sweepAtStart({ onlyHere: false, place: "server", open: using(), now: 0 }, storage().sweep, () => Promise.reject(new Error("a project could not be read")))).rejects.toThrow("a project could not be read");
  });
});
