// Pictures for an agent, which cannot look at the screen: the drawing with
// each shape's id on it, and the stock seen from above with its depths shaded.
// Both are made from the data, not taken from the screen, so they come out
// the same whatever the page is showing, and in a tab that is hidden.

import type { Project, ToolLists } from "../core/types";
import { isHole } from "../components/holes";
import { isInlay, regionOwners, stepColor, stockColor } from "../state/model";
import { againstColour, againstColours, blendHex, thinAgainst, type AgainstKind } from "../components/against";
import { inkOn } from "../util/colour";
import { faceOfShape, isEdgeShape, isUnderside } from "../model/shapeFaces";

const round = (n: number) => n.toFixed(2);

/** The inks of the shapes' ids: the one that stands out more on what they lie on is taken. */
const INK_DARK = "#2b2114";
const INK_LIGHT = "#f6ecd8";

/** The drawing as an SVG `width` pixels wide: the stock in its colour, every shape in its inlay's colour, and each shape's id. */
export function drawingSvg(project: Project, width: number, lists: ToolLists): { svg: string; width: number; height: number } {
  const design = project.design;
  if (!design) throw new Error("The project has no drawing.");
  // Shapes may lie outside the stock: the picture takes in both.
  let [x0, y0, x1, y1] = [0, 0, design.width, design.height];
  const boxes = new Map<number, [number, number, number, number]>();
  // A part's edge shapes lie on their edge's page, in that page's frame: not on this drawing, and not in its bounds.
  // Nor do the shapes seen with the bar turned to an angle: they lie on their direction's page.
  const onPage = design.regions.filter((r) => !isEdgeShape(r.feature) && !(r.feature && faceOfShape(r.feature) === null));
  const edgeShapes = design.regions.filter((r) => isEdgeShape(r.feature)).length;
  for (const r of onPage) {
    const box: [number, number, number, number] = [Infinity, Infinity, -Infinity, -Infinity];
    for (const [x, y] of r.outer) {
      box[0] = Math.min(box[0], x);
      box[1] = Math.min(box[1], y);
      box[2] = Math.max(box[2], x);
      box[3] = Math.max(box[3], y);
    }
    boxes.set(r.id, box);
    [x0, y0, x1, y1] = [Math.min(x0, box[0]), Math.min(y0, box[1]), Math.max(x1, box[2]), Math.max(y1, box[3])];
  }
  const pad = 28;
  const s = (width - 2 * pad) / Math.max(x1 - x0, 1e-6);
  const height = Math.ceil((y1 - y0) * s + 2 * pad + 22);
  const px = (x: number) => round(pad + (x - x0) * s);
  // The drawing's Y points up, the picture's down.
  const py = (y: number) => round(pad + 22 + (y1 - y) * s);
  const run = (ring: [number, number][]) => ring.map(([x, y], i) => `${i === 0 ? "M" : "L"}${px(x)} ${py(y)}`).join("");
  const path = (ring: [number, number][]) => run(ring) + "Z";

  const owners = regionOwners(project.steps);
  const stock = stockColor(project, lists);
  const area = (id: number) => {
    const b = boxes.get(id)!;
    return (b[2] - b[0]) * (b[3] - b[1]);
  };
  // Large shapes first, so that what lies inside one is drawn over it.
  const regions = [...onPage].sort((a, b) => area(b.id) - area(a.id));
  const shapes = regions
    .map((r) => {
      const owner = owners.get(r.id);
      // The part's face first underneath, as the page draws it: dashed, where it lies, with nothing filled.
      if (isUnderside(r.feature)) return `<path d="${[r.outer, ...r.holes].map(path).join("")}" fill="none" stroke="#5b4a8a" stroke-width="1.2" stroke-dasharray="5 3" fill-rule="evenodd"/>`;
      // An open line is a stroke, from end to end: nothing closes it and nothing fills it.
      if (r.open) return `<path d="${run(r.outer)}" fill="none" stroke="#2b2114" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"/>`;
      const fill = owner && isInlay(owner.task) ? stepColor(owner, project.steps) : "#ffffff";
      return `<path d="${[r.outer, ...r.holes].map(path).join("")}" fill="${fill}" fill-opacity="${owner ? 1 : 0.35}" fill-rule="evenodd" stroke="#2b2114" stroke-width="1.2"/>`;
    })
    .join("");
  const labels = regions
    .map((r) => {
      const b = boxes.get(r.id)!;
      const owner = owners.get(r.id);
      const below = isUnderside(r.feature);
      const ink = below ? "#5b4a8a" : inkOn(owner && isInlay(owner.task) ? stepColor(owner, project.steps) : stock, INK_DARK, INK_LIGHT);
      const size = Math.max(10, Math.min(18, Math.min(b[2] - b[0], b[3] - b[1]) * s * 0.5));
      return `<text x="${px((b[0] + b[2]) / 2)}" y="${py((b[1] + b[3]) / 2)}" font-size="${round(size)}" fill="${ink}" text-anchor="middle" dominant-baseline="central" font-weight="600">${below ? "↓" : ""}${r.id}</text>`;
    })
    .join("");
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" font-family="system-ui, sans-serif">` +
    `<rect width="${width}" height="${height}" fill="#f4f1ea"/>` +
    `<text x="${pad}" y="20" font-size="13" fill="#2b2114">Stock ${round(design.width)} × ${round(design.height)} mm, origin at its lower left. Numbers are shape ids${design.regions.some((r) => isUnderside(r.feature)) ? "; dashed ↓ ones are of the part's face first underneath, where they lie, for steps cut from the side that has it up" : ""}${edgeShapes > 0 ? `. ${edgeShapes} shape${edgeShapes === 1 ? "" : "s"} of the part's edges ${edgeShapes === 1 ? "is" : "are"} not drawn: they lie on their edge's page, not on this one` : ""}.</text>` +
    `<rect x="${px(0)}" y="${py(design.height)}" width="${round(design.width * s)}" height="${round(design.height * s)}" fill="${stock}" stroke="#2b2114" stroke-width="1.5"/>` +
    shapes +
    labels +
    `</svg>`;
  return { svg, width, height };
}

