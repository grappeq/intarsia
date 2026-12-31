// Which switches the stock's 3D view offers, in what order, and how the buttons and the menu of the rest say them.

import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import { viewSwitches, type Offered } from "./switchList";
import { MoreSwitches, ViewSwitches } from "./ViewSwitches";

const on = (value = true) => ({ on: value, set: () => undefined });
const all = (more: Partial<Offered> = {}): Offered => ({
  stock: on(),
  path: on(),
  compare: on(),
  dimensions: on(false),
  bar: { clearances: on(false), chucks: on(false), firstTop: on() },
  part: on(false),
  air: on(),
  tool: on(),
  ...more,
});
const names = (offered: Offered) => viewSwitches(offered).map((s) => s.label);
const markup = (offered: Offered) => renderToStaticMarkup(<ViewSwitches items={viewSwitches(offered)} />);
/** The first button of this word, as written; the hidden copy that is measured comes after the row. */
const button = (html: string, word: string) => html.match(new RegExp(`<button[^>]*><svg(?:(?!</svg>).)*</svg>${word}</button>`))![0];

describe("the switches offered", () => {
  it("stand in the agreed order", () => {
    expect(names(all())).toEqual(["Stock", "Tool path", "Compare", "Dimensions", "Clearances", "Part", "Chucks", "Moves in the air", "Tool", "First top"]);
  });

  it("leave out what the view does not have", () => {
    expect(names(all({ compare: undefined, bar: undefined, part: undefined, tool: undefined }))).toEqual(["Stock", "Tool path", "Dimensions", "Moves in the air"]);
  });

  it("keep Moves in the air, disabled, while the path is off; the tool does not hang on the path", () => {
    const list = viewSwitches(all({ path: on(false) }));
    expect(list.find((s) => s.id === "air")).toMatchObject({ disabled: true, on: true });
    expect(list.find((s) => s.id === "tool")).toMatchObject({ disabled: false });
    expect(viewSwitches(all()).find((s) => s.id === "air")).toMatchObject({ disabled: false });
  });
});

describe("the buttons", () => {
  it("say by aria-pressed whether they are on, and Compare has its full name", () => {
    const html = markup(all());
    expect(button(html, "Stock")).toContain('aria-pressed="true"');
    expect(button(html, "Dimensions")).toContain('aria-pressed="false"');
    expect(button(html, "Dimensions")).not.toContain("disabled");
    expect(button(html, "Compare")).toContain('aria-label="Compare with the part"');
    expect(button(html, "Compare")).toContain('title="Compare with the part"');
  });

  it("say under the row why Compare cannot be used, and point to it", () => {
    const html = markup(all({ compare: { ...on(), why: "not from a face" } }));
    const id = html.match(/<p class="view-why muted" id="([^"]+)">Compare with the part: not from a face<\/p>/)![1];
    expect(button(html, "Compare")).toContain("disabled");
    expect(button(html, "Compare")).toContain(`aria-describedby="${id}"`);
    expect(markup(all())).not.toContain("view-why");
  });

  it("have no More while all are shown", () => {
    // Nothing is measured here: all are shown, and More stands only in the hidden copy.
    expect(markup(all()).match(/More /g)).toHaveLength(1);
  });
});

describe("the menu of the rest", () => {
  const rest = viewSwitches(all({ path: on(false), compare: { ...on(), why: "not from an angle" } })).slice(2);

  it("is closed until asked for, and its button says how many it holds", () => {
    const html = renderToStaticMarkup(<MoreSwitches rest={rest} open={false} toggle={() => undefined} />);
    expect(html).toContain('aria-expanded="false"');
    expect(html).toContain("More 8 ▾");
    expect(html).not.toContain("checkbox");
  });

  it("lists them ticked as they are, by their full names, with the reason and what is disabled", () => {
    const html = renderToStaticMarkup(<MoreSwitches rest={rest} open toggle={() => undefined} />);
    expect(html.match(/type="checkbox"/g)).toHaveLength(8);
    expect(html).toContain("Compare with the part<small>not from an angle</small>");
    expect(html.match(/disabled=""/g)).toHaveLength(2);
  });
});
