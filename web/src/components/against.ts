// The stock's difference from the parts of the 3D models, as the stock's 3D view colours it. The core gives one number per
// cell (mm, positive for material left on a part, negative for a cut into it, NaN where nothing is said) and one byte of
// `AGAINST_BITS` (model/maps.ts); what is chosen here is what colour each is, how a large map is thinned for the screen,
// and what is said of the cell under the pointer. Nothing here touches the window.

import { AGAINST_BITS } from "../model/maps";
import { lab, labDistance, labOfLinear, linearRgb } from "../util/colour";

/** What a difference is, for its colour. */
export type AgainstKind =
  /** Material left on a level face. */
  | "left"
  /** Material left on a sloped or curved face: a pocket down to the part cuts it as stairs, and finishing to the model goes over those. */
  | "sloped"
  /** A cut into the part by a step tied to the model, by a Facing, or by no step known: a fault. */
  | "fault"
  /** A cut into the part by any other step on drawn shapes: meant, an inlay or an engraving over the part. */
  | "drawn";

/**
 * The colours, as #rrggbb. They are blended into the stock's colour at a strength, so that each is plainly seen on the stock and
 * on the same stock deep in a cut (`againstFit` measures it in Lab). They differ in lightness as well as hue: the blue is
 * dark, the violet light, the red middling and the yellow very light, so that those who cannot tell blue from violet or red
 * from yellow tell them by how light they are. The stock's view has one look in the light and the dark theme: the canvas is
 * the stock's, so these are the same in both. On a stock of a colour one of them is too near to, `againstColours` puts in a
 * stand-in for it.
 */
export const AGAINST_COLOURS: Record<AgainstKind, string> = {
  left: "#1450c0",
  sloped: "#c27ff5",
  fault: "#c81414",
  drawn: "#ffe600",
};

/** Most vertices per side of the displayed surface; finer maps are thinned for display only. */
export const MAX_DISPLAY = 600;

/** How many cells of the stock's grid are one cell of the surface drawn: the grid is thinned so that no side is over `MAX_DISPLAY`. The scene and the difference are thinned by this one. */
export function displayStep(nx: number, ny: number): number {
  return Math.max(1, Math.ceil(Math.max(nx, ny) / MAX_DISPLAY));
}

/** The smallest difference said when the project does not say, mm. */
export const SMALLEST = 0.05;

/** A smallest difference as it is to be used: a number above zero, else the usual. */
export function saidSmallest(smallest: unknown): number {
  return typeof smallest === "number" && Number.isFinite(smallest) && smallest > 0 ? smallest : SMALLEST;
}

