import { describe, expect, it } from "vitest";
import { againstColour, againstText, thinAgainst } from "../components/against";
import { againstBelowAt, mapFor } from "./againstSeen";
import { AGAINST_BITS, snapshotsOf } from "./maps";

const { onPart, between, sloped } = AGAINST_BITS;

describe("the words under the pointer for what is left between the sides", () => {
  it("say so with the thickness, and not material left", () => {
    expect(againstText({ diff: 0.36, bits: onPart | between })).toBe("left between the sides 0.36 mm");
    expect(againstText({ diff: 0.36, bits: onPart })).toBe("material left 0.36 mm");
  });

  it("keep the blue of material left: no colour of its own", () => {
    expect(againstColour(0.36, onPart | between, 0.05)).toMatchObject({ kind: "left" });
    expect(againstColour(0.36, onPart | between, 0.05)?.colour).toBe(againstColour(0.36, onPart, 0.05)?.colour);
  });

  it("survive thinning of the map", () => {
    const map = thinAgainst(new Float32Array([0.36, NaN]), new Uint8Array([onPart | between, 0]), 2, 1, 2);
    expect(map && againstText({ diff: map.diff[0], bits: map.bits[0] })).toBe("left between the sides 0.36 mm");
  });

  it("say nothing of the bit on a cut", () => {
    expect(againstText({ diff: -0.2, bits: onPart | between })).toBe("cut into the part 0.20 mm");
  });

  it("are for a level face only: a sloped one is material left on slopes", () => {
    expect(againstText({ diff: 0.3, bits: onPart | sloped })).toBe("material left on slopes 0.30 mm");
  });
});

describe("the map looked at", () => {
  it("is the side up's from above and the face underneath's from below", () => {
    expect(mapFor("above", "top", "under")).toBe("top");
    expect(mapFor("below", "top", "under")).toBe("under");
  });

  it("is none from below after a turn where the face underneath says nothing", () => {
    expect(mapFor("below", "top", null, true)).toBeNull();
  });

  it("is the one map from below too where the list has no turn, as it was before the turn existed", () => {
    expect(mapFor("below", "top", null, false)).toBe("top");
    expect(mapFor("above", "top", null, false)).toBe("top");
  });
});

describe("the difference of the face underneath", () => {
  it("is read from a point of the list that has it", () => {
    const result = { snapshots: [{}, { againstBelow: new Float32Array([0.2]), againstBelowKinds: new Uint8Array([onPart | between]) }] };
    expect(againstBelowAt(result, 1)?.difference).toEqual(new Float32Array([0.2]));
    expect(againstBelowAt(result, 1)?.kinds).toEqual(new Uint8Array([onPart | between]));
  });

  it("is none before a turn (empty), at a point that lacks it, and for a core that lacks it", () => {
    expect(againstBelowAt({ snapshots: [{ againstBelow: new Float32Array(0) }] }, 0)).toBeUndefined();
    expect(againstBelowAt({ snapshots: [{}] }, 0)).toBeUndefined();
    expect(againstBelowAt(undefined, 0)).toBeUndefined();
  });

  it("is carried by the snapshots where the core gives it, and left out where it does not", () => {
    const plain = {
      heights: () => new Float32Array([0]),
      owners: () => new Uint8Array([0]),
      unders: () => new Float32Array([NaN]),
      floors: () => new Float32Array([NaN]),
    };
    const given = snapshotsOf({ ...plain, againstBelow: (at: number) => (at === 0 ? new Float32Array(0) : new Float32Array([0.3])), againstBelowKinds: () => new Uint8Array([between]) }, 1) as object[];
    expect(given[1]).toMatchObject({ againstBelow: new Float32Array([0.3]), againstBelowKinds: new Uint8Array([between]) });
    expect("againstBelow" in snapshotsOf(plain, 1)[0]).toBe(false);
  });
});
