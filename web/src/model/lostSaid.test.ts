import { describe, expect, it } from "vitest";
import { asLostNow } from "./lostSaid";

describe("a shape lost", () => {
  it("is not said to be missing from a new file, which a turn does not bring", () => {
    expect(asLostNow("1 of its shapes is not in the part's new STEP file (shape 14): take it out, or choose another.")).toBe(
      "1 of its shapes is not on the part as it now is (shape 14): take it out, or choose another.",
    );
    expect(asLostNow("Choose a tool.")).toBe("Choose a tool.");
  });
});
