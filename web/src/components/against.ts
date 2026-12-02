// The stock's difference from the parts of the 3D models, as the stock's 3D view colours it. The core gives one number per
// cell (mm, positive for wood left on a part, negative for a cut into it, NaN where nothing is said) and one byte of
// `AGAINST_BITS` (model/maps.ts); what is chosen here is what colour each is, how a large map is thinned for the screen,
// and what is said of the cell under the pointer. Nothing here touches the window.

import { AGAINST_BITS } from "../model/maps";

/** What a difference is, for its colour. */
export type AgainstKind =
  /** Wood left on a level face. */
  | "left"
  /** Wood left on a sloped or curved face: nothing cuts those yet. */
  | "sloped"
  /** A cut into the part by a step tied to the model, or by no step known: a fault. */
  | "fault"
  /** A cut into the part by a step on drawn shapes: meant, an inlay or an engraving over the part. */
  | "drawn";

/**
 * The colours, as #rrggbb. They are blended into the wood at a strength, so that each is plainly seen on the tan of the wood and
 * on the same wood deep in a cut (the tests hold their distances in Lab). They differ in lightness as well as hue: the blue is
 * dark, the violet light, the red middling and the yellow very light, so that those who cannot tell blue from violet or red
 * from yellow tell them by how light they are. The stock's view has one look in the light and the dark theme: the canvas is
 * the wood's, so these are the same in both.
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

/** A colour #rrggbb blended into a wood, `mix` of it (0 to 1), as the scene does it: in linear light. Gives #rrggbb. */
export function blendHex(wood: string, colour: string, mix: number): string {
  const channel = (hex: string, i: number) => {
    const c = parseInt(hex.slice(1 + i * 2, 3 + i * 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const out = [0, 1, 2].map((i) => {
    const a = channel(wood, i);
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
/** How much of its colour the smallest difference said is given: enough that it is plainly seen on the wood. */
export const WEAKEST = 0.7;
/** Under this a difference is none: a number the core gave as nothing. */
const NONE = 1e-6;

/** Where a colour reaches its full strength: a fixed number, and twice the smallest said where that is larger. */
export function fullAt(smallest?: number | null): number {
  return Math.max(FULL_AT, saidSmallest(smallest) * 2);
}

/** What a difference is, from its number and its byte; null where nothing is said. A cut is by its step, a wood left by its face. */
export function kindOfDifference(diff: number | undefined, bits = 0): AgainstKind | null {
  if (diff === undefined || !(Math.abs(diff) > NONE)) return null;
  if (diff > 0) return bits & AGAINST_BITS.sloped ? "sloped" : "left";
  // A step tied to the model is a fault wherever it was made; a cut no step is known for is one too.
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
 * The colour to blend into the wood for one cell, and how much of it (0 to 1); null where nothing is said, a number that is
 * missing or NaN, or a byte that is missing (then a cut is a fault, a wood left is on a level face).
 */
export function againstColour(diff: number | undefined, bits: number | undefined, smallest?: number | null): { kind: AgainstKind; colour: string; mix: number } | null {
  const kind = kindOfDifference(diff, bits ?? 0);
  if (kind === null) return null;
  return { kind, colour: AGAINST_COLOURS[kind], mix: strength(Math.abs(diff as number), smallest) };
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
 * wins over wood left, a cut by a tied or unknown step over one by a drawn step, then the larger, and the byte is that cell's. A block with no difference said is NaN, and has the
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
          // A cut into a part wins over wood left; among cuts one by a step tied to the model, or by none known, over one by a
          // drawn step, then the deeper; among wood left, the more.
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
  if (kind === "left") return `wood left ${size} mm`;
  if (kind === "sloped") return `wood left on slopes ${size} mm`;
  if (kind === "drawn") return `cut as drawn ${size} mm`;
  return `cut into the part ${size} mm`;
}

/** The numbers at the ends of the scale in the legend, mm: the smallest said, and where the colour is at its full strength. */
export function legendSteps(smallest?: number | null): [number, number] {
  smallest = saidSmallest(smallest);
  return [smallest, fullAt(smallest)];
}

/** The legend's entries: the colour of each, and the words. The scale's numbers are `legendSteps`. */
export function legendEntries(): { kind: AgainstKind; colour: string; label: string }[] {
  return [
    { kind: "left", colour: AGAINST_COLOURS.left, label: "Wood left" },
    { kind: "sloped", colour: AGAINST_COLOURS.sloped, label: "Wood left on slopes" },
    { kind: "fault", colour: AGAINST_COLOURS.fault, label: "Cut into the part" },
    { kind: "drawn", colour: AGAINST_COLOURS.drawn, label: "Cut as drawn" },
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

/** Whether the part is seen through the wood: as the user chose, and where they have not, not while the difference is in colour (the part dulls it), else yes. */
export function partVisible(chosen: boolean | null, comparing: boolean): boolean {
  return chosen ?? !comparing;
}

/** The colour of the part seen through the wood: the blue it has apart from every wood, or a neutral grey while the difference is in colour, so that it is not taken for the blue of wood left. */
export const PART_COLOUR = "#5b7ea3";
export const PART_COLOUR_COMPARING = "#8c8c8c";
