// The marks as drawn: Y turned over to the picture's, the words on hover and to a screen reader.

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { SlantMarks } from "./SlantMarks";

vi.mock("../state/store", () => ({ useApp: () => ({ project: {}, timeline: null }) }));
vi.mock("../model/slantMarks", () => ({ slantMarks: () => [{ x: 12, y: 30, tone: "check", text: "Side 2 at 30° · Cut into" }, { x: 12, y: 31, tone: "plain", text: "Side 2 at 30° · Material left" }] }));

describe("a slant's marks", () => {
  it("draws each at its place on the page, with its words", () => {
    const out = renderToStaticMarkup(
      <svg>
        <SlantMarks angle={30} depthMm={44} across={100} />
      </svg>,
    );
    // Four arms about the place, none reaching it, so that a click there is the shape's; no ring, which would read as a hole.
    const d = out.match(/<path class="slant-mark check" d="([^"]+)"/)![1];
    const points = [...d.matchAll(/[ML](-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]) - 12, Number(m[2]) - 14]);
    expect(points).toHaveLength(8);
    for (const [x, y] of points) {
      expect(Math.abs(x)).toBeCloseTo(Math.abs(y), 6);
      expect(Math.abs(x)).toBeGreaterThan(0.3);
      expect(Math.abs(x)).toBeLessThan(0.91);
    }
    expect(out).not.toContain("<circle");
    expect(out).toContain("<title>Side 2 at 30° · Cut into</title>");
    expect(out).toContain('aria-label="Side 2 at 30° · Cut into"');
  });

  it("draws a fault over a fact beside it, whichever the list gives first", () => {
    const out = renderToStaticMarkup(
      <svg>
        <SlantMarks angle={30} depthMm={44} across={100} />
      </svg>,
    );
    expect(out.indexOf('class="slant-mark check"')).toBeGreaterThan(out.indexOf('class="slant-mark plain"'));
  });

  it("lets only its strokes take the pointer, so that a click beside them reaches the shape", async () => {
    const { readFileSync }: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
    const css = readFileSync(new URL("./slantMarks.css", import.meta.url), "utf8");
    expect(css).toContain("fill: none;");
    expect(css).toContain("pointer-events: visibleStroke;");
  });
});
