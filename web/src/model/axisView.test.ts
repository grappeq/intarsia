import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { AXIS_METAL, buildAxis, HOLDING } from "../components/axisScene";
import type { MaterialHeld } from "../core/types";
import { lieOfAngle } from "../state/axisTurn";
import { lieKey } from "./lie";
import { axisCaption, axisView, CHUCK_BODY, sectionLying, TAILSTOCK_BODY } from "./axisView";

/** A bar 200 long from the jaws' tips, which take it 15 in, to the tailstock, as `materialHeld` says it. */
function held(over: Partial<MaterialHeld> = {}): MaterialHeld {
  return {
    held: "axis",
    bar: "rectangular",
    length: 200,
    farEnd: "tailstock",
    jawsGrip: { chuck: 15, secondChuck: null },
    sweptDiameter: 72.111,
    noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock: { diameter: 70, beginsAt: 200 }, secondChuck: null, clearance: 2 },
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
    expect(view.tailstock).toEqual({ from: 200, to: 200 + TAILSTOCK_BODY, radius: 35 });
    expect(view.circle).toBeNull();
    expect(view.x0).toBe(-44);
  });

  it("keeps the axis through the middle of the bar at every quarter angle", () => {
    for (const thickness of [40, 60]) {
      const view = axisView(held(), first, thickness, false)!;
      const { deep, high } = sectionLying(thickness, first);
      expect(high).toBe(thickness);
      expect([view.y, view.z]).toEqual([deep / 2, -thickness / 2]);
      expect(view.ends).toEqual([{ from: -15, to: 0, round: false, deep, high }]);
    }
  });

  it("keeps a square bar's section", () => {
    expect(sectionLying(50, { depth: 50, thickness: 50 })).toEqual({ deep: 50, high: 50 });
  });

  it("marks a round bar's stretch round", () => {
    const view = axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false)!;
    expect(view.ends).toEqual([{ from: -15, to: 0, round: true, radius: 25 }]);
  });

  it("has no tailstock for a free end", () => {
    const h = held();
    const view = axisView({ ...h, noToolGoes: { ...h.noToolGoes!, tailstock: null } }, first, 40, false)!;
    expect(view.tailstock).toBeNull();
    expect(view.box.size[0]).toBe(200 + CHUCK_BODY);
  });

  it("has X 0 at the jaws' tips for each far end: the bar from x 0 to its length, the zero `jawsFace` before it", () => {
    for (const [farEnd, tailstock, secondChuck] of [
      ["tailstock", { diameter: 70, beginsAt: 200 }, null],
      [undefined, null, null],
      ["chuck", null, { diameter: 60, beginsAt: 200 }],
    ] as const) {
      const view = axisView(held({ farEnd, jawsGrip: { chuck: 15, secondChuck: secondChuck ? 15 : null }, noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock, secondChuck, clearance: 2 } }), first, 40, false)!;
      expect([view.chuck.body.to, view.length, view.x0]).toEqual([0, 200, -44]);
      expect(view.mark.from[0]).toBe(0);
      expect(view.mark.to[0]).toBe(200);
      expect(view.ends[0]).toMatchObject({ from: -15, to: 0 });
    }
  });

  it("gives no zero along the bar while its length is not said, and no grey end where the jaws' are not known", () => {
    const view = axisView(held({ lengthNotSaid: true, jawsGrip: null }), first, 40, false)!;
    expect(view.chuck.body.to).toBe(0);
    expect(view.ends).toEqual([]);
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
    // The tool, beside the holding's group, which has the chuck's body and the tailstock's.
    expect(fixed.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(1);
    expect(fixed.getObjectByName(HOLDING)!.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(2);
    expect(fixed.children.filter((o) => o.type === "Line")).toHaveLength(1);
    const mark = new THREE.Box3().setFromObject(onStock);
    // The grey end in the jaws, and the blue mark from the tips to the tailstock.
    expect([mark.min.x, mark.max.x].map(Math.round)).toEqual([-15, 200]);
  });
});

