// A face on both a bevel (or rounding) of a part and the slope the core also gives for it: picked as the bevel with nothing open or a
// chamfer open, as the slope while a pocket down to the part is open, which cannot cut the bevel and holds the slope; the bevel's own
// fallback, the level at its foot, where the open step takes neither. The drawing's click agrees (`givesWay`).

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, DesignRegion, FromModel, Step } from "../core/types";
import { newProject, newStep } from "../state/model";
import { openStep } from "./downToPart";
import { regionLying } from "./lying";

type Flips = [1 | -1, 1 | -1, 1 | -1];
const diag = (f: Flips) => [[f[0], 0, 0], [0, f[1], 0], [0, 0, f[2]]];
import { aimOffered, faceTable, REASONS, type Aim, type PartPick } from "./pickFace";
import type { PartFace } from "./reader";
import { withTie } from "./tie";
import { givesWay, givingWay } from "./tiedLook";

const EDGE = 3;
const SLOPE = 4;
const rim: [number, number][] = [[0, 0], [60, 0], [60, 40], [0, 40]];
const SIZE: [number, number, number] = [60, 40, 8];
type P3 = [number, number, number];

const outlineRegion = (): DesignRegion => ({ id: 1, layer: 1, outer: rim.map(([x, y]) => [x, y] as [number, number]), holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0, areas: [] } });
const edgeRegion = (along: boolean): DesignRegion => ({
  id: EDGE,
  layer: 1,
  outer: rim.map(([x, y]) => [x, y] as [number, number]),
  holes: [],
  feature: { model: 1, key: "edge@front", kind: "edge", floor: 4, top: 6, edge: { side: "outside", width: 2, angle: 45, ...(along ? { along: { from: 0, to: 1 } } : {}) } },
});
const slopeRegion = (): DesignRegion => ({ id: SLOPE, layer: 1, outer: rim.map(([x, y]) => [x, y] as [number, number]), holes: [], feature: { model: 1, key: "surface@bevel", kind: "surface", floor: 4, top: 6 } });

/** A plate 60 by 40, 8 thick, its front edge bevelled from 4 up to 6, laid as `flips`; `slope` whether a slope covers the bevel's faces. */
function plate(flips: Flips, along: boolean, slope: boolean): { pick: PartPick; names: string[]; regions: DesignRegion[] } {
  const at = ([x, y, z]: P3): P3 => [flips[0] > 0 ? x : 60 - x, flips[1] > 0 ? y : 40 - y, z];
  const mirrored = flips[0] * flips[1] < 0;
  const faces: { name: string; out: P3; tris: P3[][] }[] = [
    { name: "top", out: [0, 0, 1], tris: [[[2, 2, 6], [58, 2, 6], [58, 38, 6]], [[2, 2, 6], [58, 38, 6], [2, 38, 6]]] },
    { name: "bevel", out: [0, -1, 1], tris: [[[0, 0, 4], [60, 0, 4], [60, 2, 6]], [[0, 0, 4], [60, 2, 6], [0, 2, 6]]] },
    { name: "front", out: [0, -1, 0], tris: [[[0, 0, 0], [60, 0, 0], [60, 0, 4]], [[0, 0, 0], [60, 0, 4], [0, 0, 4]]] },
  ];
  const mesh: number[] = [];
  const list: PartFace[] = [];
  const names: string[] = [];
  for (const face of faces) {
    const first = mesh.length / 9;
    for (const t of face.tris) {
      const [a, b, c] = t.map(at);
      mesh.push(...a, ...(mirrored ? c : b), ...(mirrored ? b : c));
      names.push(face.name);
    }
    const out = at(face.out);
    const origin = at([0, 0, 0]);
    list.push({ kind: "plane", first, count: face.tris.length, reversed: false, area: 1, meets: [], normal: [out[0] - origin[0], out[1] - origin[1], face.out[2]] });
  }
  const regions = [outlineRegion(), edgeRegion(along), ...(slope ? [slopeRegion()] : [])].map((region) => regionLying(region, diag(flips), SIZE));
  return { pick: { mesh: new Float32Array(mesh), at: [0, 0, 0], faces: list, regions, thickness: 8 }, names, regions };
}

const setup = newProject("x").setup;
const pocketOf = (regionIds: number[], tie: FromModel): Step => withTie({ ...newStep("pocket", regionIds, [], setup), id: "p" }, tie);
const design = (regions: DesignRegion[]): Pick<Design, "regions"> => ({ regions });

