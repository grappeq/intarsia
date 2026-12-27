// Fit stock to shapes where a part is not alone or not square to the stock, on the 4th axis, and an undo or redo to a thickness at which
// a part cannot be laid over, against the core's own find where the page's copy of the core is built (`npm run wasm`). Beside
// `shapesFollowCore.test.ts`; see `shapesKit.ts`.

import { beforeAll, describe, expect, it, vi } from "vitest";
import type { Ring } from "../core/types";
import { faceOfShape } from "../model/shapeFaces";
import { modelBox } from "./arrange";
import { fitStock } from "./axisFit";
import { holdOn, setBarLength } from "./axis";
import { withAxisSize } from "./machineAxis";
import { newProject } from "./model";
import { makeKit, ringsApart, type App, type Wasm } from "./shapesKit";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Wasm;
      const json = JSON.stringify(args[0]);
      if (method === "projectToFile") return wasm.projectToFile(json);
      if (method === "stepSides") return JSON.parse(wasm.stepSides(json));
      if (method === "materialHeld") return JSON.parse(wasm.materialHeld(json));
      if (method === "modelChecks") return [];
      throw new Error(`no ${method} in a test`);
    },
  },
}));

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

it("tells a turned or mirrored outline from the right one, though the box is the same", () => {
  const el: Ring = [[0, 0], [10, 0], [10, 4], [4, 4], [4, 10], [0, 10]];
  expect(ringsApart(el, [...el.slice(2), ...el.slice(0, 2)])).toBeNull();
  expect(ringsApart(el, el.map(([x, y]) => [x + 0.01, y]))).toBeNull();
  expect(ringsApart(el, el.map(([x, y]) => [10 - x, y]))).not.toBeNull();
  expect(ringsApart(el, el.map(([x, y]) => [10 - x, 10 - y]))).not.toBeNull();
});

it("shifts the shape of a part that is gone flat, as a drawn one, and leaves its heights", () => {
  const ring = (x: number, y: number): Ring => [[x, y], [x + 4, y], [x + 4, y + 4], [x, y + 4]];
  const feature = (model: number, key: string) => ({ model, key, kind: "outline" as const, floor: 2, top: 6 });
  const project = {
    ...newProject("Gone"),
    design: {
      sourceName: "",
      width: 80,
      height: 60,
      scale: 1,
      mirror: false,
      models: [{ id: 1, fingerprint: "e".repeat(64), name: "a.step", up: "+z" as const, at: [20, 20] as [number, number], size: [10, 10, 5] as [number, number, number] }],
      regions: [
        { id: 1, outer: ring(8, 10), holes: [ring(9, 11)], feature: feature(99, "bottom:area@1.00,2.00,3.00") },
        { id: 2, outer: ring(22, 22), holes: [], feature: feature(1, "area@1.00,2.00,3.00") },
      ],
    },
  };
  const made = fitStock(project, 3);
  if (!("project" in made)) throw new Error(made.refused);
  const [gone, held] = made.project.design!.regions;
  // The box was from (8, 10): everything goes by (-5, -7).
  expect(made.project.design!.models![0].at).toEqual([15, 13]);
  expect(gone).toEqual({ ...project.design.regions[0], outer: ring(3, 3), holes: [ring(4, 4)] });
  expect(held.outer).toEqual(ring(17, 15));
});

