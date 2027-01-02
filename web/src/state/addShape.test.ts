import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import { Cancelled } from "../core/calls";
import type { Brought } from "../model/bring";
import type { MadeShape } from "../model/madeShape";
import { addShape, type AddHost } from "./addShape";
import { editMode, setEditMode } from "./editMode";
import { forgetMade, madeState } from "./madeMode";
import { newProject } from "./model";

const shape: MadeShape = { kind: "cuboid", width: 40, height: 30, tall: 20 };
const placed = { how: "placed", placed: { id: 3 }, text: "Cuboid 1: 40 × 30 × 20 mm." } as unknown as Brought;

/** A page whose load ends when asked to. */
function page() {
  let end!: (got: Brought) => void;
  let fail!: (error: unknown) => void;
  const done: string[] = [];
  const now = { project: newProject(), selected: "|" };
  const host: AddHost = {
    now: () => ({ ...now }),
    load: vi.fn(() => new Promise<Brought>((resolve, reject) => ([end, fail] = [resolve, reject]))),
    select: (part) => void done.push(`select ${part}`),
    say: (notice) => void done.push(`${notice.kind}: ${notice.text}`),
  };
  return { host, done, now, end: (got = placed) => end(got), fail: (error: unknown) => fail(error) };
}

beforeEach(() => {
  forgetMade();
  setEditMode(null);
  setEditMode("cuboid");
});

describe("Add", () => {
  it("ends the mode, selects the part and says what came", async () => {
    const { host, done, end } = page();
    const added = addShape(shape, host);
    end();
    await added;
    expect(editMode()).toBeNull();
    expect(done).toEqual(["select 3", "info: Cuboid 1: 40 × 30 × 20 mm."]);
  });

  it("adds one of two fast presses, and nothing of sizes that are none", async () => {
    const { host, end } = page();
    const first = addShape(shape, host);
    await addShape(shape, host);
    expect(host.load).toHaveBeenCalledTimes(1);
    expect(madeState().adding).toBe(true);
    end();
    await first;
    expect(madeState().adding).toBe(false);
    await addShape({ ...shape, width: 0 }, host);
    expect(host.load).toHaveBeenCalledTimes(1);
  });

  it("takes neither the selection nor the mode from a user who has gone on", async () => {
    for (const goOn of [(p: ReturnType<typeof page>) => void (p.now.selected = "1|"), (p: ReturnType<typeof page>) => void (p.now.project = newProject()), () => setEditMode("move")]) {
      setEditMode("cuboid");
      const p = page();
      const added = addShape(shape, p.host);
      goOn(p);
      const mode = editMode();
      p.end();
      await added;
      expect(editMode()).toBe(mode);
      expect(p.done).toEqual(["info: Cuboid 1: 40 × 30 × 20 mm."]);
    }
  });

  it("leaves a mode left and come back to as it is", async () => {
    const p = page();
    const added = addShape(shape, p.host);
    setEditMode(null);
    setEditMode("cuboid");
    p.end();
    await added;
    expect(editMode()).toBe("cuboid");
    expect(p.done).toHaveLength(1);
  });

  it("says a load called off and one that failed as for a file, and stays in the mode", async () => {
    const off = page();
    const first = addShape(shape, off.host);
    off.fail(new Cancelled());
    await first;
    expect(off.done).toEqual(["info: Loading Cuboid 1 was cancelled. Nothing was added."]);
    const bad = page();
    const second = addShape(shape, bad.host);
    bad.fail(new Error("It came to nothing."));
    await second;
    expect(bad.done).toEqual(["error: It came to nothing."]);
    expect(editMode()).toBe("cuboid");
    expect(madeState().adding).toBe(false);
  });
});
