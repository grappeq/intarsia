// Messages between the page and the core worker. Every core call is listed
// here once, so the worker and the client cannot drift apart.

import type { Thumb } from "../storage/db";
import type { PartFace } from "../model/reader";
import type { GivenMaps } from "../model/maps";
import type { PartName } from "../model/scaledPart";
import type { TurnedOutline } from "./turnedOutline";
import type { AnglePage, Attention, BarClearances, BarReach, BroughtUp, Built, ClearancesAsk, Design, EdgePlan, Face, FacePage, Feature, JawsOnBar, Nearest, SeenAtAngle, SeenFrom, FlatArea, FoundShape, ModelCheck, PlacedModel, Ring, FusionExport, MakeraExport, Machine, MakeraImportPlan, MaterialHeld, FeedEntry, Profile, FeedFlags, FeedOptions, FeedSuggestion, RowCheck, FitCheck, Part, PocketPreview, Project, ReachAsk, ShapeCut, StepSide, StepWood, StockTimeline, SvgImport, ThreadAsk, ThreadNumbers, Tool, ToolLibrary, Unreached, GrooveList, PegList, BarThreadFacts } from "./types";

/** A part as the core is given it: its triangles, nine numbers each in the axes of the file, and its faces where the reader gave them. */
export interface GivenPart {
  triangles: Float32Array;
  faces?: PartFace[];
}

/** A shape of a part as the core takes it from the drawing. */
export interface ScaledShape {
  outer: Ring;
  holes: Ring[];
  feature: Feature;
}

