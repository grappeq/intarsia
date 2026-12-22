// The side view under the drawing, rendered to text: no window is needed for that.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Design, Feature, Ring, ShapeCut, Step, StepWood } from "../core/types";
import { newProject, newStep } from "../state/model";
import { groupsOf, membersOf } from "../model/groups";
import { lineFor, cutMember } from "../model/sideView";
import { withTie } from "../model/tie";
import { keptSideView, sideViewOpen, type SideSource } from "../state/sideView";
import { SideViewPicture, ballEdge, type SideViewPictureProps } from "./SideView";

const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 5, top: 28, ...extra });
const design: Design = {
  sourceName: "",
  width: 61.5,
  height: 106.5,
  scale: 1,
  mirror: false,
  regions: [1, 2, 3].map((id) => ({ id, outer: rect(11, id * 12, 50.5, id * 12 + 6.5), holes: [], feature: feature() })),
  layers: [],
};
const cut = (shape: number, extra: Partial<ShapeCut> = {}): ShapeCut => ({ shape, start: 0, depth: 22.75, through: false, end: 22.75, ...extra });
const step: Step = withTie(newStep("pocket", [1, 2, 3], [], newProject().setup), {});

function source(more: Partial<SideSource> = {}): SideSource {
  const cuts = [1, 2, 3].map((id) => cut(id));
  const groups = groupsOf(membersOf(cuts, { step, design, thickness: 28, rest: false, wood: null }).members);
  const line = lineFor(design, cutMember([], [groups[0].members[0]]), { width: 61.5, height: 106.5 }, 10);
  return { stepId: step.id, groups, wood: null, line, waiting: false, bit: { diameter: 3, shank: 3.175, edge: 12 }, thickness: 28, fresh: true, ...more };
}

function view(src: SideSource, more: Partial<SideViewPictureProps> = {}) {
  return renderToStaticMarkup(
    <SideViewPicture design={design} source={src} picked={[]} hovered={null} open width={600} onOpen={() => undefined} onPick={() => undefined} onPoint={() => undefined} onEnd={() => undefined} {...more} />,
  );
}

