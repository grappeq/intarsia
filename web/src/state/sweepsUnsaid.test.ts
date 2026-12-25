import { describe, expect, it } from "vitest";
import { sweepsUnsaid } from "./axisScreen";

describe("the line for sweeps not typed", () => {
  it("says no step is cut, of each chuck where there are two, until the sweeps or the jaws are typed, where the chucks are said to have none", () => {
    expect(sweepsUnsaid({ jaws: "none" })).toContain("No step is cut until the jaws' steps or what the chuck sweeps");
    expect(sweepsUnsaid({ jaws: "none", farEnd: "chuck", chuckDiameter: 70 })).toContain("what each chuck sweeps");
    expect(sweepsUnsaid({ jaws: "none", farEnd: "chuck", chuckDiameter: 70, farChuckDiameter: 70 })).toBeNull();
    expect(sweepsUnsaid({ jaws: "none", chuckDiameter: 70 })).toBeNull();
    // The default jaws ask for no sweep.
    expect(sweepsUnsaid(undefined)).toBeNull();
    expect(sweepsUnsaid({ farEnd: "chuck" })).toBeNull();
    expect(sweepsUnsaid({ jaws: { steps: [], thick: 10 } })).toBeNull();
  });
});
