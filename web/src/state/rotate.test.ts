// The Rotate mode's sums, its store and how its turns are made, with the core and the frames given by the test.

import { beforeEach, describe, expect, it } from "vitest";
import type { Design, DesignRegion, PlacedModel } from "../core/types";
import { about, faceNormal, freshPivot, hullOf, kindOf, shadowPath, sitAngles, stampOf, stampOfPart, turnAboutPivot, turnAt, turnBetween, xyOff, SEVERAL_Z_ONLY, SHAPES_Z_ONLY, fieldAngles, seenNormal } from "../model/rotateSums";
import { axisTurn, ringFrame, turnOfAngles, type Angles } from "../model/turnAngles";
import { rotated, type V3 } from "../model/turnRings";
import { dragHeld, dragKey, modeForProject as rotateForProject, takeClick, tookClick } from "./editMode";
import { countZ, endPreview, forgetPivot, forgetZ, keepPivot, pivotNow, resetSlid, rotateState, setRotating, setSitting, shownAngles, slide, zCount } from "./rotateMode";
import { noteSelected, turnedNow, type Target } from "./rotateTurned";
import { dragRing, resetTurns, sitOn, stillHeld, turning, typeAngle, type Turned, type TurnHost } from "./rotateTurns";
import { newProject } from "./model";

const near = (a: readonly number[], b: readonly number[], by = 1e-6) => a.every((v, i) => Math.abs(v - b[i]) < by);
const FP = "a".repeat(64);
const bracket: PlacedModel = { id: 1, fingerprint: FP, name: "bracket.step", up: "+z", at: [20, 30], size: [40, 20, 6] };
const square = (id: number, x: number, y: number): DesignRegion => ({ id, outer: [[x, y], [x + 10, y], [x + 10, y + 10], [x, y + 10]], holes: [] });
const design = (more: Partial<Design> = {}): Design => ({ sourceName: "t", width: 200, height: 100, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [square(4, 100, 20), square(5, 130, 20)], models: [bracket], ...more });
const corner = (d: Design, id: number): [number, number] => d.regions.find((r) => r.id === id)!.outer[0] as [number, number];

beforeEach(() => {
  setRotating(false);
  resetTurns();
  forgetPivot();
  forgetZ();
  endPreview("kept");
  resetSlid();
  setRotating(true);
});

describe("what can be turned", () => {
  it("is all three axes for one part alone, Z for anything else", () => {
    expect([kindOf(0, 1), kindOf(1, 0), kindOf(1, 1), kindOf(0, 2), kindOf(0, 0)]).toEqual(["part", "several", "several", "several", "none"]);
    expect(xyOff("part", 1)).toBeNull();
    expect(xyOff("several", 0)).toBe(SHAPES_Z_ONLY);
    expect(xyOff("several", 2)).toBe(SEVERAL_Z_ONLY);
    expect(xyOff("none", 0)).not.toBeNull();
  });
});

