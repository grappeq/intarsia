import { describe, expect, it } from "vitest";
import { menuPlace } from "./menuPlace";

const room = { width: 1000, height: 600 };
const menu = { width: 170, height: 200 };

describe("where a right click's menu goes", () => {
  it("opens at the pointer where there is room", () => {
    expect(menuPlace({ x: 300, y: 120 }, menu, room)).toEqual({ left: 300, top: 120 });
  });

  it("stays inside the window at its right and bottom edges", () => {
    expect(menuPlace({ x: 990, y: 590 }, menu, room)).toEqual({ left: 826, top: 396 });
  });

  it("shows its beginning in a window too small for it", () => {
    expect(menuPlace({ x: 90, y: 90 }, menu, { width: 100, height: 100 })).toEqual({ left: 4, top: 4 });
  });
});
