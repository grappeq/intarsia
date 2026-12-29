import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import { countText, createTasks } from "../state/tasks";
import { createOpening, LOADING_KEY } from "./opening";
import type { ReadProgress } from "./reader";
import { partName } from "./scaledPart";
import point from "./fixtures/found-point-118.json";

const part = (id: number, name: string, extra: Partial<PlacedModel> = {}): PlacedModel => ({ ...(point.placed as PlacedModel), id, name, fingerprint: name, ...extra });
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

function setup({ kept = false } = {}) {
  const tasks = createTasks({ now: () => 0, later: () => () => {} });
  const had = new Set<string>();
  const reads = new Map<string, { answer: () => void; fail: () => void; tell: (progress: ReadProgress) => void }>();
  const sights = new Map<string, () => void>();
  const opened = createOpening({
    tasks,
    had: (model) => had.has(partName(model)),
    read: (model, tell) => new Promise<void>((answer, fail) => reads.set(model.name, { answer: () => (had.add(partName(model)), answer()), fail: () => fail(new Error("unreadable")), tell })),
    see: (model) => new Promise<void>((answer) => sights.set(model.name, answer)),
    kept: async () => kept,
  });
  const task = () => tasks.find(LOADING_KEY);
  return { tasks, had, reads, sights, opened, task };
}

describe("the loading of a project's parts", () => {
  it("is one of two where the shapes are to be checked, and ends only when the part is seen", async () => {
    const t = setup();
    t.opened("p", [part(1, "pen.step")]);
    await tick();
    expect(t.task()).toMatchObject({ label: "Loading pen.step", stage: "Reading the file", total: 2, view: "design", cancellable: false });
    expect(countText(t.task()!)).toBe("1 of 2");
    t.reads.get("pen.step")!.tell({ done: 0, total: 1 });
    expect(t.task()!.part).toBeNull();
    t.reads.get("pen.step")!.tell({ done: 1, total: 4 });
    expect(t.task()!.part).toBe(0.25);
    t.reads.get("pen.step")!.answer();
    await tick();
    // Read, not yet seen. Moved or turned meanwhile, it is the same loading.
    t.opened("p", [part(1, "pen.step", { at: [3, 3], turn: 90 })]);
    expect(t.task()).not.toBeNull();
    t.sights.get("pen.step")!();
    await tick();
    expect(t.task()).toBeNull();
  });

  it("has no count where the notes are kept", async () => {
    const t = setup({ kept: true });
    t.opened("p", [part(1, "pen.step")]);
    await tick();
    expect(countText(t.task()!)).toBe("");
  });

  it("counts several parts by part, and names none, as the reader may have any of them in hand", async () => {
    const t = setup();
    const models = [part(1, "a.step"), part(2, "b.step"), part(3, "c.step")];
    t.opened("p", models);
    await tick();
    expect(t.task()).toMatchObject({ label: "Loading 3 parts", stage: "Reading the files", total: 3, done: 0 });
    // How far it is comes from the one that says so, wherever it is in the list.
    t.reads.get("b.step")!.tell({ done: 1, total: 2 });
    expect(t.task()!.part).toBe(0.5);
    t.reads.get("a.step")!.answer();
    await tick();
    t.sights.get("a.step")!();
    await tick();
    expect(t.task()).toMatchObject({ stage: "Reading the files", done: 1 });
    expect(countText(t.task()!)).toBe("2 of 3");
  });

  it("ends for a part that cannot be read, and is not begun again for it", async () => {
    const t = setup();
    t.opened("p", [part(1, "pen.step")]);
    t.reads.get("pen.step")!.fail();
    await tick();
    expect(t.task()).toBeNull();
    t.opened("p", [part(1, "pen.step", { at: [1, 1] })]);
    expect(t.task()).toBeNull();
  });

  it("is nothing for a part already read, as after an import, nor for another size of one that was shown", async () => {
    const t = setup();
    t.had.add("pen.step");
    t.opened("p", [part(1, "pen.step")]);
    expect(t.task()).toBeNull();
    t.opened("p", [part(1, "pen.step", { scale: 2 })]);
    expect(t.task()).toBeNull();
    expect(t.reads.size).toBe(0);
  });

  it("ends when the part is removed or another project opened, and what ends late changes nothing", async () => {
    const t = setup();
    t.opened("p", [part(1, "pen.step")]);
    t.opened("p", []);
    expect(t.task()).toBeNull();
    t.opened("q", [part(1, "a.step")]);
    const old = t.task()!.id;
    t.opened("r", [part(1, "b.step")]);
    expect(t.task()!.id).not.toBe(old);
    t.reads.get("a.step")!.answer();
    await tick();
    expect(t.task()).toMatchObject({ label: "Loading b.step", done: 0 });
    t.opened("s", []);
    expect(t.task()).toBeNull();
  });
});
