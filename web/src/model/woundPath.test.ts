import { describe, expect, it } from "vitest";
import { PIECE } from "./pathLine";
import { angleWords, barAt, BEND, LIFT, linesOf, linesShown, pathSets, placeOnBar, standsAsAtEnd, staysUp, turnTo, windOf, type PathSet, type Wind } from "./woundPath";

const AXIS = { y: 10, z: -5 };
const CEILING = 15;
const NONE = new Set<number>();
/** The bar as drawn after a quarter turn: the back face up. */
const QUARTER = "1,0,0,0,0,-1,0,1,0";

type At = [number, number, number];
/** A move from one place of the tool to another while the bar turns from one angle to another. */
type Move = { from: At; to: At; a: [number, number]; rapid?: boolean; tool?: number };
const pathOf = (moves: Move[]) => new Float32Array(moves.flatMap(({ from, to, rapid, tool = 1 }, i) => [...from, ...to, rapid ? 1 : 0, tool, i + 1]));
const wound = (moves: Move[], lie = "") => {
  const path = pathOf(moves);
  return { path, wind: windOf(path, new Float32Array(moves.flatMap((m) => m.a)), AXIS, lie)! };
};
/** A place on the drawn bar, with the bar turned to `degrees`: about the axis as three.js turns a group about x. */
const turnedTo = (wind: Wind, degrees: number, [x, y, z]: ArrayLike<number> & Iterable<number>): At => {
  const t = turnTo(wind, degrees);
  const [dy, dz] = [y - AXIS.y, z - AXIS.z];
  return [x, AXIS.y + dy * Math.cos(t) - dz * Math.sin(t), AXIS.z + dy * Math.sin(t) + dz * Math.cos(t)];
};
const pointsOf = (set: PathSet) => Array.from({ length: set.points.length / 3 }, (_, i) => [...set.points.slice(i * 3, i * 3 + 3)] as At);
const near = (got: ArrayLike<number>, want: ArrayLike<number>, by = 1e-3) => {
  for (let i = 0; i < want.length; i++) expect(Math.abs(got[i] - want[i])).toBeLessThan(by);
};
const radius = ([, y, z]: At) => Math.hypot(y - AXIS.y, z - AXIS.z);
const bearing = ([, y, z]: At) => (Math.atan2(y - AXIS.y, z - AXIS.z) * 180) / Math.PI;

/** Every end of every move comes back under the tool with the bar at that end's angle. */
function comesBack(moves: Move[], lie = "") {
  const { path, wind } = wound(moves, lie);
  for (const set of pathSets(path, NONE, CEILING, wind)) {
    const points = pointsOf(set);
    set.order.forEach((k, n) => {
      const { from, to, a, rapid } = moves[k];
      // An entry of the moves in the air for a cut is the turn before it alone.
      if (set.tool === null && !rapid) return;
      const last = points[set.starts![n + 1] * 2 - 1];
      near(turnedTo(wind, a[1], last), [to[0], to[1], Math.min(to[2], CEILING) + LIFT]);
      const [first] = points.slice(set.starts![n] * 2);
      if (k === 0 || moves[k - 1].a[1] === a[0]) near(turnedTo(wind, a[0], first), [from[0], from[1], Math.min(from[2], CEILING) + LIFT]);
    });
  }
}

const helix: Move[] = [
  { from: [0, 10, 3], to: [0, 10, -1], a: [0, 0] },
  { from: [0, 10, -1], to: [50, 10, -1], a: [0, 450] },
  { from: [50, 10, -1], to: [50, 10, 20], a: [450, 450], rapid: true },
];

