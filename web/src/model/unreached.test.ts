import { describe, expect, it } from "vitest";
import type { Unreached } from "../core/types";
import { createUnreachedNotes, unreachedKey } from "./unreached";
import { plate, pocket, project, topShapes, turn } from "./testParts";

const said: Unreached = { model: 1, from: ["top", "bottom"], byFaces: false, faces: [], area: 0 };

describe("what no side reaches, kept for the visit", () => {
  const p = project([pocket("a", []), turn()], topShapes());
  const model = plate();

  it("is asked for once for what it hangs on, and given after", async () => {
    let calls = 0;
    const notes = createUnreachedNotes(async () => (calls++, said));
    expect(notes.get(p, model)).toBeUndefined();
    await notes.ask(p, model);
    expect(notes.ask(p, model)).toBeNull();
    expect(notes.get(p, model)).toBe(said);
    expect(calls).toBe(1);
  });

  it("is a null for a list with no turn that counts, which is an answer", async () => {
    const notes = createUnreachedNotes(async () => null);
    await notes.ask(p, model);
    expect(notes.get(p, model)).toBeNull();
  });

  it("is asked again when the part, its place, the stock or the list's turns change, and not for anything else", async () => {
    let calls = 0;
    const notes = createUnreachedNotes(async () => (calls++, said));
    await notes.ask(p, model);
    const asks = async (project: typeof p, placed = model) => void (await notes.ask(project, placed));
    await asks({ ...p, name: "renamed", steps: [...p.steps, pocket("c", [])] });
    expect(calls).toBe(1);
    await asks(p, plate({ at: [11, 10] }));
    await asks(p, plate({ turn: 20 }));
    await asks(p, plate({ lift: 1 }));
    await asks({ ...p, base: { ...p.base, thickness: 15 } });
    await asks({ ...p, steps: p.steps.map((s) => (s.id === "t1" ? { ...s, suppressed: true } : s)) });
    await asks({ ...p, steps: p.steps.map((s) => (s.id === "t1" ? { ...s, task: { type: "turn" as const, about: "x" as const, angle: 180 } } : s)) });
    // A turn's moves, whatever they are: a quarter turn, a spin about Z, moves in a list, each in its order.
    const turned = (task: Record<string, unknown>) => ({ ...p, steps: p.steps.map((s) => (s.id === "t1" ? { ...s, task: { type: "turn" as const, ...task } } : s)) });
    await asks(turned({ about: "x", angle: 90 }));
    await asks(turned({ about: "z", angle: 90 }));
    await asks(turned({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] }));
    await asks(turned({ moves: [{ about: "z", angle: 90 }, { about: "x", angle: 270 }] }));
    expect(calls).toBe(11);
    expect(new Set([unreachedKey(p, model), unreachedKey(p, plate({ id: 2 }))]).size).toBe(2);
  });

  it("is asked again when the part's lathe profile comes, goes or takes another stretch, and not for another part's", () => {
    const with_ = (task: Record<string, unknown>, more: Record<string, unknown> = {}) =>
      ({ ...p, base: { ...p.base, held: "axis" }, steps: [...p.steps, { ...p.steps[0], id: "l", task: { type: "lathe", model: model.id, clearingToolIds: [], ...task }, ...more }] }) as unknown as typeof p;
    const none = unreachedKey({ ...p, base: { ...p.base, held: "axis" } } as typeof p, model);
    expect(new Set([none, unreachedKey(with_({}), model), unreachedKey(with_({ to: 10 }), model), unreachedKey(with_({ from: 10 }), model)]).size).toBe(4);
    expect(unreachedKey(with_({}, { suppressed: true }), model)).toBe(none);
    expect(unreachedKey(with_({ model: 2 }), model)).toBe(none);
    expect(unreachedKey(with_({ neck: 3 }), model)).toBe(unreachedKey(with_({}), model));
  });

  it("keeps a failure as unknown, says why, and asks again when told a file was brought", async () => {
    let fail = true;
    const notes = createUnreachedNotes(async () => {
      if (fail) throw new Error("It has no file.");
      return said;
    });
    await notes.ask(p, model);
    expect(notes.get(p, model)).toBeUndefined();
    expect(notes.failure(p, model)).toBe("It has no file.");
    fail = false;
    notes.lookAgain();
    await notes.ask(p, model);
    expect(notes.get(p, model)).toBe(said);
  });

  it("tells those who listen when an answer comes", async () => {
    const notes = createUnreachedNotes(async () => said);
    let heard = 0;
    const stop = notes.hear(() => heard++);
    const before = notes.looks();
    await notes.ask(p, model);
    expect(heard).toBe(1);
    expect(notes.looks()).toBe(before + 1);
    stop();
    await notes.ask(p, plate({ at: [1, 1] }));
    expect(heard).toBe(1);
  });
});
