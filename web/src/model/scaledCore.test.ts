// A part of another size against the same part drawn at that size, both read by the app's own reader of STEP files and cut by the
// core: the same shapes, heights, holes and edges, the same files (`scaledCutsCore.test.ts`). And a part scaled in a project,
// by the core's own scaling: its steps keep their shapes. Where the page's copy of the core is built (`npm run wasm`).

import { OcctKernel } from "occt-wasm";
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Record<string, (json: string) => string>;
      if (method === "modelChecks") return [];
      if (method === "projectToFile") return wasm.projectToFile(JSON.stringify(args[0]));
      if (["stepSides", "materialHeld"].includes(method)) return JSON.parse(wasm[method](JSON.stringify(args[0])));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

import type { Face, FoundShape, PlacedModel, Project, Step } from "../core/types";
import { copySelection } from "../state/arrangeParts";
import { ringsApart } from "../state/shapesKit";
import { bodyRange, rangeOf } from "./bodies";
import { ofBody, stoodOn, turnedTo } from "./place";
import type { ReadPart } from "./reader";
import { replaceModel, type Replacing } from "./replace";
import { makeWorld, NEAR, partFile, textsApart, type Opened } from "./scaledKit";
import { scalePart, type PartScaled } from "./scalePart";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("a part of another size, by the reader and the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const k = await OcctKernel.init();
  /** The part (1), the same with a second body (2), and each made at the sizes asked for. */
  const MADE: Record<number, string> = { 0.5: "a", 1.2: "b", 3: "c" };
  const files: Record<string, Uint8Array> = { 1: partFile(k, 1), 2: partFile(k, 1, true) };
  for (const [s, digit] of Object.entries(MADE)) files[digit] = partFile(k, Number(s));
  files.d = partFile(k, 1.2, true);
  const parts: Record<string, ReadPart> = {};
  const world = makeWorld(wasm, k, files, parts);

  /** What a shape says of itself, but for its outlines and which model it is of. */
  const said = ({ feature: { areas, model: _model, ...rest } }: Pick<FoundShape, "feature">) => JSON.stringify({ ...rest, areas: (areas ?? []).map(({ outer: _o, holes: _h, ...area }) => area) });
  /** How two keys are apart, or null: how the part stands, which names its scale, is told apart from the rest. */
  const keyWords = (text: string) => text.replace(/\/up[+-][xyz]\*[\d.]+/g, (m) => m.split("*")[0]);
  /** Every shape of `a` is one of `b` and the other way about: its words, its numbers and its outlines. */
  function same(a: Pick<FoundShape, "outer" | "holes" | "feature">[], b: Pick<FoundShape, "outer" | "holes" | "feature">[], within = NEAR, holes = true) {
    expect(a.length).toBe(b.length);
    const left = [...b];
    for (const one of a) {
      const i = left.findIndex((other) => textsApart(keyWords(said(one)), keyWords(said(other)), within) === null);
      if (i < 0) throw new Error(`${said(one)} is none of ${left.map(said).join("\n")}`);
      const [other] = left.splice(i, 1);
      const rings = (s: Pick<FoundShape, "outer" | "holes" | "feature">) => [s.outer, ...(holes ? s.holes : []), ...(s.feature.areas ?? []).flatMap((l) => [l.outer, ...(l.holes ?? [])])];
      const [mine, theirs] = [rings(one), rings(other)];
      expect(mine.length).toBe(theirs.length);
      mine.forEach((ring, j) => expect(ringsApart(ring, theirs[j]), said(one)).toBeNull());
    }
  }
  const area = (ring: [number, number][]) => Math.abs(ring.reduce((sum, [x, y], i) => sum + x * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * y, 0) / 2);
  /**
   * The shapes but for the slivers of a tilted part, under `least` mm2 at the size in the file: the bits of a hole's wall seen past
   * its rim. How many pieces they come out in hangs on the last digits of the triangles, of a part drawn so as of one scaled.
   */
  const whole = <T extends Pick<FoundShape, "outer" | "feature">>(shapes: readonly T[], s: number, least: number) => shapes.filter((one) => one.feature.kind !== "surface" || area(one.outer) > least * s * s);
  const FACES: Face[] = ["top", "bottom", "front", "back", "left", "right"];

  describe.each([0.5, 1.2, 3])("at %s against the same part made so", (s) => {
    it.each([
      ["as it is", {}],
      ["turned over and by 33 degrees", { up: "-z", turn: 33 }],
      ["on its end, lifted", { up: "+x", turn: 90, lift: 7 }],
      ["tilted", { tilt: [30, 20], turn: 40 }],
    ] as [string, Partial<PlacedModel>][])("has the same size, shapes, heights, holes and edges from every face, %s", async (_name, extra) => {
      const stock: [number, number, number] = [320, 320, 170];
      const [mine, made] = [await world.open("1", { ...extra, scale: s }, stock), await world.open(MADE[s], extra, stock)];
      mine.model().size.forEach((v, i) => expect(v).toBeCloseTo(made.model().size[i], 3));
      const [part, other] = [await world.partOf(mine.model()), await world.partOf(made.model())];
      let seen = 0;
      for (const face of FACES) {
        // Seen from an edge only squarely turned.
        if ((extra.tilt || (extra.turn ?? 0) % 90 !== 0) && face !== "top" && face !== "bottom") continue;
        const [a, b] = [world.faceOf(part, mine.model(), mine.now(), face), world.faceOf(other, made.model(), made.now(), face)];
        if (extra.tilt) same(whole(a.shapes, s, 100), whole(b.shapes, s, 100), 0.02 * Math.max(s, 1), false);
        else same(a.shapes, b.shapes);
        expect(textsApart(a.notes.join("\n"), b.notes.join("\n"), extra.tilt ? 5 * s * s : 0.02)).toBeNull();
        seen += a.shapes.length;
      }
      expect(seen).toBeGreaterThan(extra.tilt ? 1 : 6);
    });
  });

  const scaled = (got: PartScaled) => {
    if (got.how !== "scaled") throw new Error(JSON.stringify(got));
    return got;
  };
  /** The drawing's shapes are those the core finds of the part as it now is, none lost. */
  async function fresh(app: Opened) {
    expect(app.regions().filter((r) => r.feature?.lost).map((r) => r.feature!.key)).toEqual([]);
    same(app.regions() as unknown as FoundShape[], await app.anew());
  }

  describe("scaled in a project", () => {
    it.each([
      ["as it is", {}],
      ["turned over", { up: "-z", turn: 33 }],
      ["tilted", { tilt: [30, 20], turn: 40 }],
      ["on its end, lifted", { up: "+x", turn: 90, lift: 7 }],
    ] as [string, Partial<PlacedModel>][])("keeps every shape where it is at 50 and 300 % and back, %s", async (_name, extra) => {
      const app = await world.open("1", extra, [320, 320, 170]);
      await app.turnOver();
      const was = structuredClone(app.now().design!);
      const steps = structuredClone(app.now().steps);
      expect(app.regions().length).toBeGreaterThan(extra.tilt ? 1 : 3);
      const kept = whole(was.regions as unknown as (FoundShape & { id: number })[], 1, extra.tilt ? 5 : 0);
      const [x, y] = [90, 80];
      let about: [number, number, number] = [x, y, 7];
      const at = (id: number) => app.regions().find((r) => r.id === id)!;
      for (const s of [0.5, 3, 1.01, 1]) {
        const before = structuredClone(app.model());
        const got = scaled(await scalePart(app.to, 1, s, about));
        ({ about } = got);
        expect(got.what.lost).toEqual([]);
        if (!extra.tilt) expect([got.what.gone, got.what.added]).toEqual([[], []]);
        expect(about.slice(0, 2)).toEqual([x, y]);
        const now = app.model();
        expect([now.up, now.tilt, now.turn, now.body, now.scale]).toEqual([before.up, before.tilt, before.turn, before.body, s === 1 ? undefined : s]);
        if (!extra.lift) expect(now.lift ?? 0).toBe(0);
        // Each shape, by its id, is the one it was, scaled about the point.
        for (const old of kept) {
          const mine = at(old.id);
          expect(mine.feature!.kind).toBe(old.feature!.kind);
          const middle = (of: Pick<FoundShape, "outer">, axis: number) => (Math.min(...of.outer.map((p) => p[axis])) + Math.max(...of.outer.map((p) => p[axis]))) / 2;
          for (const axis of [0, 1]) expect(Math.abs(middle(mine, axis) - about[axis] - (middle(old, axis) - about[axis]) * s)).toBeLessThan(extra.tilt ? 0.3 * Math.max(s, 1) : 0.02);
        }
        await fresh(app);
        // It is a project the core takes, and reads back.
        const text = JSON.stringify(app.now());
        expect(JSON.parse(wasm.projectFromFile(wasm.projectToFile(text))).design.models[0].scale).toBe(now.scale);
      }
      const { size, ...back } = app.model();
      const { size: first, ...from } = was.models![0];
      expect(back).toEqual(from);
      size.forEach((v, i) => expect(v).toBeCloseTo(first[i], 6));
      expect(app.now().steps).toEqual(steps);
    });

    it.each([{}, { up: "-z", turn: 33 }] as Partial<PlacedModel>[])("takes the levels a step picked of an outline along, and there and back they are the ones picked: %j", async (extra) => {
      const app = await world.open("1", extra);
      const outline = app.regions().find((r) => r.feature!.kind === "outline")!;
      const areas = () => app.regions().find((r) => r.id === outline.id)!.feature!.areas!;
      await app.add("pocket", "pocket", [outline.id], { clearingToolIds: ["m"] });
      const [first, second] = [...areas()].filter((area) => area.key).sort((a, b) => a.floor - b.floor);
      const picked = [first.key!, second.key!];
      app.send({ type: "updateProject", update: (p: Project) => ({ ...p, steps: p.steps.map((s) => ({ ...s, task: { ...s.task, fromModel: { levels: { [outline.id]: picked } } } }) as Step) }) });
      const levels = () => (app.now().steps[0].task as { fromModel: { levels: Record<string, string[]> } }).fromModel.levels[outline.id];
      for (const s of [3, 0.5, 1]) {
        scaled(await scalePart(app.to, 1, s, [70, 60, 0]));
        expect(levels().length).toBe(2);
        levels().forEach((key, i) => expect(areas().find((area) => area.key === key)!.floor).toBeCloseTo([first, second][i].floor * s, 3));
      }
      expect(levels()).toEqual(picked);
    });

    it("keeps the body it is of, whose shapes are followed, and all bodies together", async () => {
      for (const body of [undefined, 0, 1]) {
        const app = await world.open("2", { body, turn: 21 });
        const ids = app.regions().map((r) => r.id);
        for (const s of [3, 0.5, 1.2]) {
          expect(scaled(await scalePart(app.to, 1, s, [70, 60, 0])).what.lost).toEqual([]);
          expect(app.regions().map((r) => r.id).sort()).toEqual([...ids].sort());
          expect(app.model().body).toBe(body);
          await fresh(app);
        }
        const made = await world.open("d", { body, turn: 21, at: app.model().at });
        app.model().size.forEach((v, i) => expect(v).toBeCloseTo(made.model().size[i], 3));
        same(app.regions() as unknown as FoundShape[], made.regions() as unknown as FoundShape[]);
      }
    });

    it("stands on the bottom where it stood, and one lifted is never put below it", async () => {
      const app = await world.open("1");
      scaled(await scalePart(app.to, 1, 3, [80, 65, 9]));
      expect(app.model().lift ?? 0).toBe(0);
      const lifted = await world.open("1", { lift: 5 });
      const got = scaled(await scalePart(lifted.to, 1, 1.2, [80, 65, 10]));
      expect(lifted.model().lift).toBeCloseTo(4, 9);
      expect(got.about).toEqual([80, 65, 10]);
      scaled(await scalePart(lifted.to, 1, 3, [80, 65, 10]));
      expect(lifted.model().lift ?? 0).toBe(0);
    });

    it("put down for being too large goes back up made smaller, from its top, its middle or its bottom, as if it had never been larger", async () => {
      for (const share of [1, 0.5, 0]) {
        const app = await world.open("1", { lift: 28 }, [320, 320, 40]);
        const top = () => [80, 65, (app.model().lift ?? 0) + share * app.model().size[2]] as [number, number, number];
        const straight = await world.open("1", { lift: 28 }, [320, 320, 40]);
        scaled(await scalePart(straight.to, 1, 1.2, top()));
        expect(straight.model().lift).toBeCloseTo(28 - share * 2, 6);
        for (const s of [1.2, 6, 10, 9, 1.2]) {
          const got = scaled(await scalePart(app.to, 1, s, top()));
          const down = 28 + share * 10 * (1 - s) < 0;
          expect(app.model().lift ?? 0).toBeCloseTo(down ? 0 : 28 + share * 10 * (1 - s), 5);
          expect(got.text.includes("put down on the stock's bottom")).toBe(down);
          expect(got.about[2]).toBeCloseTo(top()[2], 6);
        }
        expect(app.model().lift).toBeCloseTo(straight.model().lift!, 6);
        await fresh(app);
      }
      // One that was stood on the bottom stays there, whatever another part did.
      const low = await world.open("1", {}, [320, 320, 40]);
      for (const s of [6, 1.2]) scaled(await scalePart(low.to, 1, s, [80, 65, 10]));
      expect(low.model().lift ?? 0).toBe(0);
    });

    it("changes nothing for the size it has, one it may not have, a file that is not here, and a part changed meanwhile", async () => {
      const app = await world.open("1");
      const was = app.now();
      expect((await scalePart(app.to, 1, 1, [0, 0, 0])).how).toBe("same");
      for (const wrong of [0.09, 10.1, NaN, -1, 0]) expect(await scalePart(app.to, 1, wrong, [0, 0, 0])).toMatchObject({ how: "failed", why: "A part can be 10% to 1000% of the size in its file." });
      expect((await scalePart(app.to, 7, 2, [0, 0, 0])).how).toBe("failed");
      expect(await scalePart({ ...app.to, partOf: async () => undefined }, 1, 2, [0, 0, 0])).toEqual({ how: "failed", why: 'The STEP file of "plate.step" is not here. Bring it first.' });
      expect(app.now()).toBe(was);
      const features: Opened["to"]["features"] = async (part, placed) => {
        app.send({ type: "editDrawing", update: (p: Project) => ({ ...p, design: { ...p.design!, models: p.design!.models!.map((m) => ({ ...m, at: [61, 50] as [number, number] })) } }) });
        return app.to.features(part, placed);
      };
      expect(await scalePart({ ...app.to, features }, 1, 2, [0, 0, 0])).toEqual({ how: "dropped" });
      expect([app.model().scale, app.model().at]).toEqual([undefined, [61, 50]]);
      // The limits are the core's.
      const text = JSON.stringify(app.model());
      const { triangles } = await world.partOf(app.model());
      for (const [scale, may] of [[0.1, true], [10, true], [0.0999, false], [10.001, false]] as const) {
        const ask = () => wasm.modelScaled(triangles, triangles, text, scale, "[0,0,0]", true);
        if (may) expect(ask).not.toThrow();
        else expect(ask).toThrow("its scale must be a number from 0.1 to 10");
      }
    });

    it("keeps its scale turned, on another side, of another body, copied, and when its file is replaced", async () => {
      const app = await world.open("2", { scale: 1.2 });
      const part = await world.partOf(app.model());
      const model = app.model();
      for (const next of [turnedTo(model, 30), stoodOn(model, "-x", part), ofBody(model, 1, part)]) expect(next.scale).toBe(1.2);
      // The size on another side and of a body is of the part as large as it is.
      const [x, y, z] = model.size;
      stoodOn(model, "+x", part).size.forEach((v, i) => expect(v).toBeCloseTo([z, y, x][i], 3));
      const { triangles } = part;
      const about = JSON.parse(wasm.modelTurned(triangles, JSON.stringify(model), "[30,20,10]", "[0,0,0]", true)).placed as PlacedModel;
      expect([about.scale, about.tilt !== undefined]).toEqual([1.2, true]);
      const copied = copySelection(app.now().design!, [], [1]).design.models!;
      expect(copied.map((m) => m.scale)).toEqual([1.2, 1.2]);

      const read: number[] = [];
      const to: Replacing = {
        ...app.to,
        fingerprintOf: async () => "1".repeat(64),
        read: async (of) => (read.push(of.scale ?? 1), world.partOf(of)),
        keep: async () => undefined,
        lookAgain: () => undefined,
        refit: async (placed, before, after) => JSON.parse(wasm.modelRefitted(JSON.stringify(placed), rangeOf(before.triangles, bodyRange(before, placed.body)), rangeOf(after.triangles, bodyRange(after, placed.body)))),
        match: async (old, found) => JSON.parse(wasm.matchFeatures(JSON.stringify(old), JSON.stringify(found))),
        carryLevels: async (picked, old, found) => JSON.parse(wasm.carriedLevels(JSON.stringify(picked), JSON.stringify(old), JSON.stringify(found))),
      };
      const got = await replaceModel({ name: "plate-2.step", bytes: new Uint8Array(1) }, 1, to);
      expect(got.how).toBe("replaced");
      expect(read).toEqual([1.2]);
      expect([app.model().scale, app.model().name]).toEqual([1.2, "plate-2.step"]);
      app.model().size.forEach((v, i) => expect(v).toBeCloseTo([48, 36, 12][i], 4));
      await fresh(app);
    });
  });
});
