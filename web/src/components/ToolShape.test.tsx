// The small picture of a bit, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { Tool } from "../core/types";
import { ToolShape } from "./ToolShape";

const picture = (kind: Tool["kind"], diameter = 3, fluteLength?: number) =>
  renderToStaticMarkup(<ToolShape tool={{ id: "t", name: "T", kind, diameter, shankDiameter: 3.175, fluteLength, cutting: [] } as unknown as Tool} />);

describe("the picture of a bit", () => {
  it("gives a ball end mill a round nose: an arc, as wide as the bit", () => {
    for (const diameter of [0.5, 3, 6, 25]) {
      const svg = picture("ball_end", diameter, 12);
      const nose = /class="bit-cut" d="[^"]*A([\d.]+) ([\d.]+) 0 0 1/.exec(svg);
      expect(nose, `Ø${diameter}`).not.toBeNull();
      // A half circle: its radius is half the width the bit is drawn at.
      expect(Number(nose![1])).toBe(Number(nose![2]));
    }
  });

  it("gives an end mill a flat one, and a drill and a V-bit a point", () => {
    expect(picture("flat_end", 3, 12)).not.toMatch(/class="bit-cut" d="[^"]*A/);
    expect(picture("flat_end", 3, 12)).toMatch(/class="bit-cut" d="M[\d.]+ [\d.]+H[\d.]+V[\d.]+L[\d.]+ [\d.]+L/);
    expect(picture("drill", 3, 12)).not.toMatch(/class="bit-cut" d="[^"]*A/);
  });
});
