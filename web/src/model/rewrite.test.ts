import { describe, expect, it } from "vitest";
import type { Design, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { shapesOf, withFeatures } from "./features";
import { movedBy, stoodOn, turnedTo, withModel } from "./place";
import { rewriteShapes, withFound, type Writing } from "./rewrite";

const FP = "a".repeat(64);
const square = (x0: number, y0: number, x1: number, y1: number): Ring => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
];
const part = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12], ...extra });

/**
 * A core for the test: the part's outline and one pocket, wherever the part lies, keyed by the side that is up, so that standing it
 * on another side gives other keys. The pocket is at the middle of the part's box.
 */
function shapesFor(model: PlacedModel): FoundShape[] {
  const [x, y] = model.at;
  const [w, h] = (model.turn ?? 0) % 180 === 0 ? [model.size[0], model.size[1]] : [model.size[1], model.size[0]];
  const [mx, my] = [x + w / 2, y + h / 2];
  return [
    { outer: square(x, y, x + w, y + h), holes: [], feature: { model: model.id, key: `outline@${model.up}`, kind: "outline", floor: model.lift ?? 0 } },
    { outer: square(mx - 5, my - 5, mx + 5, my + 5), holes: [], feature: { model: model.id, key: `area@${model.up}`, kind: "area", floor: (model.lift ?? 0) + 7, top: (model.lift ?? 0) + 12 } },
  ];
}

const drawing = (extra: Partial<Design> = {}): Design => ({ sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [{ id: 0, outer: square(150, 10, 190, 40), holes: [] }], models: [part()], ...extra });
const opened = (design = drawing(), id = "p1"): Project => ({ id, name: id, design: withFeatures(design, 1, shapesFor(part()), []), steps: [] }) as unknown as Project;

/** An app for the test: the open project, a core that answers when it is let, and a record of the changes made. */
function app(start: Project, options: { fails?: string; meanwhile?: (project: Project) => Project } = {}) {
  const world = { open: start, changes: 0, asked: [] as PlacedModel[] };
  const to: Writing = {
    project: () => world.open,
    margin: () => 6,
    find: async (model) => {
      world.asked.push(model);
      // The user goes on while the core works.
      if (options.meanwhile) world.open = options.meanwhile(world.open);
      if (options.fails) throw new Error(options.fails);
      return shapesFor(model);
    },
    change: async (update) => {
      const next = update(world.open);
      if (next !== world.open) world.changes++;
      world.open = next;
      return world.open;
    },
  };
  return { to, world };
}
const keysOf = (project: Project) => shapesOf(project.design!, 1).map((r) => [r.id, r.feature!.key]);
const edit = (change: (design: Design) => Design) => (project: Project): Project => ({ ...project, design: change(project.design!) });