describe("the point turned about", () => {
  it("is the reference point of the part's box, at the point of its height", () => {
    const d = design();
    expect(freshPivot(d, [], [1], [0, 0], "bottom", 18)).toEqual([20, 30, 0]);
    expect(freshPivot(d, [], [1], [1, 1], "top", 18)).toEqual([60, 50, 6]);
    // Drawn shapes alone lie on the stock's top.
    expect(freshPivot(d, [4, 5], [], [0.5, 0.5], "bottom", 18)).toEqual([120, 25, 18]);
    expect(freshPivot(d, [], [], [0, 0], "top", 18)).toBeNull();
  });

  it("is kept between turns, and taken anew once the thing or the point has changed", () => {
    keepPivot("a", "after", [1, 2, 3]);
    expect(pivotNow("a", "after", [9, 9, 9])).toEqual([1, 2, 3]);
    expect(pivotNow("a", "undone", [9, 9, 9])).toEqual([9, 9, 9]);
    // Redone, it holds again; another selection or reference point drops it for good.
    expect(pivotNow("a", "after", [9, 9, 9])).toEqual([1, 2, 3]);
    expect(pivotNow("b", "after", [9, 9, 9])).toEqual([9, 9, 9]);
    expect(pivotNow("a", "after", [9, 9, 9])).toEqual([9, 9, 9]);
  });

  it("stays put when a selection is turned about Z, whatever it holds, and turns back where it began", () => {
    const pivot: V3 = [100, 20, 18];
    for (const [shapes, parts] of [[[4, 5], []], [[4], [1]], [[], [1]]] as const) {
      const d = design();
      const turned = turnAboutPivot(d, shapes, parts, 30, pivot);
      expect(turned).not.toBe(d);
      const back = turnAboutPivot(turned, shapes, parts, -30, pivot);
      for (const id of shapes) expect(near(corner(back, id), corner(d, id), 1e-4), `${id}`).toBe(true);
      for (const id of parts) expect(near(back.models!.find((m) => m.id === id)!.at, bracket.at, 1e-4)).toBe(true);
    }
    // The corner of shape 4 that lies on the point stays on it; the others go round it.
    const turned = turnAboutPivot(design(), [4], [], 90, pivot);
    expect(turned.regions[0].outer.some((p) => near(p, [100, 20], 1e-4))).toBe(true);
    expect(Math.min(...turned.regions[0].outer.map((p) => p[0]))).toBeCloseTo(90, 4);
  });

  it("is told apart by what it turns", () => {
    const d = design();
    expect(stampOf(d, [], [1])).toBe(stampOfPart(bracket));
    expect(stampOf(turnAboutPivot(d, [4], [], 45, [0, 0, 0]), [4], [])).not.toBe(stampOf(d, [4], []));
  });
});

describe("a selection's Z", () => {
  it("counts from 0, goes back with an undo and starts again for another selection", () => {
    expect(zCount("s", "one")).toBe(0);
    countZ("one", "two", 30);
    expect(zCount("s", "two")).toBe(30);
    expect(zCount("s", "nudged")).toBe(30);
    expect(zCount("s", "one")).toBe(0);
    expect(zCount("s", "two")).toBe(30);
    expect(zCount("t", "two")).toBe(0);
  });
});

describe("what a preview shows", () => {
  it("is the turn between two sets of angles, and part of it on the way", () => {
    const from: Angles = [10, 20, 30];
    const to: Angles = [-40, 5, 100];
    const q = turnBetween(from, to);
    const v: V3 = [1, 2, 3];
    expect(near(rotated(q, rotated(turnOfAngles(from), v)), rotated(turnOfAngles(to), v), 1e-9)).toBe(true);
    expect(turnAt(q, 0)).toEqual([0, 0, 0, 1].map((n) => expect.closeTo(n, 9)));
    expect(near(rotated(turnAt(q, 1), v), rotated(q, v), 1e-9)).toBe(true);
    expect(near(rotated(turnAt(axisTurn("z", 90), 0.5), [1, 0, 0]), rotated(axisTurn("z", 45), [1, 0, 0]), 1e-9)).toBe(true);
    expect(near(about(axisTurn("z", 90), [10, 10, 0], [11, 10, 0]), [10, 11, 0], 1e-9)).toBe(true);
  });

  it("is a part's shadow as triangles all wound one way, or the hull of a large one", () => {
    const two = [0, 0, 0, 10, 0, 0, 0, 10, 0, 0, 0, 5, 0, 10, 5, 10, 0, 5];
    const d = shadowPath(two, [0, 0, 0], [0, 0, 0, 1], [0, 0, 0], 100);
    expect(d.match(/M/g)).toHaveLength(2);
    expect(hullOf([[0, 0], [2, 0], [1, 1], [2, 2], [0, 2], [1, 0]])).toHaveLength(4);
  });

  it("is the face's own exact normal, turned as the part is, to the side it was seen from", () => {
    const placed = { up: "+z" as const, turn: 90 };
    expect(near(faceNormal(placed, [1, 0, 0], [0, 1, 0]), [0, 1, 0], 1e-12)).toBe(true);
    expect(near(faceNormal(placed, [1, 0, 0], [0, -1, 0]), [0, -1, 0], 1e-12)).toBe(true);
    // Sitting on it: that face goes down.
    const n: V3 = [Math.sin(0.5), 0, Math.cos(0.5)];
    const to = sitAngles([0, 0, 0], n);
    expect(near(rotated(turnOfAngles(to), n), [0, 0, -1], 1e-9)).toBe(true);
  });
});