/** The y of each rect of the wood as it stands. */
const stockTops = (html: string): number[] => [...html.matchAll(/class="side-stock" x="[^"]*" y="([^"]*)"/g)].map((m) => Number(m[1]));

describe("what is said while the wood is not known", () => {
  it("is that it is being worked out, and where the core cannot tell, that it is not known", () => {
    expect(view(source({ waiting: true }))).toContain("Working out where the material stands");
    expect(view(source())).toContain("Where the material stands is not known.");
    // Another row picked: its reach is known already, and only the picture's line is still to come.
    const moved = view(source({ waiting: true, wood: { shapes: { "1": { over: 3, reachFrom: 3 } }, levels: {}, after: [] } }));
    expect(moved).toContain("of material beside the bit");
    expect(moved).not.toContain("Working out");
    const known = view(source({ wood: { shapes: {}, levels: {}, line: { length: 106.5, wood: [3, 3] }, after: [] } }));
    expect(known).not.toContain("Working out");
    expect(known).not.toContain("not known");
  });
});

describe("a cut right through", () => {
  it("is held to the bit as deep as it goes, past the bottom where the picture ends", () => {
    const through = groupsOf(membersOf([cut(1, { depth: null, through: true, end: 28.4 })], { step, design, thickness: 28, rest: false, wood: null }).members);
    const says = (reachFrom: number) =>
      view(source({ groups: through, bit: { diameter: 6, shank: 6, edge: 28 }, wood: { shapes: { "1": { over: 0, reachFrom } }, levels: {}, after: [] } }));
    expect(says(0)).toContain("28.4 mm of material beside the bit, 28 mm of cutting edge: too short");
    expect(says(3)).toContain("25.4 mm of material beside the bit, 28 mm of cutting edge: reaches");
  });
});

describe("the wood taken away before the step", () => {
  it("is not drawn: the board begins at the top of the wood, and what is gone above it is only outlined", () => {
    // A board faced by 3 mm: its wood begins 3 mm down, and the tan with it.
    const html = view(source({ wood: { shapes: {}, levels: {}, line: { length: 106.5, wood: [3, 3, 3, 3] }, after: ["Facing 1"] } }));
    const tops = stockTops(html);
    expect(tops.length).toBeGreaterThan(0);
    expect(Math.min(...tops)).toBeGreaterThan(78);
    expect(html).toContain("side-gone");
  });
  it("is drawn gone where an outer pocket was cleared by a step above, and not where the board stands", () => {
    const html = view(source({ wood: { shapes: {}, levels: {}, line: { length: 106.5, wood: [0, 0, 8, 8, 0] }, after: ["Pocket 1"] } }));
    const tops = stockTops(html);
    expect(tops.some((y) => y === 78)).toBe(true);
    expect(tops.some((y) => y > 78)).toBe(true);
  });
});

describe("the side view of a tied pocket", () => {
  it("names the picked row, and has a From and a To to move, each a slider with its depth", () => {
    const html = view(source());
    expect(html).toContain("Side view: 3 areas, 39.5 × 6.5 mm");
    expect(html).toContain('role="slider"');
    expect(html).toContain('aria-label="From, mm below the top"');
    expect(html).toContain('aria-label="To, mm below the top"');
    expect(html).toContain('aria-valuenow="0"');
    expect(html).toContain('aria-valuenow="22.75"');
    expect(html).toContain('aria-valuetext="22.75 mm"');
    expect(html).toContain('aria-orientation="vertical"');
  });

  it("draws what the step cuts, the picked row stronger, and the bit at the end of the cut", () => {
    const first = source().groups[0];
    const html = view(source(), { picked: first.members });
    expect(html).toContain('class="side-band picked"');
    expect(html).toContain('class="side-bit"');
  });

  it("says how much wood stands beside the bit against its cutting edge, and that it is too short", () => {
    const wood: StepWood = { shapes: { "1": { over: 3, reachFrom: 3 }, "2": { over: 3, reachFrom: 3 }, "3": { over: 3, reachFrom: 3 } }, levels: {}, line: { length: 106.5, wood: [3, 3, 3] }, after: ["Facing 1"] };
    const html = view(source({ wood }));
    expect(html).toContain("19.75 mm of material beside the bit, 12 mm of cutting edge: too short");
    expect(html).toContain("Material stands from 3 mm, after Facing 1");
    expect(html).toContain('class="side-bit short"');
    const roomy = view(source({ wood: { ...wood, shapes: { "1": { over: 12, reachFrom: 12 } } } }));
    expect(roomy).toContain("10.75 mm of material beside the bit, 12 mm of cutting edge: reaches");
  });

  it("says nothing of the wood or the reach while the wood is not known, and shows the surface", () => {
    const html = view(source());
    expect(html).not.toContain("Material stands");
    expect(html).not.toContain("beside the bit");
    expect(html).toContain('class="side-stock"');
    expect(html).not.toContain("side-gone");
  });

  it("shows the wood that is gone where earlier steps took it away", () => {
    const wood: StepWood = { shapes: {}, levels: {}, line: { length: 106.5, wood: [0, 0, 3, 3, 0] }, after: [] };
    expect(view(source({ wood }))).toContain("side-gone");
  });

  it("says nothing of the reach where the tool's cutting length is not known, and draws no bit", () => {
    const html = view(source({ bit: { diameter: 3, shank: 3, edge: null }, wood: { shapes: { "1": { over: 0, reachFrom: 0 } }, levels: {}, after: [] } }));
    expect(html).not.toContain("beside the bit");
    expect(html).not.toContain("side-bit");
  });

  it("draws the part's floors dashed", () => {
    expect(view(source())).toContain('class="side-floor"');
  });

  it("can be shut, and is then only the button that opens it", () => {
    const html = view(source(), { open: false });
    expect(html).toContain("Show the side view");
    expect(html).not.toContain("slider");
    expect(view(source())).toContain('aria-label="Close the side view"');
  });

  it("says what to pick where no line passes through an area", () => {
    expect(view(source({ line: null }))).toContain("Pick a row with an area to cut through.");
  });
});

describe("the side view given the core's answer as it is built", () => {
  // The outline has an entry in `shapes` too, `levels` holds levels not cleared, and the line is left out where none is asked for.
  const answer: StepWood = { shapes: { "1": { over: 0, reachFrom: 0 }, "2": { over: 0, reachFrom: 0 }, "3": { over: 0, reachFrom: 0 }, "13": { over: 0, reachFrom: 0 } }, levels: { "13": { "area@x": { over: 0, reachFrom: 0 } } }, after: [] };

  it("shows the surface and says nothing of the wood where no line came back", () => {
    const html = view(source({ wood: answer }));
    expect(html).not.toContain("Material stands");
    expect(html).not.toContain("side-gone");
    expect(html).toContain("22.75 mm of material beside the bit, 12 mm of cutting edge: too short");
  });

  it("draws wood glued in above the surface as wood, and words it as standing above it", () => {
    const glued: StepWood = { ...answer, shapes: { "1": { over: -2, reachFrom: -2 } }, line: { length: 106.5, wood: [0, -2, -2, 0] }, after: [] };
    const html = view(source({ wood: glued }));
    // The wood stands above the surface line, at y 78 where the surface is.
    expect(stockTops(html).some((y) => y < 78)).toBe(true);
    expect(html).toContain("Material stands 2 mm above the surface");
    expect(html).not.toContain("from 0 mm");
    expect(html).toContain("24.75 mm of material beside the bit");
  });

  it("draws a place cut through, or off the stock, as the whole thickness gone", () => {
    const html = view(source({ wood: { ...answer, line: { length: 106.5, wood: [0, 28, 28, 0] } } }));
    expect(html).toContain("side-gone");
  });
});

describe("the line of words of the side view", () => {
  const shapes = { "1": { over: 3, reachFrom: 3 }, "2": { over: 3, reachFrom: 3 }, "3": { over: 3, reachFrom: 3 } };
  const wood = (over: number): StepWood => ({ shapes: { "1": { over, reachFrom: over } }, levels: {}, line: { length: 106.5, wood: [over, over] }, after: ["Facing 1"] });

  it("says the reach and the wood as two sentences", () => {
    const html = view(source({ wood: { shapes, levels: {}, line: { length: 106.5, wood: [3, 3] }, after: ["Facing 1"] }, bit: { diameter: 3, shank: 3, edge: 30 } }), { picked: source().groups[0].members });
    expect(html).toContain("reaches.</span><span> Material stands from 3 mm, after Facing 1.</span>");
  });

  it("does not say where the wood stands where that is the From", () => {
    // The row starts at 3 mm: the wood starts there too, and the From says it.
    const base = source({ wood: wood(3) });
    const groups = base.groups.map((g) => ({ ...g, start: 3 }));
    expect(view({ ...base, groups })).not.toContain("Material stands");
    expect(view(base)).toContain("Material stands from 3 mm");
  });
});

describe("what the browser keeps of the side view", () => {
  it("is open unless it was shut", () => {
    expect(sideViewOpen(null)).toBe(true);
    expect(sideViewOpen(keptSideView(true))).toBe(true);
    expect(sideViewOpen(keptSideView(false))).toBe(false);
  });

  it("draws a ball end mill's cutting end with a round nose, and any other bit's with a flat one", () => {
    const wood: StepWood = { shapes: { "1": { over: 0, reachFrom: 0 } }, levels: {}, after: [] };
    const round = view(source({ bit: { diameter: 3, shank: 3.175, edge: 12, ball: true }, wood }));
    expect(round).toMatch(/<path class="edge" d="[^"]*A/);
    expect(round).not.toContain('<rect class="edge"');
    const flat = view(source({ bit: { diameter: 3, shank: 3.175, edge: 12 }, wood }));
    expect(flat).toContain('<rect class="edge"');
  });

  it("makes the ball's nose a half circle, or a cap of one where its edges are shorter than the ball is deep", () => {
    // A ball 30 px wide, its edges 40 px high: straight sides down to the ball's middle and a half circle under.
    expect(ballEdge(100, 30, 10, 50)).toBe("M85 10H115V35A15 15 0 0 1 85 35Z");
    // Edges 15 px high on a 30 px ball: a half circle, nothing straight.
    expect(ballEdge(100, 30, 10, 25)).toBe("M85 10H115V10A15 15 0 0 1 85 10Z");
    // 6 px high: the cap, 2 * sqrt(15² - 9²) = 24 wide at its top.
    expect(ballEdge(100, 30, 10, 16)).toBe("M88 10H112A15 15 0 0 1 88 10Z");
    expect(ballEdge(100, 30, 10, 10)).not.toContain("NaN");
  });
});
