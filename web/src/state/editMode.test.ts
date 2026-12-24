import { beforeEach, describe, expect, it } from "vitest";
import { dragHeld, dragKey, endMode, editMode, holdDrag, modeForProject, setEditMode, subscribeEditMode, whenModeChanges } from "./editMode";

const seen: string[] = [];
whenModeChanges((was, now) => void seen.push(`${was}>${now}`));

beforeEach(() => {
  setEditMode(null);
  seen.length = 0;
});

describe("the mode that is on", () => {
  it("is one at a time: turning one on ends the other, and a mode ends only itself", () => {
    setEditMode("rotate");
    setEditMode("move");
    expect(editMode()).toBe("move");
    endMode("rotate");
    expect(editMode()).toBe("move");
    endMode("move");
    expect(editMode()).toBeNull();
    expect(seen).toEqual(["null>rotate", "rotate>move", "move>null"]);
  });

  it("puts back a held drag, while its mode is still on, before another takes over", () => {
    setEditMode("rotate");
    const put: (string | null)[] = [];
    const letGo = holdDrag(() => (put.push(editMode()), letGo()));
    setEditMode("scale");
    expect(put).toEqual(["rotate"]);
    expect(dragHeld()).toBe(false);
  });

  it("tells its readers of a change, and of none where nothing changes", () => {
    let told = 0;
    const stop = subscribeEditMode(() => told++);
    setEditMode("move");
    setEditMode("move");
    stop();
    expect(told).toBe(1);
  });

  it("ends with another project", () => {
    modeForProject("a");
    setEditMode("move");
    modeForProject("a");
    expect(editMode()).toBe("move");
    modeForProject("b");
    expect(editMode()).toBeNull();
  });

  it("puts a held drag back on Escape, and lets no other key through to it", () => {
    let put = 0;
    let stopped = 0;
    const onKey = dragKey(() => put++);
    const event = (key: string) => ({ key, preventDefault: () => undefined, stopImmediatePropagation: () => void stopped++ });
    onKey(event("a"));
    onKey(event("Escape"));
    expect([put, stopped]).toEqual([1, 1]);
  });
});
