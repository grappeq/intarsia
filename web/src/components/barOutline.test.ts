import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { sizeAtAngle } from "../model/slantLying";
import { stockBlock } from "./barOutline";

const box = (block: THREE.BoxGeometry) => {
  block.computeBoundingBox();
  return [block.boundingBox!.min.toArray(), block.boundingBox!.max.toArray()];
};

describe("the block of the stock", () => {
  it("is the box of its size with a corner at the origin", () => {
    expect(box(stockBlock([70, 44, 30]))).toEqual([[0, 0, 0], [70, 44, 30]]);
  });

  it("at a slant is the bar's own section turned about the axis, filling the box of the size seen", () => {
    const first = [70, 44, 30] as const;
    const seen = sizeAtAngle(30, first, false);
    const block = stockBlock(seen, { angle: 30, first });
    const [low, high] = box(block);
    for (let i = 0; i < 3; i++) {
      expect(low[i]).toBeCloseTo(0, 4);
      expect(high[i]).toBeCloseTo(seen[i], 4);
    }
    // Its edges across are as long as the bar's sides, not the page's: it is not the box itself.
    const at = block.getAttribute("position");
    const corners = Array.from({ length: at.count }, (_, i) => new THREE.Vector3().fromBufferAttribute(at, i)).filter((p) => p.x < 1);
    const lengths = [...new Set(corners.flatMap((a) => corners.map((b) => Math.round(a.distanceTo(b) * 100) / 100)))].sort((a, b) => a - b);
    expect(lengths).toEqual([0, 30, 44, Math.round(Math.hypot(30, 44) * 100) / 100]);
  });
});
