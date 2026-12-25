import { describe, expect, it } from "vitest";
import { createGiven, MOST_GIVEN, NOT_GIVEN, withGiven } from "./given";
import { partName } from "./scaledPart";

const fp = (digit: string) => partName({ fingerprint: digit.repeat(64) });

describe("the parts the core was given", () => {
  it("are held by their names, and one that was not given is said not to be", () => {
    const given = createGiven<string>();
    given.give(fp("a"), "part a");
    expect(given.of(fp("a"))).toBe("part a");
    expect(given.has(fp("a"))).toBe(true);
    expect(given.has(fp("b"))).toBe(false);
    expect(() => given.of(fp("b"))).toThrow(NOT_GIVEN);
  });

  it("are kept when they come with a question, and that one is what the question is about", () => {
    const given = createGiven<string>();
    expect(given.of(fp("a"), "part a")).toBe("part a");
    expect(given.of(fp("a"))).toBe("part a");
    // Given anew, the new one is held.
    expect(given.of(fp("a"), "part a, read again")).toBe("part a, read again");
    expect(given.of(fp("a"))).toBe("part a, read again");
  });

  it("are so many at most: one more, and the one used longest ago goes", () => {
    const given = createGiven<number>(3);
    for (const [i, digit] of ["a", "b", "c"].entries()) given.give(fp(digit), i);
    // Asked about, the first is the one used last.
    expect(given.of(fp("a"))).toBe(0);
    given.give(fp("d"), 4);
    expect(["a", "b", "c", "d"].map((digit) => given.has(fp(digit)))).toEqual([true, false, true, true]);
    expect(MOST_GIVEN).toBeGreaterThanOrEqual(2);
  });
});

/** A core for the test, which holds so many parts and counts what is asked of it. */
function core(most = MOST_GIVEN) {
  const state = { held: createGiven<string>(most), sent: 0, asks: 0, failing: "" };
  return {
    state,
    /** A question about the part of a model, as the page asks it: with the part when told to send it. */
    ask: (digit: string) => async (withPart: boolean) => {
      state.asks++;
      if (withPart) state.sent++;
      if (state.failing) throw new Error(state.failing);
      return `outline of ${state.held.of(fp(digit), withPart ? `part ${digit}` : undefined)}`;
    },
  };
}

describe("asking the core about a part", () => {
  it("sends the part when the core does not hold it, with the question asked again", async () => {
    const c = core();
    expect(await withGiven(c.ask("a"))).toBe("outline of part a");
    expect([c.state.sent, c.state.asks]).toEqual([1, 2]);
  });

  it("does not send a part the core holds", async () => {
    const c = core();
    await withGiven(c.ask("a"));
    await withGiven(c.ask("a"));
    await withGiven(c.ask("a"));
    expect([c.state.sent, c.state.asks]).toEqual([1, 4]);
  });

  it("sends it again when the core has been started anew and holds nothing", async () => {
    const c = core();
    await withGiven(c.ask("a"));
    c.state.held = createGiven<string>();
    expect(await withGiven(c.ask("a"))).toBe("outline of part a");
    expect(c.state.sent).toBe(2);
  });

  it("answers for every part when more are asked about at once than the core holds", async () => {
    // A project with eight different models, opened: all eight outlines are asked for before any answer is back. The core holds
    // three. Every first asking fails, and every second comes with its part, whatever the core has let go of meanwhile.
    const c = core(3);
    const digits = ["a", "b", "c", "d", "e", "f", "0", "1"];
    const answers = await Promise.all(digits.map((digit) => withGiven(c.ask(digit))));
    expect(answers).toEqual(digits.map((digit) => `outline of part ${digit}`));
    expect(c.state.sent).toBe(8);
    // And again, by turns: each is answered, sent anew only when it was let go of.
    for (const digit of [...digits, ...digits]) expect(await withGiven(c.ask(digit))).toBe(`outline of part ${digit}`);
  });

  it("passes on any other failure without sending the part, and a failure of the second asking", async () => {
    const c = core();
    c.state.failing = "the triangles make no sense";
    await expect(withGiven(c.ask("a"))).rejects.toThrow("make no sense");
    expect(c.state.sent).toBe(0);
    // A core that says it has no part even when the part comes with the question: that is passed on, and not asked a third time.
    const deaf = { asks: 0 };
    await expect(
      withGiven(async () => {
        deaf.asks++;
        throw new Error(NOT_GIVEN);
      }),
    ).rejects.toThrow(NOT_GIVEN);
    expect(deaf.asks).toBe(2);
    // The second asking fails otherwise, as when the part is too large to send.
    await expect(withGiven((withPart) => Promise.reject(new Error(withPart ? "too large to send" : NOT_GIVEN)))).rejects.toThrow("too large to send");
    // What is no error at all is passed on as it is.
    await expect(withGiven(() => Promise.reject("a word"))).rejects.toBe("a word");
  });
});
