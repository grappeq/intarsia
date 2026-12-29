import { describe, expect, it } from "vitest";
import { lieShownKey } from "./boardLying";
import { FIRST_LIE, moved, sizeLying } from "./lie";
import { pointLying } from "./lying";
import { angleKey, directionAtAngle, directionFromAngle, partsAtAngle, partsFromAngle, pointAtAngle, pointFromAngle, sizeAtAngle, viewTurnedBy } from "./slantLying";
import { firstDirection } from "../state/bringUp";
import { slantAt } from "./edgeView";
import type { Shown } from "./shown";

const FIRST = [70, 44, 30] as const;

const near = (got: ArrayLike<number>, want: ArrayLike<number>, places = 6) => {
  expect(got.length).toBe(want.length);
  for (let i = 0; i < want.length; i++) expect(got[i]).toBeCloseTo(want[i], places);
};

describe("a bar at an angle", () => {
  it("has at the quarters the points and the size of the lies", () => {
    let lie = FIRST_LIE;
    for (const angle of [90, 180, 270, 360]) {
      lie = moved(lie, { about: "x", angle: 90 });
      const seen = sizeLying(lie, FIRST);
      near(sizeAtAngle(angle, FIRST, false), seen);
      near(pointAtAngle(angle, FIRST, seen, [5, 7, 11]), pointLying(lie, FIRST, [5, 7, 11]));
    }
  });

  it("turns about the bar's axis, towards 90 the back coming up, and comes back", () => {
    const seen = sizeAtAngle(30, FIRST, false);
    near(pointAtAngle(30, FIRST, seen, [3, 22, 15]), [3, seen[1] / 2, seen[2] / 2]);
    near(directionAtAngle(90, [0, 1, 0]), [0, 0, 1]);
    near(directionFromAngle(300, directionAtAngle(300, [1, 2, 3])), [1, 2, 3]);
    near(pointFromAngle(30, FIRST, seen, pointAtAngle(30, FIRST, seen, [5, 7, 11])), [5, 7, 11]);
  });

  it("gives a face clicked in the view its direction as the bar first lay, whatever angle the bar stands at", () => {
    for (const angle of [37.5, 60, 120, 240, 300]) {
      for (const flat of [0, 60, 120, 180, 240, 300]) {
        const a = (flat * Math.PI) / 180;
        const first = [0, Math.sin(a), Math.cos(a)] as const;
        near(firstDirection(viewTurnedBy(angle, null), directionAtAngle(angle, first)), first);
      }
    }
    const over = moved(FIRST_LIE, { about: "x", angle: 90 });
    expect(viewTurnedBy(undefined, over)).toBe(over);
    expect(viewTurnedBy(undefined, null)).toBeNull();
  });

  it("is said by its side, and of a suppressed turn, which starts none, by the angle alone", () => {
    expect(slantAt(2, 60)).toBe("Side 2: at 60°");
    expect(slantAt(null, 300)).toBe("At 300°, once unsuppressed");
  });

  it("carries a part's triangles with its place worked in, there and back", () => {
    const part: Shown = { id: 4, triangles: Float32Array.from([0, 0, 0, 10, 0, 0, 0, 5, 2]), at: [3, 7, 1] };
    const seen = sizeAtAngle(60, FIRST, false);
    const [there] = partsAtAngle([part], 60, FIRST, seen);
    expect(there.id).toBe(4);
    expect(there.at).toEqual([0, 0, 0]);
    near(there.triangles.subarray(6, 9), pointAtAngle(60, FIRST, seen, [3, 12, 3]), 4);
    const [back] = partsFromAngle([there], 60, FIRST, seen);
    near(back.triangles, [3, 7, 1, 13, 7, 1, 3, 12, 3], 4);
  });

  it("keeps a round bar as wide and high as it is across", () => {
    expect(sizeAtAngle(45, [70, 30, 30], true)).toEqual([70, 30, 30]);
  });

  it("tells the angle by the text a side's rotation gives", () => {
    const rows = angleKey(60).split(",").map(Number);
    expect(rows).toHaveLength(9);
    near(rows, [1, 0, 0, 0, 0.5, -Math.sqrt(3) / 2, 0, Math.sqrt(3) / 2, 0.5]);
    expect(lieShownKey([rows.slice(0, 3), rows.slice(3, 6), rows.slice(6, 9)])).toBe(angleKey(60));
  });
});
