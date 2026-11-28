// The drilling's picture, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { Tool } from "../core/types";
import { DrillDiagram } from "./DrillDiagram";

const drill = (diameter: number, tipAngle?: number) => ({ id: "d", name: "Drill", kind: "drill", diameter, tipAngle }) as Tool;

const picture = (tool: Tool, depth: number | null, start = 0, thickness = 10, fullWidth = false) =>
  renderToStaticMarkup(<DrillDiagram tool={tool} depth={depth} fullWidth={fullWidth} start={start} thickness={thickness} throughCut={0.2} hot={null} blocked={false} />);

/** Every number an attribute of the picture holds. */
const numbers = (svg: string) => [...svg.matchAll(/ (?:x|y|width|height)="([^"]*)"/g)].map((m) => Number(m[1]));

describe("the picture of a drilled hole", () => {
  it("gives the drill's width, its point and the depths of a hole to a depth", () => {
    const svg = picture(drill(3, 118), 5);
    expect(svg).toContain("Ø3");
    expect(svg).toContain("5 deep");
    expect(svg).toContain("point 0.9");
    expect(svg).toContain("full 4.1");
    // The numbers are on the picture: nothing is said beside it.
    expect(svg).not.toContain("figcaption");
    expect(svg).not.toContain("dr-spoil");
  });

  it("shows the stock and the spoilboard under a hole right through", () => {
    const svg = picture(drill(3, 118), null);
    expect(svg).toContain("11.1 deep");
    expect(svg).toContain("stock 10");
    expect(svg).toContain("dr-spoil");
    expect(svg).not.toContain("figcaption");
  });

  it("marks the wood that must be gone above a start depth, and says when a hole never gets its width", () => {
    // A hole that starts below the surface: where it starts, how deep the hole itself is, and how deep its tip lies from the surface.
    const lowered = picture(drill(3, 118), 6, 3);
    expect(lowered).toContain("3 start");
    expect(lowered).toContain("3 hole");
    expect(lowered).toContain(">6<");
    expect(lowered).not.toContain("6 deep");
    expect(lowered).toContain("ch-gone");
    // With the depth given for the full width, the hole is deeper by the point.
    const seated = picture(drill(3, 120), 15, 5, 20, true);
    expect(seated).toContain("5 start");
    expect(seated).toContain("10.87 hole");
    expect(seated).toContain(">15.87<");
    expect(seated).toContain("full 15");
    // From the surface there is one depth, and no hole apart from it.
    expect(picture(drill(3, 118), 6)).toContain("6 deep");
    expect(picture(drill(3, 118), 6)).not.toContain(" hole</text>");
    const shallow = picture(drill(6, 118), 1);
    expect(shallow).toContain("The point is 1.8 mm long: this hole never gets as wide as the drill.");
    expect(shallow).not.toContain("full ");
  });

  it("takes the point below a depth given for the full width", () => {
    const svg = picture(drill(3, 118), 5, 0, 10, true);
    expect(svg).toContain("5.9 deep");
    expect(svg).toContain("full 5");
    expect(svg).toContain("point 0.9");
  });

  it("draws an end mill's hole with a flat floor and no point", () => {
    const mill = { id: "m", name: "Mill", kind: "flat_end", diameter: 3.175 } as Tool;
    const svg = picture(mill, 3);
    expect(svg).toContain("Ø3.175");
    expect(svg).toContain("3 deep");
    expect(svg).not.toContain("point");
    expect(svg).not.toContain("full ");
    expect(svg).not.toContain("figcaption");
    expect(picture(mill, null)).toContain("10.2 deep");
  });

  it("marks where the cutting edges end in a hole deeper than they reach", () => {
    const long = { ...drill(3, 118), fluteLength: 12 } as Tool;
    const short = { ...drill(3, 118), fluteLength: 4 } as Tool;
    expect(picture(long, 5)).not.toContain("dr-short");
    expect(picture(short, 5)).toContain("dr-short");
    expect(picture(short, 4)).not.toContain("dr-short");
    // Not in a hole that starts low enough for them to reach what is left to drill.
    expect(picture(short, 5, 1)).not.toContain("dr-short");
    expect(picture(short, 5, 0.5)).toContain("dr-short");
  });

  it("keeps its labels on the picture beside a wide, shallow hole", () => {
    /** Each label with where it starts and ends, by about 6.3 units a letter, and its height. */
    const labels = (svg: string) =>
      [...svg.matchAll(/<text x="([^"]+)" y="([^"]+)"(?: text-anchor="(\w+)")?>([^<]*)<\/text>/g)].map(([, x, y, anchor, text]) => {
        const width = text.length * 6.3;
        const left = anchor === "end" ? Number(x) - width : anchor === "middle" ? Number(x) - width / 2 : Number(x);
        return { text, left, right: left + width, y: Number(y) };
      });
    const mill = (diameter: number) => ({ id: "m", name: "Mill", kind: "flat_end", diameter }) as Tool;
    const cases: [Tool, number | null, number, number, boolean][] = [
      [drill(12, 118), 1, 0.5, 3, false],
      [mill(12), null, 0, 12, false],
      [mill(6), null, 0, 12.5, false],
      [drill(3.175, 118), 0.5, 0.5, 3, true],
      [drill(12, 118), 19.05, 0, 30, true],
      [drill(3, 118), 15, 5, 20, true],
    ];
    for (const [tool, depth, start, thickness, fullWidth] of cases) {
      const svg = picture(tool, depth, start, thickness, fullWidth);
      const where = `Ø${tool.diameter} depth ${depth} start ${start} stock ${thickness}`;
      const height = Number(/viewBox="0 0 320 ([^"]+)"/.exec(svg)?.[1]);
      const all = labels(svg);
      expect(all.length, where).toBeGreaterThan(1);
      for (const label of all) {
        expect(label.left, `${where}: "${label.text}"`).toBeGreaterThanOrEqual(0);
        expect(label.right, `${where}: "${label.text}"`).toBeLessThanOrEqual(320);
        expect(label.y, `${where}: "${label.text}"`).toBeLessThanOrEqual(height - 3);
      }
      // No two on one line run into each other.
      for (const a of all) for (const b of all) if (a !== b && Math.abs(a.y - b.y) < 9) expect(a.right <= b.left || b.right <= a.left, `${where}: "${a.text}" and "${b.text}"`).toBe(true);
    }
    // Where the word does not fit, the number stands alone.
    expect(picture(mill(12), null, 0, 12)).not.toContain("stock");
    expect(picture(mill(12), null, 0, 12)).toContain(">12<");
    expect(picture(drill(3, 118), null, 0, 12)).toContain("stock 12");
  });

  it("stays within itself for any drill a tool list can hold, and draws nothing for a point no drill has", () => {
    for (const diameter of [0.1, 3, 40]) {
      for (const angle of [undefined, 10, 60, 118, 179]) {
        for (const depth of [null, 0.01, 0.5, 5, 18, 100]) {
          for (const start of [0, 2, 18, -3]) {
            for (const thickness of [0.5, 18, 200]) {
              const svg = picture(drill(diameter, angle), depth, start, thickness);
              const where = `Ø${diameter} ${angle}° depth ${depth} start ${start} stock ${thickness}`;
              expect(svg, where).not.toMatch(/NaN|Infinity|undefined/);
              if (svg === "") continue;
              const height = Number(/viewBox="0 0 320 ([^"]+)"/.exec(svg)?.[1]);
              expect(height, where).toBeGreaterThan(0);
              for (const n of numbers(svg)) {
                expect(n, where).toBeGreaterThanOrEqual(0);
                expect(n, where).toBeLessThanOrEqual(Math.max(320, height));
              }
            }
          }
        }
      }
    }
    // A point angle of 0 or 1° makes a point without end: nothing is drawn.
    expect(picture(drill(3, 0), 5)).toBe("");
    expect(picture(drill(3, 1), 5)).toBe("");
    expect(picture(drill(3, Number.NaN), null)).toBe("");
    expect(picture(drill(0, 118), 5)).toBe("");
  });
});
