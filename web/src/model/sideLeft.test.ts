// The material-left rows of a side: quiet while the outline is not cut over an edge, what a drill's point left said apart, and where
// each of a side's hovers says the place is.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Face, PartChecked, Place, PlacedModel, Project, Ring, ShapeJudged, SideChecked, StockTimeline, Tool } from "../core/types";
import { cardOf, lineOf, type CardLine } from "./partCard";
import { drilledHoles, placeWords, splitLeft } from "./sideLeft";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const model = { id: 1, name: "plate.step" } as unknown as PlacedModel;
const drill = { id: "dr", kind: "drill", diameter: 5, tipAngle: 118 } as unknown as Tool;
const mill = { id: "em", kind: "flat_end", diameter: 5 } as unknown as Tool;
/** A hole `deep` mm from where it starts to its floor; with no `top` it starts at the material's surface as that edge has it. */
const hole = (id: number, face: Face, end: "flat" | "through" = "flat", { deep = 4, diameter = 5, top = true } = {}) => ({
  id,
  outer: square(10, 2, 15, 7),
  holes: [],
  feature: { model: 1, key: `${face}:h${id}`, kind: "hole", floor: 20 - deep, ...(top ? { top: 20 } : {}), hole: { diameter, end } },
});
const project = (toolId = "dr", more: Partial<Project> = {}) =>
  ({
    id: "p",
    name: "P",
    design: { models: [model], regions: [hole(3, "front")], layers: [], width: 110, height: 40, scale: 1 },
    base: { thickness: 10 },
    steps: [{ id: "d", name: "Drill", regionIds: [3], task: { type: "drill", toolId } }],
    tools: [drill, mill],
    ...more,
  }) as unknown as Project;

const found = (most: number, at: [number, number] = [55, 9]) => ({ most, at, area: 12, cells: 40 });
const place = (most: number, at: [number, number]): Place => ({ most, at, area: 4, cells: 40 });
/** A place in the hole, and one well away from it. */
const inHole = place(1.47, [12.5, 6.5]);
const away = place(20, [80, 5]);
const side = (n: number, face: Face, places: Place[], change: Partial<SideChecked> = {}): SideChecked => {
  const worst = places.reduce<Place | null>((a, b) => (!a || b.most > a.most ? b : a), null);
  return {
    side: n,
    sideName: `side ${n}`,
    face,
    tied: null,
    drawn: null,
    end: { left: worst ? found(worst.most, worst.at) : null, leftSloped: null, cutInto: null },
    places: { largest: places, count: places.length, area: 4 },
    ...change,
  };
};
const outline = (verdict: ShapeJudged["verdict"]): ShapeJudged => ({ shape: 0, kind: "outline", verdict, cells: 10, share: 0.5, shareInside: null, most: null, wall: null });

function rows(sides: SideChecked[], p = project(), verdict: ShapeJudged["verdict"] = "cut", errors: string[] = []): CardLine[] {
  const part = { model: 1, name: "plate.step", unchecked: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, shapes: [outline(verdict)], sides } as unknown as PartChecked;
  const result = { steps: [{ stepId: "d", errors }], models: [part], smallest: 0.05, snapshots: [{}, {}] } as unknown as StockTimeline;
  const card = cardOf({ project: p, result }, p, model);
  if (card.state !== "checked") throw new Error(card.state);
  return card.lines.filter((l) => l.key.startsWith("side"));
}