describe.skipIf(!existsSync(wasmFile))("a part's shapes after a fit of the stock, and after undo to a thinner stock", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const kit = makeKit(wasm);
  beforeAll(() => void vi.stubGlobal("confirm", () => true));

  /** Every step named in the app follows, but those in `waits`. */
  const followed = (a: App, waits: string[] = []) => expect(kit.check(a)).toEqual({ stale: [], steps: Object.fromEntries(Object.keys(a.ids).map((name) => [name, waits.includes(name) ? "waits" : "follows"])) });

  /** The button's own way: `useFit`. */
  const button = async (a: App, margin: number) => {
    const made = fitStock(a.now().project, margin);
    if ("refused" in made) throw new Error(made.refused);
    a.send({
      type: "editDrawing",
      // As the button dispatches it (`useFit`).
      saysLength: true,
      update: (p) => {
        const again = fitStock(p, margin);
        return "project" in again ? again.project : p;
      },
    });
    await a.settle();
  };
  const agent = async (a: App, margin: number) => void (await a.cmd("stock_set", { fitToShapes: margin }));
  const ways = [
    ["the button", button],
    ["stock_set fitToShapes", agent],
  ] as const;

  /** The least X and Y of what is on the page: the parts' boxes and the drawn shapes. */
  const corner = (a: App) => {
    const design = a.now().project.design!;
    const points = [...(design.models ?? []).map((m) => modelBox(m)), ...design.regions.filter((r) => !r.feature).flatMap((r) => r.outer)];
    return [Math.min(...points.map((p) => p[0])), Math.min(...points.map((p) => p[1]))];
  };

  describe.each(ways)("two parts and a drawn shape, fitted by %s", (_name, fit) => {
    it.each([3, 12])("margin %i: each part's shapes go with their own part", async (margin) => {
      const a = await kit.app({ two: true });
      await a.edit((d) => ({ ...d, regions: [...d.regions, { id: 500, outer: [[2, 3], [6, 3], [6, 7], [2, 7]], holes: [] }] }));
      followed(a);
      expect(Object.keys(a.ids)).toHaveLength(8);
      await fit(a, margin);
      const models = a.now().project.design!.models!;
      expect(models.map((m) => m.at)).toEqual([
        [margin + 8, margin + 7],
        [margin + 63, margin + 11],
      ]);
      followed(a);
    });
  });

  describe.each(ways)("a part turned in its place, fitted by %s", (_name, fit) => {
    it.each([30, 90])("turned %i degrees: what the turn left goes with the part", async (turn) => {
      const a = await kit.app();
      await a.cmd("model_place", { id: 1, turn });
      // The turn itself leaves the front edge's step waiting, before anything is fitted.
      followed(a, ["front"]);
      if (turn === 90) {
        // Turned by a quarter the edge is seen again, with other shapes: a step on one of them, for the fit to carry.
        await a.add("front again", "pocket", kit.shapeOf(a, "front"), { clearingToolIds: ["m"] });
        followed(a, ["front"]);
      }
      await fit(a, 3);
      corner(a).forEach((v) => expect(v).toBeCloseTo(3, 6));
      followed(a, ["front"]);
    });
  });

  describe.each(ways)("a rectangular bar on the 4th axis, fitted by %s", (_name, fit) => {
    it.each([12, 15])("margin %i: the top shapes go with the part and the steps cut where it is", async (margin) => {
      const a = await kit.app({ turns: false });
      // The machine as this list was made with: its own sizes in place of the defaults, and no jaws.
      // A narrow collet: the margins are more than the room the bit needs at the jaws, so the cuts stand clear of the wall there.
      const swept = withAxisSize(a.now().project.machine, "chuckDiameter", 50);
      if (!("machine" in swept)) throw new Error(swept.refused);
      const back = withAxisSize(swept.machine, "backY", -20);
      if (!("machine" in back)) throw new Error(back.refused);
      a.send({ type: "setMachine", machine: { ...back.machine, axis: { ...back.machine.axis, jaws: "none", jawsFace: 44, tailstockDiameter: 70 }, holderDiameter: 3, holderHeight: 20, spindleDiameter: 50 } });
      a.send({
        type: "updateProject",
        update: (p) => {
          const on = holdOn(p, "axis");
          if (!("project" in on)) throw new Error(on.refused);
          const said = setBarLength(on.project, 80);
          if (!("project" in said)) throw new Error(said.refused);
          return said.project;
        },
      });
      expect(a.now().project.design!.width).toBe(80);
      followed(a);
      await fit(a, margin);
      // Shorter now, and its end is free: the length is to be typed before anything is cut.
      expect(a.now().project.base.lengthNotSaid).toBe(true);
      await a.cmd("stock_set", { width: a.now().project.design!.width });
      expect(a.now().project.base.held).toBe("axis");
      expect(a.now().project.design!.models![0].at).toEqual([margin, margin]);
      followed(a);
    });
  });

  /** Every shape of the underside and the front edge is marked lost or gone, and no height is below the bottom. */
  const taken = (a: App) => {
    const project = a.now().project;
    for (const { feature } of project.design!.regions) {
      if (!feature) continue;
      if (faceOfShape(feature) !== "top") expect(feature.lost, feature.key).toBe(true);
      const heights = [feature.floor, feature.top ?? 0, feature.hole?.tip ?? 0, ...(feature.areas ?? []).flatMap((l) => [l.floor, l.top ?? 0])];
      expect(Math.min(...heights), feature.key).toBeGreaterThanOrEqual(0);
    }
    const saved = kit.accepted(project);
    expect(saved.design!.regions).toHaveLength(project.design!.regions.length);
    // The steps of those faces wait and give no file.
    for (const name of ["bottom", "front"]) expect(kit.cutOf(project, a.ids[name])).toHaveProperty("none");
    expect(kit.check(a)).toMatchObject({ stale: [], steps: { bottom: "waits", front: "waits" } });
  };
  const lift = (a: App, value: number) => a.cmd("model_place", { id: 1, lift: value });
  const thickness = (a: App, value: number) => a.cmd("stock_set", { thickness: value });

  it("redo of a lift in a stock made too thin for it since: the shapes are marked lost, with no height below the bottom", async () => {
    const a = await kit.app();
    await thickness(a, 18);
    await lift(a, 6);
    followed(a);
    await a.cmd("history_undo", {});
    await thickness(a, 13);
    followed(a);
    await a.cmd("history_redo", {});
    expect(a.now().project.design!.models![0].lift).toBe(6);
    expect(a.now().project.base.thickness).toBe(13);
    taken(a);
  });

  it("undo to a lift in a stock made too thin for it since: the same", async () => {
    const a = await kit.app();
    await thickness(a, 18);
    await lift(a, 6);
    await lift(a, 0);
    await thickness(a, 13);
    followed(a);
    await a.cmd("history_undo", {});
    expect(a.now().project.design!.models![0].lift).toBe(6);
    taken(a);
  });
});
