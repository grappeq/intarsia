// The colours offered for the stock and for an inlay, in groups by what is cut; the colour a material suggests for the stock
// until one is picked by hand; and the colour a new inlay is given, one that stands out from the stock. Colours only: the
// pictures show the stock in its colour and nothing of its gloss. Nothing here touches the window or the rest of the state.

import { deltaE } from "../util/colour";

export interface Swatch {
  name: string;
  color: string;
}

/** Common woods, light to dark. */
export const WOOD_SWATCHES: Swatch[] = [
  { name: "Maple", color: "#e3cfa4" },
  { name: "Oak", color: "#c9a56b" },
  { name: "Cherry", color: "#b06a3c" },
  { name: "Padauk", color: "#a8432b" },
  { name: "Walnut", color: "#5d3d24" },
  { name: "Purpleheart", color: "#6d3a5c" },
  { name: "Wenge", color: "#3b2a20" },
  { name: "Ebony", color: "#26211e" },
];

/** Plastic sheet as it is sold: white, black and a few colours of acrylic. */
export const PLASTIC_SWATCHES: Swatch[] = [
  { name: "White", color: "#f2f1ec" },
  { name: "Black", color: "#1d1d1f" },
  { name: "Red", color: "#c4202b" },
  { name: "Yellow", color: "#f2c21b" },
  { name: "Green", color: "#1e8a4a" },
  { name: "Blue", color: "#1f4fae" },
];

export const METAL_SWATCHES: Swatch[] = [
  { name: "Aluminium", color: "#c6cacf" },
  { name: "Brass", color: "#c8a54b" },
  { name: "Copper", color: "#b87333" },
  { name: "Titanium", color: "#878b90" },
];

/** Made boards and sheets. */
export const SHEET_SWATCHES: Swatch[] = [
  { name: "MDF", color: "#a88b65" },
  { name: "Plywood", color: "#ead9b5" },
  { name: "Hardboard", color: "#6e4f35" },
  { name: "Laminate", color: "#45423f" },
  { name: "Stone", color: "#d3d0c9" },
];

/** The swatches as they are offered, each group with a word for it. */
export const SWATCH_GROUPS: { name: string; swatches: Swatch[] }[] = [
  { name: "Woods", swatches: WOOD_SWATCHES },
  { name: "Plastics", swatches: PLASTIC_SWATCHES },
  { name: "Metals", swatches: METAL_SWATCHES },
  { name: "Sheet", swatches: SHEET_SWATCHES },
];

/** Every swatch, group after group. */
export const ALL_SWATCHES: Swatch[] = SWATCH_GROUPS.flatMap((g) => g.swatches);

/** The swatch of a colour, #rrggbb in any case; none for a colour that is not one. */
export function swatchOf(color: string): Swatch | undefined {
  const c = color.toLowerCase();
  return ALL_SWATCHES.find((s) => s.color === c);
}

/** What a colour is called on the closed colour button: its swatch's name, else #rrggbb in lower case; "No colour" for none. */
export function colourName(color: string): string {
  const c = color.trim().toLowerCase();
  const swatch = swatchOf(c);
  if (swatch) return swatch.name;
  return /^#[0-9a-f]{6}$/.test(c) ? c : "No colour";
}

/** The stock's colour when none is picked and its material suggests none: the tan of a light wood. */
export const DEFAULT_STOCK_COLOR = "#dcbd8e";

const named = (name: string) => ALL_SWATCHES.find((s) => s.name === name)!.color;

/** The colour each material the feeds model knows suggests for the stock, by its key. */
const SUGGESTED: Record<string, string> = {
  hardwood: DEFAULT_STOCK_COLOR,
  softwood: DEFAULT_STOCK_COLOR,
  plastic: named("White"),
  // PCB, carbon fibre and Bakelite: a dark neutral.
  pcb: named("Laminate"),
  bakelite: named("Laminate"),
  carbon_fiber: named("Laminate"),
  synthetic_stone: named("Stone"),
  aluminum: named("Aluminium"),
  brass: named("Brass"),
  copper: named("Copper"),
  titanium: named("Titanium"),
};

/**
 * The colour a material suggests for the stock, by the key the feeds model knows it by (a material of the user's by what it
 * is said to cut like: `feedMaterial`); the tan of a light wood for one it does not know.
 */
export function suggestedStockColor(feedKey: string): string {
  return Object.hasOwn(SUGGESTED, feedKey) ? SUGGESTED[feedKey] : DEFAULT_STOCK_COLOR;
}

/** How far apart a new inlay's colour and the stock's are at least, as ΔE, where a colour that far is left. */
export const INLAY_STANDS_OUT = 30;

/** The colours a new inlay is given first, in turn, where they stand out from the stock: woods that do on a light stock. */
const INLAY_FIRST = ["#5d3d24", "#b06a3c", "#a8432b", "#3b2a20", "#6d3a5c", "#c9a56b"];
/** Every colour a new inlay may be given, in the order they are tried. */
const INLAY_ORDER = [...INLAY_FIRST, ...ALL_SWATCHES.map((s) => s.color).filter((c) => !INLAY_FIRST.includes(c))];

/**
 * The colour for a new inlay on a stock of `stock`: the first of the swatches, in turn, that no other inlay has (`taken`) and
 * that stands out from the stock by `INLAY_STANDS_OUT`. When every one that would is taken, the one not taken that stands out
 * most; when all are taken, the one that stands out most.
 */
export function newInlayColor(stock: string, taken: Iterable<string | undefined>): string {
  const used = new Set([...taken].filter((c): c is string => typeof c === "string").map((c) => c.toLowerCase()));
  const apart = (c: string) => deltaE(c, stock);
  const free = INLAY_ORDER.filter((c) => !used.has(c));
  const first = free.find((c) => apart(c) >= INLAY_STANDS_OUT);
  if (first) return first;
  const pool = free.length > 0 ? free : INLAY_ORDER;
  return pool.reduce((best, c) => (apart(c) > apart(best) ? c : best));
}