describe("the mode", () => {
  it("is off at first, ends with another project, and a face is picked only while it is on", () => {
    setRotating(false);
    expect(rotateState().on).toBe(false);
    setSitting(true);
    expect(rotateState().sitting).toBe(false);
    rotateForProject("p1");
    setRotating(true);
    setSitting(true);
    expect(rotateState()).toMatchObject({ on: true, sitting: true });
    rotateForProject("p1");
    expect(rotateState().on).toBe(true);
    rotateForProject("p2");
    expect(rotateState()).toMatchObject({ on: false, sitting: false });
  });

  it("keeps each handle where it was let go until the view is looked at anew", () => {
    slide("x", 30);
    slide("x", 390);
    expect(rotateState().slid.x).toBe(30);
    resetSlid();
    expect(rotateState().slid.x).toBe(0);
  });
});

/** A host that records what it is asked, with a core that answers as `answer` says. */
function host(d: Design = design(), answer: (part: number) => ReturnType<TurnHost["turnPart"]> = () => Promise.resolve({ how: "dropped" })) {
  const asked: { part: number; angles: Angles; about: V3; down: boolean }[] = [];
  const said: string[] = [];
  let now = d;
  const target: Target = { project: "p", shapes: [], parts: [1], anchor: 6, zRef: "top" };
  const world = { turned: (of: Target): Turned | null => partTurned({ target: of }) };
  const h: TurnHost = {
    design: () => now,
    turned: (of) => world.turned(of),
    turnPart: (part, angles, about, down) => (asked.push({ part, angles, about, down }), answer(part)),
    edit: (update) => void (now = update(now)),
    say: (notice) => void said.push(notice.text),
    used: () => [],
    still: () => true,
    frame: () => undefined,
    now: () => 0,
  };
  /** What the host answers of a target from here on. */
  const has = (make: (of: Target) => Turned | null) => void (world.turned = make);
  return { h, asked, said, has, target, design: () => now };
}

const partTurned = (more: Partial<Turned> = {}): Turned => ({ target: { project: "p", shapes: [], parts: [1], anchor: 6, zRef: "top" }, part: bracket, parts: [1], shapes: [], pivot: [20, 30, 0], key: "k", stamp: "s", exact: [0, 0, 0], angles: [0, 0, 0], ...more });
const settled = () => new Promise((done) => setTimeout(done, 0));

