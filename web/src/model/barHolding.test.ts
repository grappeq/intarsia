// How a bar is held, as data: the same for the view of the stock step by step and for the drawing's 3D, and nothing on a board.

import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { AXIS_METAL, buildAxis } from "../components/axisScene";
import { barOutline } from "../components/barOutline";
import { BAR_LAYER, buildBarScene } from "../components/barScene";
import { buildRoundStock } from "../components/roundStock";
import type { MaterialHeld, Project } from "../core/types";
import { lieOfAngle } from "../state/axisTurn";
import { newProject } from "../state/model";
import { barHolding, plainRoundBar } from "./barHolding";
import { lieKey, sizeLying } from "./lie";

type FarEnd = "second chuck" | "tailstock" | "free";

/** A bar 150 long between the jaws' tips and what holds its far end, as `materialHeld` says it. */
function held(bar: "rectangular" | "round", far: FarEnd): MaterialHeld {
  return {
    held: "axis",
    bar,
    length: 150,
    jawsGrip: { chuck: 13.4, secondChuck: far === "second chuck" ? 13.4 : null },
    sweptDiameter: 56.6,
    noToolGoes: {
      chuck: { diameter: 50, reachesTo: 0 },
      tailstock: far === "tailstock" ? { diameter: 40, beginsAt: 150 } : null,
      secondChuck: far === "second chuck" ? { diameter: 60, beginsAt: 150 } : null,
      clearance: 2,
    },
    module: { jawsFace: { value: 44, typed: false }, jaws: { value: { thick: 8 } }, chuckDiameter: { value: 50 }, farChuckDiameter: { value: 60 } } as unknown as MaterialHeld["module"],
  };
}

/** A project on the axis, its bar 150 along, `depth` deep and `thickness` high as it first lay. */
function barProject(depth: number, thickness: number): Project {
  const made = newProject("bar");
  return { ...made, base: { ...made.base, held: "axis", thickness }, design: { sourceName: "", width: 150, height: depth, scale: 1, mirror: false, layers: [], regions: [] } };
}

const jaws = { chuck: [{ from: 0, to: 20 }], steps: [{ from: 0, to: 20, inner: 15, outer: 30 }] } as unknown as Parameters<typeof barHolding>[3];

describe("what is drawn of a bar's holding", () => {
  for (const [bar, depth, thickness] of [["rectangular", 60, 40], ["round", 40, 40]] as const) {
    for (const far of ["second chuck", "tailstock", "free"] as const) {
      it(`is the same in the view of the stock and in the drawing's: ${bar}, ${far}`, () => {
        const project = barProject(depth, thickness);
        for (const angle of [0, 90]) {
          const lay = lieOfAngle(angle);
          const lie = lieKey(lay);
          // The drawing's view takes the sizes from how the stock lies; the view of the stock from the simulated stock.
          const [, deep, high] = sizeLying(lay, [150, depth, thickness]);
          const drawing = barHolding(held(bar, far), project, { lie, depth: deep, thickness: high, turnOpen: false }, jaws)!;
          const stock = barHolding(held(bar, far), project, { lie, depth: angle === 90 ? thickness : depth, thickness: angle === 90 ? depth : thickness, turnOpen: false }, jaws)!;
          expect(drawing).toEqual(stock);
          expect(drawing.jaws?.first.blocks).toEqual([{ from: -20, to: 0, inner: 15, outer: 30 }]);
          expect(!!drawing.jaws?.second).toBe(far === "second chuck");
          expect(!!drawing.secondChuck).toBe(far === "second chuck");
          expect(!!drawing.tailstock).toBe(far === "tailstock");
          expect(drawing.ends.map((end) => [end.from, end.to])).toEqual(far === "second chuck" ? [[-13.4, 0], [150, 163.4]] : [[-13.4, 0]]);
          expect([drawing.y, drawing.z]).toEqual([deep / 2, -high / 2]);
        }
      });
    }
  }

  it("is nothing on a board, whatever the core last answered", () => {
    const board = { ...barProject(60, 40), base: newProject("board").base };
    expect(barHolding(held("rectangular", "tailstock"), board, { lie: "", depth: 60, thickness: 40, turnOpen: false })).toBeNull();
  });

  it("is drawn whole, with no X0, for a bar whose length nobody has said: the far end at the page's end, as the side picture has it", () => {
    const project = barProject(60, 40);
    const unsaid = { ...project, base: { ...project.base, lengthNotSaid: true as const } };
    for (const far of ["tailstock", "second chuck"] as const) {
      const said = held("rectangular", far);
      const placeless = <T,>(one: T | null | undefined) => (one ? { ...one, beginsAt: null } : null);
      const asked: MaterialHeld = { ...said, lengthNotSaid: true, noToolGoes: { ...said.noToolGoes!, tailstock: placeless(said.noToolGoes!.tailstock), secondChuck: placeless(said.noToolGoes!.secondChuck) } };
      const view = barHolding(asked, unsaid, { lie: "", depth: 60, thickness: 40, turnOpen: false }, jaws)!;
      expect(far === "tailstock" ? view.tailstock?.from : view.secondChuck?.body.from).toBeGreaterThanOrEqual(150);
      expect(!!view.jaws?.second).toBe(far === "second chuck");
      expect(view.x0).toBeNull();
    }
  });
});

describe("the meshes of the holding", () => {
  const view = barHolding(held("rectangular", "second chuck"), barProject(60, 40), { lie: "", depth: 60, thickness: 40, turnOpen: false }, jaws)!;

  it("are those of the axis scene, and an empty group on the axis for a layer over the bar", () => {
    const made = buildBarScene(view, AXIS_METAL);
    const own = buildAxis(view, AXIS_METAL);
    expect(made.fixed.children).toHaveLength(own.fixed.children.length + 1);
    expect(made.onStock.children).toHaveLength(own.onStock.children.length);
    expect(made.fixed.getObjectByName(BAR_LAYER)).toBe(made.layer);
    expect(made.layer.children).toHaveLength(0);
    expect(made.fixed.position.toArray()).toEqual([0, 30, -20]);
  });

  it("draw an uncut round bar from the jaws' tips to its length, at its diameter", () => {
    const group = buildRoundStock(plainRoundBar(150, 40), { y: 20, z: -20, length: 150 }, "", "#aa8855", null);
    const box = new THREE.Box3().setFromObject(group);
    expect([box.min.x, box.max.x]).toEqual([0, 150]);
    for (const [low, high] of [[box.min.y, box.max.y], [box.min.z, box.max.z]]) expect(high - low).toBeCloseTo(40, 3);
  });

  it("outline a bar dashed where its length is not said, a round one by its circles", () => {
    const block = new THREE.BoxGeometry(150, 40, 40);
    block.translate(75, 20, 20);
    expect(barOutline(block, null, "#000", false).material).toBeInstanceOf(THREE.LineBasicMaterial);
    const lines = barOutline(block, { length: 150, diameter: 40 }, "#000", true);
    expect(lines.material).toBeInstanceOf(THREE.LineDashedMaterial);
    lines.geometry.computeBoundingBox();
    const { min, max } = lines.geometry.boundingBox!;
    expect([min.x, max.x, min.y, max.y, min.z, max.z].map((v) => Math.round(v))).toEqual([0, 150, 0, 40, 0, 40]);
  });
});
