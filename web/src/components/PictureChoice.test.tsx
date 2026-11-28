// A choice by pictures, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { CONTOUR_PICTURES, PictureChoice } from "./PictureChoice";
import { contourSides } from "../state/model";

const sides = (onlyLines: boolean, value: "outside" | "inside" | "on") =>
  renderToStaticMarkup(
    <PictureChoice label="The tool runs" value={value} onChange={() => {}} options={contourSides(onlyLines).map((o) => ({ ...o, picture: CONTOUR_PICTURES[o.value] }))} />,
  );

/** The buttons of the choice, each as its opening tag. */
const buttons = (html: string) => [...html.matchAll(/<button[^>]*>/g)].map((m) => m[0]);

describe("the side a contour's tool runs on", () => {
  it("is one of three for shapes, each to be had", () => {
    expect(contourSides(false)).toEqual([
      { value: "outside", label: "Outside the shapes" },
      { value: "inside", label: "Inside the shapes" },
      { value: "on", label: "On the line" },
    ]);
    const all = buttons(sides(false, "inside"));
    expect(all).toHaveLength(3);
    for (const button of all) {
      expect(button).not.toContain("aria-disabled");
      expect(button).not.toContain("title=");
    }
    expect(all.map((b) => b.includes('aria-checked="true"'))).toEqual([false, true, false]);
  });

  it("shows all three with an open line among the shapes, outside and inside greyed out and saying why", () => {
    const why = "An open line is among the shapes: it has no inside and no outside.";
    expect(contourSides(true).map((o) => o.off)).toEqual([why, why, undefined]);
    const all = buttons(sides(true, "on"));
    expect(all).toHaveLength(3);
    for (const button of all.slice(0, 2)) {
      expect(button).toContain('aria-disabled="true"');
      expect(button).toContain(`title="${why}"`);
      // Greyed out by its state, not disabled: a disabled button would show no tooltip.
      expect(button).not.toMatch(/\sdisabled(=|\s|>)/);
    }
    expect(all[2]).not.toContain("aria-disabled");
    expect(all.map((b) => b.includes('aria-checked="true"'))).toEqual([false, false, true]);
  });
});