describe("a typed angle", () => {
  it("turns a part alone to the angle, about the point, with the others exact, and remembers where it now is", async () => {
    const written = { ...bracket, turn: 30 };
    const { h, asked, has } = host(design(), () => Promise.resolve({ how: "written", model: written, shapes: 0, lost: [], about: [21, 31, 0] }));
    has(() => partTurned({ exact: [0.001, 0, 0] }));
    typeAngle(h, partTurned({ exact: [0.001, 0, 0], angles: [0, 0, 0] }), "z", 390);
    await settled();
    expect(asked).toEqual([{ part: 1, angles: [0.001, 0, 30], about: [20, 30, 0], down: false }]);
    expect(rotateState().preview).toBeNull();
    expect(rotateState().ended).toBe("kept");
    expect(pivotNow("k", stampOfPart(written), [0, 0, 0])).toEqual([21, 31, 0]);
    expect(shownAngles(1)).toEqual([0.001, 0, 30]);
  });

  it("that the field shows already turns nothing", () => {
    const { h, asked, has } = host();
    has(() => partTurned({ angles: [0, 0, 90], exact: [0, 0, 90] }));
    typeAngle(h, partTurned({ angles: [0, 0, 90], exact: [0, 0, 90] }), "z", 90);
    typeAngle(h, partTurned(), "x", Number.NaN);
    expect(asked).toEqual([]);
  });

  it("puts the part back, and says why, where the core cannot turn it", async () => {
    const { h, said } = host(design(), () => Promise.resolve({ how: "failed", why: "No." }));
    typeAngle(h, partTurned(), "x", 45);
    await settled();
    expect(rotateState()).toMatchObject({ preview: null, ended: "back" });
    expect(said[0]).toContain("No.");
  });

  it("turns drawn shapes about Z alone, about the point, and counts it", () => {
    const { h, design: after, has } = host();
    const turned = partTurned({ part: null, parts: [], shapes: [4], pivot: [100, 20, 18] });
    has(() => turned);
    expect(zCount("4|", stampOf(design(), [4], []))).toBe(0);
    typeAngle(h, turned, "x", 45);
    expect(after()).toEqual(design());
    typeAngle(h, turned, "z", 45);
    expect(after().regions[0].outer[0][0]).toBeCloseTo(100, 4);
    expect(zCount("4|", stampOf(after(), [4], []))).toBe(45);
  });

  it("waits its turn while another is made, and is counted on the angles as they are then, in the order typed", async () => {
    let part: PlacedModel = bracket;
    let exact: Angles = [0, 0, 0];
    const answers: (() => void)[] = [];
    const { h, asked, has } = host(design(), () => new Promise((resolve) => {
      answers.push(() => {
        exact = asked[asked.length - 1].angles;
        part = { ...part, turn: exact[2] + 1 };
        resolve({ how: "written", model: part, shapes: 0, lost: [], about: [20, 30, 0] });
      });
    }));
    has(() => partTurned({ part, exact, angles: exact }));
    typeAngle(h, partTurned(), "x", 30);
    typeAngle(h, partTurned(), "y", 45);
    typeAngle(h, partTurned(), "z", 20);
    expect(asked).toHaveLength(1);
    expect(fieldAngles(partTurned(), rotateState().preview, rotateState().asked)).toEqual([30, 45, 20]);
    for (let i = 0; i < 3; i++) {
      answers.shift()!();
      await settled();
    }
    expect(asked.map((one) => one.angles)).toEqual([[30, 0, 0], [30, 45, 0], [30, 45, 20]]);
    expect(rotateState()).toMatchObject({ preview: null, asked: [], settled: { x: 1, y: 1, z: 1 } });
    expect(turning()).toBe(false);
  });

  it("is said and put back where what it was typed for is gone when its turn comes", async () => {
    const answers: (() => void)[] = [];
    const { h, asked, said, has } = host(design(), () => new Promise((resolve) => void answers.push(() => resolve({ how: "dropped" }))));
    typeAngle(h, partTurned(), "x", 30);
    typeAngle(h, partTurned(), "y", 45);
    has(() => null);
    answers.shift()!();
    await settled();
    expect(asked).toHaveLength(1);
    expect(said.at(-1)).toContain("Not turned");
    expect(rotateState()).toMatchObject({ preview: null, asked: [] });
    expect(turning()).toBe(false);
  });

  it("is made of the part as it is when the swing ends: nudged meanwhile, about where it then lies", async () => {
    const { h, asked, has } = host();
    const frames: ((now: number) => void)[] = [];
    h.still = () => false;
    h.frame = (step) => void frames.push(step);
    typeAngle(h, partTurned(), "z", 90);
    has(() => partTurned({ pivot: [21, 30, 0], stamp: "nudged", exact: [10, 0, 0], angles: [10, 0, 0] }));
    frames.shift()!(400);
    expect(asked).toEqual([{ part: 1, angles: [10, 0, 90], about: [21, 30, 0], down: false }]);
    await settled();
  });

  it("is made all the same when the mode is turned off during the swing, which shows nothing more", async () => {
    const { h, asked } = host();
    const frames: ((now: number) => void)[] = [];
    h.still = () => false;
    h.frame = (step) => void frames.push(step);
    typeAngle(h, partTurned(), "z", 90);
    setRotating(false);
    expect(rotateState().preview).toBeNull();
    frames.shift()!(100);
    expect(rotateState().preview).toBeNull();
    expect(asked).toHaveLength(1);
    await settled();
  });

  it("swings there before the core is asked, unless movement is spared", async () => {
    const { h, asked } = host();
    const frames: ((now: number) => void)[] = [];
    h.still = () => false;
    h.frame = (step) => void frames.push(step);
    typeAngle(h, partTurned(), "z", 90);
    expect(asked).toEqual([]);
    frames.shift()!(175);
    expect(near(rotated(rotateState().preview!.turn, [1, 0, 0]), rotated(axisTurn("z", 45), [1, 0, 0]), 1e-9)).toBe(true);
    frames.shift()!(400);
    expect(asked).toHaveLength(1);
    await settled();
  });
});

