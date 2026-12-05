// Offsetting shapes by a distance, as the page's Offset and an agent's
// shapes_offset do it: what the core is asked, what came of it against the
// drawing as it is when it comes back, and what is said of it. The core
// offsets; `addOffsets` in arrange.ts adds what it made.

import type { Design, Project, Ring } from "../core/types";
import { addOffsets, type OffsetPiece } from "./arrange";
import { activeLayerOf } from "./layers";

/** The distance the page's Offset starts at, mm. */
export const OFFSET_DEFAULT = 2;
/** The largest distance either way, mm on the stock: far more than a stock is wide. */
export const OFFSET_MOST = 1000;

/** Which way the page's Offset goes; outwards to start. */
export type OffsetWay = "outwards" | "inwards";
export const OFFSET_WAY_DEFAULT: OffsetWay = "outwards";

/** The distance as the offset takes it: less than 0 inwards. */
export const signedDistance = (distance: number, way: OffsetWay): number => (way === "inwards" ? -distance : distance);

/** True for a distance an offset takes: not 0, and no more than `OFFSET_MOST` either way. */
export const offsetTakes = (distance: number): boolean => Number.isFinite(distance) && distance !== 0 && Math.abs(distance) <= OFFSET_MOST;

/** The shapes named that an offset is for, in the order named, and their areas: an open line has no inside and is left out, in `lines`. */
export function offsetAreas(design: Design, ids: number[]): { ids: number[]; areas: OffsetPiece[]; lines: number[] } {
  const out: { ids: number[]; areas: OffsetPiece[]; lines: number[] } = { ids: [], areas: [], lines: [] };
  for (const id of new Set(ids)) {
    const region = design.regions.find((r) => r.id === id);
    if (!region) continue;
    if (region.open) out.lines.push(id);
    else {
      out.ids.push(id);
      out.areas.push({ outer: region.outer, holes: region.holes });
    }
  }
  return out;
}

/** What the core is asked to offset by, in the drawing's millimetres, for `distance` mm on the stock: less than 0 inwards. */
export const offsetDelta = (design: Design, distance: number): number => distance / design.scale;

/**
 * The layer the new shapes go on: the one drawn on, `wanted` where it can be, else the first that can be drawn on, as for a shape
 * drawn by hand. Or, where that layer is hidden or locked, why nothing is put on it, in the words the drawing tools use.
 */
export function offsetLayer(design: Design, wanted: number | null): { layer: number; name: string } | { refused: string } {
  const onto = activeLayerOf(design, wanted);
  if (onto.hidden || onto.locked)
    return { refused: `The layer "${onto.name}" is ${onto.hidden ? "hidden" : "locked"}. Choose another layer to draw on, or ${onto.hidden ? "show" : "unlock"} it.` };
  return { layer: onto.id, name: onto.name };
}

/** True when two sides of the ring that do not meet at a corner cross or touch: a bowtie, a figure of eight. */
export function crossesItself(ring: Ring): boolean {
  const n = ring.length;
  const cross = (o: Ring[number], a: Ring[number], b: Ring[number]) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const meet = (p: Ring[number], q: Ring[number], r: Ring[number], s: Ring[number]) => {
    const [d1, d2, d3, d4] = [cross(r, s, p), cross(r, s, q), cross(p, q, r), cross(p, q, s)];
    return ((d1 > 0 && d2 < 0) || (d1 < 0 && d2 > 0)) && ((d3 > 0 && d4 < 0) || (d3 < 0 && d4 > 0));
  };
  for (let i = 0; i < n; i++) {
    const [p, q] = [ring[i], ring[(i + 1) % n]];
    for (let j = i + 2; j < n; j++) {
      // The last side meets the first at a corner.
      if (i === 0 && j === n - 1) continue;
      if (meet(p, q, ring[j], ring[(j + 1) % n])) return true;
    }
  }
  return false;
}

/** What came to nothing of an offset: shapes nothing is left of inwards, shapes whose outline crosses itself, and the others nothing came of. */
export interface CameToNothing {
  vanished: number[];
  crossing: number[];
  none: number[];
}

/** What an offset made of the drawing, or the shapes that changed or went while the core worked, of which nothing is made. */
export type OffsetOutcome = ({ design: Design; made: { id: number; from: number }[] } & CameToNothing) | { changed: number[] };

const sameRing = (a: Ring, b: Ring) => a === b || (a.length === b.length && a.every((p, i) => p[0] === b[i][0] && p[1] === b[i][1]));

/**
 * The pieces the core made of `asked`, offset by `distance`, added to `design` on `layer`: the drawing as it is when the core is
 * done. A shape that is gone, or whose outline or holes are not those the core was given, was changed meanwhile: then nothing is
 * added, and those shapes are named.
 */
export function offsetOutcome(design: Design, asked: { ids: number[]; areas: OffsetPiece[] }, pieces: OffsetPiece[][], distance: number, layer: number): OffsetOutcome {
  const changed = asked.ids.filter((id, i) => {
    const now = design.regions.find((r) => r.id === id);
    const sent = asked.areas[i];
    return !now || !sameRing(now.outer, sent.outer) || now.holes.length !== sent.holes.length || now.holes.some((h, k) => !sameRing(h, sent.holes[k]));
  });
  if (changed.length > 0) return { changed };
  const added = addOffsets(design, asked.ids, pieces, layer);
  const out: CameToNothing = { vanished: [], crossing: [], none: [] };
  for (const id of added.vanished) {
    const outer = asked.areas[asked.ids.indexOf(id)].outer;
    if (crossesItself(outer)) out.crossing.push(id);
    else if (distance < 0) out.vanished.push(id);
    else out.none.push(id);
  }
  return { design: added.design, made: added.made, ...out };
}

