// What "Show chucks" hides in the 3D views of a bar on the 4th axis, and what it leaves.

import * as THREE from "three";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { MaterialHeld } from "../core/types";
import { axisView, CHUCK_BODY, TAILSTOCK_BODY, type AxisView } from "../model/axisView";
import { createChucksView } from "../state/chucksView";
import { addAxisLabels } from "./axisLabels";
import { AXIS_METAL, HOLDING } from "./axisScene";
import { buildBarScene, followChucks } from "./barScene";

const held = (farEnd: "chuck" | "tailstock"): MaterialHeld => ({
  held: "axis",
  bar: "rectangular",
  length: 200,
  farEnd,
  jawsGrip: { chuck: 15, secondChuck: farEnd === "chuck" ? 15 : null },
  sweptDiameter: 72,
  noToolGoes: {
    chuck: { diameter: 50, reachesTo: 0 },
    tailstock: farEnd === "tailstock" ? { diameter: 70, beginsAt: 200 } : null,
    secondChuck: farEnd === "chuck" ? { diameter: 60, beginsAt: 200 } : null,
    clearance: 2,
  },
  module: { jawsFace: { value: 44, typed: false } } as MaterialHeld["module"],
});

const view = (farEnd: "chuck" | "tailstock"): AxisView => axisView(held(farEnd), { depth: 60, thickness: 40 }, 40, true)!;

/** The same with jaws: one block on each chuck, so four meshes a chuck. */
const jawed = (): AxisView => {
  const chuck = (face: number) => ({ face, blocks: [{ from: face - 5, to: face, inner: 20, outer: 25 }] });
  return { ...view("chuck"), jaws: { thick: 6, tilt: 0, first: chuck(0), second: chuck(200) } };
};

const meshes = (group: THREE.Object3D) => group.children.filter((o) => (o as THREE.Mesh).isMesh) as THREE.Mesh[];
const size = (mesh: THREE.Object3D) => new THREE.Box3().setFromObject(mesh);

describe("the holding's group", () => {
  it("has both chucks' bodies and jaws, and nothing else", () => {
    const { fixed, onStock, holding, layer } = buildBarScene(jawed(), AXIS_METAL);
    expect(holding.name).toBe(HOLDING);
    expect(holding.parent).toBe(fixed);
    // Two bodies and four jaws a chuck; the other children are the bodies' two rims each.
    expect(meshes(holding)).toHaveLength(2 + 8);
    expect(holding.children).toHaveLength(2 + 8 + 4);
    // The circle and the tool are beside it, the first top's mark and the two grey ends go with the stock.
    expect(fixed.children.filter((o) => o !== holding && o !== layer).map((o) => o.type)).toEqual(["Line", "Mesh"]);
    expect(onStock.children).toHaveLength(3);
  });

  it("has the chuck's body and the tailstock's", () => {
    const { fixed, holding, layer } = buildBarScene(view("tailstock"), AXIS_METAL);
    const spans = meshes(holding).map((m) => [Math.round(size(m).min.x), Math.round(size(m).max.x)]);
    expect(spans).toEqual([
      [-CHUCK_BODY, 0],
      [200, 200 + TAILSTOCK_BODY],
    ]);
    expect(holding.children).toHaveLength(2 + 4);
    expect(fixed.children.filter((o) => o !== holding && o !== layer)).toHaveLength(2);
  });
});

describe("Show chucks, as a view follows it", () => {
  const off = () => createChucksView(() => ({ getItem: () => null, setItem: () => undefined }));

  it("hides the holding alone, shows it again, and draws at each change", () => {
    const bar = buildBarScene(jawed(), AXIS_METAL);
    const chucks = off();
    const names: boolean[] = [];
    const draw = vi.fn();
    const stop = followChucks(bar.holding, { showHolding: (on) => names.push(on) }, draw, chucks);
    expect(bar.holding.visible).toBe(false);
    expect(draw).not.toHaveBeenCalled();
    for (const other of [bar.fixed, bar.onStock, bar.layer, ...bar.onStock.children, ...bar.fixed.children.filter((o) => o !== bar.holding)]) expect(other.visible).toBe(true);
    chucks.set(true);
    expect(bar.holding.visible).toBe(true);
    expect(draw).toHaveBeenCalledTimes(1);
    expect(names).toEqual([false, true]);
    stop();
    chucks.set(false);
    expect(bar.holding.visible).toBe(true);
    expect(draw).toHaveBeenCalledTimes(1);
  });
});

describe("the names over the bar", () => {
  afterEach(() => vi.unstubAllGlobals());

  /** The names' tags, with as much of a page as they need. */
  const tagged = (labels: AxisView["labels"]) => {
    const tags: { textContent: string; style: { display: string; transform: string } }[] = [];
    vi.stubGlobal("document", {
      createElement: (kind: string) => {
        const node = { className: "", textContent: "", style: { display: "", transform: "" }, appendChild: () => undefined, remove: () => undefined };
        if (kind === "span") tags.push(node);
        return node;
      },
    });
    const names = addAxisLabels({ clientWidth: 100, clientHeight: 100, appendChild: () => undefined } as unknown as HTMLElement, labels);
    const camera = new THREE.OrthographicCamera(-1000, 1000, 1000, -1000, -1000, 1000);
    camera.updateMatrixWorld();
    const shown = () => {
      names.place(camera);
      return tags.filter((tag) => tag.style.display === "").map((tag) => tag.textContent);
    };
    return { names, shown };
  };

  it.each([
    ["tailstock", ["chuck", "tailstock"]],
    ["chuck", ["chuck", "second chuck"]],
  ] as const)("takes the holding's names and leaves the tool's, with a %s at the far end", (farEnd, holding) => {
    const { names, shown } = tagged(view(farEnd).labels);
    const tool = "tool, above the circle swept";
    names.showHolding(false);
    expect(shown()).toEqual([tool]);
    // It holds through another draw.
    expect(shown()).toEqual([tool]);
    names.showHolding(true);
    expect(shown()).toEqual([...holding, tool]);
  });
});
