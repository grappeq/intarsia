// Runs the WebAssembly core off the main thread so long computations never
// freeze the page. Structured values cross into the core as JSON text.

import { asLostNow } from "../model/lostSaid";
import init, * as wasm from "../wasm/inlay_wasm";
import { createAngleCalls } from "./angleCalls";
import { turnedInList, turnedOf } from "./barAngles";
import { createPace } from "./calls";
import { turnedOutlineOf } from "./turnedOutline";
import { rangeOf } from "../model/bodies";
import { FACES_SET_ASIDE, partInRange, type Handed } from "../model/faces";
import { createGiven } from "../model/given";
import { giveBuildParts } from "../model/buildParts";
import { shownFromList } from "../model/listShown";
import { roundOfPreview } from "../model/roundBar";
import { giveMaps, snapshotsOf, type TimelineSnapshots } from "../model/maps";
import type { PartName } from "../model/scaledPart";
import type { CoreApi, CoreNote, CoreRequest, CoreResponse, GivenPart, ProgressStage } from "./protocol";
import type { FoundShape } from "./types";

/** The stock timeline last made and the project text it was made for, kept for `seenFrom` and `seenAtAngle`. */
let held: { text: string; timeline: ReturnType<typeof wasm.stockTimeline> } | null = null;

/** The call that is going on, for its words of progress to be sent under. */
let current: number | null = null;
/** At most a word of progress each this long, ms, within one stage. */
const PACE = 100;
const pace = createPace(() => performance.now(), PACE);

const ready = init().then(() => {
  // The core says how far long work is; it is passed on under the call that asked for the work.
  // The listener only posts: it must not call into the core, which is in the middle of its work.
  try {
    wasm.setProgress((stage: ProgressStage, done: number, total: number) => {
      if (current === null) return;
      const progress = { stage, done, total };
      if (!pace(progress)) return;
      const note: CoreNote = { id: current, progress };
      self.postMessage(note);
    });
  } catch {
    // A core that cannot say how far it is still does its work: the bars go on without numbers.
  }
});

/** The parts of models the core was given: their triangles and faces, kept for as long as this worker lives. */
const given = createGiven<GivenPart>();

/** The part a question is about, held or given: all of it, or the triangles `range` names with their faces. */
function asked(name: PartName, range: [number, number] | null, part?: GivenPart): Handed {
  return partInRange(given.of(name, part), range);
}

/** The triangles a question that needs no faces is about: those of the part held or given, all of them or the ones `range` names. */
const trianglesAsked = (name: PartName, range: [number, number] | null, part?: GivenPart): Float32Array => rangeOf(given.of(name, part).triangles, range);

/** The parts of the project that a build of its files needs, given to the core before the call that builds: those of `stepId`'s build where the call builds that one step. */
function giveParts(project: Parameters<CoreApi["previewPart"]>[0], given: Parameters<CoreApi["previewPart"]>[3], stepId?: string): void {
  giveBuildParts(project, wasm as unknown as Parameters<typeof giveBuildParts>[1], given, (name, range, part) => trianglesAsked(name, range, part), stepId);
}

/** The maps of the parts the core lacks, given before a call that takes the stock through the list. A core older than the check has none to keep, and checks nothing. */
function giveModelMaps(project: Parameters<CoreApi["previewPart"]>[0], given: Parameters<CoreApi["previewPart"]>[3]): void {
  const core = wasm as unknown as Record<string, unknown>;
  const [lacking, make] = [core.modelMapsLacking, core.modelMap] as ((...args: unknown[]) => unknown)[];
  if (typeof lacking !== "function" || typeof make !== "function") return;
  const text = JSON.stringify(project);
  giveMaps(
    project,
    { lacking: () => JSON.parse(lacking(text) as string), make: (triangles, placed) => void make(triangles, JSON.stringify(placed), text) },
    given,
    (name, range, part) => trianglesAsked(name, range, part),
  );
}

/**
 * A call of the core that this build of it may not have yet (slice 3.7): the core's own function by its name, or one that fails in
 * words. When the page's copy of the core has it, it is called as any other.
 */
