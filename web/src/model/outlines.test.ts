import { describe, expect, it } from "vitest";
import type { PlacedModel } from "../core/types";
import type { Outline } from "./outline";
import { createOutlines, TRY_AGAIN, unreadNote } from "./outlines";
import { MissingModel } from "./parts";
import type { ReadPart } from "./reader";

const fp = (digit: string) => digit.repeat(64);
const model = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: fp("a"), name: "part.step", up: "+z", at: [20, 30], size: [40, 20, 6], ...extra });
const part: ReadPart = { triangles: new Float32Array(9), size: [40, 20, 6], bodies: 1, kinds: {} };
const square: Outline[] = [{ outer: [[0, 0], [40, 0], [40, 20], [0, 20]], holes: [] }];

/** Parts and a core for the test: which models are kept can be changed, and what was asked is counted. */
function world() {
  const state = { kept: new Set([fp("a")]), broken: "", clock: 1_000_000, parts: 0, worked: [] as PlacedModel[], gates: [] as (() => void)[], held: false };
  const outlines = createOutlines(
    async ({ fingerprint }) => {
      state.parts++;
      if (state.held) await new Promise<void>((go) => state.gates.push(go));
      if (!state.kept.has(fingerprint)) throw new MissingModel(fingerprint);
      if (state.broken) throw new Error(state.broken);
      return part;
    },
    async (_part, placed) => {
      state.worked.push(placed);
      return square;
    },
    () => state.clock,
  );
  return { outlines, state, letGo: () => state.gates.splice(0).forEach((go) => go()) };
}

describe("what is known of a placed model's outline", () => {
  it("is nothing until it is asked for, and the outline once it is worked out", async () => {
    const { outlines, state } = world();
    expect(outlines.get(model())).toBeUndefined();
    await outlines.ask(model());
    expect(outlines.get(model())).toEqual({ outlines: square });
    // Worked out for the part at the stock's corner, on its bottom.
    expect(state.worked[0].at).toEqual([0, 0]);
  });

  it("is worked out once, however often it is asked for and wherever the part lies", async () => {
    const { outlines, state } = world();
    const first = outlines.ask(model());
    expect(outlines.ask(model({ at: [0, 0] }))).toBe(first);
    await first;
    expect(outlines.ask(model())).toBeNull();
    expect(outlines.ask(model({ id: 2, at: [50, 50], lift: 2 }))).toBeNull();
    expect(state.worked.length).toBe(1);
    // Another side up is another outline.
    await outlines.ask(model({ up: "-z" }));
    expect(state.worked.length).toBe(2);
  });

  it("is that the model is missing, or why it could not be read", async () => {
    const { outlines, state } = world();
    await outlines.ask(model({ fingerprint: fp("b") }));
    expect(outlines.get(model({ fingerprint: fp("b") }))).toEqual({ missing: true });
    state.broken = "the reader could not be fetched";
    await outlines.ask(model());
    expect(outlines.get(model())).toEqual({ failed: "the reader could not be fetched" });
  });

  it("is tried again after a while when it could not be had, and not before", async () => {
    const { outlines, state } = world();
    state.broken = "the reader could not be fetched";
    await outlines.ask(model());
    state.broken = "";
    // At once, nothing is asked anew: a drawing that is drawn again and again must not read a bad file each time.
    expect(outlines.ask(model())).toBeNull();
    expect(state.parts).toBe(1);
    state.clock += TRY_AGAIN;
    const again = outlines.ask(model());
    // Until the answer is there, what was known stands.
    expect(outlines.get(model())).toEqual({ failed: "the reader could not be fetched" });
    await again;
    expect(outlines.get(model())).toEqual({ outlines: square });
    // An outline that is had is never worked out again.
    state.clock += 100 * TRY_AGAIN;
    expect(outlines.ask(model())).toBeNull();
  });

  it("is looked for again at once when the model's file has been brought, and those who listen are told", async () => {
    const { outlines, state } = world();
    const missing = model({ fingerprint: fp("b") });
    await outlines.ask(missing);
    await outlines.ask(model());
    let heard = 0;
    const stop = outlines.hear(() => heard++);
    state.kept.add(fp("b"));
    outlines.lookAgain(fp("b"));
    expect([heard, outlines.looks()]).toEqual([1, 1]);
    // What was missing is forgotten; an outline that is had stays.
    expect(outlines.get(missing)).toBeUndefined();
    expect(outlines.get(model())).toEqual({ outlines: square });
    await outlines.ask(missing);
    expect(outlines.get(missing)).toEqual({ outlines: square });
    stop();
    outlines.lookAgain(fp("b"));
    expect(heard).toBe(1);
  });

  it("does not say a model is missing that was brought while it was being looked for", async () => {
    const { outlines, state, letGo } = world();
    const missing = model({ fingerprint: fp("b") });
    state.held = true;
    const asked = outlines.ask(missing);
    // The file is brought while the store is still being asked whether it has it.
    outlines.lookAgain(fp("b"));
    // The store answers the first asking: it had none.
    letGo();
    await new Promise((soon) => setTimeout(soon, 0));
    // That is not taken for an answer: the model is asked for anew, and by now it is kept.
    expect(state.parts).toBe(2);
    expect(outlines.get(missing)).toBeUndefined();
    state.kept.add(fp("b"));
    letGo();
    await asked;
    expect(outlines.get(missing)).toEqual({ outlines: square });
  });
});

describe("what is said beside a part whose outline is not there", () => {
  it("is why, and nothing for a part that is drawn or still being read", () => {
    expect(unreadNote({ missing: true })).toBe(" (its STEP file is not kept in this browser)");
    expect(unreadNote({ failed: "whatever" })).toBe(" (its STEP file could not be read)");
    expect(unreadNote({ outlines: [] })).toBe("");
    expect(unreadNote(undefined)).toBe("");
  });

  it("says where models are kept, where they are kept elsewhere than in this browser", () => {
    expect(unreadNote({ missing: true }, "on the server")).toBe(" (its STEP file is not kept on the server)");
    expect(unreadNote({ failed: "whatever" }, "on the server")).toBe(" (its STEP file could not be read)");
  });
});
