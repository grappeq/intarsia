import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../../core/client", () => ({ core: {} }));

import { editMode, setEditMode } from "../../state/editMode";
import { rotateState, setSitting } from "../../state/rotateMode";
import { EDIT_KEYS, keysFor } from "../editKeys";
import { grouped, modeOn, MODES, pressEscape } from "./index";

/** A page that records what Escape did to it. */
function page(drawTool = false) {
  const done: string[] = [];
  return { done, page: { drawTool, putToolAway: () => void done.push("tool"), clearSelection: () => void done.push("selection") } };
}

beforeEach(() => setEditMode(null));

describe("the list of modes", () => {
  it("has a letter of its own where it has one, none taken by another key of the drawing, and rows in the key list", () => {
    const letters = MODES.flatMap((mode) => mode.key ?? []);
    expect(new Set(letters).size).toBe(letters.length);
    for (const mode of MODES) {
      // Z, Y, A and D are the drawing's own (`editKeys.ts`).
      if (mode.key) expect(mode.key).toMatch(/^[bce-x]$/);
      expect(keysFor(null, 1, mode.name)).toEqual([mode.title, "View"]);
      expect(EDIT_KEYS.find((group) => group.title === mode.title)?.rows).toBe(mode.keys);
      const changes = EDIT_KEYS.find((group) => group.title === "Change")!.rows.map((row) => row.what);
      expect(changes.includes(`${mode.title} mode`)).toBe(mode.key !== undefined);
    }
  });
});

describe("the toolbar's groups", () => {
  it("has adding a cuboid and a cylinder side by side in one group, first, and each other mode in its own", () => {
    expect(grouped(MODES, (mode) => mode.group).map((group) => group.map((mode) => mode.name))).toEqual([["cuboid", "cylinder"], ["move"], ["rotate"], ["scale"]]);
    expect(grouped([1, 1, 2, 1], String)).toEqual([[1, 1], [2], [1]]);
  });
});

describe("Escape", () => {
  it("puts a drawing tool away, then takes back the mode's own step, then ends the mode, then clears the selection", () => {
    setEditMode("rotate");
    setSitting(true);
    const drawing = page(true);
    pressEscape(drawing.page);
    expect(drawing.done).toEqual(["tool"]);
    expect(rotateState().sitting).toBe(true);

    const bare = page();
    pressEscape(bare.page);
    expect(rotateState().sitting).toBe(false);
    expect(editMode()).toBe("rotate");
    pressEscape(bare.page);
    expect(editMode()).toBeNull();
    expect(modeOn()).toBeUndefined();
    expect(bare.done).toEqual([]);
    pressEscape(bare.page);
    expect(bare.done).toEqual(["selection"]);
  });
});
