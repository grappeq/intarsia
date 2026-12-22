import { describe, expect, it } from "vitest";
import { cameraPlan, copyCamera, type CameraKept } from "./turnCamera";

const kept: CameraKept = { position: [50, -100, 80], target: [50, 35, 5], lie: "" };

describe("the camera with no turn open", () => {
  it("is put back while the material lies as it did", () => {
    expect(cameraPlan(kept, "")).toEqual({ kind: "keep", position: kept.position, target: kept.target });
  });

  it("is fitted anew from the side it was on when the lie shown is another, both ways", () => {
    const there = cameraPlan(kept, "1,0,0,0,0,-1,0,1,0");
    expect(there.kind).toBe("refit");
    const length = Math.hypot(0, -135, 75);
    if (there.kind === "refit") [0, -135 / length, 75 / length].forEach((v, i) => expect(there.direction[i]).toBeCloseTo(v, 9));
    expect(cameraPlan({ ...kept, lie: "1,0,0,0,0,-1,0,1,0" }, "").kind).toBe("refit");
  });

  it("is the view's own where none was kept, or it stands on its target", () => {
    expect(cameraPlan({}, "x")).toEqual({ kind: "default" });
    expect(cameraPlan(undefined, "")).toEqual({ kind: "default" });
    expect(cameraPlan({ position: [1, 1, 1], target: [1, 1, 1], lie: "" }, "x")).toEqual({ kind: "default" });
  });

  it("is copied with the lie it was placed for, to be given back when a turn is closed", () => {
    expect(copyCamera(kept)).toEqual(kept);
  });
});
