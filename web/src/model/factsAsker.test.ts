import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createAsker, PAUSE, type Told } from "./factsAsker";

describe("asking for the facts", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  const setUp = () => {
    const asked: string[] = [];
    const told: Told<string, string>[] = [];
    const answers: ((value: string) => void)[] = [];
    const asker = createAsker<string, string>(
      (ask) => {
        asked.push(ask);
        return new Promise((resolve) => answers.push(resolve));
      },
      (one) => told.push(one),
    );
    const want = (ask: string) => asker.want({ key: ask, subject: "s", ask });
    return { asker, asked, told, answers, want };
  };

  it("asks once after a pause in typing, for the last that was typed", async () => {
    const { asked, want } = setUp();
    want("a");
    await vi.advanceTimersByTimeAsync(PAUSE - 1);
    want("b");
    await vi.advanceTimersByTimeAsync(PAUSE - 1);
    expect(asked).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(asked).toEqual(["b"]);
  });

  it("never asks twice at once, and tells each answer with its own question", async () => {
    const { asked, told, answers, want } = setUp();
    want("a");
    await vi.advanceTimersByTimeAsync(PAUSE);
    want("b");
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(asked).toEqual(["a"]);
    answers[0]("of a");
    await vi.advanceTimersByTimeAsync(0);
    expect(asked).toEqual(["a", "b"]);
    expect(told.map((t) => [t.question.key, t.answer])).toEqual([["a", { facts: "of a" }]]);
    answers[1]("of b");
    await vi.advanceTimersByTimeAsync(0);
    expect(told[1].question.key).toBe("b");
    // The same question is not asked again.
    want("b");
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(asked).toEqual(["a", "b"]);
  });

  it("keeps the answer there is when the question goes back to it while another is worked out", async () => {
    const { asked, told, answers, want } = setUp();
    want("a");
    await vi.advanceTimersByTimeAsync(PAUSE);
    answers[0]("of a");
    await vi.advanceTimersByTimeAsync(0);
    want("b");
    await vi.advanceTimersByTimeAsync(PAUSE);
    want("a");
    answers[1]("of b");
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(asked).toEqual(["a", "b"]);
    expect(told.map((t) => t.question.key)).toEqual(["a"]);
    // The one dropped is asked again when it is wanted again.
    want("b");
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(asked).toEqual(["a", "b", "b"]);
  });

  it("tells a failure, and nothing once stopped", async () => {
    const told: Told<string, string>[] = [];
    const asker = createAsker<string, string>(() => Promise.reject(new Error("no part")), (one) => told.push(one));
    asker.want({ key: "a", subject: "s", ask: "a" });
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(told[0].answer).toEqual({ failed: "no part" });
    asker.want({ key: "b", subject: "s", ask: "b" });
    asker.stop();
    await vi.advanceTimersByTimeAsync(PAUSE);
    expect(told).toHaveLength(1);
  });
});
