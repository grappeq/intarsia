import { describe, expect, it } from "vitest";
import { isCancelled } from "../core/calls";
import type { CoreProgress } from "../core/protocol";
import type { PlacedModel } from "../core/types";
import { createTasks, headline } from "../state/tasks";
import type { Found } from "./notes";
import { checkKey, createLoneCore, createNotesSearch } from "./shapesSearch";
import point from "./fixtures/found-point-118.json";

const model = point.placed as PlacedModel;
const found: Found = { shapes: [], notes: [] };
const tick = () => new Promise((resolve) => setTimeout(resolve, 0));

function cores() {
  const all: { ended: boolean }[] = [];
  const spawn = () => {
    const core = { ended: false, dispose: () => void (core.ended = true) };
    all.push(core);
    return core;
  };
  return { all, spawn };
}

/** A job that ends when told. */
function held<T>() {
  let answer!: (value: T) => void, fail!: (error: Error) => void;
  const promise = new Promise<T>((a, f) => ((answer = a), (fail = f)));
  return { promise, answer, fail };
}

describe("the core of its own", () => {
  it("is started for a job, takes one at a time, and is ended when none is left", async () => {
    const { all, spawn } = cores();
    const run = createLoneCore(spawn);
    expect(all).toHaveLength(0);
    const [one, two] = [held<number>(), held<number>()];
    let secondStarted = false;
    const first = run(new AbortController().signal, () => one.promise);
    const second = run(new AbortController().signal, () => ((secondStarted = true), two.promise));
    await tick();
    expect(secondStarted).toBe(false);
    one.answer(1);
    expect(await first).toBe(1);
    await tick();
    expect([all.length, all[0].ended, secondStarted]).toEqual([1, false, true]);
    two.answer(2);
    expect(await second).toBe(2);
    await tick();
    expect(all[0].ended).toBe(true);
  });

  it("is ended after a failure, and a new one takes the next", async () => {
    const { all, spawn } = cores();
    const run = createLoneCore(spawn);
    const one = held<number>();
    const first = run(new AbortController().signal, () => one.promise);
    const second = run(new AbortController().signal, async () => 2);
    one.fail(new Error("The core worker failed to load"));
    await expect(first).rejects.toThrow("failed to load");
    expect(await second).toBe(2);
    await tick();
    expect(all.map((core) => core.ended)).toEqual([true, true]);
  });

  it("is ended at once for a job called off, and answers one called off while it waits", async () => {
    const { all, spawn } = cores();
    const run = createLoneCore(spawn);
    const [a, b] = [new AbortController(), new AbortController()];
    let ran = false;
    const first = run(a.signal, () => new Promise<never>(() => {}));
    const second = run(b.signal, async () => void (ran = true));
    b.abort();
    await expect(second).rejects.toSatisfy(isCancelled);
    await tick();
    a.abort();
    await expect(first).rejects.toSatisfy(isCancelled);
    await tick();
    expect(all.map((core) => core.ended)).toEqual([true]);
    expect(ran).toBe(false);
  });
});

describe("the search for a part's notes", () => {
  const tasks = () => createTasks({ now: () => 0, later: (fn) => (fn(), () => {}) });

  it("is a task with how far it is, which the header says in hundredths, and which ends with it", async () => {
    const list = tasks();
    const answer = held<Found>();
    let tell!: (progress: CoreProgress) => void;
    const search = createNotesSearch({ spawn: cores().spawn, part: async () => "part", ask: (_core, _part, _model, onProgress) => ((tell = onProgress), answer.promise), tasks: list });
    const going = search(model, new AbortController().signal);
    await tick();
    expect(list.find(checkKey(model))).toMatchObject({ label: "Checking shapes", part: null, heavy: false, place: "inline", view: "design" });
    tell({ stage: "shapes", done: 7, total: 20 });
    expect(headline(list.get())?.text).toBe("Checking shapes · 35%");
    // Behind other work, the header speaks of that.
    const other = list.start({ key: "x", label: "Working" });
    expect(headline(list.get())?.text).toBe("Working");
    other.end();
    answer.answer(found);
    expect(await going).toEqual(found);
    expect(list.get()).toEqual([]);
  });

  it("ends its task when called off or failing, and starts none when called off while the part is read", async () => {
    const list = tasks();
    const read = held<string>();
    const search = createNotesSearch({ spawn: cores().spawn, part: () => read.promise, ask: () => new Promise<Found>(() => {}), tasks: list });
    const early = new AbortController();
    const before = search(model, early.signal);
    early.abort();
    read.answer("part");
    await expect(before).rejects.toSatisfy(isCancelled);
    expect(list.get()).toEqual([]);

    const later = new AbortController();
    const going = search(model, later.signal);
    await tick();
    expect(list.get()).toHaveLength(1);
    later.abort();
    expect(list.get()).toEqual([]);
    await expect(going).rejects.toSatisfy(isCancelled);

    const failing = createNotesSearch({ spawn: cores().spawn, part: async () => "part", ask: () => Promise.reject(new Error("no")), tasks: list });
    await expect(failing(model, new AbortController().signal)).rejects.toThrow("no");
    expect(list.get()).toEqual([]);
  });
});
