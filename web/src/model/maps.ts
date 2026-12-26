// The maps of the parts, which the core checks the stock against as it takes
// it through the list. A map is made of a part's triangles on the stock's
// grid, and the core keeps it by a key it can work out without them: before
// the stock is asked for, the core is given the map of every part that it
// lacks. The core's worker has the triangles of a part it was given; one it
// was not given is asked of the page, the way every other question about a
// part is (model/given.ts). A part whose file is not here at all has no map,
// and the core says it is unchecked: the stock is worked out all the same.
// Free of the window and the core, so that it can be tested.

import type { GivenPart } from "../core/protocol";
import type { PlacedModel, Project, StockTimeline } from "../core/types";
import { bodyRange } from "./bodies";
import { NOT_GIVEN } from "./given";
import type { ReadPart } from "./reader";
import { fileOfName, partName, type PartName, type PartOf } from "./scaledPart";
import { roundOf, type RoundCalls } from "./roundBar";

/** The bits of a snapshot's `againstKinds`, the byte of a thinned cell, as the core packs it. */
export const AGAINST_BITS = {
  /** Some cell of the block holds a part. */
  onPart: 1,
  /** The difference the block gives lies on a sloped or curved face of the part, else on a level one. */
  sloped: 2,
  /** That difference is a cut into the part by a drawn step. */
  drawn: 4,
  /** That difference is a cut into the part by a step tied to the model, or by a Facing. */
  tied: 8,
  /** That difference is material left between the sides of a turned list: a thickness that stands between two cuts. Coloured as material left; the bit is for the words under the pointer. */
  between: 16,
} as const;

/** A part handed to the core with the stock, for the map it lacks: which of the drawing's models, which of its triangles (`bodyRange`), and the part. */
export interface PartForMap {
  model: number;
  range: [number, number] | null;
  part: GivenPart;
}

/** What the page hands the core with the stock for the maps it lacks: the parts it has, and the models whose files are not here. */
export interface GivenMaps {
  parts: PartForMap[];
  missing: number[];
}

/** What giving the maps needs of the core. */
export interface MapCore {
  /** The ids of the project's models whose maps the core lacks and can still be given. The project's maps are held from then on. */
  lacking(project: Project): number[];
  /** Makes and keeps the map of a part from its triangles. Fails for a part that has none, which the core then remembers. */
  make(triangles: Float32Array, placed: PlacedModel): void;
}

/**
 * The worker's side: gives the core the map of every part of the project that it lacks, and returns the ids of the models it
 * gave. `given` is what the page handed with the question: a part it lacks that is neither among the parts nor among the
 * models whose files are missing fails with `NOT_GIVEN`, and the page asks again; so does any lacking part without `given`.
 * `triangles` gives the triangles of a part, those the worker holds or those handed. A part whose file is missing, and one that
 * has no map, are left out: the core says why they are unchecked.
 */
export function giveMaps(
  project: Project,
  core: MapCore,
  given: GivenMaps | undefined,
  triangles: (name: PartName, range: [number, number] | null, part: GivenPart) => Float32Array,
): number[] {
  const made: number[] = [];
  const models = project.design?.models ?? [];
  for (const id of core.lacking(project)) {
    const placed = models.find((m) => m.id === id);
    if (!placed) continue;
    const handed = given?.parts.find((p) => p.model === id);
    if (handed) {
      try {
        core.make(triangles(partName(placed), handed.range, handed.part), placed);
        made.push(id);
      } catch {
        // A part with no map: the core keeps why, and says it.
      }
      continue;
    }
    if (given?.missing.includes(id)) continue;
    throw new Error(NOT_GIVEN);
  }
  return made;
}

/** The names of the parts whose files could not be read in this visit: not tried again until `forgetUnreadable`. */
const unreadable = new Set<PartName>();

/** A model's file has been brought: it is read again, for a part of any size, the next time its part's map is lacking. */
export function forgetUnreadable(fingerprint: string): void {
  for (const name of [...unreadable]) if (fileOfName(name) === fingerprint) unreadable.delete(name);
}

/**
 * The parts of the models `ids` that can be had, to be handed to the core for their maps, and those whose files are not here:
 * remembered for the visit, so that they are not read again.
 */
export async function partsForMaps(project: Project, ids: number[], read: (of: PartOf) => Promise<ReadPart>): Promise<GivenMaps> {
  const given: GivenMaps = { parts: [], missing: [] };
  for (const placed of project.design?.models ?? []) {
    if (!ids.includes(placed.id)) continue;
    if (unreadable.has(partName(placed))) {
      given.missing.push(placed.id);
      continue;
    }
    try {
      const part = await read(placed);
      given.parts.push({ model: placed.id, range: bodyRange(part, placed.body), part: { triangles: part.triangles, ...(part.faces ? { faces: part.faces } : {}) } });
    } catch {
      // Not here, or not to be read: unchecked, and not read again in this visit.
      unreadable.add(partName(placed));
      given.missing.push(placed.id);
    }
  }
  return given;
}

