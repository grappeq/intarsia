// The switch "Clearances": one for the flat drawing and the 3D views, the legend of at most three entries and the one line.

import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { chucksView } from "../state/chucksView";
import { firstTopView } from "../state/firstTopView";
import { reachView } from "../state/reachView";
import { ClearancesBar, type Clearances } from "./Clearances";
import { ReachSwitch, type Reach } from "./ReachBands";

const shown = (more: Partial<Clearances> = {}): Clearances => ({
  offered: true,
  on: reachView.get(),
  tool: "a",
  tools: [{ id: "a", name: "Six" }],
  choose: () => undefined,
  layer: { never: [], rings: [], lines: null, deep: [], labels: [], legend: ["never", "fit", "deep"], line: "Why not." },
  hang: () => ({ place: () => undefined, remove: () => undefined }),
  ...more,
});
const bar = (more?: Partial<Clearances>) => renderToStaticMarkup(<ClearancesBar shown={shown(more)} />);
const flat = () => renderToStaticMarkup(<ReachSwitch reach={{ offered: true, on: reachView.get(), tools: [], tool: null } as unknown as Reach} />);

describe("the switch Clearances", () => {
  it("is one switch: on in one view is on in the others", () => {
    expect(bar()).not.toContain('checked=""/>Clearances');
    reachView.set(true);
    expect(bar()).toContain('checked=""/>Clearances');
    expect(flat()).toContain('aria-pressed="true">On');
    reachView.set(false);
    expect(flat()).toContain('aria-pressed="true">Off');
  });

  it("is not there for a view with no bar, and off shows the switch alone", () => {
    expect(bar({ offered: false })).toBe("");
    const off = bar({ on: false });
    expect(off).toContain("Clearances");
    expect(off).not.toContain("<select");
    expect(off).not.toContain("Why not.");
  });

  it("lists the bits, has at most three short entries and one line", () => {
    const on = bar({ on: true });
    expect(on).toContain(">No bit</option>");
    expect(on).toContain(">Six</option>");
    expect([...on.matchAll(/<li>/g)]).toHaveLength(3);
    for (const word of ["Never cut", "A part fits", "Too deep for this bit", "Why not."]) expect(on).toContain(word);
  });
});

describe("the switch Show chucks", () => {
  /** The box's checkbox labelled Show chucks, as written. */
  const box = () => bar().match(/<input type="checkbox"([^>]*)\/>Show chucks<\/label>/)?.[1];

  it("stands in the box, off until set, and is one switch for both views", () => {
    expect(box()).toBe("");
    chucksView.set(true);
    // Each view draws this box of its own.
    expect([box(), box()]).toEqual([' checked=""', ' checked=""']);
    chucksView.set(false);
    expect(box()).toBe("");
  });

  it("has \"Show first top\" after it, on until switched off", () => {
    const top = () => bar().match(/Show chucks<\/label><label class="check"><input type="checkbox"([^>]*)\/>Show first top<\/label>/)?.[1];
    expect(top()).toBe(' checked=""');
    firstTopView.set(false);
    expect(top()).toBe("");
    firstTopView.set(true);
    expect(bar({ offered: false })).not.toContain("Show first top");
  });

  it("is there whether Clearances is on or not, and not for a view with no bar", () => {
    expect(bar({ on: false })).toContain("Show chucks");
    expect(bar({ on: true }).indexOf("Show chucks")).toBeLessThan(bar({ on: true }).indexOf("<select"));
    expect(bar({ offered: false })).not.toContain("Show chucks");
  });
});
