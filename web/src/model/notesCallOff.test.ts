// The calling off of a search for a part's notes: when its part is gone, or the
// notes are had another way.

import { describe, expect, it, vi } from "vitest";
import { Cancelled } from "../core/calls";
import type { PlacedModel } from "../core/types";
import { createFeatureNotes, type Found } from "./notes";
import point from "./fixtures/found-point-118.json";

const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ ...(point.placed as PlacedModel), ...extra });

/** Searches that answer when told, and remember their signals. */
function searches() {
  const all: { signal: AbortSignal; answer: (found: Found) => void; fail: (error: Error) => void }[] = [];
  const search = vi.fn((_model: PlacedModel, signal: AbortSignal) => new Promise<Found>((answer, fail) => all.push({ signal, answer, fail })));
  return { all, search };
}

describe("a search for notes", () => {
  it("is called off when its part is gone, is no failure, and is made again when asked", async () => {
    const { all, search } = searches();
    const notes = createFeatureNotes(search);
    const asked = notes.ask(part())!;
    notes.only([part({ at: [50, 50] })]);
    expect(all[0].signal.aborted).toBe(false);
    notes.only([part({ fingerprint: "other" })]);
    expect(all[0].signal.aborted).toBe(true);
    const again = notes.ask(part())!;
    expect(search).toHaveBeenCalledTimes(2);
    all[0].fail(new Cancelled());
    await asked;
    // The end of the old one does not forget the new one.
    expect(notes.ask(part())).toBe(again);
    all[1].answer({ shapes: [], notes: ["ok"] });
    await again;
    expect(notes.get(part())?.notes).toEqual(["ok"]);
  });

  it("is called off by notes put meanwhile, which its late answer does not replace", async () => {
    const { all, search } = searches();
    const notes = createFeatureNotes(search);
    const asked = notes.ask(part())!;
    notes.put(part(), { shapes: [], notes: ["written"] });
    expect(all[0].signal.aborted).toBe(true);
    all[0].answer({ shapes: [], notes: ["late"] });
    await asked;
    expect(notes.get(part())?.notes).toEqual(["written"]);
  });

  it("remembers a failure, but not a call-off that came from elsewhere", async () => {
    const { all, search } = searches();
    const notes = createFeatureNotes(search);
    const first = notes.ask(part())!;
    all[0].fail(new Cancelled());
    await first;
    const second = notes.ask(part())!;
    all[1].fail(new Error("broke"));
    await second;
    expect(notes.ask(part())).toBeNull();
  });
});
