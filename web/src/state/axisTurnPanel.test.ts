import { describe, expect, it } from "vitest";
import { axisFacts, sectionOf, SECTION, upWords, type SectionSizes } from "./axisTurnPanel";

const { cx, cy } = SECTION;
const rect: SectionSizes = { bar: "rectangular", width: 60, thickness: 40, swept: Math.hypot(60, 40) };

/** Where the middle of the edge of the face first up is, from the axis: [right, up]. */
function face(angle: number): [number, number] {
  const [a, b] = sectionOf(rect, angle).face!;
  return [Math.round((a[0] + b[0]) / 2 - cx), Math.round(cy - (a[1] + b[1]) / 2)];
}

describe("the picture of a rectangular bar's section", () => {
  it("has the face first up on top at 0, at the front at 90, underneath at 180 and at the back at 270", () => {
    expect(face(0)[0]).toBe(0);
    expect(face(0)[1]).toBeGreaterThan(0);
    expect(face(90)[0]).toBeLessThan(0);
    expect(face(90)[1]).toBe(0);
    expect(face(180)[1]).toBeLessThan(0);
    expect(face(270)[0]).toBeGreaterThan(0);
  });

  it("is as wide as the bar is deep, and on an edge as tall", () => {
    const extent = (angle: number) => {
      const xs = sectionOf(rect, angle).corners!.map((p) => p[0]);
      const ys = sectionOf(rect, angle).corners!.map((p) => p[1]);
      return (Math.max(...xs) - Math.min(...xs)) / (Math.max(...ys) - Math.min(...ys));
    };
    expect(extent(0)).toBeCloseTo(60 / 40, 2);
    expect(extent(90)).toBeCloseTo(40 / 60, 2);
    expect(extent(180)).toBeCloseTo(60 / 40, 2);
  });

  it("has its corners on the circle swept, and the tool above it", () => {
    for (const angle of [0, 90, 180, 270]) {
      const s = sectionOf(rect, angle);
      for (const [x, y] of s.corners!) expect(Math.hypot(x - cx, y - cy)).toBeCloseTo(s.swept, 1);
      expect(s.toolBottom).toBeLessThan(cy - s.swept);
      expect(s.chuck).toBeGreaterThan(s.swept);
    }
  });
});

describe("the picture of a round bar's section", () => {
  const round: SectionSizes = { bar: "round", width: 50, thickness: 50, swept: 50 };
  it("marks where the top was", () => {
    const at = (angle: number) => {
      const s = sectionOf(round, angle);
      return [Math.round(s.round!.dot[0] - cx), Math.round(cy - s.round!.dot[1])];
    };
    const r = Math.round(sectionOf(round, 0).round!.r);
    expect(at(0)).toEqual([0, r]);
    expect(at(90)).toEqual([-r, 0]);
    expect(at(180)).toEqual([0, -r]);
    expect(at(270)).toEqual([r, 0]);
    expect(sectionOf(round, 0).corners).toBeNull();
  });
});

describe("the facts of a turn on the axis", () => {
  it("says what is up in the mockup's words", () => {
    expect([0, 90, 180, 270].map((a) => upWords(a, "rectangular"))).toEqual(["the face first up, as it first lay", "the back face", "the face first underneath", "the front face"]);
    expect([0, 90].map((a) => upWords(a, "round"))).toEqual(["as it first lay", "turned to 90°"]);
  });

  it("lists who does it, what is up, how it lies and where the tool travels", () => {
    expect(axisFacts(90, "rectangular", [200, 40, 60], true, false)).toEqual([
      { label: "Done", text: "by the machine, in the file" },
      { label: "Up", text: "the back face" },
      { label: "As it lies", text: "200 long, 40 wide, 60 tall" },
      { label: "Tool travels", text: "above the bar's circle, the chuck and the tailstock" },
    ]);
    expect(axisFacts(90, "rectangular", null, false, false).map((f) => f.label)).toEqual(["Done", "Up", "Tool travels"]);
    expect(axisFacts(90, "rectangular", null, false, false)[2].text).toBe("above the bar's circle and the chuck");
  });

  it("says what the tool travels above by what holds the far end", () => {
    const travels = (tailstock: boolean, farEnd: "tailstock" | "chuck" | "none") => axisFacts(90, "rectangular", null, tailstock, false, farEnd)[2].text;
    expect(travels(true, "chuck")).toBe("above the bar's circle and both chucks");
    expect(travels(false, "chuck")).toBe("above the bar's circle and the chuck");
    expect(travels(true, "none")).toBe("above the bar's circle and the chuck");
  });

  it("says a round bar's length and how far across it is, at a quarter angle and at a slant", () => {
    for (const angle of [90, 30]) expect(axisFacts(angle, "round", [200, 50, 50], true, false)[2]).toEqual({ label: "As it lies", text: "200 long, 50 across" });
  });

  it("says only who does a suppressed turn", () => {
    expect(axisFacts(90, "round", [200, 50, 50], true, true)).toEqual([{ label: "Done", text: "by the machine, in the file" }]);
  });
});
