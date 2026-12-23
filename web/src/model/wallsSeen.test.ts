// The line under the stock view says what of the side faces was drawn, not what was asked for.

import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { wallsNow, wallsSeen, type WallAsk, type WallView } from "./walls";

const view = { heights: new Float32Array(1) } as unknown as WallView;
const faces: WallAsk[] = [{ side: "front", look: "front" }, { side: "back", look: "back" }];
const angles: WallAsk[] = [{ side: "front", look: 300 }, { side: "back", look: 120 }];

describe("the side faces drawn and their line", () => {
  it("says a face's view is as last seen only where it arrived", () => {
    expect(wallsSeen(faces, [view, view])).toEqual({ views: { front: view, back: view }, note: "Side faces: as last seen with them up." });
    // An angle's view is the bar as it stands: nothing to say.
    expect(wallsSeen(angles, [view, view]).note).toBe("");
  });

  it("says that no face is shown where no view came", () => {
    for (const asks of [faces, angles]) expect(wallsSeen(asks, [null, null])).toEqual({ views: {}, note: "Side faces not shown: work the stock out again." });
  });

  it("names the one of two that did not arrive", () => {
    expect(wallsSeen(faces, [null, view])).toEqual({ views: { back: view }, note: "Back face: as last seen with it up. Front face not shown: work the stock out again." });
    expect(wallsSeen(angles, [view, null])).toEqual({ views: { front: view }, note: "Back face not shown: work the stock out again." });
    expect(wallsSeen([faces[1]], [null]).note).toBe("Back face not shown: work the stock out again.");
  });

  it("gives no walls of another project, point or question", () => {
    const project = {} as Project;
    const answer = { project, at: 2, key: "k", walls: "walls" };
    expect(wallsNow(answer, project, 2, "k")).toBe("walls");
    expect(wallsNow(answer, {} as Project, 2, "k")).toBeUndefined();
    expect(wallsNow(answer, project, 1, "k")).toBeUndefined();
    expect(wallsNow(answer, project, 2, "other")).toBeUndefined();
    expect(wallsNow(answer, project, 2, "")).toBeUndefined();
    expect(wallsNow(null, project, 2, "k")).toBeUndefined();
  });
});
