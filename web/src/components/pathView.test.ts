// The tool path of the 3D view as the ticks and the slider have it, on a view just made: the part's triangles come after the file,
// the view is made again with them, and the path has to be on it though no tick and no slider moved.
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import type { PocketPreview } from "../core/types";
import { PIECE } from "../model/pathLine";
import { buildPath, dressView, type ViewShown } from "./pathView";

// Three moves of one tool: from, to, rapid or not, the tool, the line of the file.
const path = [0, 0, 5, 1, 0, 5, 1, 1, 1, 1, 0, 5, 2, 0, -1, 0, 1, 2, 2, 0, -1, 3, 0, -1, 0, 1, 3];
const preview = { path, problems: [] } as unknown as PocketPreview;
const all: ViewShown = { showPath: true, showRapids: true, hideStock: false, moves: path.length / PIECE, marks: [] };

const made = () => ({ view: buildPath(preview, 100, "#dcbd8e", []), stock: new THREE.Group() });
const dressed = (over: Partial<ViewShown> = {}) => {
  const { view, stock } = made();
  const edges: unknown[] = [];
  dressView(view, stock, (marks) => edges.push(marks), path, { ...all, ...over });
  return { view, stock, edges };
};
const drawn = (view: ReturnType<typeof made>["view"]) => view.sets.map((set) => set.lines.geometry.drawRange.count);

describe("a 3D view made anew", () => {
  it("has its path hidden until it is dressed, and shown as ticked then", () => {
    expect(made().view.group.visible).toBe(false);
    const { view, stock } = dressed();
    expect(view.group.visible).toBe(true);
    expect(stock.visible).toBe(true);
    expect(drawn(view)).toEqual([4, 2]);
    expect(view.marker.visible).toBe(false);
  });

  it("keeps the stock hidden, the moves in the air off, the slider's place and the lines to the edges", () => {
    const marks = [{ a: [0, 0, 0], b: [1, 0, 0], text: "1" }] as unknown as ViewShown["marks"];
    const { view, stock, edges } = dressed({ hideStock: true, showRapids: false, moves: 2, marks });
    expect(stock.visible).toBe(false);
    expect(view.sets.map((set) => set.lines.visible)).toEqual([true, false]);
    expect(drawn(view)).toEqual([2, 2]);
    expect(view.marker.visible).toBe(true);
    expect(view.marker.position.toArray()).toEqual([2, 0, -1]);
    expect(edges).toEqual([marks]);
  });

  it("has no marker where the mill itself is drawn, and has it again with the mill hidden", () => {
    expect(dressed({ moves: 2, mill: true }).view.marker.visible).toBe(false);
    expect(dressed({ moves: 2, mill: false }).view.marker.visible).toBe(true);
  });

  it("hides the stock whether or not the path is shown", () => {
    const { view, stock } = dressed({ showPath: false, hideStock: true });
    expect(view.group.visible).toBe(false);
    expect(stock.visible).toBe(false);
    expect(dressed({ showPath: false }).stock.visible).toBe(true);
    expect(dressed({ hideStock: true }).stock.visible).toBe(false);
  });
});