describe("the names, the mark and the tool", () => {
  const texts = (view: ReturnType<typeof axisView>) => view!.labels.map((label) => label.text);
  const x = (lie: string) => axisView(held(), first, 40, false, lie)!.mark;
  const lie = (angle: 0 | 90 | 180 | 270) => lieKey(lieOfAngle(angle));

  it("names the chuck and the tailstock over each, and no tailstock where there is none", () => {
    const view = axisView(held(), first, 40, false)!;
    expect(view.labels).toEqual([
      { at: [-CHUCK_BODY / 2, 30, -20 + 25 + 6], text: "chuck", holding: true },
      { at: [200 + TAILSTOCK_BODY / 2, 30, -20 + 35 + 6], text: "tailstock", holding: true },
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
    expect(x("")).toEqual({ from: [0, 30 - 30.1, -20 + 20.1], to: [200, 30 - 30.1, -20 + 20.1], round: false });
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
    const grey = "Grey ends: in the jaws, not stock.";
    const circle = "Dotted: the circle the bar sweeps.";
    expect(axisCaption(axisView(held(), first, 40, true)!)).toBe(`${rect} ${grey} ${circle}`);
    expect(axisCaption(axisView(held(), first, 40, false)!)).toBe(`${rect} ${grey}`);
    expect(axisCaption(axisView(held({ jawsGrip: null }), first, 40, false)!)).toBe(rect);
    expect(axisCaption(axisView(held({ bar: "round" }), { depth: 50, thickness: 50 }, 50, false)!)).toBe(`Blue line: where the top was as the bar first lay. ${grey}`);
    expect(axisCaption(axisView(held(), first, 40, true)!, false)).toBe(circle);
  });
});

describe("a second chuck at the bar's far end, in the 3D view", () => {
  const far = (beginsAt: number | null, grip: number | null, bar: "rectangular" | "round" = "rectangular") =>
    held({ bar, length: 180, farEnd: "chuck", jawsGrip: { chuck: 15, secondChuck: grip }, noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock: null, secondChuck: { diameter: 60, beginsAt }, clearance: 2 } });

  it("is the first mirrored: its body outward from its jaws' tips, the grey end beyond the bar", () => {
    const view = axisView(far(180, 20), first, 40, false)!;
    expect(view.tailstock).toBeNull();
    expect(view.secondChuck).toEqual({ body: { from: 180, to: 180 + CHUCK_BODY, radius: 30 } });
    expect(view.ends).toEqual([
      { from: -15, to: 0, round: false, deep: 60, high: 40 },
      { from: 180, to: 200, round: false, deep: 60, high: 40 },
    ]);
    expect(view.mark.from[0]).toBe(0);
    expect(view.mark.to[0]).toBe(180);
    expect(view.labels.map((l) => l.text)).toEqual(["chuck", "second chuck"]);
    expect(view.box.size[0]).toBe(CHUCK_BODY + 180 + CHUCK_BODY);
    expect(axisCaption(view)).toBe("Blue edge: the face first up. Grey ends: in the jaws, not stock.");
  });

  it("marks a round bar's far grey end round", () => {
    expect(axisView(far(180, 20, "round"), { depth: 50, thickness: 50 }, 50, false)!.ends[1]).toEqual({ from: 180, to: 200, round: true, radius: 25 });
  });

  it("has no far grey end where where it stands, or how far it takes the bar in, is not known", () => {
    for (const [beginsAt, grip] of [[null, 20], [180, null]] as const) {
      const view = axisView(far(beginsAt, grip), first, 40, false)!;
      expect(view.secondChuck!.body.from).toBe(180);
      expect(view.ends).toHaveLength(1);
      expect(view.mark.to[0]).toBe(180);
    }
  });

  it("draws the circle on the bar, off the jaws' tips", () => {
    expect(axisView(far(180, 20), first, 40, true)!.circle!.x).toBe(179.5);
  });

  it("draws nothing at the far end where the machine has nothing there", () => {
    const view = axisView(held({ noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock: null, secondChuck: null, clearance: 2 } }), first, 40, false)!;
    expect([view.tailstock, view.secondChuck, view.ends.length]).toEqual([null, null, 1]);
  });

  it("is made of the meshes of two chucks and two marks", () => {
    const { fixed, onStock } = buildAxis(axisView(far(180, 20), first, 40, false)!, AXIS_METAL);
    expect(fixed.getObjectByName(HOLDING)!.children.filter((o) => (o as THREE.Mesh).isMesh)).toHaveLength(2);
    const size = new THREE.Box3().setFromObject(fixed);
    expect([size.min.x, size.max.x]).toEqual([-CHUCK_BODY, 180 + CHUCK_BODY]);
    expect(onStock.children).toHaveLength(3);
    const marks = new THREE.Box3().setFromObject(onStock.children[2]);
    expect(marks.min.x).toBeCloseTo(180);
    expect(marks.max.x).toBeCloseTo(200);
  });
});
