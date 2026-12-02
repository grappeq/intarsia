// The parts whose shapes are being written, for the whole page: the card and the toolbar see the same list.

import { describe, expect, it } from "vitest";
import { createWriting } from "./writing";

describe("the parts being written", () => {
  it("holds a part while its work runs, tells who listens, and lets go when it ends, as it ends", async () => {
    const writing = createWriting();
    const heard: (readonly number[])[] = [];
    const stop = writing.hear(() => heard.push(writing.looks()));
    let finish!: () => void;
    const work = writing.during(3, () => new Promise<string>((done) => (finish = () => done("written"))));
    expect(writing.has(3)).toBe(true);
    expect(writing.looks()).toEqual([3]);
    finish();
    expect(await work).toBe("written");
    expect(writing.has(3)).toBe(false);
    expect(heard).toEqual([[3], []]);
    stop();
    await writing.during(4, async () => undefined);
    expect(heard.length).toBe(2);
  });

  it("lets go of a part whose work fails, and keeps one written twice until both are done", async () => {
    const writing = createWriting();
    await expect(writing.during(1, async () => Promise.reject(new Error("no core")))).rejects.toThrow("no core");
    expect(writing.has(1)).toBe(false);
    let first!: () => void;
    const one = writing.during(2, () => new Promise<void>((done) => (first = done)));
    const two = writing.during(2, async () => undefined);
    await two;
    expect(writing.has(2)).toBe(true);
    first();
    await one;
    expect(writing.has(2)).toBe(false);
  });

  it("is the same list while nothing changes, for the page to draw again only on a change", () => {
    const writing = createWriting();
    expect(writing.looks()).toBe(writing.looks());
  });
});
