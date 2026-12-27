// The layer of a bar's clearances: every place along the bar is the core's, in the view's own X, for each far end.

import { describe, expect, it } from "vitest";
import * as THREE from "three";

import { buildBarLayer, clearBarLayer, seeThrough } from "../components/barLayerScene";
import { AGAINST_COLOURS, againstColours, LEGEND_RAMP, legendEntries, PART_COLOUR, PART_COLOUR_COMPARING } from "../components/against";
import type { BarClearances, FarEnd, Project, Tool } from "../core/types";
import { barLayer, barSection, CLEAR_COLOURS, NO_BIT, type Section } from "./barLayer";
import { lieKey, lieOfAngle } from "./lie";
import { slantRotation } from "./slant";
import { emptyDesign, newProject, DEFAULT_MACHINE } from "../state/model";

const answer = (more: Partial<BarClearances> = {}): BarClearances => ({
  refused: null,
  length: 150,
  farEnd: "chuck",
  middle: { from: 10, to: 140 },
  neverCut: [{ from: 0, to: 7 }, { from: 143, to: 150 }],
  part: { from: 13.1, to: 136.9 },
  noPart: null,
  depth: { cuts: 5, boundBy: "axis" },
  depths: more.depth === null ? [] : [{ from: 7, to: 143, ...(more.depth ?? { cuts: 5, boundBy: "axis" }) }],
  ...more,
});

const round: Section = { round: true, radius: 5 };
const flat: Section = { round: false, deep: 40, high: 30, tilt: 0 };

/** From x to x of each object of the layer, by name. */
function spans(layer: THREE.Group, name: string): [number, number][] {
  layer.updateMatrixWorld(true);
  return layer.children
    .filter((c) => c.name === name)
    .map((c) => {
      const box = new THREE.Box3().setFromObject(c);
      return [+box.min.x.toFixed(2), +box.max.x.toFixed(2)];
    });
}
/** The x at the middle of each ring. */
const ringsAt = (layer: THREE.Group, name: string): number[] => spans(layer, name).map(([a, b]) => +((a + b) / 2).toFixed(2));

