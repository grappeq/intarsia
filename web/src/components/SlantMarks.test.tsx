// The marks as drawn: Y turned over to the picture's, the words on hover and to a screen reader.

import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { SlantMarks } from "./SlantMarks";

vi.mock("../state/store", () => ({ useApp: () => ({ project: {}, timeline: null }) }));
vi.mock("../model/slantMarks", () => ({ slantMarks: () => [{ x: 12, y: 30, tone: "check", text: "Side 2 at 30° · Cut into" }] }));

describe("a slant's marks", () => {
  it("draws each at its place on the page, with its words", () => {
    const out = renderToStaticMarkup(
      <svg>
        <SlantMarks angle={30} depthMm={44} across={100} />
      </svg>,
    );
    // A cross about the place, its two strokes meeting there; no ring, which would read as a hole.
    expect(out).toContain('<path class="slant-mark check" d="M11.4 13.4L12.6 14.6M12.6 13.4L11.4 14.6"');
    expect(out).not.toContain("<circle");
    expect(out).toContain("<title>Side 2 at 30° · Cut into</title>");
    expect(out).toContain('aria-label="Side 2 at 30° · Cut into"');
  });

  it("lets only its strokes take the pointer, so that a click beside them reaches the shape", async () => {
    const { readFileSync }: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
    const css = readFileSync(new URL("./slantMarks.css", import.meta.url), "utf8");
    expect(css).toContain("fill: none;");
    expect(css).toContain("pointer-events: visibleStroke;");
  });
});
