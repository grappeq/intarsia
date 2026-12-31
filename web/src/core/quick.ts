// The app's core is two workers, so that a save, a project being opened or a
// check of a tool is not answered only after a long list or a step being
// generated: one for the quick calls, one for all the rest.

import type { CoreClient } from "./coreClient";
import type { CoreApi, CoreMethod, CoreProgress } from "./protocol";

/**
 * Which worker answers each call: `true` for the quick one. A call is quick only when it keeps and reads nothing in its worker and
 * is over at once, however large the project. The stock, the parts, the maps, the list and the triangles of a part are held by the
 * main worker, and whatever may be slow belongs there too. In doubt, `false`. A call added to `CoreApi` has to be decided here.
 */
export const QUICK = {
  angleBringingUp: true,
  anglePage: false,
  applyMakeraImport: true,
  buildPartsLacking: false,
  camNameProblem: true,
  carriedLevels: false,
  chamferPlan: true,
  checkFit: false,
  checkRow: true,
  clearancesOnBar: false,
  coreVersion: true,
  designThumbnail: true,
  exportFusion: true,
  exportMakera: true,
  exportSteps: false,
  facePage: true,
  facingStart: true,
  importDxf: false,
  importSvg: false,
  jawsOnBar: false,
  libraryFromFile: true,
  libraryToFile: true,
  matchFeatures: false,
  matchScaled: false,
  materialHeld: true,
  modelAngles: true,
  modelChecks: true,
  modelFeatures: false,
  modelFeaturesNoted: false,
  modelFeaturesOfAngle: false,
  modelFeaturesOfFace: false,
  modelFingerprint: true,
  modelPegs: false,
  barThreadFacts: false,
  modelGrooves: false,
  modelMapsLacking: false,
  modelMesh: false,
  modelOutline: false,
  modelRefitted: false,
  modelScaled: false,
  modelTurned: false,
  modelUnreached: false,
  nearestFace: true,
  needsAttention: true,
  offsetShapes: false,
  oneTrackWidths: true,
  planMakeraImport: true,
  previewPart: false,
  projectFromFile: true,
  projectToFile: true,
  reachOnBar: false,
  scallopHeight: true,
  seenAtAngle: false,
  seenFrom: false,
  starterLibrary: true,
  stepCuts: true,
  stepoverForScallop: true,
  stepSides: true,
  stepWood: false,
  stockTimeline: false,
  suggestEntry: true,
  suggestFeeds: true,
  suggestName: true,
  suggestStops: true,
  threadNumbers: true,
  turnedOutline: false,
  validateTool: true,
} satisfies Record<CoreMethod, boolean>;

/**
 * The two clients as one, with the calls of `CoreClient`. Calls to the same worker are answered in the order they were made; a
 * quick one may be answered before an earlier one of the main worker.
 */
export class SplitCore {
  constructor(
    private readonly main: CoreClient,
    private readonly quick: CoreClient,
  ) {}

  private for(method: CoreMethod): CoreClient {
    return QUICK[method] ? this.quick : this.main;
  }

  call<M extends CoreMethod>(method: M, ...args: Parameters<CoreApi[M]>): Promise<ReturnType<CoreApi[M]>> {
    return this.for(method).call(method, ...args);
  }

  /** See `CoreClient.watch`. */
  watch<M extends CoreMethod>(onProgress: (progress: CoreProgress) => void, method: M, ...args: Parameters<CoreApi[M]>): Promise<ReturnType<CoreApi[M]>> {
    return this.for(method).watch(onProgress, method, ...args);
  }

  /** See `CoreClient.work`. Always the main worker, whatever the call: it is the one `cancel` ends. */
  work<M extends CoreMethod>(tag: string, onProgress: (progress: CoreProgress) => void, method: M, ...args: Parameters<CoreApi[M]>): Promise<ReturnType<CoreApi[M]>> {
    return this.main.work(tag, onProgress, method, ...args);
  }

  /** See `CoreClient.cancel`. The main worker alone is ended and started anew: a quick call under way goes on. */
  cancel(tag: string): boolean {
    return this.main.cancel(tag);
  }

  dispose(): void {
    this.main.dispose();
    this.quick.dispose();
  }
}