/** What the bevel's face is picked as with the step `open`: nothing, a chamfer, a pocket down to the part, a pocket on the flat levels. */
function pickedWith(open: "none" | "chamfer" | "toPart" | "levels", flips: Flips, along: boolean, slope: boolean): Aim | null {
  const { pick, names, regions } = plate(flips, along, slope);
  const table = faceTable(pick);
  const step =
    open === "none"
      ? undefined
      : open === "chamfer"
        ? openStep(withTie({ ...newStep("chamfer", [], [], setup), id: "c" }, {}), design(regions))
        : open === "toPart"
          ? openStep(pocketOf(slope ? [SLOPE] : [1], { toModel: {} }), design(regions))
          : openStep(pocketOf([1], {}), design(regions));
  const yields = givingWay(regions, step, false);
  return aimOffered(table, names.indexOf("bevel"), true, yields);
}

const LIES: Flips[] = [[1, 1, 1], [1, -1, -1], [-1, 1, -1], [-1, -1, 1]];

describe.each([
  ["a bevel along part of its rim", true],
  ["a bevel all round", false],
])("%s, covered by a slope", (_name, along) => {
  it("is picked as the bevel with nothing open and with a chamfer open, in each lie", () => {
    for (const flips of LIES) {
      expect(pickedWith("none", flips, along, true), JSON.stringify(flips)).toEqual({ target: { shape: EDGE } });
      expect(pickedWith("chamfer", flips, along, true), JSON.stringify(flips)).toEqual({ target: { shape: EDGE } });
    }
  });

  it("is picked as the slope while a pocket down to the part is open, in each lie", () => {
    for (const flips of LIES) expect(pickedWith("toPart", flips, along, true), JSON.stringify(flips)).toEqual({ target: { shape: SLOPE } });
  });

  it("is picked as neither while a pocket on its flat levels is open: the level at its foot, or nothing where there is none", () => {
    for (const flips of LIES) {
      const aim = pickedWith("levels", flips, along, true)!;
      expect("target" in aim && (aim.target.shape === EDGE || aim.target.shape === SLOPE), JSON.stringify(flips)).toBe(false);
    }
  });

  it("keeps the bevel's behaviour where no slope lies over it", () => {
    for (const flips of LIES) {
      expect(pickedWith("none", flips, along, false), JSON.stringify(flips)).toEqual({ target: { shape: EDGE } });
      expect(pickedWith("chamfer", flips, along, false), JSON.stringify(flips)).toEqual({ target: { shape: EDGE } });
      expect(pickedWith("toPart", flips, along, false), JSON.stringify(flips)).toEqual({ reason: REASONS.notCut });
    }
  });
});

describe("the table under a bevel", () => {
  it("has the slope under the bevel's faces, and the flat level apart, where a slope covers them", () => {
    const { pick, names } = plate([1, 1, 1], false, true);
    const table = faceTable(pick);
    const i = names.indexOf("bevel");
    expect(table.aims[table.under![i]]).toEqual({ target: { shape: SLOPE } });
    expect(table.flat![i]).toBeGreaterThanOrEqual(0);
    expect(table.aims[table.flat![i]]).not.toEqual({ target: { shape: SLOPE } });
  });

  it("has nothing different under the bevel's faces where no slope covers them", () => {
    const { pick, names } = plate([1, 1, 1], false, false);
    const table = faceTable(pick);
    const i = names.indexOf("bevel");
    expect(table.under![i]).toBe(table.flat![i]);
  });
});

describe("the drawing's click on a bevel's band", () => {
  const regions = [outlineRegion(), edgeRegion(false), slopeRegion()];
  it("goes through the bevel to the slope while a pocket down to the part is open", () => {
    const open = openStep(pocketOf([SLOPE], { toModel: {} }), design(regions));
    expect(givesWay(regions[1], open, false)).toBe(true);
    expect(givesWay(regions[2], open, false)).toBe(false);
  });

  it("takes the bevel, and not the slope, with a chamfer open", () => {
    const open = openStep(withTie({ ...newStep("chamfer", [], [], setup), id: "c" }, {}), design(regions));
    expect(givesWay(regions[1], open, false)).toBe(false);
    expect(givesWay(regions[2], open, false)).toBe(true);
  });

  it("leaves both to the pointer with nothing open, as before", () => {
    expect(givesWay(regions[1], undefined, false)).toBe(false);
    expect(givesWay(regions[2], undefined, false)).toBe(false);
  });
});
