import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { AXIS_METAL, buildAxis } from "../components/axisScene";
import type { MaterialHeld } from "../core/types";
import { lieOfAngle } from "../state/axisTurn";
import { lieKey } from "./lie";
import { axisCaption, axisView, CHUCK_BODY, sectionLying, TAILSTOCK_BODY } from "./axisView";

/** A bar 200 long, 15 in the jaws, on the tailstock, as `materialHeld` says it. */
function held(over: Partial<MaterialHeld> = {}): MaterialHeld {
  return {
    held: "axis",
    bar: "rectangular",
    length: 200,
    inChuck: 15,
    sweptDiameter: 72.111,
    noToolGoes: { chuck: { diameter: 50, reachesTo: 15 }, tailstock: { diameter: 70, beginsAt: 200 }, secondChuck: null, clearance: 2 },
    module: { jawsFace: { value: 44, typed: false } } as MaterialHeld["module"],
    ...over,
  };
}

const first = { depth: 60, thickness: 40 };

describe("the bar on the axis in the 3D view", () => {
  it("draws nothing on the bed, or before the core has answered", () => {
    expect(axisView(undefined, first, 40, false)).toBeNull();
    expect(axisView(held({ held: "bed", noToolGoes: undefined }), first, 40, false)).toBeNull();
    expect(axisView(held({ length: null }), first, 40, false)).toBeNull();
  });

  it("draws the chuck and the tailstock as large as the core says no tool goes", () => {
    const view = axisView(held(), first, 40, false)!;
    expect(view.chuck.body).toEqual({ from: -CHUCK_BODY, to: 0, radius: 25 });
    expect(view.chuck.over).toEqual({ from: 0, to: 15, radius: 25 });
    expect(view.tailstock).toEqual({ from: 200, to: 200 + TAILSTOCK_BODY, radius: 35 });
    expect(view.circle).toBeNull();
    expect(view.x0).toBe(15 - 44);
  });

  it("keeps the axis through the middle of the bar at every quarter angle", () => {
    for (const thickness of [40, 60]) {
      const view = axisView(held(), first, thickness, false)!;
      const { deep, high } = sectionLying(thickness, first);
      expect(high).toBe(thickness);
      expect([view.y, view.z]).toEqual([deep / 2, -thickness / 2]);
      expect(view.band).toEqual({ to: 15, round: false, deep: deep + 0.2, high: high + 0.2 });
    }
  });

  it("keeps a square bar's section", () => {
    expect(sectionLying(50, { depth: 50, thickness: 50 })).toEqual({ deep: 50, high: 50 });
  });

  it("marks a round bar's stretch round", () => {
    const view = axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false)!;
    expect(view.band).toEqual({ to: 15, round: true, radius: 25.1 });
  });

  it("has no tailstock for a free end", () => {
    const h = held();
    const view = axisView({ ...h, noToolGoes: { ...h.noToolGoes!, tailstock: null } }, first, 40, false)!;
    expect(view.tailstock).toBeNull();
    expect(view.box.size[0]).toBe(200 + CHUCK_BODY);
  });

  it("draws the chuck to the bar's end and no stretch where the stretch in the jaws is not said", () => {
    const h = held({ inChuck: null });
    const view = axisView({ ...h, noToolGoes: { ...h.noToolGoes!, chuck: { diameter: 50, reachesTo: null } } }, first, 40, false)!;
    expect(view.chuck.body.to).toBe(0);
    expect(view.chuck.over).toBeNull();
    expect(view.band).toBeNull();
    expect(view.x0).toBeNull();
  });

  it("draws the circle the bar sweeps only while a turn is open", () => {
    expect(axisView(held(), first, 40, true)!.circle).toEqual({ x: 200.5, radius: 72.111 / 2 });
    expect(axisView(held(), first, 40, false)!.circle).toBeNull();
  });

  it("has the chuck, the bar, the tailstock and the circle all in view", () => {
    const { box } = axisView(held(), first, 40, true)!;
    expect(box.size[0]).toBe(CHUCK_BODY + 200 + TAILSTOCK_BODY);
    expect(box.size[1]).toBeCloseTo(72.111);
    // Upwards it reaches the tool's name: 72.111 / 2 + 8 + 26 + 12 above the axis, and as far below as the circle.
    expect(box.size[2]).toBeCloseTo(72.111 / 2 + 46 + 72.111 / 2);
    expect(box.centre.slice(0, 2)).toEqual([(-CHUCK_BODY + 200 + TAILSTOCK_BODY) / 2, 30]);
    expect(box.centre[2]).toBeCloseTo(3);
  });

  it("makes meshes about the axis, the mark going with the stock", () => {
    const { fixed, onStock } = buildAxis(axisView(held(), first, 40, true)!, AXIS_METAL);
    // The tool stands over the circle, so the chuck and the tailstock are measured with no turn open.
    const size = new THREE.Box3().setFromObject(buildAxis(axisView(held(), first, 40, false)!, AXIS_METAL).fixed);
    expect([size.min.x, size.max.x]).toEqual([-CHUCK_BODY, 200 + TAILSTOCK_BODY]);
    expect((size.min.y + size.max.y) / 2).toBeCloseTo(30);
    expect((size.min.z + size.max.z) / 2).toBeCloseTo(-20);
    expect(fixed.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(4);
    expect(fixed.children.filter((o) => o.type === "Line")).toHaveLength(1);
    const mark = new THREE.Box3().setFromObject(onStock);
    // The band from the jaws' end, and the blue mark on from it to the free end.
    expect([mark.min.x, mark.max.x].map(Math.round)).toEqual([0, 200]);
  });
});