describe("a part's shapes written anew through the core", () => {
  it("are found for the part as it is to stand, and written with the change as one step", async () => {
    const { to, world } = app(opened());
    const written = await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"));
    expect(world.asked.map((m) => m.up)).toEqual(["-z"]);
    expect(world.changes).toBe(1);
    expect(world.open.design?.models?.[0].up).toBe("-z");
    // Other keys: other shapes, with ids above the largest there was.
    expect(keysOf(world.open)).toEqual([
      [3, "outline@-z"],
      [4, "area@-z"],
    ]);
    expect(written).toMatchObject({ how: "written", shapes: 2, lost: [] });
  });

  it("keep their ids by their keys when the side is the same, and change nothing when nothing changed", async () => {
    const { to, world } = app(opened());
    const before = world.open;
    expect(await rewriteShapes(to, 1)).toMatchObject({ how: "written", shapes: 2 });
    expect(keysOf(world.open)).toEqual([
      [1, "outline@+z"],
      [2, "area@+z"],
    ]);
    expect(world.open).toBe(before);
    expect(world.changes).toBe(0);
  });

  it("keep a shape a step uses that the part no longer has, and say so", async () => {
    const used = { ...opened(), steps: [{ id: "s", name: "Pocket", regionIds: [2] }] } as unknown as Project;
    const { to, world } = app(used);
    const written = await rewriteShapes(to, 1, (m) => stoodOn(m, "+x"));
    expect(written).toMatchObject({ how: "written", shapes: 2, lost: [2] });
    expect(shapesOf(world.open.design!, 1).find((r) => r.id === 2)?.feature?.lost).toBe(true);
  });

  it("are carried to where the part is when it was moved or turned while they were worked out", async () => {
    const { to, world } = app(opened(), { meanwhile: edit((d) => withModel(d, 1, (m) => turnedTo(movedBy(m, 10, 5), 90))) });
    await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"));
    const model = world.open.design!.models![0];
    expect(model).toMatchObject({ up: "-z", turn: 90 });
    // What the core would have found for the part where it lies now.
    const now = shapesFor(model);
    const mine = shapesOf(world.open.design!, 1);
    mine.forEach((region, i) =>
      region.outer
        .flat()
        .sort((a, b) => a - b)
        .forEach((v, k) => expect(v).toBeCloseTo(now[i].outer.flat().sort((a, b) => a - b)[k], 9)),
    );
  });

  it("are dropped when the part was stood on another side, made of another body, or taken away meanwhile", async () => {
    for (const meanwhile of [
      edit((d) => ({ ...d, models: d.models!.map((m) => stoodOn(m, "+y")) })),
      edit((d) => ({ ...d, models: d.models!.map((m) => ({ ...m, body: 0 })) })),
      edit((d) => ({ ...d, models: [] })),
    ]) {
      const { to, world } = app(opened(), { meanwhile });
      const after = world.open;
      expect(await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"))).toEqual({ how: "dropped" });
      expect(world.changes).toBe(0);
      expect(world.open).not.toBe(after);
    }
  });

  it("are dropped when another project was opened meanwhile, which is left as it is", async () => {
    const other = opened(drawing(), "p2");
    const { to, world } = app(opened(), { meanwhile: () => other });
    expect(await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"))).toEqual({ how: "dropped" });
    expect(world.open).toBe(other);
  });

  it("are not written, and nothing is changed, when the core cannot work them out", async () => {
    const { to, world } = app(opened(), { fails: '"bracket.step" reaches more than 100000 mm above the stock\'s bottom.' });
    const before = world.open;
    expect(await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"))).toEqual({ how: "failed", why: '"bracket.step" reaches more than 100000 mm above the stock\'s bottom.' });
    expect(world.open).toBe(before);
    expect(await rewriteShapes(to, 9)).toEqual({ how: "failed", why: "There is no part 9." });
  });

  it("replace that part's shapes alone: drawn shapes and another part's stay", async () => {
    const two = drawing({ models: [part(), part({ id: 2, at: [120, 80] })] });
    const start = opened(two);
    const lid = withFeatures(start.design!, 2, shapesFor(part({ id: 2, at: [120, 80] })), []);
    const { to, world } = app({ ...start, design: lid });
    await rewriteShapes(to, 1, (m) => stoodOn(m, "-z"));
    expect(shapesOf(world.open.design!, 2)).toEqual(shapesOf(lid, 2));
    expect(world.open.design!.regions[0]).toBe(lid.regions[0]);
  });
});

describe("shapes found, put into the project as it is", () => {
  it("go into a drawing that an older app scaled, once the scale is worked into its drawn shapes", () => {
    const scaled = { id: "p", design: drawing({ scale: 2, width: 100, height: 75 }), steps: [] } as unknown as Project;
    const after = withFound(scaled, part(), part(), shapesFor(part()))!;
    expect([after.design!.scale, after.design!.width]).toEqual([1, 200]);
    expect(after.design!.regions[0].outer).toEqual(square(300, 20, 380, 80));
    expect(shapesOf(after.design!, 1)[0].outer).toEqual(square(20, 30, 100, 90));
  });

  it("are none when the part is no longer as it was asked for", () => {
    const project = opened();
    expect(withFound(project, part({ up: "-z" }), part({ up: "-z" }), [])).toBeNull();
    expect(withFound(project, part({ id: 4 }), part({ id: 4 }), [])).toBeNull();
    // A change that cannot be made to the part as it is now.
    expect(
      withFound(project, part(), part(), [], () => {
        throw new Error("no such body");
      }),
    ).toBeNull();
  });
});

describe("a part turned about X or Y, its shapes written anew", () => {
  it("loses the shapes its steps use, whose keys go with the side up, and that is said once, with how to undo it", async () => {
    const { partTurnedInPlace } = await import("../state/arrangeParts");
    const { lostNotice } = await import("./rewrite");
    const start = opened();
    const pocket = shapesOf(start.design!, 1).find((r) => r.feature!.kind === "area")!.id;
    const withStep = { ...start, steps: [{ id: "s", name: "Pocket", material: "hardwood", regionIds: [pocket], task: { type: "pocket" } }] } as unknown as Project;
    const { to } = app(withStep);
    const written = await rewriteShapes(to, 1, (m) => partTurnedInPlace(m, "x", 1, [0, 0], "top"));
    expect(written.how).toBe("written");
    if (written.how !== "written") return;
    expect(written.model.up).toBe("+y");
    expect(written.lost).toEqual([pocket]);
    // The shapes the steps hold once the shapes are written.
    const used = to.project().steps.flatMap((step) => step.regionIds);
    expect(lostNotice(written, "test-part.step", "side", [], used)).toEqual({ kind: "info", text: '"test-part.step": 1 shape a step uses is lost. Undo turns it back.', untilUndo: true });
    // Lost before, it is not said again; nothing lost, nothing said; and nothing for a write that came to nothing.
    expect(lostNotice(written, "part.step", "side", [pocket], used)).toBeNull();
    expect(lostNotice({ ...written, lost: [] }, "part.step", "side", [], used)).toBeNull();
    expect(lostNotice({ how: "dropped" }, "part.step", "side", [], used)).toBeNull();
    // Only what a step of the project uses once the shapes are written: a step deleted meanwhile does not count.
    expect(lostNotice(written, "part.step", "side", [], [])).toBeNull();
    expect(lostNotice({ ...written, lost: [4, 5, 6] }, "part.step", "body", [], [4, 5])!.text).toBe('"part.step": 2 shapes steps use are lost. Undo puts it back.');
  });
});