describe("the layer of a bar's clearances", () => {
  for (const section of [round, flat]) {
    it(`puts the sleeves and the rings at the core's numbers on a ${section.round ? "round" : "rectangular"} bar`, () => {
      const data = barLayer(answer(), true);
      const scene = buildBarLayer(data, section);
      expect(spans(scene, "never")).toEqual([[0, 7], [143, 150]]);
      expect(ringsAt(scene, "ring-fit")).toEqual([13.1, 136.9]);
      expect(spans(scene, "line")).toHaveLength(4);
      for (const [from, to] of spans(scene, "line")) {
        expect(from).toBeCloseTo(13.1, 0);
        expect(to).toBeCloseTo(136.9, 0);
      }
      expect(data.legend).toEqual(["never", "fit"]);
      expect(data.line).toBeNull();
      expect(data.labels.map((l) => l.text)).toEqual(["7", "a part fits: 13.1 to 136.9 mm"]);
    });
  }

  it("draws no ring at a free end, where nothing is never cut either", () => {
    const data = barLayer(answer({ farEnd: "none", neverCut: [{ from: 0, to: 7 }], part: { from: 13.1, to: 150 } }), true);
    const scene = buildBarLayer(data, round);
    expect(ringsAt(scene, "ring-fit")).toEqual([13.1]);
    expect(spans(scene, "never")).toEqual([[0, 7]]);
    const bare = barLayer(answer({ farEnd: "none", middle: { from: 10, to: 150 }, neverCut: [], part: null, depth: null }), false);
    expect(ringsAt(buildBarLayer(bare, round), "ring-every")).toEqual([10]);
  });

  it("with no bit has the ring for every bit alone, and asks for a bit", () => {
    const data = barLayer(answer({ neverCut: [], part: null, depth: null }), false);
    const scene = buildBarLayer(data, round);
    expect(ringsAt(scene, "ring-every")).toEqual([10, 140]);
    expect(scene.children).toHaveLength(2);
    expect(data.line).toBe(NO_BIT);
    expect(data.legend).toEqual([]);
  });

  it("says why no part fits, and draws none", () => {
    const why = '"Drill" does not cut round the end of a part.';
    const data = barLayer(answer({ part: null, noPart: why }), true);
    expect(data.line).toBe(why);
    expect(data.rings).toEqual([]);
    expect(data.legend).toEqual(["never"]);
  });

  it("draws nothing while the length is not said, and says why", () => {
    const data = barLayer(answer({ refused: "Say how long the bar is.", length: null, middle: null, neverCut: [], part: null, depth: null }), true);
    expect(data.line).toBe("Say how long the bar is.");
    expect(buildBarLayer(data, round).children).toHaveLength(0);
  });

  it("marks what a bit does not reach, only where the core says it stops short of the axis", () => {
    const short = answer({ depth: { cuts: 3, boundBy: "cuttingLength" } });
    const data = barLayer(short, true);
    expect(data.deep).toEqual([{ from: 7, to: 143, cuts: 3 }]);
    expect(data.legend).toEqual(["never", "fit", "deep"]);
    expect(data.labels.map((l) => l.text)).toContain("to 3 deep");
    expect(spans(buildBarLayer(data, round), "deep")).toEqual([[7, 143]]);
    expect(spans(buildBarLayer(data, flat), "deep")).toEqual([[7, 143]]);
    expect(barLayer(answer(), true).deep).toEqual([]);
    // A depth that is of another side than the one up in the view is not drawn.
    expect(barLayer(short, true, false).deep).toEqual([]);
  });

  it("marks only the stretches it stops short in, each at its own depth, and says the longest", () => {
    const data = barLayer(answer({ depth: { cuts: 2, boundBy: "housing" }, depths: [{ from: 7, to: 30, cuts: 2, boundBy: "housing" }, { from: 30, to: 90, cuts: 5, boundBy: "axis" }, { from: 90, to: 143, cuts: 4, boundBy: "collet" }] }), true);
    expect(spans(buildBarLayer(data, round), "deep")).toEqual([[7, 30], [90, 143]]);
    expect(data.labels.map((l) => l.text).filter((text) => text.endsWith("deep"))).toEqual(["to 4 deep"]);
  });

  it("puts the level of a rectangular bar that far under its top, at a slant too", () => {
    const data = barLayer(answer({ depth: { cuts: 10, boundBy: "cuttingLength" } }), true);
    for (const [section, top] of [[flat, 15], [{ ...flat, tilt: Math.PI / 6 }, (40 * 0.5 + 30 * Math.cos(Math.PI / 6)) / 2]] as [Section, number][]) {
      const deep = buildBarLayer(data, section).getObjectByName("deep") as THREE.Mesh;
      const box = new THREE.Box3().setFromObject(deep);
      expect(box.max.z).toBeCloseTo(top - 10, 4);
      expect(box.min.z).toBeCloseTo(top - 10, 4);
    }
  });

  it("makes an opaque stock see-through only while something inside it is marked", () => {
    const material = new THREE.MeshBasicMaterial();
    const through = seeThrough(new THREE.Group().add(new THREE.Mesh(new THREE.BoxGeometry(), material)));
    through(true);
    expect([material.transparent, material.opacity, material.depthWrite]).toEqual([true, 0.5, false]);
    through(false);
    expect([material.transparent, material.opacity, material.depthWrite]).toEqual([false, 1, true]);
  });

  it("is taken down whole", () => {
    const into = new THREE.Group();
    into.add(buildBarLayer(barLayer(answer(), true), flat));
    clearBarLayer(into);
    expect(into.children).toHaveLength(0);
  });

  it("has no colour of Compare's", () => {
    const theirs = [...Object.values(AGAINST_COLOURS), LEGEND_RAMP.from, LEGEND_RAMP.to, PART_COLOUR, PART_COLOUR_COMPARING];
    for (const stock of ["#dcbd8e", "#1450c0", "#c81414", "#e07a00", "#888888"]) theirs.push(...Object.values(againstColours(stock)), ...legendEntries(stock).map((e) => e.colour));
    for (const own of Object.values(CLEAR_COLOURS)) expect(theirs.map((c) => c.toLowerCase())).not.toContain(own);
  });

  it("follows the section of the bar as it lies", () => {
    const project = { ...newProject("Bar"), machine: DEFAULT_MACHINE, design: { ...emptyDesign(), width: 100, height: 40 } } as Project;
    const first = { depth: project.design!.height, thickness: 30 };
    expect(barSection(true, { y: 10, z: -10 }, "", first)).toEqual({ round: true, radius: 10 });
    expect(barSection(false, { y: 15, z: -20 }, lieKey(lieOfAngle(90)), first)).toEqual({ round: false, deep: 30, high: 40, tilt: 0 });
    const half = slantRotation(30).flat().join(",");
    const slant = barSection(false, { y: 30, z: -30 }, half, first) as Extract<Section, { round: false }>;
    expect([slant.deep, slant.high]).toEqual([40, 30]);
    expect(Math.abs(slant.tilt)).toBeCloseTo(Math.PI / 6, 4);
  });
});

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  it("draws the core's own answer for each far end", () => {
    const tool = { id: "t", name: "Six", kind: "flat_end", diameter: 6, shankDiameter: 6, flutes: 2, cutting: [] } as unknown as Tool;
    for (const far of ["chuck", "tailstock", "none"] as FarEnd[]) {
      const project = {
        ...newProject("Bar"),
        machine: { ...DEFAULT_MACHINE, axis: { farEnd: far } },
        tools: [tool],
        base: { thickness: 30, material: "hardwood", held: "axis", ...(far === "none" ? {} : { farEnd: far }) },
        design: { ...emptyDesign(), width: 150, height: 30 },
      } as unknown as Project;
      const said: BarClearances = JSON.parse(wasm.clearancesOnBar(JSON.stringify(project), JSON.stringify({ tool: "t" })));
      expect(said.refused, far).toBeNull();
      const scene = buildBarLayer(barLayer(said, true), { round: false, deep: 30, high: 30, tilt: 0 });
      expect(ringsAt(scene, "ring-fit"), far).toEqual(far === "none" ? [13.1] : [13.1, 136.9]);
      expect(spans(scene, "never"), far).toEqual(far === "none" ? [[0, 7]] : [[0, 7], [143, 150]]);
    }
  });
});
