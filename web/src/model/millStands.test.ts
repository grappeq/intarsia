import { describe, expect, it } from "vitest";
import { millStands } from "./millStands";

const flat = (radius: number) => ({ radius, tipRadius: radius, slope: 0, round: 0 });
const TOOLS = [
  { number: 1, profile: flat(1.5875) },
  { number: 2, profile: flat(0.75) },
];
/** A move to `to`, from where the one before ended, by tool `tool`. */
type Move = { to: [number, number, number]; rapid?: boolean; tool?: number };
function path(moves: Move[]): Float32Array {
  let from: [number, number, number] = [0, 10, 20];
  return new Float32Array(
    moves.flatMap(({ to, rapid, tool = 1 }, i) => {
      const piece = [...from, ...to, rapid ? 1 : 0, tool, i + 1];
      from = to;
      return piece;
    }),
  );
}

/** A bar whose axis is at y 10: in over the bar, one cut, and away, `side` mm beside the axis. */
const step = (side: number) =>
  path([
    { to: [5, 10 + side, 8], rapid: true },
    { to: [5, 10 + side, -4] },
    { to: [30, 10 + side, -4] },
    { to: [30, 10 + side, 20], rapid: true },
  ]);

describe("the mill of a turned bar", () => {
  it("stands at the last cut, on the side of the axis the moves have it, whichever way A turns", () => {
    expect(millStands(step(1.5), TOOLS, null)).toEqual({ at: [30, 11.5, -4], radius: 1.5875 });
    expect(millStands(step(-1.5), TOOLS, null)).toEqual({ at: [30, 8.5, -4], radius: 1.5875 });
  });

  it("stands with its middle over the axis after a slide in Y", () => {
    const slid = path([{ to: [5, 11.5, -4] }, { to: [5, 10, -4] }, { to: [5, 10, 9], rapid: true }]);
    expect(millStands(slid, TOOLS, null)?.at).toEqual([5, 10, -4]);
  });

  it("is the step's last mill where it has several", () => {
    const two = path([{ to: [30, 11.5, -4] }, { to: [30, 11.5, 9], rapid: true }, { to: [20, 10.75, -2], tool: 2 }, { to: [20, 10.75, 9], rapid: true, tool: 2 }]);
    expect(millStands(two, TOOLS, null)).toEqual({ at: [20, 10.75, -2], radius: 0.75 });
    expect(millStands(two, TOOLS, 2)).toEqual({ at: [30, 11.5, 9], radius: 1.5875 });
  });

  it("stands where the moves shown end, and before the first where it begins", () => {
    expect(millStands(step(1.5), TOOLS, 1)?.at).toEqual([5, 11.5, 8]);
    expect(millStands(step(1.5), TOOLS, 2)?.at).toEqual([5, 11.5, -4]);
    expect(millStands(step(1.5), TOOLS, 0)?.at).toEqual([0, 10, 20]);
    expect(millStands(step(1.5), TOOLS, 99)?.at).toEqual([30, 11.5, 20]);
  });

  it("comes no higher than the path is drawn", () => {
    expect(millStands(step(1.5), TOOLS, 0, 15)?.at).toEqual([0, 10, 15]);
  });

  it("has the ball and the shank of the tool whose move is shown", () => {
    const ball = { number: 3, profile: { ...flat(0.5), ball: 0.5 }, shank: { from: 4, diameter: 3.175 } };
    const two = path([{ to: [30, 10, -4] }, { to: [20, 10, -2], tool: 3 }]);
    expect(millStands(two, [...TOOLS, ball], 2)).toEqual({ at: [20, 10, -2], radius: 0.5, ball: 0.5, shank: ball.shank });
    expect(millStands(two, [...TOOLS, ball], 1)).toEqual({ at: [30, 10, -4], radius: 1.5875 });
  });

  it("is not there without a cut, or without its tool", () => {
    expect(millStands(new Float32Array(0), TOOLS, null)).toBeNull();
    expect(millStands(path([{ to: [1, 1, 1], rapid: true }]), TOOLS, null)).toBeNull();
    expect(millStands(step(1.5), [], null)).toBeNull();
  });
});
