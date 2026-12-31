import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Figures } from "../model/cardGroups";
import { cardTip, type PictureName } from "../model/cardTips";
import { CardPicture, cardTipEntry } from "./cardTipPictures";

/** Every picture: a new name does not compile until it is listed. */
const NAMES: Record<PictureName, true> = {
  "hole-under": true,
  "hole-closed": true,
  "hole-covered": true,
  "hole-slant": true,
  "hole-other": true,
  "hole-bottom": true,
  grooves: true,
  barThread: true,
  slopes: true,
  "slope-faces": true,
  curves: true,
  others: true,
  "over-outline": true,
  held: true,
  neck: true,
  "cut-free": true,
  "cut-loose": true,
  "cut-into": true,
  drawn: true,
  overlap: true,
  "to-cut": true,
  "other-side": true,
  between: true,
  "not-checked": true,
  "left-level": true,
  "left-drill": true,
  "left-edge": true,
  "too-high": true,
  "too-high-lifted": true,
  "past-edge": true,
  lifted: true,
  lost: true,
  overhang: true,
  bevel: true,
  "faces-doubted": true,
  position: true,
};

const figures: Figures = { amount: "12.4 mm", count: 12, from: "0.8", to: "100", high: "25.4 mm", lift: "4.39 mm", stock: "18 mm", x: "125.5", y: "99.25" };
/** About how wide a letter is drawn at the pictures' 13 units. */
const WIDE = 7;

describe("the pictures of the part card's tips", () => {
  it.each(Object.keys(NAMES) as PictureName[])("%s is hidden from a screen reader, says material, and keeps its words in the frame", (name) => {
    const markup = renderToStaticMarkup(<CardPicture name={name} figures={figures} />);
    expect(markup).toContain('viewBox="0 0 280 130"');
    expect(markup).toContain('aria-hidden="true"');
    expect(markup).not.toMatch(/wood|undefined|NaN/i);
    for (const [, x, y, anchor, word] of markup.matchAll(/<text x="([\d.]+)" y="([\d.]+)"[^>]*?text-anchor="(\w+)"[^>]*>([^<]*)</g)) {
      const wide = word.length * WIDE;
      const left = anchor === "end" ? Number(x) - wide : anchor === "middle" ? Number(x) - wide / 2 : Number(x);
      expect(left, word).toBeGreaterThanOrEqual(0);
      expect(left + wide, word).toBeLessThanOrEqual(280);
      expect(Number(y), word).toBeGreaterThanOrEqual(12);
      expect(Number(y), word).toBeLessThanOrEqual(127);
    }
  });

  it("show the row's numbers, and none where the row has none", () => {
    expect(renderToStaticMarkup(<CardPicture name="slopes" figures={{ amount: "1.4 mm" }} />)).toContain("1.4 mm left");
    expect(renderToStaticMarkup(<CardPicture name="grooves" figures={{}} />)).not.toContain(" mm<");
  });

  it("stand over the words of a tip, with what can be done and the small words after them", () => {
    const tip = cardTip({ id: "a", help: "cut-loose", tone: "danger", label: "x", text: "x", title: "The whole sentence.", source: { of: "state" } }, { axis: false })!;
    const entry = cardTipEntry(tip);
    const markup = renderToStaticMarkup(<>{entry.body}</>);
    expect(markup.indexOf("What you can do:")).toBeGreaterThan(markup.indexOf("<strong>"));
    expect(markup.indexOf("The whole sentence.")).toBeGreaterThan(markup.indexOf("What you can do:"));
    expect(entry.picture).toBeDefined();
  });
});
