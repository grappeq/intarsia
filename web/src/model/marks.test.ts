import { describe, expect, it } from "vitest";
import { CHECK_MARKS, unreadMark } from "./marks";

describe("what is said of a part in the panel", () => {
  it("is a few words for each thing the core says, and no sentence", () => {
    expect(Object.keys(CHECK_MARKS).sort()).toEqual(["lifted", "pastEdge", "tooHigh"]);
    for (const mark of Object.values(CHECK_MARKS)) {
      expect(mark.split(" ").length, mark).toBeLessThanOrEqual(5);
      expect(mark, mark).not.toMatch(/[.:]/);
    }
  });

  it("says that a model is not kept or not read, and nothing of one that is drawn or still being read", () => {
    expect(unreadMark({ missing: true })).toBe("STEP file not kept here");
    expect(unreadMark({ failed: "whatever the reader said" })).toBe("STEP file not read");
    expect(unreadMark({ outlines: [] })).toBe("");
    expect(unreadMark(undefined)).toBe("");
  });
});