describe("the names, the mark and the tool", () => {
  const texts = (view: ReturnType<typeof axisView>) => view!.labels.map((label) => label.text);
  const x = (lie: string) => axisView(held(), first, 40, false, lie)!.mark;
  const lie = (angle: 0 | 90 | 180 | 270) => lieKey(lieOfAngle(angle));

  it("names the chuck and the tailstock over each, and no tailstock where there is none", () => {
    const view = axisView(held(), first, 40, false)!;
    expect(view.labels).toEqual([
      { at: [-CHUCK_BODY / 2, 30, -20 + 25 + 6], text: "chuck" },
      { at: [200 + TAILSTOCK_BODY / 2, 30, -20 + 35 + 6], text: "tailstock" },
    ]);
    const h = held();
    expect(texts(axisView({ ...h, noToolGoes: { ...h.noToolGoes!, tailstock: null } }, first, 40, false))).toEqual(["chuck"]);
  });

  it("draws a tool above the circle swept only while a turn is open", () => {
    expect(axisView(held(), first, 40, false)!.tool).toBeNull();
    const view = axisView(held(), first, 40, true)!;
    expect(view.tool!.from[2]).toBeGreaterThan(view.z + view.circle!.radius);
    expect(texts(view)).toContain("tool, above the circle swept");
  });

  it("marks the front edge of the face first up, from the jaws to the free end", () => {
    expect(x("")).toEqual({ from: [15, 30 - 30.1, -20 + 20.1], to: [200, 30 - 30.1, -20 + 20.1], round: false });
  });

  // The section about the axis as it first lay is 60 deep and 40 high; a quarter turn swaps the two, and the mark goes with the bar.
  it.each([
    [90, 60],
    [180, 40],
  ] as const)("turns the mark with the bar, at %s degrees", (angle, thickness) => {
    const view = axisView(held(), first, thickness, false, lie(angle))!;
    const { from, to } = view.mark;
    const [dy, dz] = [from[1] - view.y, from[2] - view.z];
    // Turned about X from [-30.1, 20.1] as it first lay: the back comes up at 90.
    expect([dy, dz].map((n) => Math.round(n * 10) / 10)).toEqual(angle === 90 ? [-20.1, -30.1] : [30.1, -20.1]);
    expect(to[0]).toBe(200);
  });

  it("marks where a round bar's top was", () => {
    const round = axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false, lie(90))!;
    expect(round.mark.round).toBe(true);
    expect([round.mark.from[1] - round.y, round.mark.from[2] - round.z]).toEqual([-25.1, 0]);
  });

  it("says in the caption what is drawn, and no more", () => {
    const rect = "Blue edge: the face first up.";
    const band = "Dark band: the stretch in the chuck.";
    const circle = "Dotted: the circle the bar sweeps.";
    expect(axisCaption(axisView(held(), first, 40, true)!)).toBe(`${rect} ${band} ${circle}`);
    expect(axisCaption(axisView(held(), first, 40, false)!)).toBe(`${rect} ${band}`);
    expect(axisCaption(axisView(held({ inChuck: null }), first, 40, false)!)).toBe(rect);
    expect(axisCaption(axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false)!)).toBe(`Blue line: where the top was as the bar first lay. ${band}`);
    expect(axisCaption(axisView(held(), first, 40, true)!, false)).toBe(circle);
  });
});

