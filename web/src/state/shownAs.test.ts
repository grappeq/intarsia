import { describe, expect, it } from "vitest";
import { createShownAs, SHOWN_AS_KEY } from "./shownAs";

const memory = () => {
  const kept = new Map<string, string>();
  return { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) };
};

describe("the choice of how the flat drawing is shown", () => {
  it("starts as drawn and is kept in the browser", () => {
    const storage = memory();
    const choice = createShownAs(() => storage);
    expect(choice.get()).toBe("drawn");
    let heard = 0;
    choice.hear(() => heard++);
    choice.set("lies");
    choice.set("lies");
    expect([choice.get(), heard, storage.getItem(SHOWN_AS_KEY)]).toEqual(["lies", 1, "lies"]);
    expect(createShownAs(() => storage).get()).toBe("lies");
    choice.set("drawn");
    expect(createShownAs(() => storage).get()).toBe("drawn");
  });

  it("takes anything else kept for as drawn", () => {
    const storage = memory();
    storage.setItem(SHOWN_AS_KEY, "sideways");
    expect(createShownAs(() => storage).get()).toBe("drawn");
  });

  it("works where the browser keeps nothing", () => {
    const choice = createShownAs(() => {
      throw new Error("refused");
    });
    expect(choice.get()).toBe("drawn");
    choice.set("lies");
    expect(choice.get()).toBe("lies");
  });
});
