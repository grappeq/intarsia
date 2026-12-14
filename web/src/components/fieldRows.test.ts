// Fields side by side keep their boxes on one line, also where only one of them has small text under its box (a thread step's
// "Passes" beside "Looser by"). That is the style sheet's doing: these hold its rules, as far as they can be held with no window.

import { describe, expect, it } from "vitest";

// The stylesheet as a file: the tests run without a browser, where a stylesheet imported is empty.
const fs: { readFileSync(path: URL, encoding: "utf8"): string } = await import("node:" + "fs");
const css = fs.readFileSync(new URL("../app.css", import.meta.url), "utf8");

/** What the style sheet says for a selector, as one text of all its rules. */
function rules(selector: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const found = [...css.matchAll(new RegExp(`(?:^|\\})\\s*(?:/\\*[^]*?\\*/\\s*)?${escaped}\\s*\\{([^}]*)\\}`, "g"))];
  return found.map((m) => m[1]).join("\n");
}

const ROW = ".row:not(.end, .center, .links, .tools):has(> .field > .hint)";

describe("a row of fields where one has small text under its box", () => {
  it("has a line for the labels, one for the boxes and one for the small texts", () => {
    expect(rules(ROW)).toMatch(/display:\s*grid/);
    expect(rules(ROW)).toMatch(/grid-template-rows:\s*auto auto auto/);
    expect(rules(ROW)).toMatch(/grid-auto-flow:\s*column/);
  });

  it("gives each field those three lines, so no field's box stands lower than its neighbour's", () => {
    expect(rules(`${ROW} > *`)).toMatch(/grid-row:\s*1 \/ span 3/);
    expect(rules(`${ROW} > .field`)).toMatch(/grid-template-rows:\s*subgrid/);
    expect(rules(`${ROW} > .field > :nth-child(1)`)).toMatch(/grid-row:\s*1;/);
    expect(rules(`${ROW} > .field > :nth-child(2)`)).toMatch(/grid-row:\s*2;/);
    expect(rules(`${ROW} > .field > :nth-child(n + 3)`)).toMatch(/grid-row:\s*3;/);
  });

  it("no longer pushes a box to the foot of its field, where the neighbour's small text is", () => {
    expect(rules(`${ROW} > .field > :nth-child(2)`)).toMatch(/margin-top:\s*0/);
  });

  it("sets a label that takes one line at the foot of the labels' line, beside one that takes two", () => {
    expect(rules(`${ROW} > .field > :nth-child(1)`)).toMatch(/align-self:\s*end/);
  });

  it("leaves rows of buttons and links as they are laid out, should one ever hold such a field", () => {
    // Every rule of the mend is for rows other than these: none is for any row with small text under a field.
    expect(css).not.toMatch(/\.row:has\(> \.field > \.hint\)/);
    expect(css.match(/\.row:not\(\.end, \.center, \.links, \.tools\):has\(> \.field > \.hint\)/g)?.length).toBe(7);
  });

  it("keeps a field one column wide, whatever it holds beside its label, box and small text", () => {
    expect(rules(`${ROW} > .field`)).toMatch(/grid-template-columns:\s*minmax\(0, 1fr\)/);
    expect(rules(`${ROW} > .field > *`)).toMatch(/grid-column:\s*1;/);
  });
});