/** An SVG as a PNG, base64. */
export async function svgToPng(svg: string, width: number, height: number): Promise<string> {
  const image = new Image();
  image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("This browser gave no canvas to draw on.");
  ctx.drawImage(image, 0, 0, width, height);
  return canvas.toDataURL("image/png").split(",")[1];
}

function rgb(color: string): [number, number, number] {
  const n = parseInt(color.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export interface Relief {
  nx: number;
  ny: number;
  cell: number;
  /** Height per cell, 0 at the uncut top, row by row from Y = 0. */
  heights: Float32Array;
  /** Whose each cell is, the stock's or a glued-in inlay's: an index into `colors`. Absent: all the first, the stock's. */
  owners?: Uint8Array;
  colors: string[];
  thickness: number;
  /** The difference from the parts, per cell as the heights are: laid over the stock in the page's own colours. */
  against?: { diff: Float32Array; bits?: Uint8Array; smallest: number };
}

const hex2 = (n: number) => Math.max(0, Math.min(255, Math.round(n))).toString(16).padStart(2, "0");
const hexOf = (c: [number, number, number]) => `#${hex2(c[0])}${hex2(c[1])}${hex2(c[2])}`;

/**
 * Lays the difference over a picture already drawn, `data` being its RGBA pixels, `width` × `height`, the top row the far edge. The
 * difference is thinned to the picture's size as the 3D view thins its own, the worst of a block (a cut into a part wins), so that
 * a single cell is not washed into the stock by smoothing; a pixel it colours is opaque, also where the stock is cut right through
 * there (then over `holeBase`), since a fault in a hole is the one to see. `holeBase` is the stock's colour, which the colours of
 * the difference are chosen for.
 */
export function overlayAgainst(
  data: Uint8ClampedArray,
  width: number,
  height: number,
  against: { diff: ArrayLike<number>; bits?: ArrayLike<number>; smallest: number },
  nx: number,
  ny: number,
  holeBase: [number, number, number],
): void {
  const map = thinAgainst(against.diff, against.bits, nx, ny, width < nx || height < ny ? Math.ceil(Math.max(nx / width, ny / height)) : 1);
  if (!map) return;
  const stock = againstColours(hexOf(holeBase));
  for (let Y = 0; Y < height; Y++) {
    // The picture's top row is the far edge: the grid's highest row.
    const row = Math.min(map.dy - 1, Math.floor(((height - 1 - Y) * map.dy) / height));
    for (let X = 0; X < width; X++) {
      const k = row * map.dx + Math.min(map.dx - 1, Math.floor((X * map.dx) / width));
      const i = (Y * width + X) * 4;
      const clear = data[i + 3] === 0;
      if (!againstColour(map.diff[k], map.bits[k], against.smallest)) continue;
      const [r, g, b] = againstPixel(clear ? holeBase : [data[i], data[i + 1], data[i + 2]], map.diff[k], map.bits[k], against.smallest, stock);
      data[i] = r;
      data[i + 1] = g;
      data[i + 2] = b;
      data[i + 3] = 255;
    }
  }
}

/**
 * A pixel with the colour of a difference laid over it, as the stock's 3D view lays it over the stock (components/against.ts), in
 * the colours for a stock of `stock` (the usual ones without it); the pixel as it is where nothing is said.
 */
export function againstPixel(base: [number, number, number], diff: number | undefined, bits: number | undefined, smallest: number, stock?: string | Record<AgainstKind, string>): [number, number, number] {
  const said = againstColour(diff, bits, smallest, stock);
  if (!said) return base;
  const [r, g, b] = rgb(blendHex(hexOf(base), said.colour, said.mix));
  return [r, g, b];
}

/**
 * A board seen from above as a PNG, base64: each cell in its own colour, the stock's or a glued-in inlay's,
 * darker the deeper it is cut, lit from the upper left; clear where it is
 * cut right through. `lowest` is the deepest floor left, `through` whether
 * any of it is cut right through.
 */
export function reliefPng(
  relief: Relief,
  width: number,
): { data: string; width: number; height: number; lowest: number; highest: number; through: boolean } {
  const { nx, ny, cell, heights, owners, thickness } = relief;
  const colors = relief.colors.map(rgb);
  const small = document.createElement("canvas");
  small.width = nx;
  small.height = ny;
  const ctx = small.getContext("2d");
  if (!ctx) throw new Error("This browser gave no canvas to draw on.");
  const pixels = ctx.createImageData(nx, ny);
  const at = (x: number, y: number) => {
    const h = heights[Math.max(0, Math.min(ny - 1, y)) * nx + Math.max(0, Math.min(nx - 1, x))];
    return Number.isFinite(h) ? h : 0;
  };
  const { lowest, highest, through } = reliefRange(heights, thickness);
  // The deepest cut is the darkest, however shallow it is on a thick board.
  const deepest = Math.max(-lowest, Math.min(thickness, 0.5), 1e-6);
  for (let y = 0; y < ny; y++) {
    for (let x = 0; x < nx; x++) {
      const h = at(x, y);
      // The slope, for the light: from the upper left, as on a map.
      const gx = (at(x + 1, y) - at(x - 1, y)) / (2 * cell);
      const gy = (at(x, y + 1) - at(x, y - 1)) / (2 * cell);
      const length = Math.hypot(gx, gy, 1);
      const lit = (gx * 0.41 - gy * 0.41 + 0.82) / length;
      const depth = Math.max(0, Math.min(1, -h / deepest));
      const shade = (1 - 0.4 * depth) * (0.45 + 0.67 * lit);
      const own = colors[owners?.[y * nx + x] ?? 0] ?? colors[0];
      const [r, g, b] = own;
      // The top row of the picture is the far edge of the board.
      const i = ((ny - 1 - y) * nx + x) * 4;
      const lit0: [number, number, number] = [Math.max(0, Math.min(255, r * shade)), Math.max(0, Math.min(255, g * shade)), Math.max(0, Math.min(255, b * shade))];
      pixels.data[i] = lit0[0];
      pixels.data[i + 1] = lit0[1];
      pixels.data[i + 2] = lit0[2];
      pixels.data[i + 3] = isHole(h, thickness) ? 0 : 255;
    }
  }
  ctx.putImageData(pixels, 0, 0);
  const height = Math.max(1, Math.round((width * ny) / nx));
  const large = document.createElement("canvas");
  large.width = width;
  large.height = height;
  const out = large.getContext("2d");
  if (!out) throw new Error("This browser gave no canvas to draw on.");
  out.imageSmoothingEnabled = width < nx;
  out.drawImage(small, 0, 0, width, height);
  if (relief.against) {
    const picture = out.getImageData(0, 0, width, height);
    overlayAgainst(picture.data, width, height, relief.against, nx, ny, colors[0]);
    out.putImageData(picture, 0, 0);
  }
  return { data: large.toDataURL("image/png").split(",")[1], width, height, lowest, highest, through };
}

/** The deepest floor and the highest top of a board's cells, leaving out where it is cut right through; and whether any is. */
export function reliefRange(heights: Float32Array, thickness: number): { lowest: number; highest: number; through: boolean } {
  let lowest = 0;
  let highest = 0;
  let through = false;
  for (const h of heights) {
    if (!Number.isFinite(h)) continue;
    if (isHole(h, thickness)) {
      through = true;
      continue;
    }
    lowest = Math.min(lowest, h);
    highest = Math.max(highest, h);
  }
  return { lowest, highest, through };
}
