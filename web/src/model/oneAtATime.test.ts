import { describe, expect, it } from "vitest";
import { oneAtATime, samePartsAs } from "./oneAtATime";

const later = () => {
  let done!: () => void;
  const promise = new Promise<void>((resolve) => (done = resolve));
  return { promise, done };
};

describe("a call asked for again while it runs", () => {
  it("is not run at once, nor cut short, and is run once more after the first, however often it was asked for", async () => {
    const gates = [later(), later(), later()];
    let started = 0;
    let running = 0;
    let most = 0;
    const { ask } = oneAtATime(async () => {
      const gate = gates[started++];
      running++;
      most = Math.max(most, running);
      await gate.promise;
      running--;
    });
    ask();
    ask();
    ask();
    ask();
    expect(started).toBe(1);
    gates[0].done();
    await new Promise((r) => setTimeout(r));
    expect(started).toBe(2);
    gates[1].done();
    await new Promise((r) => setTimeout(r));
    // Asked for none since: no third.
    expect(started).toBe(2);
    expect(most).toBe(1);
  });

  it("runs again after one that failed", async () => {
    let started = 0;
    const { ask } = oneAtATime(async () => {
      started++;
      throw new Error("no");
    });
    ask();
    await new Promise((r) => setTimeout(r));
    ask();
    await new Promise((r) => setTimeout(r));
    expect(started).toBe(2);
  });
});

describe("a call asked for by a component that is taken down", () => {
  it("is not begun while it is down, and is begun again once it is put up again", async () => {
    const gates = [later(), later()];
    let started = 0;
    const asking = oneAtATime(() => gates[started++].promise);
    // As React does while the app is developed: down and up again before anything is asked. The wood was then never asked for.
    asking.wake();
    asking.rest();
    asking.wake();
    asking.ask();
    expect(started).toBe(1);
    // Down with one running and one more asked for: the running one is let finish, and none follows.
    asking.ask();
    asking.rest();
    expect(asking.awake()).toBe(false);
    gates[0].done();
    await new Promise((r) => setTimeout(r));
    asking.ask();
    expect(started).toBe(1);
    asking.wake();
    asking.ask();
    expect(started).toBe(2);
  });
});

describe("the parts of a state an answer was asked of", () => {
  it("are the same where each is the very one", () => {
    const [a, b] = [{}, {}];
    expect(samePartsAs([a, b], [a, b])).toBe(true);
    expect(samePartsAs([a, b], [a, {}])).toBe(false);
    expect(samePartsAs([a], [a, b])).toBe(false);
  });
});
