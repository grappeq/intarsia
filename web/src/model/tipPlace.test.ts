import { describe, expect, it } from "vitest";
import { EDGE, placeCard } from "./tipPlace";

const win = { width: 1200, height: 700 };
const mark = (left: number, top: number) => ({ left, top, right: left + 16, bottom: top + 16 });
const card = { width: 330, height: 400 };

describe("where a help card is placed", () => {
  it("is under its mark where there is room, above where there is not", () => {
    expect(placeCard(mark(300, 100), card, win, true)).toEqual({ left: 143, top: 122 });
    expect(placeCard(mark(300, 600), card, win, true)).toEqual({ left: 143, top: 194 });
  });

  it("stays off the window's sides", () => {
    expect(placeCard(mark(0, 100), card, win).left).toBe(EDGE);
    expect(placeCard(mark(1190, 100), card, win).left).toBe(1200 - 330 - EDGE);
  });

  it("goes beside a mark it fits neither under nor above, and does not cover it", () => {
    const at = mark(200, 340);
    const placed = placeCard(at, card, win, true);
    expect(placed.left).toBeGreaterThanOrEqual(at.right);
    expect(placed.top).toBeGreaterThanOrEqual(EDGE);
    expect(placed.top + card.height).toBeLessThanOrEqual(700 - EDGE);
    const right = placeCard(mark(1100, 340), card, win, true);
    expect(right.left + card.width).toBeLessThanOrEqual(1100);
  });

  it("is made no higher than the larger room where there is none beside", () => {
    const at = mark(200, 340);
    const placed = placeCard(at, card, { width: 375, height: 700 }, true);
    expect(placed).toEqual({ left: 37, top: 362, maxHeight: 330 });
    expect(placed.top).toBeGreaterThanOrEqual(at.bottom);
    expect(placeCard(mark(200, 500), { width: 330, height: 600 }, { width: 375, height: 700 }, true)).toEqual({ left: 37, top: EDGE, maxHeight: 486 });
  });

  it("is placed as before for a card of the app's other help", () => {
    expect(placeCard(mark(300, 340), card, win)).toEqual({ left: 143, top: EDGE });
  });
});