export interface CoreApi {
  coreVersion(): string;
  /** `gap`: the ends of open outlines are joined across gaps up to this, mm, when it is more than the usual 0.01 mm. */
  importSvg(text: string, sourceName: string, gap?: number): SvgImport;
  /** Reads a DXF drawing, text or binary, from its bytes. `gap` as for an SVG. */
  importDxf(bytes: Uint8Array, sourceName: string, gap?: number): SvgImport;
  /** Reads a project file of any supported format version. */
  projectFromFile(text: string): Project;
  /** Validates the project and returns the file text. */
  projectToFile(project: Project): string;
  /** A small picture of a drawing, for the list of projects; null for one without a size. */
  designThumbnail(design: Design): Thumb | null;
  /** The fingerprint of a model's file, which it is kept and named by. */
  modelFingerprint(bytes: Uint8Array): string;
  /** What is to be said of how each model's part sits in the stock. */
  modelChecks(project: Project): ModelCheck[];
  /** The size of the box round a model as it stands with `up` up: along x, along y and its height, mm. `triangles`: those of its file, nine numbers each. Empty for none. */
  /** The outline from above of a model as it is placed, in the stock's millimetres: an outer ring and the ways through it, for each piece. */
  /**
   * The outline from above of a model's part, placed as `placed` says. The part is named by its file and its size (`partName`): the core
   * holds the parts it was given. `part`, its triangles and faces, gives it the part, which it then keeps; without it, it fails
   * with `NOT_GIVEN` (model/given.ts) when it does not hold the part, and is then asked again with it. `range` is which of the
   * part's triangles are meant, from which up to which, for one body of a file with several, and its faces are cut to that body;
   * `null` for all of them.
   */
  modelOutline(name: PartName, placed: PlacedModel, range: [number, number] | null, part?: GivenPart): { outer: Ring; holes: Ring[] }[];
  /** The triangles of a model's part as it lies in the stock: nine numbers each, mm, z up from the stock's bottom. Asked as `modelOutline` is. */
  modelMesh(name: PartName, placed: PlacedModel, range: [number, number] | null, part?: GivenPart): Float32Array;
  /** The outline of a turned part from the side, on the bar of `project`, asked as `modelOutline` is. Null where the core has no such call. */
  turnedOutline(name: PartName, placed: PlacedModel, range: [number, number] | null, project: Project, part?: GivenPart): TurnedOutline | null;
  /**
   * The shapes of a model's part as it is placed, largest first, each with its heights above the stock's bottom and its key, and
   * `feature.model` the id of `placed`: its outline, which keeps its areas at flat heights, its ways through, round holes and edges.
   * Asked as `modelOutline` is. Fails, in words, for a placing the file refuses, as a part that reaches too high.
   */
  modelFeatures(name: PartName, placed: PlacedModel, range: [number, number] | null, part?: GivenPart): FoundShape[];
  /**
   * As `modelFeatures`, with what the core found of the part that is no shape, in sentences for its row in the layers: a round hole that opens
   * downward or lies closed inside the part, one at a slant, one whose bottom is not given, faces that do not fit the triangles.
   * The faces it is given are those of the body `range` names, `first` and `meets` counted from that body's first triangle and
   * face (`facesInRange`).
   */
  modelFeaturesNoted(name: PartName, placed: PlacedModel, range: [number, number] | null, part?: GivenPart): { shapes: FoundShape[]; notes: string[]; unreached?: number };
  /**
   * As `modelFeaturesNoted`, for the part seen from `face` of the material: `top`, the face first up, is `modelFeaturesNoted` to the
   * bit; `bottom`, the face first underneath, gives shapes whose outlines are as the material first lay (the drawing's frame), whose
   * keys and level keys say the face (`bottom:` before them) and whose heights are mm above the bottom the material lies on with
   * that face up. `project` gives the material's size and the list's turns: send `projectForFaces` of it, not the whole. `bottom`
   * with no drawing fails in words. Asked as `modelOutline` is.
   */
  modelFeaturesOfFace(name: PartName, placed: PlacedModel, range: [number, number] | null, project: Project, face: Face, part?: GivenPart): { shapes: FoundShape[]; notes: string[]; unreached?: number };
  /**
   * What no side of the project's list reaches of its part `modelId`: null for a list with no turn that counts, a part the drawing
   * does not place, and one with no triangles. `project` as for `modelFeaturesOfFace`. Asked as `modelOutline` is.
   */
  modelUnreached(name: PartName, range: [number, number] | null, project: Project, modelId: number, part?: GivenPart): Unreached | null;
  /** The pegs of the project's part `modelId` that a thread by its numbers may go on. Asked as `modelOutline` is. */
  modelPegs(name: PartName, range: [number, number] | null, project: Project, modelId: number, part?: GivenPart): PegList;
  /** What the thread on the bar of step `stepId` comes to; `name` is its part's. Takes seconds on a drawn thread: ask in the worker alone. */
  barThreadFacts(name: PartName, range: [number, number] | null, project: Project, stepId: string, part?: GivenPart): BarThreadFacts;
  /** The grooves of the project's part `modelId`, on the 4th axis; refused in the step's words. Asked as `modelOutline` is. */
  modelGrooves(name: PartName, range: [number, number] | null, project: Project, modelId: number, part?: GivenPart): GrooveList;
  /**
   * A part placed for a new version of its file: `placed` as it is, for the old file's triangles `before` (those of the body
   * placed), made to be of the new file's `after`, with `size` said anew and `at` put so that the file's origin stays where it was
   * in the stock. Side up, turn, lift and body stay. Slice 3.7: the core's `modelRefitted`.
   */
  modelRefitted(placed: PlacedModel, before: Float32Array, after: Float32Array): PlacedModel;
  /**
   * The part placed as `placed` says, turned to `angles`, degrees about the stock's X, then Y, then Z from how its file has it,
   * with the point `about` of it kept where it is: mm from the stock's lower left corner and above its bottom. A part that
   * `stands` on the bottom stands on it after. `about` in the answer is where the point now is: give it to the next turn about
   * the same point, so that turns there and back end where they began. Asked as `modelOutline` is.
   */
  modelTurned(name: PartName, placed: PlacedModel, range: [number, number] | null, angles: [number, number, number], about: [number, number, number], stands: boolean, part?: GivenPart): { placed: PlacedModel; about: [number, number, number] };
  /**
   * The part placed as `placed` says made `scale` times the size in its file, with the point `about` of it kept where it is: as
   * `modelTurned` has the point, a part that `stands`, and the answer. `before` are the triangles of the body placed as the part is,
   * `after` those of the part at the new size (`scaledPart`).
   */
  modelScaled(before: Float32Array, after: Float32Array, placed: PlacedModel, scale: number, about: [number, number, number], stands: boolean): { placed: PlacedModel; about: [number, number, number] };
  /**
   * A part's shapes carried to its new size and known again among those found of it there, `old` and `found` as `matchFeatures` has
   * them: `before` and `after` the part as it was and as `modelScaled` gives it, `from` and `to` where the point it was scaled about
   * was and is, and `project` what says how large the material is (`projectForFaces`). Gives, each as long as `old`: the old shapes
   * scaled, the index in `found` of the shape each is or null, and for an outline the key of each of its levels to its keys now.
   */
  matchScaled(project: Project, old: ScaledShape[], found: FoundShape[], before: PlacedModel, after: PlacedModel, from: [number, number, number], to: [number, number, number]): { shapes: ScaledShape[]; matches: (number | null)[]; levels: [string, string[]][][] };
  /** The angles a placing is turned by, as `modelTurned` takes them. */
  modelAngles(placed: PlacedModel): [number, number, number];
  /**
   * Which of a part's new shapes each of its old shapes is, as long as `old`: the index in `found` of the shape it is, or null for
   * one the new file does not have. `old` is the part's shapes as the drawing has them, in its order; `found` what
   * `modelFeaturesNoted` gave for the new file. Slice 3.7: the core's `matchFeatures`.
   */
  matchFeatures(old: { outer: Ring; holes: Ring[]; feature: Feature }[], found: FoundShape[]): (number | null)[];
  /**
   * Each shape offset by `delta` mm on its own, as a filled area: positive outwards, negative inwards, corners round. For each
   * shape in turn, the pieces it gives: one as a rule, one for each part where it splits, none where nothing is left of it.
   */
  offsetShapes(shapes: { outer: Ring; holes: Ring[] }[], delta: number): { outer: Ring; holes: Ring[] }[][];
  /**
   * The keys of an outline's new areas, `found`, that the levels `picked` of its old areas, `old`, are: by key, else by the same
   * floor and enough of the same place; a key no new area is stays, lost. The core's `carriedLevels`.
   */
  carriedLevels(picked: string[], old: FlatArea[], found: FlatArea[]): string[];
  /** The tools, materials and profiles the app can start a tool list with. */
  starterLibrary(): ToolLibrary;
  /** Reads a tool-library file of any supported format version. */
  libraryFromFile(text: string): ToolLibrary;
  /** Validates the tools and what they refer to, and returns the file text. */
  libraryToFile(library: ToolLibrary): string;
  /** A starting point for a tool's cutting settings in a material. Its status says whether there are values, and whether to trust them. */
  suggestFeeds(tool: Tool, material: string, options: FeedOptions): FeedSuggestion;
  /** The height of the ridges that passes `stepover` mm apart leave on a flat floor, mm: for a ball end mill, else null (also for a stepover below 0 or wider than the tool). */
  scallopHeight(tool: Tool, stepover: number): number | null;
  /** The stepover whose ridges on a flat floor are `height` mm high, at most the tool's diameter: for a ball end mill, else null (also for a height below 0). */
  stepoverForScallop(tool: Tool, height: number): number | null;
  /** The suggestion at each of the five stops, gentlest first. */
  suggestStops(tool: Tool, material: string, flags: FeedFlags): FeedSuggestion[];
  /** The standard name to offer for a tool, or null. `named`: the name a V-bit is read by; `taken`: every other tool's name and shown name. */
  suggestName(tool: Tool, named: string, taken: string[]): { name: string; accepted: string[] } | null;
  /** A tool list as a Makera CAM or Makera Studio library. `now`: ISO-8601 UTC. */
  exportMakera(library: ToolLibrary, app: "cam" | "studio", now: string): MakeraExport;
  exportFusion(library: ToolLibrary): FusionExport;
  /** Holds an export of Makera CAM or Makera Studio against the tool list. */
  planMakeraImport(library: ToolLibrary, data: Uint8Array): MakeraImportPlan;
  /** The tool list with the ticked changes of a plan made to it. */
  applyMakeraImport(library: ToolLibrary, plan: MakeraImportPlan, selected: string[]): ToolLibrary;
  /** Everything the feeds model has for one cutting row; `profile` is null for a plain row. */
  suggestEntry(tool: Tool, material: string, profile: Profile | null, machine: Machine): FeedEntry;
  /** Holds a cutting row's numbers against the feeds model. */
  checkRow(tool: Tool, material: string, values: { rpm: number; feed: number; plunge: number; stepover: number; stepdown: number; adaptive: boolean }, machine: Machine): RowCheck;
  /** What wants looking at in a tool list, worst first. */
  needsAttention(tools: Tool[]): Attention[];
  /** A thread's bores, and what a thread mill makes of it: the circle its centre runs on, and its passes. */
  threadNumbers(ask: ThreadAsk): ThreadNumbers;
  /** The problem with the tool as text, or null when it is valid. */
  validateTool(tool: Tool): string | null;
  /** Why Makera CAM could not read the tool's shown name, or null when it can or the tool does not go there. */
  camNameProblem(tool: Tool): string | null;
  /**
   * Builds the G-code for one part of a step and simulates it. Fails with
   * every reason the part cannot be built, one per line of the error message.
   * `given`: the parts the page has of the models the build lacks (model/buildParts.ts); a lacking one not in it fails with `NOT_GIVEN`.
   */
  previewPart(project: Project, stepId: string, part: Part, given?: GivenMaps): PocketPreview;
  /** For a facing: how far above the surface its first pass begins, as given or as the list gives it. Null for any other step. */
  facingStart(project: Project, stepId: string): number | null;
  /** How wide a bevel each tool cuts from one track, its tip `tipClearance` clear of the edge, mm, in the tools' order: null for a tool that is no V-bit. */
  oneTrackWidths(tools: Tool[], tipClearance: number): (number | null)[];
  /** For a chamfer: how its edge would be cut, pass by pass, or why it cannot be. Null for any other step. */
  chamferPlan(project: Project, stepId: string): { plan: EdgePlan } | { problem: string } | null;
  /**
   * From where to where a step cuts each of its shapes: to the numbers typed into it, or, tied to the model, from each shape's top
   * to its floor. Else everything that keeps it from being cut as it is, in words. Null for a step not in the project.
   */
  stepCuts(project: Project, stepId: string): { cuts: ShapeCut[] } | { refused: string[] } | null;
  /**
   * Of a tied pocket, contour or drilling: by shape and by level the highest wood over it and beside it, and, for `line` (two
   * points on the stock, mm), the wood's heights along it, for the side view. May take long: it works the stock out step by step.
   * Null where the stock cannot be worked out, and while this build of the core has no such call (slice 2).
   */
  stepWood(project: Project, stepId: string, line: [[number, number], [number, number]] | null): StepWood | null;
  /**
   * Takes the stock through every inlay and operation of the project, in the order of the list, and makes the files for the
   * stock. Fails only for a project without a drawing. Each part of the drawing's models is checked against on the way, by its
   * map: the core is given first the map of each part that it lacks (model/maps.ts). `given` are the parts the page has of
   * those, and the models whose files it has not; a lacking part that is in neither fails with `NOT_GIVEN`, and it is asked again.
   * A part with no map is unchecked, and the core says why.
   */
  stockTimeline(project: Project, given?: GivenMaps): StockTimeline;
  /** The ids of the project's models whose maps the core lacks and can still be given (model/maps.ts). The project's maps are held from then on. */
  modelMapsLacking(project: Project): number[];
  /** One file for the picked entries of the list, which have to stand between the same two steps done by hand. Fails with every reason it cannot be made, one per line of the error message. */
  exportSteps(project: Project, stepIds: string[], given?: GivenMaps): Built;
  /** The ids of the project's models whose triangles the core lacks for building and can still be given (model/buildParts.ts): none for a project with no pocket down to the part. With `stepId`, the parts of that step's build, which the core holds before the others. */
  buildPartsLacking(project: Project, stepId?: string): number[];
  /** Which side of the material each step of the list is cut from, and how the material lies, in the order of the list. Of the steps and their turns only: the drawing is not read. */
  stepSides(project: Project): StepSide[];
  /** How the material is held, the bar, the places no tool goes and the module's sizes. */
  materialHeld(project: Project): MaterialHeld;
  /** How the material is held, the bar, the places no tool goes and the module's sizes. */
  materialHeld(project: Project): MaterialHeld;
  /** How the machine's stepped jaws stand on the bar: their steps, and what a caliper should read across them; null on the bed and where the machine says "none". */
  jawsOnBar(project: Project): JawsOnBar | null;
  /** How deep a bit reaches along the bar on the 4th axis, and what a step that makes a cut there is refused in; null on the bed and with no drawing. */
  reachOnBar(project: Project, ask: ReachAsk): BarReach | null;
  /** Where a bit never cuts along the bar on the 4th axis and where a part fits, or of the bar alone; null on the bed and with no drawing. */
  clearancesOnBar(project: Project, ask: ClearancesAsk): BarClearances | null;
  /** The page of a face of the material: the top and the bottom have the drawing's, an edge the material stood on it, seen from above. Fails for a project with no drawing. */
  facePage(project: Project, face: Face): FacePage;
  /** The face of the material nearest a direction of the material as it first lay (a part's face's normal), how far off it is, and the turn that brings it up from the lie `rotation` (a `StepSide`'s). A sloped face is the page's to refuse. */
  nearestFace(rotation: number[][], direction: [number, number, number]): Nearest;
  /**
   * The stock seen from a face at point `at` of the list (0 the fresh stock, n after step n), of the timeline `stockTimeline` last made
   * for this very project: the heights are those of `seenFromHeights`, laid as `seen` says. Null where no view is kept of that face
   * there, or where the timeline held is not of this project (ask `stockTimeline` first).
   */
  seenFrom(project: Project, at: number, face: Face): { seen: SeenFrom; heights: Float32Array } | null;
  /**
   * As `seenFrom`, seen from above with the bar on the 4th axis turned to `angle`, any angle. Null for a list of quarter angles
   * alone (which `seenFrom` answers for), on the bed, past the end of the list, and where the timeline held is not of this project.
   * Takes a quarter of a second and more: for a click, not for a drag.
   */
  seenAtAngle(project: Project, at: number, angle: number): { seen: SeenAtAngle; heights: Float32Array } | null;
  /** The angle that brings a direction of the material as it first lay (a part's face's normal) straight up, with the bar now at `angle`; or why none does. */
  angleBringingUp(angle: number, direction: [number, number, number]): BroughtUp;
  /** The page of the bar turned to `angle`. Fails on the bed and for a project with no drawing. */
  anglePage(project: Project, angle: number): AnglePage;
  /**
   * As `modelFeaturesOfFace`, the part's shapes seen with the bar turned to `angle`, any angle; their keys say it (`a30:…`). Fails on
   * the bed, with no drawing and for a part that does not stand inside the bar.
   */
  modelFeaturesOfAngle(name: PartName, placed: PlacedModel, range: [number, number] | null, project: Project, angle: number, part?: GivenPart): { shapes: FoundShape[]; notes: string[]; unreached?: number };
  /** Builds and simulates both parts of a V-carve inlay and measures their fit. */
  checkFit(project: Project, stepId: string, given?: GivenMaps): FitCheck;
}