describe("a second chuck at the bar's far end, in the 3D view", () => {
  const far = (beginsAt: number | null, holds: number | null, bar: "rectangular" | "round" = "rectangular") =>
    held({ bar, noToolGoes: { chuck: { diameter: 50, reachesTo: 15 }, tailstock: null, secondChuck: { diameter: 60, beginsAt, holds }, clearance: 2 } });

  it("is the first mirrored: its body outward from the far end, and over the bar from its jaws' tips", () => {
    const view = axisView(far(180, 20), first, 40, false)!;
    expect(view.tailstock).toBeNull();
    expect(view.secondChuck).toEqual({ body: { from: 200, to: 200 + CHUCK_BODY, radius: 30 }, over: { from: 180, to: 200, radius: 30 } });
    expect(view.farBand).toEqual({ from: 180, to: 200, round: false, deep: 60.2, high: 40.2 });
    expect(view.band).toEqual({ to: 15, round: false, deep: 60.2, high: 40.2 });
    expect(view.mark.from[0]).toBe(15);
    expect(view.mark.to[0]).toBe(180);
    expect(view.labels.map((l) => l.text)).toEqual(["chuck", "second chuck"]);
    expect(view.box.size[0]).toBe(CHUCK_BODY + 200 + CHUCK_BODY);
    expect(axisCaption(view)).toBe("Blue edge: the face first up. Dark bands: the stretches in the two chucks.");
  });

  it("marks a round bar's stretch round", () => {
    expect(axisView(far(180, 20, "round"), { depth: 50, thickness: 50 }, 50, false)!.farBand).toEqual({ from: 180, to: 200, round: true, radius: 25.1 });
  });

  it("has no stretch where how much it holds is not said, or nothing of the bar", () => {
    for (const [beginsAt, holds] of [[null, null], [200, 0]] as const) {
      const view = axisView(far(beginsAt, holds), first, 40, false)!;
      expect(view.secondChuck!.body.from).toBe(200);
      expect(view.secondChuck!.over).toBeNull();
      expect(view.farBand).toBeNull();
      expect(view.mark.to[0]).toBe(200);
    }
  });

  it("draws the circle on the bar, off the jaws' tips", () => {
    expect(axisView(far(180, 20), first, 40, true)!.circle!.x).toBe(179.5);
  });

  it("draws nothing at the far end where the machine has nothing there", () => {
    const view = axisView(held({ noToolGoes: { chuck: { diameter: 50, reachesTo: 15 }, tailstock: null, secondChuck: null, clearance: 2 } }), first, 40, false)!;
    expect([view.tailstock, view.secondChuck, view.farBand]).toEqual([null, null, null]);
  });

  it("is made of the meshes of two chucks and two marks", () => {
    const { fixed, onStock } = buildAxis(axisView(far(180, 20), first, 40, false)!, AXIS_METAL);
    expect(fixed.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(4);
    const size = new THREE.Box3().setFromObject(fixed);
    expect([size.min.x, size.max.x]).toEqual([-CHUCK_BODY, 200 + CHUCK_BODY]);
    expect(onStock.children).toHaveLength(3);
    const marks = new THREE.Box3().setFromObject(onStock.children[2]);
    expect(marks.min.x).toBeCloseTo(180);
    expect(marks.max.x).toBeCloseTo(200);
  });
});