function later(name: "modelRefitted" | "matchFeatures"): (...args: unknown[]) => string {
  const call = (wasm as unknown as Record<string, unknown>)[name];
  if (typeof call !== "function") throw new Error(`This build of the core cannot do ${name} yet: it comes with slice 3.7.`);
  return call as (...args: unknown[]) => string;
}

const api: CoreApi = {
  ...createAngleCalls(wasm, () => held?.text ?? null, asked),
  coreVersion: () => wasm.coreVersion(),
  importSvg: (text, sourceName, gap) => JSON.parse(wasm.importSvg(text, sourceName, gap)),
  importDxf: (bytes, sourceName, gap) => JSON.parse(wasm.importDxf(bytes, sourceName, gap)),
  projectFromFile: (text) => JSON.parse(wasm.projectFromFile(text)),
  projectToFile: (project) => wasm.projectToFile(JSON.stringify(project)),
  designThumbnail: (design) => JSON.parse(wasm.designThumbnail(JSON.stringify(design))),
  modelFingerprint: (bytes) => wasm.modelFingerprint(bytes),
  modelChecks: (project) => JSON.parse(wasm.modelChecks(JSON.stringify(project))),
  // The outline and the triangles need no faces, and are had whatever the faces are.
  modelOutline: (name, placed, range, part) => JSON.parse(wasm.modelOutline(trianglesAsked(name, range, part), JSON.stringify(placed))),
  modelMesh: (name, placed, range, part) => wasm.modelMesh(trianglesAsked(name, range, part), JSON.stringify(placed)),
  turnedOutline: (name, placed, range, project, part) => turnedOutlineOf(wasm, trianglesAsked(name, range, part), placed, project),
  modelFeatures: (name, placed, range, part) => {
    const { triangles, faces } = asked(name, range, part).part;
    // The faces tell the core's round holes apart by how they end. A part read before the reader gave faces has none.
    return JSON.parse(wasm.modelFeatures(triangles, JSON.stringify(placed), faces ? JSON.stringify(faces) : null));
  },
  modelFeaturesNoted: (name, placed, range, part) => {
    const handed = asked(name, range, part);
    const { triangles, faces } = handed.part;
    const found: { shapes: FoundShape[]; notes: string[]; unreached?: number } = JSON.parse(wasm.modelFeaturesNoted(triangles, JSON.stringify(placed), faces ? JSON.stringify(faces) : null));
    // Faces left out as not fitting the body's triangles: said, as the core says it of faces it sets aside.
    return handed.setAside ? { ...found, notes: [FACES_SET_ASIDE, ...found.notes] } : found;
  },
  modelFeaturesOfFace: (name, placed, range, project, face, part) => {
    const handed = asked(name, range, part);
    const { triangles, faces } = handed.part;
    const found: { shapes: FoundShape[]; notes: string[]; unreached?: number } = JSON.parse(wasm.modelFeaturesOfFace(triangles, JSON.stringify(placed), faces ? JSON.stringify(faces) : null, JSON.stringify(project), face));
    return handed.setAside ? { ...found, notes: [FACES_SET_ASIDE, ...found.notes] } : found;
  },
  modelUnreached: (name, range, project, modelId, part) => {
    const { triangles, faces } = asked(name, range, part).part;
    return JSON.parse(wasm.modelUnreached(triangles, faces ? JSON.stringify(faces) : null, JSON.stringify(project), modelId));
  },
  modelPegs: (name, range, project, modelId, part) => JSON.parse(wasm.modelPegs(trianglesAsked(name, range, part), JSON.stringify(project), modelId)),
  barThreadFacts: (name, range, project, stepId, part) => JSON.parse(wasm.barThreadFacts(trianglesAsked(name, range, part), JSON.stringify(project), stepId)),
  modelGrooves: (name, range, project, modelId, part) => JSON.parse(wasm.modelGrooves(trianglesAsked(name, range, part), JSON.stringify(project), modelId)),
  modelTurned: (name, placed, range, angles, about, stands, part) =>
    JSON.parse(wasm.modelTurned(trianglesAsked(name, range, part), JSON.stringify(placed), JSON.stringify(angles), JSON.stringify(about), stands)),
  modelScaled: (before, after, placed, scale, about, stands) => JSON.parse(wasm.modelScaled(before, after, JSON.stringify(placed), scale, JSON.stringify(about), stands)),
  matchScaled: (project, old, found, before, after, from, to) =>
    JSON.parse(wasm.matchScaled(JSON.stringify(project), JSON.stringify(old), JSON.stringify(found), JSON.stringify(before), JSON.stringify(after), JSON.stringify(from), JSON.stringify(to))),
  modelAngles: (placed) => JSON.parse(wasm.modelAngles(JSON.stringify(placed))),
  modelRefitted: (placed, before, after) => JSON.parse(later("modelRefitted")(JSON.stringify(placed), before, after)),
  matchFeatures: (old, found) => JSON.parse(later("matchFeatures")(JSON.stringify(old), JSON.stringify(found))),
  offsetShapes: (shapes, delta) => JSON.parse(wasm.offsetShapes(JSON.stringify(shapes), delta)),
  carriedLevels: (picked, old, found) => JSON.parse(wasm.carriedLevels(JSON.stringify(picked), JSON.stringify(old), JSON.stringify(found))),
  starterLibrary: () => JSON.parse(wasm.starterLibrary()),
  libraryFromFile: (text) => JSON.parse(wasm.libraryFromFile(text)),
  libraryToFile: (library) => wasm.libraryToFile(JSON.stringify(library)),
  scallopHeight: (tool, stepover) => wasm.scallopHeight(JSON.stringify(tool), stepover) ?? null,
  stepoverForScallop: (tool, height) => wasm.stepoverForScallop(JSON.stringify(tool), height) ?? null,
  suggestFeeds: (tool, material, options) => JSON.parse(wasm.suggestFeeds(JSON.stringify(tool), material, JSON.stringify(options))),
  suggestStops: (tool, material, flags) => JSON.parse(wasm.suggestStops(JSON.stringify(tool), material, JSON.stringify(flags))),
  suggestEntry: (tool, material, profile, machine) => JSON.parse(wasm.suggestEntry(JSON.stringify(tool), material, JSON.stringify(profile), JSON.stringify(machine))),
  suggestName: (tool, named, taken) => JSON.parse(wasm.suggestName(JSON.stringify(tool), named, JSON.stringify(taken))),
  exportMakera: (library, app, now) => JSON.parse(wasm.exportMakera(JSON.stringify(library), app, now)),
  exportFusion: (library) => JSON.parse(wasm.exportFusion(JSON.stringify(library))),
  planMakeraImport: (library, data) => JSON.parse(wasm.planMakeraImport(JSON.stringify(library), data)),
  applyMakeraImport: (library, plan, selected) => JSON.parse(wasm.applyMakeraImport(JSON.stringify(library), JSON.stringify(plan), JSON.stringify(selected))),
  checkRow: (tool, material, values, machine) => JSON.parse(wasm.checkRow(JSON.stringify(tool), material, JSON.stringify(values), JSON.stringify(machine))),
  needsAttention: (tools) => JSON.parse(wasm.needsAttention(JSON.stringify(tools))),
  threadNumbers: (ask) => JSON.parse(wasm.threadNumbers(JSON.stringify(ask))),
  validateTool: (tool) => wasm.validateTool(JSON.stringify(tool)) ?? null,
  camNameProblem: (tool) => wasm.camNameProblem(JSON.stringify(tool)) ?? null,
  previewPart: (project, stepId, part, given) => {
    giveParts(project, given, stepId);
    // Out of the list, the maps come first: without them the list does not check the part, and is checked again after.
    if (part === "pocket" && shownFromList(project, stepId)) giveModelMaps(project, given);
    const preview = wasm.previewPart(JSON.stringify(project), stepId, part);
    try {
      const path = preview.path;
      return { ...JSON.parse(preview.info), heights: preview.heights, path, ...turnedOf(preview.turned, path), ...roundOfPreview(preview) };
    } finally {
      preview.free();
    }
  },
  facingStart: (project, stepId) => wasm.facingStart(JSON.stringify(project), stepId) ?? null,
  oneTrackWidths: (tools, tipClearance) => JSON.parse(wasm.oneTrackWidths(JSON.stringify(tools), tipClearance)),
  chamferPlan: (project, stepId) => {
    const planned = wasm.chamferPlan(JSON.stringify(project), stepId);
    return planned ? JSON.parse(planned) : null;
  },
  stepCuts: (project, stepId) => {
    const cuts = wasm.stepCuts(JSON.stringify(project), stepId);
    const answer = cuts ? JSON.parse(cuts) : null;
    return answer && "refused" in answer ? { refused: answer.refused.map(asLostNow) } : answer;
  },
  stepWood: (project, stepId, line) => {
    // A core before slice 2 has no such call: the wood is then not known, as where the stock cannot be worked out.
    const call = (wasm as unknown as Record<string, unknown>).stepWood;
    if (typeof call !== "function") return null;
    const wood = (call as (...args: unknown[]) => string | undefined)(JSON.stringify(project), stepId, line ? JSON.stringify(line) : undefined);
    return wood ? JSON.parse(wood) : null;
  },
  stockTimeline: (project, given) => {
    const text = JSON.stringify(project);
    giveParts(project, given);
    giveModelMaps(project, given);
    const timeline = wasm.stockTimeline(text);
    // The timeline is kept, to be asked what the stock looks like from a face (`seenFrom`), until the next one is made.
    held?.timeline.free();
    held = { text, timeline };
    const info = JSON.parse(timeline.info);
    return {
      ...info,
      steps: info.steps.map((step: object, i: number) => {
        const path = timeline.path(i);
        return { ...step, path, ...turnedInList(timeline, i, path) };
      }),
      snapshots: snapshotsOf(timeline as unknown as TimelineSnapshots, info.steps.length),
    };
  },
  seenFrom: (project, at, face) => {
    // Only of the timeline last made, for this very project: the stock is not worked out again for a look.
    const text = JSON.stringify(project);
    if (!held || held.text !== text) return null;
    const seen = held.timeline.seenFrom(at, face);
    return seen ? { seen: JSON.parse(seen), heights: held.timeline.seenFromHeights(at, face) } : null;
  },
  facePage: (project, face) => JSON.parse(wasm.facePage(JSON.stringify(project), face)),
  nearestFace: (rotation, direction) => JSON.parse(wasm.nearestFace(JSON.stringify(rotation), JSON.stringify(direction))),
  modelMapsLacking: (project) => {
    const lacking = (wasm as unknown as Record<string, unknown>).modelMapsLacking;
    return typeof lacking === "function" ? JSON.parse(lacking(JSON.stringify(project)) as string) : [];
  },
  buildPartsLacking: (project, stepId) => {
    const lacking = (wasm as unknown as Record<string, unknown>).buildPartsLacking;
    return typeof lacking === "function" ? JSON.parse(lacking(JSON.stringify(project), stepId) as string) : [];
  },
  exportSteps: (project, stepIds, given) => {
    giveParts(project, given);
    return JSON.parse(wasm.exportSteps(JSON.stringify(project), JSON.stringify(stepIds)));
  },
  stepSides: (project) => JSON.parse(wasm.stepSides(JSON.stringify(project))),
  materialHeld: (project) => JSON.parse(wasm.materialHeld(JSON.stringify(project))),
  jawsOnBar: (project) => JSON.parse(wasm.jawsOnBar(JSON.stringify(project))),
  reachOnBar: (project, ask) => JSON.parse(wasm.reachOnBar(JSON.stringify(project), JSON.stringify(ask))),
  clearancesOnBar: (project, ask) => JSON.parse(wasm.clearancesOnBar(JSON.stringify(project), JSON.stringify(ask))),
  checkFit: (project, stepId, given) => {
    giveParts(project, given, stepId);
    const check = wasm.checkFit(JSON.stringify(project), stepId);
    try {
      return { ...JSON.parse(check.info), gap: check.gap, plugUnder: check.plugUnder, face: check.face, base: check.base };
    } finally {
      check.free();
    }
  },
};

self.onmessage = async (event: MessageEvent<CoreRequest>) => {
  const { id, method, args } = event.data;
  let response: CoreResponse;
  try {
    await ready;
    const fn = api[method] as (...a: unknown[]) => unknown;
    current = id;
    pace.reset();
    response = { id, ok: true, value: fn(...args) };
  } catch (e) {
    response = { id, ok: false, error: e instanceof Error ? e.message : String(e) };
  } finally {
    current = null;
  }
  self.postMessage(response);
};