describe("sitting on a face", () => {
  it("turns the part there, puts it on the bottom and takes the point anew", async () => {
    const { h, asked } = host(design(), () => Promise.resolve({ how: "written", model: bracket, shapes: 0, lost: [], about: [1, 1, 1] }));
    sitOn(h, partTurned(), [30, 0, 0]);
    await settled();
    expect(asked[0]).toMatchObject({ angles: [30, 0, 0], down: true });
    expect(pivotNow("k", stampOfPart(bracket), [7, 7, 7])).toEqual([7, 7, 7]);
  });

  it("does nothing for a face that is down already on a part on the bottom", () => {
    const { h, asked } = host();
    sitOn(h, partTurned(), [0, 0, 0]);
    expect(asked).toEqual([]);
    sitOn(h, partTurned({ part: { ...bracket, lift: 3 } }), [0, 0, 0]);
    expect(asked).toHaveLength(1);
    endPreview("back");
  });
});

describe("a handle dragged", () => {
  // Seen from above, the screen being the stock with Y down.
  const sight = { project: (p: V3): [number, number] => [p[0], -p[1]], ray: ([x, y]: [number, number]) => ({ origin: [x, -y, 1000] as V3, direction: [0, 0, -1] as V3 }) };
  const at = (turned: Turned, h: TurnHost) => {
    const frame = ringFrame("z", [0, 0, 1]);
    const start: [number, number] = sight.project([turned.pivot[0] + 50 * frame.b[0], turned.pivot[1] + 50 * frame.b[1], 0]);
    const ring = dragRing(h, turned, { axis: "z", frame, radius: 50, toEye: [0, 0, 1], pointer: start, sight })!;
    /** The pointer `degrees` round the ring from where it was taken. */
    const to = (degrees: number): [number, number] => {
      const r = rotated(axisTurn("z", degrees), frame.b);
      return sight.project([turned.pivot[0] + 50 * r[0], turned.pivot[1] + 50 * r[1], 0]);
    };
    return { ring, to };
  };

  it("shows the turn in whole degrees and asks the core once, on release", async () => {
    const { h, asked } = host();
    const { ring, to } = at(partTurned(), h);
    ring.move(to(20.3), {});
    expect(rotateState().preview).toMatchObject({ axis: "z", degrees: 20, angles: [0, 0, 20], part: 1 });
    ring.move(to(44), {});
    expect(rotateState().preview!.degrees).toBe(45);
    ring.move(to(44), { ctrl: true });
    expect(rotateState().preview!.degrees).toBeCloseTo(44, 6);
    ring.move(to(52), { shift: true });
    expect(asked).toEqual([]);
    ring.release();
    expect(asked).toEqual([{ part: 1, angles: [0, 0, 45], about: [20, 30, 0], down: false }]);
    expect(rotateState().slid.z).toBe(45);
    await settled();
    expect(rotateState().preview).toBeNull();
  });

  it("is put back when cancelled, or let go where it was taken", () => {
    const { h, asked } = host();
    const first = at(partTurned(), h);
    first.ring.move(first.to(30), {});
    first.ring.cancel();
    expect(rotateState()).toMatchObject({ preview: null, ended: "back" });
    at(partTurned(), h).ring.release();
    expect(rotateState().preview).toBeNull();
    expect(asked).toEqual([]);
  });

  it("is put back, and the next one can be taken, when its end is no release", () => {
    for (const end of [
      () => setRotating(false),
      () => stillHeld(null),
      () => stillHeld(partTurned({ key: "another" })),
      () => stillHeld(partTurned({ stamp: "undone" })),
    ]) {
      setRotating(true);
      const { h, asked } = host();
      const { ring, to } = at(partTurned(), h);
      ring.move(to(30), {});
      stillHeld(partTurned());
      expect(dragHeld()).toBe(true);
      end();
      expect([dragHeld(), rotateState().preview, turning()]).toEqual([false, null, false]);
      ring.release();
      expect(asked).toEqual([]);
    }
  });

  it("is put back by Escape, which goes no further; another key is nobody's here", () => {
    const { h, asked } = host();
    const { ring, to } = at(partTurned(), h);
    ring.move(to(30), {});
    const heard: string[] = [];
    const key = (name: string) => ({ key: name, preventDefault: () => heard.push("default"), stopImmediatePropagation: () => heard.push("stopped") });
    const onKey = dragKey(ring.cancel);
    onKey(key("a"));
    expect([heard, dragHeld()]).toEqual([[], true]);
    onKey(key("Escape"));
    expect([heard, dragHeld(), rotateState().preview, rotateState().on]).toEqual([["default", "stopped"], false, null, true]);
    ring.release();
    expect(asked).toEqual([]);
  });

  it("is not made of a part turned another way since it was taken, or gone", () => {
    for (const then of [partTurned({ part: { ...bracket, turn: 45 } }), null]) {
      const { h, asked, said, has } = host();
      const { ring, to } = at(partTurned(), h);
      ring.move(to(30), {});
      has(() => then);
      ring.release();
      expect(asked).toEqual([]);
      expect(said[0]).toContain("Not turned");
      expect(rotateState()).toMatchObject({ preview: null, ended: "back" });
    }
  });

  it("starts where its handle was placed, and is left there", () => {
    const { h } = host();
    const frame = ringFrame("z", [0, 0, 1]);
    const ring = dragRing(h, partTurned(), { axis: "z", frame, radius: 50, toEye: [0, 0, 1], pointer: [0, 0], sight, from: 40 })!;
    ring.move(sight.project([20 + 50 * rotated(axisTurn("z", 30), frame.b)[0], 30 + 50 * rotated(axisTurn("z", 30), frame.b)[1], 0]), {});
    expect(rotateState().preview!.from).toBe(40);
    ring.cancel();
  });

  it("turns a selection's shapes at once, by what it says", () => {
    const { h, design: after, has } = host();
    has(() => partTurned({ part: null, parts: [], shapes: [4], pivot: [100, 20, 18] }));
    const { ring, to } = at(partTurned({ part: null, parts: [], shapes: [4], pivot: [100, 20, 18] }), h);
    ring.move(to(90), {});
    expect(rotateState().preview).toMatchObject({ part: null, shapes: [4], degrees: 90 });
    ring.release();
    expect(rotateState().preview).toBeNull();
    expect(after().regions[0].outer.every((p) => p[0] <= 100 + 1e-4)).toBe(true);
  });
});

