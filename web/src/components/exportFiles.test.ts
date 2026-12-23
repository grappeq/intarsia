// A list worked out before the project changed waits for no file: nothing is making it.

import { describe, expect, it } from "vitest";

import { filesAwaited, staleLine, unnamedFile } from "./exportFiles";

const unmade = { built: null, errors: [] };
const made = { built: {}, errors: [] };
const failed = { built: null, errors: ["No."] };

describe("Export's files still to be made", () => {
  it("are waited for while the list is as the project is", () => {
    expect(filesAwaited([made, unmade], false)).toBe(true);
    expect(unnamedFile(unmade, false)).toBe("Making the file…");
    expect(staleLine([unmade], false)).toBeNull();
  });

  it("are not waited for once it is out of date: the card says there is none, and what brings it", () => {
    expect(filesAwaited([unmade], true)).toBe(false);
    expect(unnamedFile(unmade, true)).toBe("No file");
    expect(staleLine([made, unmade], true)).toBe("Work it out again to make the files.");
  });

  it("says nothing of a list out of date that has every file, or cannot make one", () => {
    expect(staleLine([made, failed], true)).toBeNull();
    expect(unnamedFile(failed, false)).toBe("No file");
  });
});
