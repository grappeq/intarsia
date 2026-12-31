import { describe, expect, it, vi } from "vitest";
import { createFirstTopView, FIRST_TOP_VIEW_KEY } from "./firstTopView";

const storage = (kept: Record<string, string> = {}) => ({ getItem: (key: string) => kept[key] ?? null, setItem: (key: string, value: string) => void (kept[key] = value) });

describe("Show first top", () => {
  it("is on where nothing is kept, and off where the browser has it as off", () => {
    expect(createFirstTopView(() => storage()).get()).toBe(true);
    expect(createFirstTopView(() => storage({ [FIRST_TOP_VIEW_KEY]: "off" })).get()).toBe(false);
    expect(createFirstTopView(() => storage({ [FIRST_TOP_VIEW_KEY]: "on" })).get()).toBe(true);
  });

  it("is remembered, and says when it changes", () => {
    const kept: Record<string, string> = {};
    const view = createFirstTopView(() => storage(kept));
    const heard = vi.fn();
    view.hear(heard);
    view.set(false);
    expect(kept[FIRST_TOP_VIEW_KEY]).toBe("off");
    expect(createFirstTopView(() => storage(kept)).get()).toBe(false);
    view.set(false);
    view.set(true);
    expect(kept[FIRST_TOP_VIEW_KEY]).toBe("on");
    expect(heard).toHaveBeenCalledTimes(2);
  });

  it("is on, and still switches, where the browser refuses its storage", () => {
    const view = createFirstTopView(() => {
      throw new Error("refused");
    });
    expect(view.get()).toBe(true);
    view.set(false);
    expect(view.get()).toBe(false);
  });
});