const mm = (v: number) => Math.round(Math.abs(v) * 1000) / 1000;

/** "the shape", "the 3 shapes" or "1 of the 3 shapes": of `n` of the `asked`. */
const ofThe = (n: number, asked: number) => (n === asked ? (asked === 1 ? "the shape" : `the ${asked} shapes`) : `${n} of the ${asked} shapes`);

/** The line the page says of the `asked` shapes that came to nothing, offset by `distance`: null when something came of each. */
export function offsetLine(asked: number, out: CameToNothing, distance: number): string | null {
  const said: string[] = [];
  if (out.vanished.length > 0) said.push(`Nothing is left of ${ofThe(out.vanished.length, asked)} ${mm(distance)} mm in.`);
  if (out.crossing.length > 0) {
    const what = ofThe(out.crossing.length, asked);
    said.push(`${what[0].toUpperCase()}${what.slice(1)} could not be offset: ${out.crossing.length === 1 ? "its outline crosses itself" : "their outlines cross themselves"}.`);
  }
  if (out.none.length > 0) {
    const what = ofThe(out.none.length, asked);
    said.push(`${what[0].toUpperCase()}${what.slice(1)} could not be offset.`);
  }
  return said.length > 0 ? said.join(" ") : null;
}

/** "shape 3" or "shapes 3, 4". */
const named = (ids: number[]) => (ids.length === 1 ? `shape ${ids[0]}` : `shapes ${ids.join(", ")}`);
const Named = (ids: number[]) => `S${named(ids).slice(1)}`;

/** Why nothing came of an agent's offset by `distance`, in sentences, when nothing came of any shape. */
export function offsetRefusal(out: CameToNothing, distance: number): string {
  const said: string[] = [];
  if (out.vanished.length > 0) said.push(`Nothing is left of ${named(out.vanished)} at ${mm(distance)} mm inwards.`);
  if (out.crossing.length > 0) said.push(`${Named(out.crossing)} could not be offset: ${out.crossing.length === 1 ? "its outline crosses itself" : "their outlines cross themselves"}.`);
  if (out.none.length > 0) said.push(`Nothing came of ${named(out.none)} offset ${mm(distance)} mm ${distance < 0 ? "inwards" : "outwards"}.`);
  return [...said, "Nothing was changed."].join(" ");
}

/** What the page says while the shapes were changed or went during an offset. */
export const OFFSET_CHANGED = "The shapes changed while they were offset. Nothing was changed.";

/** What the page's Offset comes to: a line to say, and a change to the drawing with what to select after it. */
export interface PageOffset {
  say: { kind: "info" | "error"; text: string } | null;
  edit: { update: (project: Project) => Project; select: number[]; layer: number } | null;
}

/**
 * The page's Offset, without the page: the selected shapes offset by `distance` (less than 0 inwards). `ask` is the core's
 * offsetShapes; `now` the drawing as it is when the core is done, against which what came back is held. The update is made again
 * against the drawing it is given, and changes nothing where the shapes changed meanwhile.
 */
export async function offsetSelection(o: {
  design: Design;
  selection: number[];
  distance: number;
  activeLayer: number | null;
  ask: (areas: OffsetPiece[], delta: number) => Promise<OffsetPiece[][]>;
  now: () => Design | null;
}): Promise<PageOffset> {
  const nothing: PageOffset = { say: null, edit: null };
  if (!offsetTakes(o.distance)) return nothing;
  const asked = offsetAreas(o.design, o.selection);
  if (asked.ids.length === 0 || asked.lines.length > 0) return nothing;
  const onto = offsetLayer(o.design, o.activeLayer);
  if ("refused" in onto) return { say: { kind: "info", text: onto.refused }, edit: null };
  let pieces: OffsetPiece[][];
  try {
    pieces = await o.ask(asked.areas, offsetDelta(o.design, o.distance));
  } catch (e) {
    return { say: { kind: "error", text: `The shapes could not be offset: ${e instanceof Error ? e.message : String(e)}` }, edit: null };
  }
  const base = o.now();
  if (!base) return { say: { kind: "info", text: OFFSET_CHANGED }, edit: null };
  const out = offsetOutcome(base, asked, pieces, o.distance, onto.layer);
  if ("changed" in out) return { say: { kind: "info", text: OFFSET_CHANGED }, edit: null };
  const line = offsetLine(asked.ids.length, out, o.distance);
  const say = line ? { kind: "info" as const, text: line } : null;
  if (out.made.length === 0) return { say, edit: null };
  const select = out.made.map((m) => m.id);
  // Made again against the drawing it is given, which is `base` but for a change in the moment between: written only where its new
  // shapes are those selected.
  const update = (project: Project): Project => {
    if (!project.design) return project;
    const again = project.design === base ? out : offsetOutcome(project.design, asked, pieces, o.distance, onto.layer);
    if ("changed" in again || again.made.some((m, i) => m.id !== select[i])) return project;
    return { ...project, design: again.design };
  };
  return { say, edit: { update, select, layer: onto.layer } };
}

/**
 * Whether an offset that was done takes away the line shown: one an earlier offset said, `said`, that a later one that says nothing
 * of its own makes old. Any other line stays, as lines do, until it is dismissed.
 */
export const clearsOffsetLine = (done: PageOffset, shown: string | null | undefined, said: string | null): boolean =>
  done.edit !== null && done.say === null && shown != null && shown === said;
