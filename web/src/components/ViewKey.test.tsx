// The key over the stock's 3D view: a section for each layer that is on, and the folding.

import { describe, expect, it, vi } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import { thinAgainst } from "./against";
import type { Clearances } from "./Clearances";
import { ViewKey, type ViewKeyProps } from "./ViewKey";

const clearances = (more: Partial<Clearances> = {}): Clearances => ({
  offered: false,
  on: false,
  tool: null,
  tools: [{ id: "a", name: "Six" }],
  choose: () => undefined,
  layer: null,
  hang: () => ({ place: () => undefined, remove: () => undefined }),
  ...more,
});
const key = (more: Partial<ViewKeyProps> = {}) => renderToStaticMarkup(<ViewKey clearances={clearances()} folded={false} onFold={() => undefined} {...more} />);
const against = (diff: number[], everyCutChecked = true): ViewKeyProps["against"] => ({
  maps: { top: thinAgainst(diff, [], diff.length, 1, 1), below: null, needsBelow: false },
  everyCutChecked,
  stock: "#dcbd8e",
  least: 0.05,
});
const path = { tools: [{ number: 2, name: "Six", color: "#123456" }], rapids: true, through: false, stock: "#dcbd8e" };

describe("the key", () => {
  it("is not there with nothing on", () => {
    expect(key()).toBe("");
    expect(key({ clearances: clearances({ offered: false, on: true }) })).toBe("");
  });

  it("lists of the difference what is there, the cut into the part always, and the scale", () => {
    const html = key({ against: against([0.3]) });
    expect(html).toContain("Against the part");
    expect(html).toContain("Material left<");
    expect(html).not.toContain("on slopes");
    expect(html).not.toContain("Cut as drawn");
    expect(html).toContain("Cut into the part: none");
    expect(html).toContain("0.05 to 0.5 mm");
  });

  it("says no none where there is a cut or where not all was checked", () => {
    for (const given of [against([-0.3]), against([0.3], false)]) {
      const html = key({ against: given });
      expect(html).toContain("Cut into the part<");
      expect(html).not.toContain("none");
    }
  });

  it("has the clearances' bit with No bit, their colours and their line", () => {
    const layer = { never: [], rings: [], lines: null, deep: [], labels: [], legend: ["never" as const], line: "Why not." };
    const html = key({ clearances: clearances({ offered: true, on: true, layer }) });
    expect(html).toContain(">No bit</option>");
    expect(html).toContain("Never cut");
    expect(html).toMatch(/role="status">Why not\.</);
  });

  it("has the path's tools, the moves in the air while shown, and the rapids through material", () => {
    const html = key({ path });
    expect(html).toContain("T2 Six");
    expect(html).toContain("In the air");
    expect(html).not.toContain("Rapid through");
    expect(key({ path: { ...path, rapids: false, through: true } })).toMatch(/Rapid through material/);
    expect(key({ path: { ...path, rapids: false } })).not.toContain("In the air");
  });

  it("folded still says why no part fits", () => {
    const layer = { never: [], rings: [], lines: null, deep: [], labels: [], legend: ["never" as const], line: "Why not." };
    const html = key({ clearances: clearances({ offered: true, on: true, layer }), folded: true });
    expect(html).toContain("Why not.");
    expect(html).not.toContain("Never cut");
  });

  it("folded has its button and name alone", () => {
    const html = key({ path, folded: true });
    expect(html).toContain('aria-expanded="false">Open');
    expect(html).toContain("Colours");
    expect(html).not.toContain("T2 Six");
  });
});