describe("material left on a side with an edge up", () => {
  it("is quiet, still a link, and said as uncut over the edge while the outline is not cut", () => {
    const [line] = rows([side(2, "front", [away, place(3, [40, 5])])], project(), "notCut");
    expect(line).toEqual({
      key: "side2-left",
      tone: "quiet",
      text: "Side 2 · Uncut over the edge: up to 20 mm",
      row: { label: "Side 2 · Uncut over the edge", value: "up to 20 mm" },
      place: "deepest at X 80.0 Y 5.0 mm on the front edge as it stands",
      title: "Seen from the front edge, material stands over the part by up to 20 mm, deepest at X 80.0 Y 5.0 mm on the front edge as it stands. The outline is not cut yet, so most of it is the stock around the part.",
      go: { to: "stock", at: 1, colours: false },
      figures: { amount: "20 mm", seen: "Side 2, seen from the front edge" },
    });
  });

  it("is as before once the outline is cut or held, and on a side from above or below", () => {
    for (const verdict of ["cut", "inPart"] as const) {
      expect(rows([side(2, "front", [away])], project(), verdict)[0]).toMatchObject({ tone: "plain", text: "Side 2 · Material left: up to 20 mm in 1 place" });
    }
    for (const face of ["top", "bottom"] as const) {
      expect(rows([side(2, face, [away])], project(), "notCut")[0]).toMatchObject({ tone: "plain", text: "Side 2 · Material left: up to 20 mm in 1 place" });
    }
  });

  it("says what a drill's point left apart, and counts the other places alone", () => {
    const [rest, point, ...more] = rows([side(2, "front", [away, inHole])]);
    expect(more).toEqual([]);
    expect(rest).toMatchObject({ key: "side2-left", tone: "plain", text: "Side 2 · Material left: up to 20 mm in 1 place" });
    expect(rest.title).toContain("by up to 20 mm, at X 80.0 Y 5.0 mm on the front edge as it stands.");
    expect(point).toEqual({
      key: "side2-drill-left",
      tone: "quiet",
      text: "Side 2 · Left by a drill's point: up to 1.47 mm",
      row: { label: "Side 2 · Left by a drill's point", value: "up to 1.47 mm" },
      place: expect.any(String),
      title: "A drill's point is a cone: it leaves this at the corner of the hole's flat floor. A flat end mill takes it.",
      go: { to: "stock", at: 1, colours: false },
      figures: { amount: "1.47 mm", seen: "Side 2" },
    });
    // And with the outline not cut, the others are the uncut row.
    expect(rows([side(2, "front", [away, inHole])], project(), "notCut").map((l) => l.text)).toEqual(["Side 2 · Uncut over the edge: up to 20 mm", "Side 2 · Left by a drill's point: up to 1.47 mm"]);
  });

  it("has only the drill's row where every place is the point's", () => {
    expect(rows([side(2, "front", [inHole, place(1.2, [11, 3])])]).map((l) => l.text)).toEqual(["Side 2 · Left by a drill's point: up to 1.47 mm"]);
  });

  it("does not split where not every place is listed, or the listed do not come to the side's most", () => {
    const some = side(2, "front", [inHole], { places: { largest: [inHole], count: 13, area: 4 } });
    expect(rows([some]).map((l) => l.text)).toEqual(["Side 2 · Material left: up to 1.47 mm in 13 places"]);
    const short = side(2, "front", [inHole], { end: { left: found(9), leftSloped: null, cutInto: null } });
    expect(rows([short]).map((l) => l.text)).toEqual(["Side 2 · Material left: up to 9 mm in 1 place"]);
    const none = side(2, "front", [], { end: { left: found(1.47), leftSloped: null, cutInto: null }, places: undefined });
    expect(rows([none]).map((l) => l.text)).toEqual(["Side 2 · Material left: up to 1.47 mm"]);
  });

  it("is no drill's row for a flat end mill, a step that did not run or is left out, or a side from above", () => {
    const whole = ["Side 2 · Material left: up to 1.47 mm in 1 place"];
    expect(rows([side(2, "front", [inHole])], project("em")).map((l) => l.text)).toEqual(whole);
    expect(rows([side(2, "front", [inHole])], project(), "cut", ["No."]).map((l) => l.text)).toEqual(whole);
    const out = project("dr", { steps: [{ id: "d", name: "Drill", suppressed: true, regionIds: [3], task: { type: "drill", toolId: "dr" } }] as never });
    expect(rows([side(2, "front", [inHole])], out).map((l) => l.text)).toEqual(whole);
    expect(rows([side(2, "top", [inHole])]).map((l) => l.text)).toEqual(whole);
  });

  it("takes only a place in a flat-floored hole of that edge, no higher than the point is long", () => {
    const of = (p: Project) => drilledHoles(p, 1, "front", () => true);
    expect(of(project())).toHaveLength(1);
    expect(of(project())[0].point).toBeCloseTo(1.502, 3);
    const through = project("dr", { design: { models: [model], regions: [hole(3, "front", "through")], layers: [] } as never });
    expect(of(through)).toEqual([]);
    expect(drilledHoles(project(), 1, "back", () => true)).toEqual([]);
    // A hole the drill never cut stands as high as it is deep.
    expect(splitLeft(side(2, "front", [place(6, [12.5, 4.5])]), of(project())).drill).toBeNull();
  });
});

