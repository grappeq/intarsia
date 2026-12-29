import { describe, expect, it } from "vitest";
import { Cancelled } from "../core/calls";
import { createShapesRun } from "./shapesRun";

const shapes = (done: number, total: number) => ({ stage: "shapes" as const, done, total });

describe("the finding of a part's shapes, in several questions", () => {
  it("gives each question its share of the whole, so that what is told never goes back", async () => {
    const told: number[] = [];
    const tags: string[] = [];
    const run = createShapesRun({ onProgress: (part) => told.push(part) }, 2, () => {});
    for (let i = 0; i < 2; i++)
      await run.call(async (tag, onProgress) => {
        tags.push(tag);
        onProgress(shapes(0, 4));
        onProgress(shapes(2, 4));
        onProgress(shapes(4, 4));
      });
    expect(told).toEqual([...told].sort((a, b) => a - b));
    expect(told).toContain(0.25);
    expect(told).toContain(0.75);
    expect(told.at(-1)).toBe(1);
    expect(tags[0]).toBe(tags[1]);
  });

  it("tells nothing while the core counts nothing", async () => {
    const told: number[] = [];
    const run = createShapesRun({ onProgress: (part) => told.push(part) }, 2, () => {});
    await run.call(async (_tag, onProgress) => onProgress({ stage: "paths", done: 1, total: 2 }));
    await run.call(async (_tag, onProgress) => onProgress(shapes(0, 0)));
    expect(told).toEqual([]);
  });

  it("calls off the core's work under its tag, and asks no more", async () => {
    const stop = new AbortController();
    const off: string[] = [];
    const run = createShapesRun({ signal: stop.signal }, 2, (tag) => off.push(tag));
    let asked = "";
    await run.call(async (tag) => {
      asked = tag;
      stop.abort();
    });
    expect(off).toEqual([asked]);
    let again = false;
    await expect(run.call(async () => (again = true))).rejects.toBeInstanceOf(Cancelled);
    expect(again).toBe(false);
    expect(() => run.stopped()).toThrow(Cancelled);
  });

  it("calls off nothing once it is over", () => {
    const stop = new AbortController();
    const off: string[] = [];
    createShapesRun({ signal: stop.signal }, 1, (tag) => off.push(tag)).end();
    stop.abort();
    expect(off).toEqual([]);
  });
});
