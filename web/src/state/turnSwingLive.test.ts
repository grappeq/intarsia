import { afterEach, describe, expect, it } from "vitest";
import { ARROW_MOVES, FIRST_LIE, moved, sizeLying } from "../model/lie";
import { liveSwing, liveSwingPose, NO_SWING_POSE, setLiveSwing, subscribeSwing } from "./turnSwingLive";

const STOCK: [number, number, number] = [110, 70, 10];
const apply = (m: readonly (readonly number[])[], offset: number[], p: number[]) => [0, 1, 2].map((i) => m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + offset[i]);
const close = (a: number[], b: number[]) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i], 9));

afterEach(() => setLiveSwing(null));

describe("the swing shared with the 3D view", () => {
  it("is set, read, and cleared, and tells its listeners each time", () => {
    const seen: (number | null)[] = [];
    const stop = subscribeSwing(() => seen.push(liveSwing()?.t ?? null));
    setLiveSwing({ from: FIRST_LIE, arrow: "tipAway", t: 0.25 });
    expect(liveSwing()).toMatchObject({ arrow: "tipAway", t: 0.25 });
    setLiveSwing(null);
    stop();
    setLiveSwing({ from: FIRST_LIE, arrow: "tipAway", t: 1 });
    expect(seen).toEqual([0.25, null]);
    expect(liveSwing()?.t).toBe(1);
  });

  it("is no turn at t = 0", () => {
    const pose = liveSwingPose({ from: FIRST_LIE, arrow: "tipAway", t: 0 }, STOCK);
    pose.matrix.forEach((row, i) => close([...row], [...NO_SWING_POSE.matrix[i]]));
    close(pose.offset, [0, 0, 0]);
  });

  it("carries the old stock onto the new one at t = 1, for each arrow", () => {
    for (const arrow of Object.keys(ARROW_MOVES) as (keyof typeof ARROW_MOVES)[]) {
      const pose = liveSwingPose({ from: FIRST_LIE, arrow, t: 1 }, STOCK);
      const next = sizeLying(moved(FIRST_LIE, ARROW_MOVES[arrow]), STOCK);
      // The old stock's corners all land inside the new stock's box, which stands on the bed.
      for (const x of [0, STOCK[0]]) for (const y of [0, STOCK[1]]) for (const z of [0, STOCK[2]]) {
        const p = apply(pose.matrix, pose.offset, [x, y, z]);
        p.forEach((v, i) => {
          expect(v).toBeGreaterThan(-1e-9);
          expect(v).toBeLessThan(next[i] + 1e-9);
        });
      }
    }
  });

  it("stands a tipped stock on the bed, not through it, half way", () => {
    const half = liveSwingPose({ from: FIRST_LIE, arrow: "tipAway", t: 0.5 }, STOCK);
    // Half way in time is half way in angle, as the picture eases: the centre is between its old and new height.
    const centre = apply(half.matrix, half.offset, [55, 35, 5]);
    expect(centre[2]).toBeCloseTo((5 + 35) / 2, 9);
    expect(centre[0]).toBeCloseTo(55, 9);
  });

  it("clamps t into the swing", () => {
    const over = liveSwingPose({ from: FIRST_LIE, arrow: "rollLeft", t: 3 }, STOCK);
    const end = liveSwingPose({ from: FIRST_LIE, arrow: "rollLeft", t: 1 }, STOCK);
    expect(over).toEqual(end);
  });
});