describe("a hole where what stands does not tell the drill's point apart", () => {
  const holed = (given: Parameters<typeof hole>[3], more: Partial<Project> = {}) => project("dr", { design: { models: [model], regions: [hole(3, "front", "flat", given)], layers: [], width: 110, height: 40, scale: 1 } as never, ...more });
  const of = (p: Project) => drilledHoles(p, 1, "front", () => true);
  const said = (p: Project, most: number) => rows([side(2, "front", [place(most, [12.5, 6.5])])], p).map((l) => l.text);

  it("is left in the ordinary row where the hole is no deeper than the point is long: not drilled, or drilled to a typed short depth", () => {
    // 8 across and 1 deep, never drilled: what stands is the whole hole.
    expect(of(holed({ deep: 1, diameter: 8 }))).toEqual([]);
    expect(said(holed({ deep: 1, diameter: 8 }), 1)).toEqual(["Side 2 · Material left: up to 1 mm in 1 place"]);
    // 1.2 deep and drilled to 0.2: 1 mm stands, no higher than the point.
    const short = holed({ deep: 1.2 }, { steps: [{ id: "d", name: "Drill", regionIds: [3], task: { type: "drill", toolId: "dr", depth: 0.2 } }] as never });
    expect(said(short, 1)).toEqual(["Side 2 · Material left: up to 1 mm in 1 place"]);
    // Just at the point's length and the slack, and just past it.
    expect(of(holed({ deep: 1.55 }))).toEqual([]);
    expect(of(holed({ deep: 1.6 }))).toHaveLength(1);
  });

  it("measures a hole with no top from the material's surface as its edge has it", () => {
    // The front edge's surface is 40 up, the floor 19: 21 deep, though the stock is 10 thick.
    expect(of(holed({ deep: 1, top: false }))).toHaveLength(1);
    const shallow = holed({ deep: 1, top: false }, { design: { models: [model], regions: [hole(3, "front", "flat", { deep: 1, top: false })], layers: [], width: 110, height: 20, scale: 1 } as never });
    expect(of(shallow)).toEqual([]);
  });

  it("is left in the ordinary row where the drill is narrower than the hole, and still split where it is as wide", () => {
    const wide = holed({ deep: 4, diameter: 8 });
    expect(of(wide)).toEqual([]);
    expect(said(wide, 1.47)).toEqual(["Side 2 · Material left: up to 1.47 mm in 1 place"]);
    expect(of(holed({ diameter: 5.04 }))).toHaveLength(1);
    expect(said(holed({}), 1.47)).toEqual(["Side 2 · Left by a drill's point: up to 1.47 mm"]);
  });
});

describe("where a side's hovers say it is", () => {
  const sided = (face: Face) =>
    side(2, face, [away], {
      tied: { ...found(1, [1, 2]), stepId: "d" },
      drawn: { ...found(2, [3, 4]), stepId: "d" },
      end: { left: found(20, [55, 9]), leftSloped: found(0.5, [7, 8]), cutInto: found(3, [5, 6]) },
    });
  const titles = (face: Face) => Object.fromEntries(rows([sided(face)]).map((l) => [l.key.replace("side2-", ""), l.title!]));

  it("names the edge after the place", () => {
    const said = titles("front");
    expect(said.tied).toContain("out of the part, deepest at X 1.0 Y 2.0 mm on the front edge as it stands. The picture");
    expect(said.cut).toContain("below the part, deepest at X 5.0 Y 6.0 mm on the front edge as it stands, deeper than");
    expect(said.drawn).toContain("out of the part, deepest at X 3.0 Y 4.0 mm on the front edge as it stands: an inlay");
    expect(said.left).toContain("by up to 20 mm, deepest at X 55.0 Y 9.0 mm on the front edge as it stands.");
    expect(said.sloped).toContain("by up to 0.5 mm, deepest at X 7.0 Y 8.0 mm on the front edge as it stands. A pocket");
  });

  it("gives the bare place on a side from above or below", () => {
    for (const face of ["top", "bottom"] as const) {
      const said = titles(face);
      expect(said.tied).toContain("out of the part, deepest at X 1.0 Y 2.0 mm. The picture");
      expect(said.left).toContain("by up to 20 mm, deepest at X 55.0 Y 9.0 mm.");
      expect(Object.values(said).join(" ")).not.toContain("as it stands");
    }
  });

  it("says nothing of a place the core did not give", () => {
    expect(placeWords(undefined, "front")).toBe("");
    expect(placeWords([Number.NaN, 2], "top")).toBe("");
    const bare = side(2, "front", [], { end: { left: { most: 4, area: 1, cells: 9 } as never, leftSloped: null, cutInto: null } });
    expect(rows([bare])[0].title).toBe("Seen from the face of side 2, material stands over the part's level faces by up to 4 mm.");
  });

  it("leaves the part's one line to what is to cut before a quiet row", () => {
    const part = { model: 1, name: "plate.step", unchecked: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, shapes: [outline("notCut")], sides: [side(2, "front", [away])] } as unknown as PartChecked;
    const result = { steps: [{ stepId: "d", errors: [] }], models: [part], smallest: 0.05, snapshots: [{}, {}] } as unknown as StockTimeline;
    const p = project();
    expect(lineOf(cardOf({ project: p, result }, p, model))?.key).toBe("tocut");
  });
});
