// The picture of a V-bit's line, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { Tool } from "../core/types";
import { GrooveDiagram } from "./GrooveDiagram";

const vbit = (tipAngle: number, diameter = 12, tipDiameter = 0.1, fluteLength?: number) => ({ id: "v", name: "V", kind: "v_bit", diameter, tipAngle, tipDiameter, fluteLength }) as Tool;

const picture = (bit: Tool, depth: number, start = 0, thickness = 10, blocked = false) =>
  renderToStaticMarkup(<GrooveDiagram bit={bit} depth={depth} start={start} thickness={thickness} hot={null} blocked={blocked} />);

/** Every number an attribute of the picture holds. */
const numbers = (svg: string) => [...svg.matchAll(/ (?:x|y|width|height)="([^"]*)"/g)].map((m) => Number(m[1]));

describe("the picture of a V-bit's line", () => {
  it("gives the line's width and its depth", () => {
    const svg = picture(vbit(60), 2);
    // The tip's 0.1 and twice 2 mm of a 30° slope.
    expect(svg).toContain("2.41 wide");
    expect(svg).toContain("2 deep");
    expect(svg).not.toContain("figcaption");
    expect(svg).not.toContain("ch-gone");
    expect(svg).not.toContain("dr-short");
  });

  it("is as wide as the bit is where the cut starts, below the surface", () => {
    const svg = picture(vbit(90, 12, 0), 3, 1);
    expect(svg).toContain("4 wide");
    expect(svg).toContain("1 start");
    expect(svg).toContain("2 cut");
    expect(svg).toContain(">3<");
    expect(svg).not.toContain("3 deep");
    expect(svg).toContain("ch-gone");
  });

  it("marks where the cutting edges end in a line deeper than they reach", () => {
    // A cone 1.45 mm of slope high at 30° a side: 2.51 mm.
    expect(picture(vbit(60, 3), 2.5)).not.toContain("dr-short");
    expect(picture(vbit(60, 3), 3)).toContain("dr-short");
    expect(picture(vbit(60, 12, 0.1, 1.5), 2)).toContain("dr-short");
    expect(picture(vbit(60), 2, 0, 10, true)).toContain("diagram blocked");
  });

  it("stays within itself for any bit and depth, and draws nothing it cannot draw to scale", () => {
    for (const angle of [10, 30, 60, 90, 120, 150])
      for (const depth of [0.05, 0.3, 1, 4, 12])
        for (const start of [0, 0.5, 3])
          for (const diameter of [0.5, 3.175, 6, 32]) {
            const svg = picture(vbit(angle, diameter), depth, start, 15);
            const where = `${angle}° Ø${diameter} depth ${depth} start ${start}`;
            if (start >= depth) {
              expect(svg, where).toBe("");
              continue;
            }
            const height = Number(/viewBox="0 0 320 ([^"]+)"/.exec(svg)?.[1]);
            expect(Number.isFinite(height) && height > 0, where).toBe(true);
            expect(numbers(svg).length, where).toBeGreaterThan(4);
            expect([...svg.matchAll(/<text /g)].length, where).toBeGreaterThanOrEqual(2);
            for (const n of numbers(svg)) expect(Number.isFinite(n), where).toBe(true);
            expect(svg, where).not.toContain("NaN");
            for (const [, y] of svg.matchAll(/<text x="[^"]+" y="([^"]+)"/g)) expect(Number(y), where).toBeLessThanOrEqual(height - 3);
          }
    expect(picture(vbit(0), 2)).toBe("");
    expect(picture(vbit(60), 0)).toBe("");
    expect(picture({ ...vbit(60), tipAngle: undefined } as Tool, 2)).toContain("4.1 wide");
  });
});
