import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { Design, PlacedModel } from "../core/types";
import type { Replaced } from "../model/replace";
import { dropDrag, holdDrag, setEditMode } from "./editMode";
import { newProject } from "./model";
import { turnedNow } from "./rotateTurned";
import { scaleState } from "./scaleMode";
import { nextPart, resetParts, scalingPart } from "./scaleParts";
import { forgetMadeSizes, madeAsked, madeState, typeMadeSize, type MadeHost } from "./scaleMade";

const part: PlacedModel = { id: 4, fingerprint: "a".repeat(64), name: "Cuboid 1", up: "+z", at: [10, 20], size: [40, 30, 20] };
const design: Design = { sourceName: "", width: 200, height: 120, scale: 1, mirror: false, regions: [], models: [part] };
const project = { ...newProject(), design };
const turned = turnedNow(project, { project: project.id, shapes: [], parts: [4], anchor: 6, zRef: "top" })!;
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

/** A page whose resizes end when asked to. */
function page() {
  const calls: { sizes: object; about: number[]; end: (got: Replaced) => void; fail: (error: Error) => void }[] = [];
  const said: string[] = [];
  const at = { project: project.id };
  const host: MadeHost = {
    project: () => at.project,
    has: () => true,
    resize: (_part, sizes, about) => new Promise<Replaced>((end, fail) => calls.push({ sizes, about, end, fail })),
    say: (notice) => void said.push(`${notice.kind}: ${notice.text}`),
  };
  return { host, calls, said, at };
}
const done = { how: "replaced", text: "Cuboid 1: done." } as Replaced;

beforeEach(() => {
  resetParts();
  forgetMadeSizes();
  dropDrag();
  setEditMode(null);
  setEditMode("scale");
});

describe("a size typed for a made shape", () => {
  it("is made one at a time, about the reference point at the time it was typed", async () => {
    const { host, calls, said } = page();
    typeMadeSize(host, turned, "width", 50);
    typeMadeSize(host, turned, "tall", 8);
    expect(calls).toHaveLength(1);
    expect([calls[0].sizes, calls[0].about]).toEqual([{ width: 50 }, [0, 0, 1]]);
    expect(madeAsked(turned.key)).toEqual({ width: 50, tall: 8 });
    expect(scalingPart()).toBe(true);
    calls[0].end(done);
    await settle();
    expect(calls[1].sizes).toEqual({ tall: 8 });
    expect(madeState().settled.width).toBe(1);
    calls[1].end({ how: "same", text: "no change" });
    await settle();
    expect(madeAsked(turned.key)).toEqual({});
    expect(scalingPart()).toBe(false);
    expect(said).toEqual(["info: Cuboid 1: done."]);
  });

  it("waits while a handle is held", async () => {
    const { host, calls } = page();
    holdDrag(() => undefined);
    typeMadeSize(host, turned, "width", 50);
    expect(calls).toHaveLength(0);
    dropDrag();
    nextPart();
    expect(calls).toHaveLength(1);
  });

  it("is said refused in the row, or as a notice once the mode is over", async () => {
    const { host, calls, said } = page();
    typeMadeSize(host, turned, "width", 0);
    calls[0].fail(new Error("Width must be at least 0.1 mm."));
    await settle();
    expect(scaleState().fault).toEqual({ key: turned.key, text: "Width must be at least 0.1 mm." });
    expect(said).toEqual([]);
    typeMadeSize(host, turned, "width", 0);
    expect(scaleState().fault).toBeNull();
    setEditMode(null);
    calls[1].fail(new Error("Width must be at least 0.1 mm."));
    await settle();
    expect(said).toEqual(["error: Not resized. Width must be at least 0.1 mm."]);
  });

  it("is not made in another project than it was typed in", async () => {
    const { host, calls, said, at } = page();
    typeMadeSize(host, turned, "width", 50);
    typeMadeSize(host, turned, "width", 60);
    at.project = "another";
    calls[0].end(done);
    await settle();
    expect(calls).toHaveLength(1);
    expect(said[1]).toBe("info: Not resized: it is no longer there, or another project is open.");
    expect(scalingPart()).toBe(false);
  });
});
