import { describe, expect, it } from "vitest";
import { cameraPlan, fittedCamera, keepAt, type CameraKept } from "./turnCamera";
import { viewDistance } from "./shown";

const STOOD = "1,0,0,0,0,-1,0,1,0";

describe("the camera a 3D view keeps", () => {
  it("is kept with the lie it was placed for, so that another lie fits it anew and the same one does not", () => {
    const kept: CameraKept = {};
    keepAt(kept, [50, -100, 80], [50, 35, 0], "");
    expect(cameraPlan(kept, "").kind).toBe("keep");
    expect(cameraPlan(kept, STOOD).kind).toBe("refit");
    keepAt(kept, [50, -100, 80], [50, 35, 0], STOOD);
    expect(cameraPlan(kept, STOOD).kind).toBe("keep");
    expect(cameraPlan(kept, "").kind).toBe("refit");
  });

  it("is nothing to keep where the view keeps none", () => {
    expect(() => keepAt(undefined, [0, 0, 0], [0, 0, 0], "")).not.toThrow();
  });

  it("is fitted to the block's middle from the side it was on, far enough for its height too", () => {
    const at = fittedCamera([0, -0.6, 0.8], [35, 6, -25], [70, 12, 50], 35, 1.5);
    expect(at.target).toEqual([35, 6, -25]);
    const distance = viewDistance([70, 12, 50], 35, 1.5);
    [0, -0.6, 0.8].forEach((v, i) => expect(at.position[i]).toBeCloseTo(at.target[i] + v * distance, 9));
    expect(distance).toBeGreaterThan(viewDistance([70, 12, 1], 35, 1.5));
  });
});
