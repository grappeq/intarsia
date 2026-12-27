// "Show chucks": off until switched on, and kept in the browser.

import { describe, expect, it } from "vitest";
import { CHUCKS_VIEW_KEY, createChucksView } from "./chucksView";

const storage = () => {
  const kept = new Map<string, string>();
  return { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), kept };
};

describe("the choice Show chucks", () => {
  it("is off with nothing kept", () => {
    expect(createChucksView(() => storage()).get()).toBe(false);
  });

  it("is kept in the browser once set", () => {
    const store = storage();
    createChucksView(() => store).set(true);
    expect(store.kept.get(CHUCKS_VIEW_KEY)).toBe("on");
    const next = createChucksView(() => store);
    expect(next.get()).toBe(true);
    next.set(false);
    expect(createChucksView(() => store).get()).toBe(false);
  });

  it("tells each hearer once a change, and none that has stopped hearing", () => {
    const view = createChucksView(() => storage());
    let heard = 0;
    const stop = view.hear(() => heard++);
    view.set(true);
    view.set(true);
    expect(heard).toBe(1);
    stop();
    view.set(false);
    expect(heard).toBe(1);
  });

  it("is off where the browser refuses the storage, and still switches", () => {
    const view = createChucksView(() => {
      throw new Error("no storage");
    });
    expect(view.get()).toBe(false);
    view.set(true);
    expect(view.get()).toBe(true);
  });
});
