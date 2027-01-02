// The row and the dashed shape of the modes that add a cuboid or a cylinder, rendered to text.

import { describe, expect, it, vi } from "vitest";

vi.mock("../../core/client", () => ({ core: {} }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Ghost } from "../../model/madeGhost";
import type { MadeShape } from "../../model/madeShape";
import { MODES } from "../modes";
import { Ghost2D } from "./Ghost2D";
import { MadeRow } from "./MadeRow";
import { looksOf } from "./mode";
import { ghostGeometry } from "./scene3d";
import type { Made } from "./useMade";

const ghost = (more: Partial<Ghost> = {}): Ghost =>
  ({ placed: { id: 1, fingerprint: "", name: "Cuboid 1", up: "+z", at: [10, 20], size: [40, 30, 20] }, room: true, lying: false, round: false, ...more }) as Ghost;
const made = (more: Partial<Made> = {}): Made => {
  const shape: MadeShape = { kind: "cuboid", width: 40, height: 30, tall: 20 };
  return { kind: "cuboid", on: true, shape, fault: null, adding: false, thickness: 20, ghost: ghost(), type: () => undefined, add: () => undefined, ...more };
};
const row = (one: Made) => renderToStaticMarkup(<MadeRow made={one} />);
const picture = (one: Ghost | null) => renderToStaticMarkup(<svg>{<Ghost2D ghost={one} height={100} />}</svg>);

describe("the row of a shape being added", () => {
  it("has the name, the sizes, Add and how to leave", () => {
    const html = row(made());
    expect(html).toContain("<strong>Cuboid</strong>");
    expect([...html.matchAll(/<label[^>]*>([^<]*)<\/label>/g)].map((m) => m[1])).toEqual(["W", "H", "Tall"]);
    expect(html).toMatch(/<button type="submit" class="primary" title="Adds the cuboid as a 3D part">Add<\/button>/);
    expect(html).toContain("Esc: done.");
    expect(html).not.toContain('role="status"');
    const round = row(made({ kind: "cylinder", shape: { kind: "cylinder", diameter: 30, tall: 20 } }));
    expect([...round.matchAll(/<label[^>]*>([^<]*)<\/label>/g)].map((m) => m[1])).toEqual(["Diameter", "Tall"]);
  });

  it("has Add off with why for sizes that are none and while one is added", () => {
    const bad = row(made({ fault: "Width must be at least 0.1 mm.", ghost: null }));
    expect(bad).toMatch(/<button type="submit"[^>]*disabled="" title="Width must be at least 0.1 mm."/);
    expect(bad).toContain('<span class="made-says" role="status">Width must be at least 0.1 mm.</span>');
    expect(row(made({ adding: true }))).toMatch(/disabled="" title="Being added"/);
  });

  it("says that the shape does not fit", () => {
    expect(row(made({ thickness: 12 }))).toContain("20 mm tall, the stock is 12 mm thick: it does not fit.");
  });
});

describe("the dashed shape", () => {
  it("is a rectangle, a circle, or for a lying cylinder a rectangle with its axis", () => {
    expect(picture(ghost())).toContain('<rect class="made-ghost" x="10" y="50" width="40" height="30"');
    expect(picture(ghost({ round: true }))).toContain('<ellipse class="made-ghost" cx="30" cy="65" rx="20" ry="15"');
    expect(picture(ghost({ round: true, lying: true }))).toMatch(/<rect[^>]*><\/rect><line/);
    expect(picture(null)).toBe("<svg></svg>");
  });

  it("stands on the stock's bottom in 3D, and a cylinder lies along X", () => {
    const box = (one: Ghost) => {
      const geometry = ghostGeometry(one);
      geometry.computeBoundingBox();
      const { min, max } = geometry.boundingBox!;
      return [...min.toArray(), ...max.toArray()].map((v) => Math.round(v * 100) / 100);
    };
    expect(box(ghost())).toEqual([10, 20, 0, 50, 50, 20]);
    const placed = { ...ghost().placed, size: [30, 30, 50] as [number, number, number] };
    expect(box(ghost({ placed, round: true }))).toEqual([10, 20, 0, 40, 50, 50]);
    const lying = { ...ghost().placed, size: [50, 30, 30] as [number, number, number] };
    expect(box(ghost({ placed: lying, round: true, lying: true }))).toEqual([10, 20, 0, 60, 50, 30]);
    // On a bar's axis it is off the bottom.
    expect(box(ghost({ placed: { ...lying, lift: 15 }, round: true, lying: true }))).toEqual([10, 20, 15, 60, 50, 45]);
  });

  it("draws the 3D view anew as the sizes are typed, and when the mode comes and goes", () => {
    const wider = ghost({ placed: { ...ghost().placed, size: [41, 30, 20] } });
    expect(looksOf(made({ ghost: wider }))).not.toBe(looksOf(made()));
    expect(looksOf(made({ on: false }))).not.toBe(looksOf(made()));
  });

  it("belongs to modes with no letter, never greyed", () => {
    expect(MODES.slice(0, 2).map((mode) => [mode.title, mode.group, mode.key])).toEqual([
      ["Add: Cuboid", "Add", undefined],
      ["Add: Cylinder", "Add", undefined],
    ]);
  });
});