/** A colour #rrggbb blended into the stock's colour, `mix` of it (0 to 1), as the scene does it: in linear light. Gives #rrggbb. */
export function blendHex(stock: string, colour: string, mix: number): string {
  const channel = (hex: string, i: number) => {
    const c = parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const out = [0, 1, 2].map((i) => {
    const a = channel(stock, i);
    const l = a + (channel(colour, i) - a) * mix;
    const s = l <= 0.0031308 ? l * 12.92 : 1.055 * l ** (1 / 2.4) - 0.055;
    return Math.round(Math.min(1, Math.max(0, s)) * 255)
      .toString(16)
      .padStart(2, "0");
  });
  return `#${out.join("")}`;
}

/** The difference at which a colour is at its full strength, mm, when the smallest said is under half of it. */
export const FULL_AT = 0.5;
/** How much of its colour the smallest difference said is given: enough that it is plainly seen on the stock. */
export const WEAKEST = 0.7;
/** Under this a difference is none: a number the core gave as nothing. */
const NONE = 1e-6;

/** Where a colour reaches its full strength: a fixed number, and twice the smallest said where that is larger. */
export function fullAt(smallest?: number | null): number {
  return Math.max(FULL_AT, saidSmallest(smallest) * 2);
}

/** What a difference is, from its number and its byte; null where nothing is said. A cut is by its step, material left by its face. */
export function kindOfDifference(diff: number | undefined, bits = 0): AgainstKind | null {
  if (diff === undefined || !(Math.abs(diff) > NONE)) return null;
  if (diff > 0) return bits & AGAINST_BITS.sloped ? "sloped" : "left";
  // A step tied to the model or a Facing (both marked `tied`) is a fault wherever it was made; a cut no step is known for is one too.
  if (bits & AGAINST_BITS.tied) return "fault";
  return bits & AGAINST_BITS.drawn ? "drawn" : "fault";
}

/** How strong a colour is for a difference: `WEAKEST` at the smallest said, 1 from `fullAt` on, and between them in a line. */
export function strength(size: number, smallest?: number | null): number {
  smallest = saidSmallest(smallest);
  const full = fullAt(smallest);
  if (!(full > smallest)) return 1;
  const t = Math.min(1, Math.max(0, (size - smallest) / (full - smallest)));
  return WEAKEST + (1 - WEAKEST) * t;
}

/**
 * The colour to blend into the stock for one cell, and how much of it (0 to 1); null where nothing is said, a number that is
 * missing or NaN, or a byte that is missing (then a cut is a fault, material left is on a level face). The colours are those
 * for a stock of `stock` (`againstColours`), the usual ones without it. In a loop over many cells, pass the colours
 * (`againstColours(stock)`, taken once) in place of the stock, so that each cell does no lookup.
 */
export function againstColour(
  diff: number | undefined,
  bits: number | undefined,
  smallest?: number | null,
  stock?: string | Record<AgainstKind, string>,
): { kind: AgainstKind; colour: string; mix: number } | null {
  const kind = kindOfDifference(diff, bits ?? 0);
  if (kind === null) return null;
  const colours = stock === undefined ? AGAINST_COLOURS : typeof stock === "string" ? againstColours(stock) : stock;
  return { kind, colour: colours[kind], mix: strength(Math.abs(diff as number), smallest) };
}

/** What the colours are held to on a stock, as ΔE in Lab: from the stock, from each other, and in lightness for the pairs one could take for each other. */
export const AGAINST_APART = { stock: 30, other: 20, yellowRed: 15, violetBlue: 8 } as const;
/** How much of the stock's colour is left deepest in a cut, in linear light, as the view shades it at most. */
export const DEEPEST = 0.45;
const KINDS: AgainstKind[] = ["left", "sloped", "fault", "drawn"];

/**
 * How well a set of colours does on a stock of `stock`: the least, over every check, of what it reaches over what it is held to
 * (`AGAINST_APART`). 1 or more where every check holds. Each colour is taken at the weakest and the full strength, blended into
 * the stock and into the stock as dark as it is deepest in a cut.
 */
export function againstFit(stock: string, colours: Record<AgainstKind, string>): number {
  const top = linearRgb(stock);
  const plain = lab(stock);
  const deep = labOfLinear(top.map((c) => c * DEEPEST));
  const seen = (kind: AgainstKind, mix: number) => labOfLinear(top.map((c, i) => c + (linearRgb(colours[kind])[i] - c) * mix));
  const mixes = [WEAKEST, 1];
  let worst = Infinity;
  for (const kind of KINDS) {
    for (const mix of mixes) {
      const at = seen(kind, mix);
      worst = Math.min(worst, labDistance(at, plain) / AGAINST_APART.stock, labDistance(at, deep) / AGAINST_APART.stock);
    }
  }
  for (const [i, a] of KINDS.entries()) {
    for (const b of KINDS.slice(i + 1)) {
      for (const ma of mixes) for (const mb of mixes) worst = Math.min(worst, labDistance(seen(a, ma), seen(b, mb)) / AGAINST_APART.other);
    }
  }
  for (const mix of mixes) {
    worst = Math.min(worst, Math.abs(seen("drawn", mix)[0] - seen("fault", mix)[0]) / AGAINST_APART.yellowRed);
    worst = Math.min(worst, Math.abs(seen("sloped", mix)[0] - seen("left", mix)[0]) / AGAINST_APART.violetBlue);
  }
  return worst;
}

/**
 * Each kind's usual colour first, then the ones that stand in for it on a stock too near to it: a teal and two blues for the
 * blue, a pink, a light cyan, a lilac and a strong violet for the violet, a pink, a maroon and an orange for the red, a green, white and an aqua
 * for the yellow.
 */
export const AGAINST_STAND_INS: Record<AgainstKind, readonly string[]> = {
  left: [AGAINST_COLOURS.left, "#008c8c", "#0a2a80", "#00b4ff", "#0d3aa8"],
  sloped: [AGAINST_COLOURS.sloped, "#ff8cc8", "#8ce6ff", "#e0b0ff", "#9b30ff"],
  fault: [AGAINST_COLOURS.fault, "#ff2a9a", "#5a0000", "#ff6a00"],
  drawn: [AGAINST_COLOURS.drawn, "#40ff70", "#ffffff", "#00ffd5"],
};

/** How many stocks' colours are kept: dragging a colour picker makes one key for each colour, and the oldest goes. */
export const CHOSEN_KEPT = 32;
const chosen = new Map<string, Record<AgainstKind, string>>();

/** How many stocks' colours are kept now. */
export function againstColoursKept(): number {
  return chosen.size;
}

/**
 * The colours of the differences on a stock of `stock`: the usual ones where they all hold there (`againstFit`), else, of the
 * sets made with stand-ins, one that holds with the fewest stand-ins, and where none holds, the one that comes nearest.
 */
export function againstColours(stock: string): Record<AgainstKind, string> {
  const key = stock.toLowerCase();
  const known = chosen.get(key);
  if (known) {
    // Used again: it is now the newest.
    chosen.delete(key);
    chosen.set(key, known);
    return known;
  }
  let best = { colours: AGAINST_COLOURS, fit: againstFit(key, AGAINST_COLOURS), stands: 0 };
  if (best.fit < 1) {
    const [lefts, slopeds, faults, drawns] = KINDS.map((kind) => AGAINST_STAND_INS[kind]);
    for (const [a, left] of lefts.entries())
      for (const [b, sloped] of slopeds.entries())
        for (const [c, fault] of faults.entries())
          for (const [d, drawn] of drawns.entries()) {
            const stands = [a, b, c, d].filter((n) => n > 0).length;
            if (stands === 0) continue;
            const colours = { left, sloped, fault, drawn };
            const fit = againstFit(key, colours);
            const better = fit >= 1 ? best.fit < 1 || stands < best.stands : best.fit < 1 && fit > best.fit;
            if (better) best = { colours, fit, stands };
          }
  }
  chosen.set(key, best.colours);
  if (chosen.size > CHOSEN_KEPT) chosen.delete(chosen.keys().next().value as string);
  return best.colours;
}

/** A map of differences as it is drawn: one number and one byte per vertex of the thinned surface. */
export interface AgainstMap {
  diff: Float32Array;
  bits: Uint8Array;
  dx: number;
  dy: number;
  /** How many cells of the snapshot's grid one cell of this map spans a side. */
  step: number;
}

/** Whether a cut with this byte is a fault (1) or one made by a drawn step (0). */
function faulty(bits: number): number {
  return bits & AGAINST_BITS.tied || !(bits & AGAINST_BITS.drawn) ? 1 : 0;
}

/**
 * The map thinned to `step` cells a side, as the heights are, the worst of each block as the core takes it: a cut into a part
 * wins over material left, a cut by a tied or unknown step over one by a drawn step, then the larger, and the byte is that cell's. A block with no difference said is NaN, and has the
 * "on a part" bit if any cell of it has. A missing byte is none. Differences that are missing or fewer than the grid give none.
 */
export function thinAgainst(diff: ArrayLike<number> | undefined, kinds: ArrayLike<number> | undefined, nx: number, ny: number, step: number): AgainstMap | null {
  if (!diff || diff.length < nx * ny) return null;
  step = Math.max(1, Math.floor(step));
  const dx = Math.ceil(nx / step);
  const dy = Math.ceil(ny / step);
  const out = new Float32Array(dx * dy).fill(NaN);
  const bits = new Uint8Array(dx * dy);
  const byteAt = (k: number) => (kinds && k < kinds.length ? kinds[k] : 0);
  for (let j = 0; j < dy; j++) {
    for (let i = 0; i < dx; i++) {
      let best = NaN;
      let bestBits = 0;
      let onPart = 0;
      for (let jj = j * step; jj < Math.min(ny, (j + 1) * step); jj++) {
        for (let ii = i * step; ii < Math.min(nx, (i + 1) * step); ii++) {
          const k = jj * nx + ii;
          onPart |= byteAt(k) & AGAINST_BITS.onPart;
          const d = diff[k];
          if (Number.isNaN(d)) continue;
          // A cut into a part wins over material left; among cuts one by a step tied to the model, or by none known, over one by a
          // drawn step, then the deeper; among material left, the more.
          const bytes = byteAt(k);
          const worse = Number.isNaN(best) || (d < 0 ? best >= 0 || faulty(bytes) > faulty(bestBits) || (faulty(bytes) === faulty(bestBits) && d < best) : best >= 0 && d > best);
          if (worse) {
            best = d;
            bestBits = bytes;
          }
        }
      }
      out[j * dx + i] = best;
      bits[j * dx + i] = Number.isNaN(best) ? onPart : bestBits | onPart;
    }
  }
  return { diff: out, bits, dx, dy, step };
}

/** The cell of a thinned map at a point of the stock, mm from its lower left corner; null outside it. `cell` is the snapshot's cell size. */
export function cellAt(map: AgainstMap, cell: number, x: number, y: number): { diff: number; bits: number } | null {
  const span = map.step * cell;
  if (!(span > 0) || !Number.isFinite(x) || !Number.isFinite(y)) return null;
  const i = Math.min(map.dx - 1, Math.max(0, Math.floor(x / span)));
  const j = Math.min(map.dy - 1, Math.max(0, Math.floor(y / span)));
  return { diff: map.diff[j * map.dx + i], bits: map.bits[j * map.dx + i] };
}

/**
 * The cell of a thinned map under a point of the scene, mm: the map's grid begins at `start` (where the core says, off the corner by
 * under half a cell after some turns), so the point is found on the grid as if it began at the corner. `x`, `y` are the scene's, as
 * the pointer's hit gives them; they are not moved twice, nor for a map whose grid begins at the corner (`start` missing or [0, 0]).
 */
export function cellUnder(map: AgainstMap, cell: number, start: readonly [number, number] | undefined, x: number, y: number): { diff: number; bits: number } | null {
  const [sx, sy] = start ?? [0, 0];
  return cellAt(map, cell, x - sx, y - sy);
}

/** A length in the legend and under the pointer: two decimals, and none that is not needed. */
function mm(size: number, plain = false): string {
  return plain ? String(Number(size.toFixed(2))) : size.toFixed(2);
}

/**
 * What is said under the pointer of the cell: "left 0.30 mm", "cut into 0.20 mm", with where it lies when that is on a slope
 * or a cut of a drawn step. "No difference" on a part where nothing is said; null off the parts.
 */
export function againstText(cell: { diff: number; bits: number } | null): string | null {
  if (!cell) return null;
  const kind = kindOfDifference(cell.diff, cell.bits);
  if (kind === null) return cell.bits & AGAINST_BITS.onPart ? "no difference" : null;
  // What rounds to nothing is said as smaller than the two decimals tell.
  const size = mm(Math.abs(cell.diff)) === "0.00" ? "under 0.01" : mm(Math.abs(cell.diff));
  // What stands between two cuts from the two sides is coloured as material left, and said apart so that it is not taken for
  // material no step has cut yet.
  if (kind === "left" && cell.bits & AGAINST_BITS.between) return `left between the sides ${size} mm`;
  if (kind === "left") return `material left ${size} mm`;
  if (kind === "sloped") return `material left on slopes ${size} mm`;
  if (kind === "drawn") return `cut as drawn ${size} mm`;
  return `cut into the part ${size} mm`;
}

/** The numbers at the ends of the scale in the legend, mm: the smallest said, and where the colour is at its full strength. */
export function legendSteps(smallest?: number | null): [number, number] {
  smallest = saidSmallest(smallest);
  return [smallest, fullAt(smallest)];
}

/** The legend's entries: the colour of each on a stock of `stock` (the usual ones without it), and the words. The scale's numbers are `legendSteps`. */
export function legendEntries(stock?: string): { kind: AgainstKind; colour: string; label: string }[] {
  const colours = stock === undefined ? AGAINST_COLOURS : againstColours(stock);
  return [
    { kind: "left", colour: colours.left, label: "Material left" },
    { kind: "sloped", colour: colours.sloped, label: "Material left on slopes" },
    { kind: "fault", colour: colours.fault, label: "Cut into the part" },
    { kind: "drawn", colour: colours.drawn, label: "Cut as drawn" },
  ];
}

/** The scale as the legend says it: "0.05 to 0.5 mm". */
export function legendScale(smallest?: number | null): string {
  const [from, to] = legendSteps(smallest);
  return `${mm(from, true)} to ${mm(to, true)} mm`;
}

/** The ramp of the legend, a scale of strength and no colour of a kind: a neutral grey, light at the smallest difference said and dark at the full strength. */
export const LEGEND_RAMP = { from: "#d4d4d4", to: "#4a4a4a" } as const;
export function legendRamp(): { from: string; to: string } {
  return { ...LEGEND_RAMP };
}

/** Whether the part is seen through the stock: as the user chose, and where they have not, not while the difference is in colour (the part dulls it), else yes. */
export function partVisible(chosen: boolean | null, comparing: boolean): boolean {
  return chosen ?? !comparing;
}

/** The colour of the part seen through the stock: a blue apart from the usual stock colours, or a neutral grey while the difference is in colour, so that it is not taken for the blue of material left. */
export const PART_COLOUR = "#5b7ea3";
export const PART_COLOUR_COMPARING = "#8c8c8c";