describe("what is turned, as a project has it", () => {
  const project = (d: Design = design()) => ({ ...newProject("p"), id: "p", design: d });
  const target: Target = { project: "p", shapes: [], parts: [1], anchor: 6, zRef: "bottom" };

  it("is nothing for another project, or with any of it gone", () => {
    expect(turnedNow(project(), target)?.pivot).toEqual([20, 30, 0]);
    expect(turnedNow({ ...project(), id: "q" }, target)).toBeNull();
    expect(turnedNow(project(design({ models: [] })), target)).toBeNull();
    expect(turnedNow(project(), { ...target, shapes: [99] })).toBeNull();
  });

  it("takes the point anew once nothing has been selected", () => {
    const now = turnedNow(project(), target)!;
    keepPivot(now.key, now.stamp, [1, 2, 3]);
    noteSelected(1);
    expect(turnedNow(project(), target)!.pivot).toEqual([1, 2, 3]);
    noteSelected(0);
    expect(turnedNow(project(), target)!.pivot).toEqual([20, 30, 0]);
  });
});

describe("the click that picks a face", () => {
  it("is told apart from a click of the view", () => {
    const [pick, other] = [{}, {}];
    takeClick(pick);
    expect([tookClick(pick), tookClick(other)]).toEqual([true, false]);
  });
});

describe("the way a triangle looks", () => {
  it("is turned as its mesh is before it is held against the ray that hit it", () => {
    // A mesh turned half round about X: its +Z triangle looks down, and one seen from above is the other side of it.
    const seen = seenNormal([0, 0, 1], axisTurn("x", 180), [0, 0, -1]);
    expect(near(seen, [0, 0, 1], 1e-12)).toBe(true);
    expect(near(seenNormal([1, 0, 0], axisTurn("z", 90), [0, 1, 0]), [0, -1, 0], 1e-12)).toBe(true);
  });
});