export type CoreMethod = keyof CoreApi;

export interface CoreRequest<M extends CoreMethod = CoreMethod> {
  id: number;
  method: M;
  args: Parameters<CoreApi[M]>;
}

export type CoreResponse =
  | { id: number; ok: true; value: unknown }
  | { id: number; ok: false; error: string };

/**
 * What long work in the core is doing. Of the list: "list" it is taken
 * through from its step `done` on, the steps before being kept from the last
 * time, and at the end, with `done` at the total, it is through; "plug" an
 * inlay's plug or inserts are made, "build" a step's file is worked out,
 * "ahead" a copy of the stock is cut with a step's file ahead of its turn,
 * "step" the stock is cut with a step, or the step is done by hand or left
 * out; all of these are counted in the steps of the list, `done` being the
 * step's place in it. Of a file:
 * "paths" its toolpaths are worked out, counted in levels (`done` of `total`) for a pocket down to the part, else with no count,
 * "write" it is written and read back,
 * "cut" a board is cut with it, counted in its moves. "fit": a plug is fitted
 * into its pocket. Of a part: "shapes" its shapes are being found, counted (`done` of `total`).
 */
export type ProgressStage = "list" | "plug" | "build" | "ahead" | "step" | "paths" | "write" | "cut" | "fit" | "shapes";

/** How far a call is: its stage and, for a stage that is counted, how many of its `total` parts are `done`. Both are 0 for one that is not. */
export interface CoreProgress {
  stage: ProgressStage;
  done: number;
  total: number;
}

/** A word of progress for the call `id`, sent while it goes on. */
export interface CoreNote {
  id: number;
  progress: CoreProgress;
}

/** Whatever the worker sends: words of progress, then the answer. */
export type CoreMessage = CoreResponse | CoreNote;
