// The parts the core needs to BUILD a step's file, as a pocket down to the
// part does (the plan's stage 5): the core keeps each placed part, made of
// its triangles in the stock, and the files are built from them. They are
// given as the maps are (model/maps.ts): before a preview, the list or the
// files are asked for, the core is asked which parts of the project it lacks,
// the page hands those, and a call that finds one lacking all the same, the
// worker having been started anew, is asked once more with the parts. A
// project with no pocket down to the part wants none, and nothing is asked
// of the page or handed. A part whose file is not here is not an error: the
// core refuses the step that needs it in words, and every other step builds.
// Free of the window and the core, so that it can be tested.

import type { GivenPart } from "../core/protocol";
import type { Project } from "../core/types";
import { giveMaps, withMaps, type GivenMaps } from "./maps";
import type { ReadPart } from "./reader";
import type { PartName, PartOf } from "./scaledPart";

/** What giving the parts needs of the core's wasm: all of it may be missing from a core older than the pocket down to the part. */
export interface PartsWasm {
  /** The JSON list of the ids of the models the project's builds want and the core lacks. With `stepId`, those that step's build wants. */
  buildPartsLacking?: (project: string, stepId?: string) => string;
  /** Keeps a part of the placed model, from its triangles and its `PlacedModel` as JSON. */
  buildPartKeep?: (triangles: Float32Array, placed: string) => string;
}

/**
 * The worker's side: gives the core every part the project's builds lack, and returns the ids of the models it gave. `given` is
 * what the page handed with the call: a lacking part in neither its parts nor its missing models fails with `NOT_GIVEN`, and the
 * page asks again with the parts. Nothing is asked of `triangles` for a project that wants none. `stepId` is the one step the
 * call builds, where it builds one: the core is then asked for that step's parts, as the page asked it before it handed them
 * (state/work.ts). Asked for the whole list's instead, a step that wants no part was refused for the part of another step's
 * pocket down to the part, which the page had no cause to hand.
 */
export function giveBuildParts(
  project: Project,
  wasm: PartsWasm,
  given: GivenMaps | undefined,
  triangles: (name: PartName, range: [number, number] | null, part: GivenPart) => Float32Array,
  stepId?: string,
): number[] {
  const { buildPartsLacking: lacking, buildPartKeep: keep } = wasm;
  if (typeof lacking !== "function" || typeof keep !== "function") return [];
  const text = JSON.stringify(project);
  return giveMaps(
    project,
    { lacking: () => JSON.parse(lacking(text, stepId)), make: (tris, placed) => void keep(tris, JSON.stringify(placed)) },
    given,
    triangles,
  );
}

/** The page's side: asks the core which parts its builds lack, reads only those, and makes the call with them. */
export function withBuildParts<T>(
  project: Project,
  lacking: (project: Project) => Promise<number[]>,
  ask: (given: GivenMaps) => Promise<T>,
  read: () => Promise<(of: PartOf) => Promise<ReadPart>>,
): Promise<T> {
  return withMaps(project, () => lacking(project), ask, read);
}

/** The ids of the two lists, each once: for the call that gives both the maps and the parts of one handing. */
export const bothLacking = (maps: number[], parts: number[]): number[] => [...new Set([...maps, ...parts])];