/**
 * The page's side: asks the core which maps it lacks, reads only the parts of those, and asks for the stock with them. Where the
 * core lacks a part all the same, its worker having been started anew in between, it is asked once more.
 */
export async function withMaps<T>(
  project: Project,
  lacking: () => Promise<number[]>,
  ask: (given: GivenMaps) => Promise<T>,
  read: () => Promise<(of: PartOf) => Promise<ReadPart>>,
): Promise<T> {
  const once = async () => {
    // Without parts there is nothing to ask the core.
    const ids = (project.design?.models ?? []).length > 0 ? await lacking() : [];
    return ask(ids.length > 0 ? await partsForMaps(project, ids, await read()) : { parts: [], missing: [] });
  };
  try {
    return await once();
  } catch (error) {
    if (!(error instanceof Error) || !error.message.includes(NOT_GIVEN)) throw error;
  }
  return once();
}

/** What a core's timeline gives of a snapshot. `against` and `againstKinds` are missing from a core older than the check. */
export interface TimelineSnapshots {
  heights(at: number): Float32Array;
  owners(at: number): Uint8Array;
  unders(at: number): Float32Array;
  floors(at: number): Float32Array;
  against?: (at: number) => Float32Array;
  againstKinds?: (at: number) => Uint8Array;
  /** After a turn, the underside as the side up sees it; empty before the first turn. Missing from a core older than the turn. */
  underside?: (at: number) => Float32Array;
  /** After a turn, the difference of the face underneath from the parts, in the frame of the side up, thinned as the underside is; empty before the first turn. */
  againstBelow?: (at: number) => Float32Array;
  againstBelowKinds?: (at: number) => Uint8Array;
  /** Where the grid's first cell begins at a point of the list, [x, y] mm. Missing from a core older than the one sheet. */
  gridStart?: (at: number) => Float64Array | number[];
  /** The cells along X and Y of a snapshot's own grid, [nx, ny]. Missing from a core older than the quarter turns. */
  gridSize?: (at: number) => Uint32Array | number[];
  /** How thick the material is as it lies at a point of the list, mm. Missing from a core older than the quarter turns. */
  thicknessAsItLies?: (at: number) => number;
}

/** The snapshots of a core's timeline of `steps` steps: the fresh stock, then the stock after each. The difference from the parts where the core gives it. */
export function snapshotsOf(timeline: TimelineSnapshots, steps: number): StockTimeline["snapshots"] {
  const checked = typeof timeline.against === "function" && typeof timeline.againstKinds === "function";
  return [...Array(steps + 1).keys()].map((i) => ({
    heights: timeline.heights(i),
    owners: timeline.owners(i),
    unders: timeline.unders(i),
    floors: timeline.floors(i),
    ...(checked ? { against: timeline.against!(i), againstKinds: timeline.againstKinds!(i) } : {}),
    ...(typeof timeline.underside === "function" ? { underside: timeline.underside(i) } : {}),
    ...(typeof timeline.againstBelow === "function" && typeof timeline.againstBelowKinds === "function"
      ? { againstBelow: timeline.againstBelow(i), againstBelowKinds: timeline.againstBelowKinds(i) }
      : {}),
    ...startOf(timeline, i),
    ...gridOf(timeline, i),
    ...roundOf(timeline as RoundCalls, i),
  }));
}

/** A snapshot's own grid and thickness, as `{ nx, ny, thickness }`; nothing where the core does not say. */
function gridOf(timeline: TimelineSnapshots, at: number): { nx?: number; ny?: number; thickness?: number } {
  const size = typeof timeline.gridSize === "function" ? timeline.gridSize(at) : undefined;
  const thickness = typeof timeline.thicknessAsItLies === "function" ? timeline.thicknessAsItLies(at) : undefined;
  return {
    ...(size && size.length === 2 && size[0] > 0 && size[1] > 0 ? { nx: size[0], ny: size[1] } : {}),
    ...(typeof thickness === "number" && Number.isFinite(thickness) ? { thickness } : {}),
  };
}

/** Where the grid begins at point `at`, as `{ start }`; nothing where the core does not say, or says [0, 0]. */
function startOf(timeline: TimelineSnapshots, at: number): { start?: [number, number] } {
  const given = typeof timeline.gridStart === "function" ? timeline.gridStart(at) : undefined;
  if (!given || given.length !== 2 || (given[0] === 0 && given[1] === 0)) return {};
  return { start: [given[0], given[1]] };
}
