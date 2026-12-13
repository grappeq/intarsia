// The depth table of a tied step, rendered to text: no window is needed for that.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Design, Feature, Ring, ShapeCut, Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { withEnd } from "../model/depths";
import { groupsOf, membersOf } from "../model/groups";
import { withTie } from "../model/tie";
import { DepthTable, type DepthTableProps } from "./ModelCuts";

const rect = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const feature = (extra: Partial<Feature> = {}): Feature => ({ model: 1, key: "k", kind: "area", floor: 5, top: 28, ...extra });
const design: Design = {
  sourceName: "",
  width: 100,
  height: 100,
  scale: 1,
  mirror: false,
  regions: [1, 2, 3].map((id) => ({ id, outer: rect(0, id * 10, 39.5, id * 10 + 6.5), holes: [], feature: feature() })),
  layers: [],
};
const cut = (shape: number, extra: Partial<ShapeCut> = {}): ShapeCut => ({ shape, start: 0, depth: 22.75, through: false, end: 22.75, ...extra });

function table(step: Step, cuts: ShapeCut[], more: Partial<DepthTableProps> = {}) {
  const { members } = membersOf(cuts, { step, design, thickness: 28, rest: false, wood: null });
  const props: DepthTableProps = {
    step,
    groups: groupsOf(members),
    plainRows: [],
    lostLevels: [],
    thickness: 28,
    dim: false,
    wood: null,
    edge: null,
    hovered: null,
    picked: [],
    marks: new Map(),
    memberMarks: new Map(),
    offers: new Map(),
    open: new Set(),
    body: { current: null },
    overTable: { current: false },
    groupHot: () => false,
    point: () => undefined,
    pick: () => undefined,
    typeEnd: () => undefined,
    giveBack: () => undefined,
    openKind: () => undefined,
    takeGroup: () => undefined,
    takeShape: () => undefined,
    takeMembers: () => undefined,
    addShapes: () => undefined,
    ...more,
  };
  return renderToStaticMarkup(<DepthTable {...props} />);
}

const step = withTie(newStep("pocket", [1, 2, 3], [], newProject().setup), {});

describe("the depth table of a tied pocket", () => {
  it("has a row to a group of alike shapes, with its size, which shapes, From and To, and an X that takes them out", () => {
    const html = table(step, [1, 2, 3].map((id) => cut(id)));
    expect(html).toContain("3 areas");
    expect(html).toContain("39.5 × 6.5 mm");
    expect(html).toContain("39.5 × 6.5 mm, 1 to 3");
    expect(html).toContain('aria-label="3 areas 1 to 3, from, mm below the top"');
    expect(html).toContain('aria-label="3 areas 1 to 3, to, mm below the top, at most 30"');
    expect(html).toContain('aria-label="Take 3 areas out"');
    expect(html).toContain('aria-expanded="false"');
    // Nothing is typed: no frame, and nothing to give back.
    expect(html).not.toContain("num typed");
    expect(html).not.toContain("Part&#x27;s:");
  });

  it("frames a number typed, gives the part's back, and says how far it goes into the part", () => {
    const typed = withEnd(step, { shape: 1 }, "depth", 23.5);
    const html = table(typed, [cut(1, { depth: 23.5, end: 23.5, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })]);
    expect(html).toContain("num typed");
    expect(html).toContain("Part&#x27;s: 0 to 22.75");
    expect(html).toContain("0.75 mm into the part");
  });

  it("says, under a row, wood that still stands over a typed start and a bit too short, each with the button that mends it", () => {
    const typed = withEnd(step, { shape: 1 }, "start", 5);
    const wood = { shapes: { "1": { over: 3, reachFrom: 3 } }, levels: {}, after: [] };
    const html = table(typed, [cut(1, { start: 5, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })], { wood, edge: 12 });
    expect(html).toContain("Material still stands here from 3 mm");
    expect(html).toContain("Start at 3");
    expect(html).toContain("Too deep for this bit: it reaches 15 mm here");
    expect(html).toContain("Stop at 15");
    // Without the wood, neither is said.
    expect(table(typed, [cut(1, { start: 5, part: { start: 0, depth: 22.75, through: false }, partEnd: 22.75 })], { edge: 12 })).not.toContain("Material still");
  });

  it("marks the row picked and the row lit, and says why a row has nothing to cut", () => {
    const html = table(step, [cut(1, { nothingToCut: "Its floor is not below its top." })], { picked: [{ shape: 1 }], groupHot: () => true });
    expect(html).toContain('class="sel off"');
    expect(html).toContain("Nothing to cut");
    expect(html).toContain("Its floor is not below its top.");
  });

  it("keeps the rows of a shape that has no From and To, and of a level the part has lost, each with its X", () => {
    const html = table(step, [], { plainRows: [{ shape: 13, text: "0 to 11.5 mm" }], lostLevels: [{ shape: 13, key: "gone" }] });
    expect(html).toContain("Shape 13: 0 to 11.5 mm");
    expect(html).toContain("Shape 13: Level lost");
    expect(html).toContain('aria-label="Take shape 13 out"');
    expect(html).toContain('aria-label="Take the lost level of shape 13 out"');
  });

  it("names a drilling's end in the row", () => {
    const hole = { id: 7, outer: rect(0, 0, 8, 8), holes: [], feature: feature({ kind: "hole", hole: { diameter: 3, end: "point" as const } }) };
    const d: Design = { ...design, regions: [hole] };
    const drill = withTie(newStep("drill", [7], [], newProject().setup), {});
    const { members } = membersOf([cut(7, { depth: 12, end: 12 })], { step: drill, design: d, thickness: 28, rest: false, wood: null });
    const html = renderToStaticMarkup(
      <DepthTable {...({ step: drill, groups: groupsOf(members), plainRows: [], lostLevels: [], thickness: 28, dim: false, wood: null, edge: 5, hovered: null, picked: [], marks: new Map(), memberMarks: new Map(), offers: new Map(), open: new Set(), body: { current: null }, overTable: { current: false }, groupHot: () => false } as unknown as DepthTableProps)} />,
    );
    expect(html).toContain("to tip");
  });
});
