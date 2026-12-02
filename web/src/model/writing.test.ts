// The parts whose shapes are being written, for the whole page: the card and the toolbar see the same list.

import { describe, expect, it } from "vitest";
import { createWriting, writingKey } from "./writing";

describe("the parts being written", () => {
  it("holds a part while its work runs, tells who listens, and lets go when it ends, as it ends", async () => {
    const writing = createWriting();
    const heard: (readonly string[])[] = [];
    const stop = writing.hear(() => heard.push(writing.looks()));
    let finish!: () => void;
    const work = writing.during(writingKey("p", 3), () => new Promise<string>((done) => (finish = () => done("written"))));
    expect(writing.has(writingKey("p", 3))).toBe(true);
    expect(writing.looks()).toEqual(["p:3"]);
    finish();
    expect(await work).toBe("written");
    expect(writing.has(writingKey("p", 3))).toBe(false);
    expect(heard).toEqual([["p:3"], []]);
    stop();
    await writing.during(writingKey("p", 4), async () => undefined);
    expect(heard.length).toBe(2);
  });

  it("lets go of a part whose work fails, and keeps one written twice until both are done", async () => {
    const writing = createWriting();
    await expect(writing.during(writingKey("p", 1), async () => Promise.reject(new Error("no core")))).rejects.toThrow("no core");
    expect(writing.has(writingKey("p", 1))).toBe(false);
    let first!: () => void;
    const one = writing.during(writingKey("p", 2), () => new Promise<void>((done) => (first = done)));
    const two = writing.during(writingKey("p", 2), async () => undefined);
    await two;
    expect(writing.has(writingKey("p", 2))).toBe(true);
    first();
    await one;
    expect(writing.has(writingKey("p", 2))).toBe(false);
  });

  it("tells a part of one project from the part of the same number in another, opened while the first is written", async () => {
    const writing = createWriting();
    let finish!: () => void;
    const work = writing.during(writingKey("first", 1), () => new Promise<void>((done) => (finish = done)));
    // Another project is opened: its part 1 is not being written, and can be turned or written itself.
    expect(writing.has(writingKey("second", 1))).toBe(false);
    await writing.during(writingKey("second", 1), async () => expect(writing.has(writingKey("first", 1))).toBe(true));
    finish();
    await work;
    expect(writing.looks()).toEqual([]);
  });

  it("is the same list while nothing changes, for the page to draw again only on a change", () => {
    const writing = createWriting();
    expect(writing.looks()).toBe(writing.looks());
  });
});
