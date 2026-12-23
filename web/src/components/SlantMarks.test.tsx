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
    expect(out).toContain('class="slant-mark check" cx="12" cy="14"');
    expect(out).toContain("<title>Side 2 at 30° · Cut into</title>");
    expect(out).toContain('aria-label="Side 2 at 30° · Cut into"');
  });
});