describe("a path wound round the bar", () => {
  it("is a helix at the tool's own radius, no line over more than a few degrees", () => {
    const { path, wind } = wound(helix);
    const [cut, air] = pathSets(path, NONE, CEILING, wind);
    const winding = pointsOf(cut).slice(2);
    for (const point of winding) expect(radius(point)).toBeCloseTo(4 + LIFT, 4);
    expect(winding.length).toBe(75 * 2);
    for (let i = 0; i < winding.length; i += 2) {
      const span = Math.abs(((bearing(winding[i + 1]) - bearing(winding[i]) + 540) % 360) - 180);
      expect(span).toBeLessThanOrEqual(BEND + 1e-3);
      if (i > 0) expect(winding[i]).toEqual(winding[i - 1]);
    }
    // A quarter of the way the back is up, and there the path lies on the back.
    near(winding[29], [10, 10 + 4 + LIFT, -5]);
    // The way out is held at the ceiling before it is wound.
    expect(radius(pointsOf(air)[1])).toBeCloseTo(CEILING + 5 + LIFT, 4);
  });

  it("comes back under the tool as the bar turns: as it first lay, on its back, and turned the other way", () => {
    comesBack(helix);
    comesBack(helix, QUARTER);
    comesBack(helix.map((m) => ({ ...m, a: [-m.a[0], -m.a[1]] as [number, number] })));
    comesBack(helix.map((m) => ({ ...m, a: [m.a[0] - 1000, m.a[1] - 1000] as [number, number] })), QUARTER);
  });

  it("comes back under a tool that stands beside the axis", () => {
    const beside = helix.map((m) => ({ ...m, from: [m.from[0], 11.5, m.from[2]] as At, to: [m.to[0], 11.5, m.to[2]] as At }));
    comesBack(beside);
    const { path, wind } = wound(beside);
    for (const point of pointsOf(pathSets(path, NONE, CEILING, wind)[0]).slice(2)) expect(radius(point)).toBeCloseTo(Math.hypot(1.5, 4 + LIFT), 4);
  });

  it("lies as the bar is drawn: at the angle it lies at, the path is where the tool is", () => {
    const { path, wind } = wound([{ from: [0, 10, -1], to: [5, 11, -1], a: [90, 90] }], QUARTER);
    near(pathSets(path, NONE, CEILING, wind)[0].points, [0, 10, -1 + LIFT, 5, 11, -1 + LIFT]);
    expect(turnTo(wind, 90)).toBeCloseTo(0, 9);
  });

  it("draws nothing for whole turns called back, whichever way it had wound", () => {
    for (const [end, back] of [
      [450, 90],
      [-800, -80],
    ]) {
      const { path, wind } = wound([
        { from: [0, 10, -1], to: [9, 10, -1], a: [0, end] },
        { from: [9, 10, -1], to: [9, 10, 8], a: [back, back], rapid: true },
      ]);
      expect(pathSets(path, NONE, CEILING, wind).at(-1)!.starts).toEqual(new Uint32Array([0, 1]));
    }
  });

  it("draws a turn in the air as an arc at the tool's height, among the moves in the air, with the later piece", () => {
    const { path, wind } = wound([
      { from: [0, 10, -1], to: [9, 10, 8], a: [0, 0] },
      { from: [9, 10, 8], to: [9, 10, -1], a: [60, 60] },
      { from: [9, 10, -1], to: [9, 10, 8], a: [60, 60], rapid: true },
      { from: [9, 10, 8], to: [0, 10, 8], a: [0, 0], rapid: true },
    ]);
    const air = pathSets(path, NONE, CEILING, wind).at(-1)!;
    expect(air.order).toEqual(new Uint32Array([1, 2, 3]));
    expect(air.starts).toEqual(new Uint32Array([0, 10, 11, 22]));
    const arc = pointsOf(air).slice(0, 20);
    for (const point of arc) expect(radius(point)).toBeCloseTo(13 + LIFT, 4);
    expect(bearing(arc[0])).toBeCloseTo(0, 3);
    expect(bearing(arc[19])).toBeCloseTo(60, 3);
    // Shown with the cut it comes before, and not a move sooner.
    expect([0, 1, 2, 3, 4].map((moves) => linesShown(air, moves))).toEqual([0, 0, 10, 11, 22]);
  });

  it("draws only the turn that is left where turns are called back before it", () => {
    const { path, wind } = wound([
      { from: [0, 10, -1], to: [9, 10, 8], a: [0, 800] },
      { from: [9, 10, 8], to: [9, 10, -1], a: [92, 92] },
    ]);
    // From 80 to 92 and not back over 708.
    expect(pathSets(path, NONE, CEILING, wind).at(-1)!.starts).toEqual(new Uint32Array([0, 2]));
  });

  it("stays under its most lines on a path that winds without end", () => {
    const moves: Move[] = Array.from({ length: 200 }, (_, i) => ({ from: [i, 10, -1], to: [i + 1, 10, -1], a: [i * 3600, (i + 1) * 3600] }));
    const { path, wind } = wound(moves);
    expect(pathSets(path, NONE, CEILING, wind)[0].points.length / 6).toBe(200 * 600);
    const under = pathSets(path, NONE, CEILING, wind, 5000)[0];
    expect(under.points.length / 6).toBeLessThanOrEqual(5000);
    expect(under.points.length / 6).toBeGreaterThan(4000);
    expect(under.starts![200] * 6).toBe(under.points.length);
  });

  it("winds the lines of single moves the same", () => {
    const { path, wind } = wound(helix);
    expect(linesOf(path, [1], CEILING, wind)).toEqual(pathSets(path, new Set([0]), CEILING, wind)[0].points);
    expect(linesOf(path, [0], CEILING, null)).toEqual(path.slice(0, 6));
  });

  it("puts a place of the tool on the bar, leaning as the bar there does", () => {
    const { wind } = wound(helix, QUARTER);
    const { x, y, bit, lean } = placeOnBar(wind, 1, { x: 50, y: 10.5, bit: -1 });
    near(turnedTo(wind, 450, [x, y, bit]), [50, 10.5, -1], 1e-9);
    expect(lean + turnTo(wind, 450)).toBeCloseTo(0, 9);
  });
});

describe("a path of a bar that does not turn", () => {
  // Two tools by turns, cuts and moves in the air, some above the ceiling and one through material.
  const path = new Float32Array(Array.from({ length: 60 }, (_, i) => [i, 1, 20 - i, i + 1, 2, 19 - i, i % 3 === 0 ? 1 : 0, i % 20 < 10 ? 4 : 2, i]).flat());

  it("has the very lines it had", () => {
    const before = new Map<number | null, { points: number[]; order: number[] }>([[4, { points: [], order: [] }], [2, { points: [], order: [] }], [null, { points: [], order: [] }]]);
    for (let i = 0; i < path.length; i += PIECE) {
      if (i / PIECE === 9) continue;
      const set = before.get(path[i + 6] === 1 ? null : path[i + 7])!;
      set.points.push(path[i], path[i + 1], Math.min(path[i + 2], CEILING), path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
      set.order.push(i / PIECE);
    }
    const sets = pathSets(path, new Set([9]), CEILING, null);
    expect(sets).toEqual([...before].map(([tool, { points, order }]) => ({ tool, order: new Uint32Array(order), starts: null, points: new Float32Array(points) })));
  });

  it("has no angles to be wound by, nor has one whose angles are not two a piece", () => {
    expect(windOf(path, undefined, AXIS, "")).toBeNull();
    expect(windOf(path, new Float32Array(0), AXIS, "")).toBeNull();
    expect(windOf(path, new Float32Array(60), AXIS, "")).toBeNull();
  });

  it("has set out what it always had for a path with no moves", () => {
    expect(pathSets(new Float32Array(0), NONE, CEILING, null)).toEqual([{ tool: null, order: new Uint32Array(0), starts: null, points: new Float32Array(0) }]);
  });
});

describe("the slider", () => {
  it("draws at every place the lines that come before it, as counted one by one", () => {
    const moves: Move[] = Array.from({ length: 90 }, (_, i) => ({ from: [i, 10, 1], to: [i + 1, 10, 1], a: [i * 7 + (i % 5) * 9, i * 7 + 13], rapid: i % 4 === 1, tool: 1 + (Math.floor(i / 11) % 3) }));
    const { path, wind } = wound(moves);
    for (const of of [wind, null]) {
      for (const set of pathSets(path, NONE, CEILING, of)) {
        for (let shown = 0; shown <= moves.length + 1; shown++) {
          let n = 0;
          while (n < set.order.length && set.order[n] < shown) n++;
          expect(linesShown(set, shown)).toBe(set.starts ? set.starts[n] : n);
        }
        expect(linesShown(set, moves.length) * 6).toBe(set.points.length);
      }
    }
  });

  it("turns the bar to where the last move shown ends, and before the first to where that begins", () => {
    const { wind } = wound([
      { from: [0, 0, 0], to: [1, 0, 0], a: [30, 214] },
      { from: [1, 0, 0], to: [2, 0, 0], a: [220, 580] },
    ]);
    expect([0, 1, 2, 9].map((moves) => barAt(wind, moves))).toEqual([30, 214, 580, 580]);
  });

  it("says the angle from 0 to 359", () => {
    expect([0, -0, 214.4, 359.6, 360, 720, -90, -0.2, -360, -725].map(angleWords)).toEqual(["0°", "0°", "214°", "0°", "0°", "0°", "270°", "0°", "0°", "355°"]);
  });

  it("knows when a place on top has gone to the underside", () => {
    expect([0, 80, -80, 90, 100, 180, 280, 360].map((degrees) => staysUp((degrees * Math.PI) / 180))).toEqual([true, true, true, false, false, false, true, true]);
  });

  it("brings each place of a path back under the tool on a bar drawn at a slant", () => {
    const [c, s] = [Math.cos(Math.PI / 6), Math.sin(Math.PI / 6)];
    const { path, wind } = wound([{ from: [0, 12, -1], to: [10, 12, -2], a: [30, 100] }], [1, 0, 0, 0, c, -s, 0, s, c].join(","));
    const points = pointsOf(pathSets(path, NONE, CEILING, wind)[0]);
    near(points[0], [0, 12, -1 + LIFT]);
    near(turnedTo(wind, 100, points[points.length - 1]), [10, 12, -2 + LIFT]);
  });

  it("knows whether the bar stands at the end as at its last cut", () => {
    const { wind } = wound([
      { from: [0, 0, 0], to: [1, 0, 0], a: [0, 450] },
      { from: [1, 0, 0], to: [2, 0, 0], a: [450, 451] },
      { from: [1, 0, 0], to: [2, 0, 0], a: [90, 90], rapid: true },
    ]);
    expect([0, 1, 2].map((piece) => standsAsAtEnd(wind, piece))).toEqual([true, false, true]);
  });
});
