// What an agent can do in the app: each command is one thing a person does
// on the screens, named and typed for something other than a mouse. A
// command changes the app through the same actions the screens dispatch, so
// what it does shows on the page, is saved as the user's own changes are,
// and a change to the drawing is one step of its undo history.
//
// A change to the project is checked by the core before it is made, as a
// project file is when it is written: a command never leaves the project in
// a state the app could not save.

import { threadMillFor, threadMillProblems } from "../model/threads";
import { withThreadMillPicked } from "./threadMill";
import { core } from "../core/client";
import { problemsSaid, rapidAbout, rapidAboutSteps } from "./rapidProblems";
import { fitListSaid, STOCK_LIST_ABOUT, stockListSaid } from "./listSaid";
import { listChecks, listSays, saysOfFile, type ListSays } from "../state/listSays";
import type { RapidMoves } from "../model/rapidMoves";
import type {
  Built,
  BuildStats,
  CutResult,
  CutValues,
  CuttingSettings,
  Design,
  DesignRegion,
  PlacedModel,
  PocketPreview,
  SimProblem,
  Project,
  Ring,
  LevelCut,
  ShapeCut,
  Step,
  StepSide,
  StepType,
  StockTimeline,
  TimelineStep,
  Task,
  Tool,
  ToModel,
  ToolKind,
  ToolLists,
} from "../core/types";
import { buildBegins, exportStepsOf, isCancelled, recordBuilt, stockOf } from "../state/work";
import { changedCuts, changedSinceBuilt } from "../model/built";
import {
  addLine,
  heldByPart,
  linesRefused,
  modelBox,
  addShape,
  duplicateShapes,
  emptiedSteps,
  mirrorOnBoard,
  moveOnBoard,
  removeShapes,
  rotateOnBoard,
  scaleOnBoard,
  trimBoard,
} from "../state/arrange";
import { activeLayerOf } from "../state/layers";
import { OFFSET_MOST, offsetAreas, offsetDelta, offsetLayer, offsetOutcome, offsetRefusal } from "../state/offset";
import { MOST_RAMP_ANGLE, cutMaterials, defaultRampAngle, libraryRampAngle, rampAngleChanged, rampAngleOf, stepRamps, withRampAngles } from "../state/ramp";
import { edgeAround, edgeCount, freshTabs, isPlace, mirrorProject, placeOnBoard, placesOf, pointOnRing, ringField, ringOutline, stepNearest, stepOutlines, tabsByUsed, takesPlaces, uncutPlace, withPlaces } from "../state/tabPlaces";
import {
  DEFAULT_SETUP,
  DEFAULT_FACING_DEPTH,
  DEFAULT_STOP_PAST,
  SETUP_LIMITS,
  type SetupNumberKey,
  STEP_LABELS,
  TOOL_KIND_LABELS,
  allMaterials,
  currentResult,
  defaultInlay,
  drillingTool,
  drillSettingsProblem,
  taskSettingsProblem,
  contourSettingsProblem,
  correctedLog,
  contourAsSaid,
  feedMaterial,
  isAdaptive,
  isBuiltInMaterial,
  materialLabel,
  today,
  displayName,
  emptyDesign,
  glueOf,
  glueStep,
  isByHand,
  isSuppressed,
  withSuppressed,
  isInlay,
  partName,
  partsOf,
  missingFor,
  missingSettings,
  newId,
  newProject,
  hasBacker,
  newStep,
  regionOwners,
  resolveTool,
  sawOf,
  sawStep,
  stepColor,
  pickedStockColor,
  stepSetup,
  stepToolIds,
  stockColor,
  trimFacing,
  withSetupChange,
  withoutStep,
} from "../state/model";
import { SMALLEST_DRAWN, drawnLine, ellipseRing, polygonRing, rectangleRing } from "../state/shapes";
import {
  loadStoredProject,
  message,
  type Action,
  type AppState,
  type Output,
  type Timeline,
} from "../state/store";
import { hasUnsaved } from "../state/unsaved";
import { LEAST_RUN_MINUTES, MOST_RUN_MINUTES, entryMinutes, runGroups, runRefused, withRun, type RunGroup } from "../state/runLog";
import { RunNotKept, RunRefused, filesMissing, makeStepFiles, refusedSaid, stepRun, writeRun } from "../state/stepRun";
import { fileChecks } from "../components/fileStatus";
import { isCutThrough } from "../components/noteKinds";
import * as db from "../storage/home";
import { packed, unpacked } from "../storage/modelFile";
import { loadPart } from "../state/loadPart";
import { bodyCount } from "../model/bodies";
import { alongOf, stretchLength } from "../model/stretch";
import { bitAngle, countedShapes, isPlainEdge, MOST_MARGIN, shapeCountOf, shapesLost, shapesOf as partShapes, turningSteps } from "../model/features";
import { bringingTo, featuresOf, lookAgain, partOf, replacingTo } from "../model/live";
import { foundOf, modelNotes } from "./partSaid";
import { asTurned } from "../model/turnedParts";
import { errorsOf, faceSaid, noSideReaches, noSideReachesOfParts, partOtherSide, placeNewStep, updateRefused, waitingFor, waitingSteps, waitsSaid } from "./otherSide";
import { replaceModel } from "../model/replace";
import { carriable, inDrawing, liftedTo, movedTo, MOST_AWAY, ofBody, removeModel, stoodOn, turnedTo, withModel } from "../model/place";
import { rewriteShapes } from "../model/rewrite";
import { alikeGroups } from "../model/alike";
import { canTie, downToPartShapes, isTied, MARGIN, shapeKinds, takesMargin, tieOf, vbitProblem, withShapesChosen } from "../model/tie";
import { oneTrackWidthsOf, plainCutOf, withOneTrackBit, type OneTrackWidths } from "../model/edgeBits";
import { keysOf, levelsOf, levelWords, lostLevelsSaid, withLevels, wholePartOf } from "../model/levels";
import { letterWords } from "../model/groups";
import { depthsHeld, depthsOf, withStaleLevelCutsDropped, depthsProblem, endTyped, isShapeKey, levelCutsOf, levelCutsProblem, MOST_PAST, notAShapeKey, startsOf, startsProblem, toThousandths, withOwnDepthsDropped } from "../model/depths";
import { withDepthFollowing, withDepthToPart } from "../model/facingDepth";
import { thicknessLying } from "../model/lyingAt";
import { PAGE_LIE } from "../model/lie";
import { stepWhereBy, stepWhereNew } from "../state/stepWhere";
import { MOST_ALLOWANCE, MOST_DEEPEST, MOST_START, offersDownToPart, toModelOf, toModelProblem, withToModelNumber, type ToModelKey } from "../model/downToPart";
import { MOST_WIDTH, stepWidth, widthsAfter, widthsHeld, widthsOf, widthsProblem } from "../model/widths";
import { partialEdgeRefused, plainEdgeRefused } from "../model/tiedLook";
import type { ReadPart } from "../model/reader";
import { UPS } from "../model/turn";
import { stretchForPart } from "../model/turningNew";
import { openedNote, readFrom } from "../state/barRecounted";
import { GROOVE_MILLS } from "../model/grooves";
import { isTurn } from "../state/turn";
import { faceOfShape, isEdgeShape } from "../model/shapeFaces";
import { isFolderPath } from "../state/folders";
import { fileStem } from "../util/files";
import type { Host } from "./host";
import { ANGLES_SAID, ANGLES_SCHEMA, anglesRefused, standingSaid, turnByAngles } from "./tilted";
import { AXIS_SAID, axisStepSaid, axisTurnHasNoFile, coreRefuses, coreWords, guarded, holdingSaid, isOnAxis, isTurnOnAxis, stepsGivenIn, turnSettings, turnsOfFile } from "./axis";
import { AXIS_STOCK_FIELDS, touchesAxis } from "./axisStock";
import { barReachCommand } from "./barReach";
import { stockWithStartFace } from "./jawsStart";
import { machineCommands } from "./machine";
import { sizeCommands } from "./madeShapes";
import { facesCommand, picksGiven, withPicks } from "./pickedFaces";
import { withFinishing } from "./finish";
import { isHeld } from "../components/givenOut";
import { boardSaid, fileBoardSaid, seenAtAngleSaid, shapeAngleSaid, shapesKept, thicknessSaid, withFaceAngle } from "./slant";
import { isAxisTurn } from "../state/axisTurn";
import { differencesSaid, settingsOf, setupDifferences } from "./defaults";
import { drawingSvg, reliefPng, svgToPng } from "./render";
import { ORIGIN_XS, ORIGIN_YS, ORIGIN_ZS, originOf, originToKeep } from "../state/origin";
import { stepBetweenAs } from "./between";
import { againstLegend, describeAgainst, describeHeldAt, describeLastCheck, describeLastStep, whyNoColours } from "./check";
import { SMALLEST_SAID_RANGE, smallestSaid, withSmallestSaid } from "../model/smallest";
import { snapshotGrid } from "../model/snapshotGrid";
import { object, problemWith, type Schema } from "./schema";
import { SEEN_FROM_FACES, seenFromSaid } from "./seenFrom";
import { isTurningType, STEP_TYPES, TURNING_ADD_SAID, TURNING_BUILD_SAID, TURNING_KEYS, TURNING_SETUP, TURNING_UPDATE_SAID, partEndAsSaid, turningAdded, turningBuiltSaid, turningChecked, turningRead, placedAboveSaid, placeAbove, listWith, turningSettings } from "./turningSteps";
import { TURN_NOTES, TURN_WHAT, belowSaid, builtTab, tabsOfBuilt, fileSide, newTurn, sidesError, sidesFor, sidesOfList, stockSizeOf, tabsAsDrawn, turnAddRefused, turnUpdateRefused, turnsBetween, updatedTurn, withSide, sideSaid, type SidesSaid, UNASKED } from "./turn";

/**
 * Why a command did not do what it was asked: the code a caller branches on,
 * the message a person reads.
 *
 * - `unknown_command`: no command by that name
 * - `invalid_input`: the input does not fit, or would leave the project invalid
 * - `not_found`: a shape, step, tool or project named does not exist
 * - `invalid_state`: the app as it stands is in the way
 * - `busy`: the app is still loading
 * - `failed`: the work ran and did not succeed
 */
export class CommandError extends Error {
  constructor(
    readonly code:
      | "unknown_command"
      | "invalid_input"
      | "not_found"
      | "invalid_state"
      | "busy"
      | "failed",
    text: string,
  ) {
    super(text);
  }
}

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Input = Record<string, any>;

export interface Command {
  /** Lower case, words joined by underscores: the thing first, then what is done to it. */
  name: string;
  /** A few words, as a menu would say it. */
  title: string;
  /** For the agent: what it does, what it answers, and what to know before calling it. */
  description: string;
  inputSchema: Schema;
  /** Changes nothing. */
  readOnly?: boolean;
  /** Takes a file: the relay reads it from a `path` and hands it over as `file: { name, text }`. */
  takesFile?: boolean;
  /** Answers `files: [{ name, text }]`, which the relay writes to disk. */
  givesFiles?: boolean;
  run(input: Input, host: Host): Promise<unknown>;
}

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** An object's numbers to three decimals, as the rest of an answer's are: what the file holds is stored as it came, with its float noise. */
export function rounded<T extends object>(values: T): T {
  return Object.fromEntries(Object.entries(values).map(([k, v]) => [k, typeof v === "number" && Number.isFinite(v) ? r3(v) : v])) as T;
}
const ids = (description: string): Schema => ({
  type: "array",
  items: { type: "integer", minimum: 0 },
  minItems: 1,
  description,
});

function designOf(state: AppState) {
  const design = state.project.design;
  if (!design)
    throw new CommandError(
      "invalid_state",
      "The project has no stock yet. Call stock_set to make one, or drawing_import to bring a drawing in.",
    );
  return design;
}

function shapesOf(state: AppState, wanted: number[]): number[] {
  const have = new Set(designOf(state).regions.map((r) => r.id));
  const missing = wanted.filter((id) => !have.has(id));
  if (missing.length > 0)
    throw new CommandError(
      "not_found",
      `The drawing has no shape ${missing.join(", ")}. project_get lists the shapes.`,
    );
  return [...new Set(wanted)];
}

/**
 * The shapes named, for a command that changes shapes by hand: a part's shape is refused, since it is written from its model and
 * moves with its part. A model's shape whose part is no longer in the drawing is taken as drawn.
 */
function drawnShapesOf(state: AppState, wanted: number[]): number[] {
  const picked = shapesOf(state, wanted);
  const design = designOf(state);
  const held = heldByPart(design);
  const models = new Set(design.regions.filter(held).map((r) => r.id));
  const theirs = picked.filter((id) => models.has(id));
  if (theirs.length > 0)
    throw new CommandError(
      "invalid_input",
      theirs.length === 1
        ? `Shape ${theirs[0]} is the model's: it moves with its part. model_place moves the part, model_scale makes it another size, model_remove takes it away.`
        : `Shapes ${theirs.join(", ")} are the model's: they move with their part. model_place moves the part, model_scale makes it another size, model_remove takes it away.`,
    );
  return picked;
}

function stepOf(state: AppState, id: string): Step {
  const step = state.project.steps.find((j) => j.id === id);
  if (!step)
    throw new CommandError(
      "not_found",
      `The project has no step "${id}". project_get lists the steps.`,
    );
  return step;
}

function boxOf(ring: Ring): [number, number, number, number] {
  const box: [number, number, number, number] = [
    Infinity,
    Infinity,
    -Infinity,
    -Infinity,
  ];
  for (const [x, y] of ring) {
    box[0] = Math.min(box[0], x);
    box[1] = Math.min(box[1], y);
    box[2] = Math.max(box[2], x);
    box[3] = Math.max(box[3], y);
  }
  return box;
}

/** A model's shape's heights as depths below the surface of stock `thickness` mm thick: where its material begins, and its floor or "through". */
function shapeDepths(feature: NonNullable<DesignRegion["feature"]>, thickness: number) {
  const tip = feature.hole?.end === "point" ? feature.hole.tip : undefined;
  return {
    from: r3(Math.max(0, thickness - (feature.top ?? thickness))),
    // A hole ending in a point goes down to its point; the bottom of its cylinder, where its full width ends, is said beside.
    to: feature.floor <= 1e-6 ? ("through" as const) : r3(thickness - (tip ?? feature.floor)),
    ...(tip !== undefined ? { fullWidthTo: r3(thickness - feature.floor) } : {}),
  };
}

/**
 * The levels of a part's outline that a Pocket can pick one by one, the highest floor first: each by its key, from and to as a
 * shape's, open to the side or not, and in a few words. Of an outline whose levels have no keys yet, why they cannot be picked.
 */
function outlineLevels(r: DesignRegion, thickness: number) {
  const feature = r.feature;
  if (!feature || feature.kind !== "outline" || feature.lost) return {};
  if ((feature.areas ?? []).some((area) => !area.key))
    return { levelsNote: "Its levels cannot be picked one by one until the part's STEP file is read again: ask the user to open the project with the file at hand." };
  const levels = levelsOf(r);
  if (levels.length === 0) return {};
  return {
    levels: levels.map((area) => ({
      key: area.key!,
      from: r3(Math.max(0, thickness - (area.top ?? thickness))),
      to: area.floor <= 1e-6 ? ("through" as const) : r3(thickness - area.floor),
      open: area.open === true,
      label: `${levelWords(area, thickness)}${area.open ? ", open to the side" : ""}`,
    })),
  };
}

/** An edge's numbers without its stretch, which is told apart (`alongSaid`). */
function withoutAlong<T extends { along?: unknown }>(edge: T): Omit<T, "along"> {
  const { along: _along, ...rest } = edge;
  return rest;
}

/**
 * Of a bevel or rounding along part of its rim only: the stretch of the shape's outer ring it runs along, as the file keeps it
 * (`from` and `to`, places counted as tabsFree's are), how long that is (mm) and the x, y on the stock of its two ends. Nothing for
 * a bevel all the way round.
 */
function alongSaid(r: DesignRegion): { along?: { from: number; to: number; length: number; fromPoint: { x: number; y: number }; toPoint: { x: number; y: number } } } {
  const along = alongOf(r.feature);
  if (!along) return {};
  const [a, b] = [pointOnRing(r.outer, along.from), pointOnRing(r.outer, along.to)];
  return { along: { from: r3(along.from), to: r3(along.to), length: r3(stretchLength(r)!), fromPoint: { x: r3(a[0]), y: r3(a[1]) }, toPoint: { x: r3(b[0]), y: r3(b[1]) } } };
}

function describeShape(r: DesignRegion, owners: Map<number, Step>, thickness?: number, sides: StepSide[] = []) {
  const [x0, y0, x1, y1] = boxOf(r.outer);
  return {
    id: r.id,
    x: r3(x0),
    y: r3(y0),
    width: r3(x1 - x0),
    height: r3(y1 - y0),
    holes: r.holes.length,
    inlay: owners.get(r.id)?.id ?? null,
    // A model's shape: which part it is of, and what of it; written from the model, never changed by hand.
    ...(r.feature
      ? {
          model: r.feature.model,
          ...faceSaid(r.feature, sides),
          ...shapeAngleSaid(r.feature.key),
          kind: r.feature.kind,
          ...(thickness !== undefined ? shapeDepths(r.feature, thickness) : {}),
          ...(r.feature.open !== undefined ? { openMargin: r3(r.feature.open) } : {}),
          // The outline's areas at flat heights, which a Pocket on it clears: how many, not their points.
          ...(r.feature.areas?.length ? { areas: r.feature.areas.length } : {}),
          ...(thickness !== undefined ? outlineLevels(r, thickness) : {}),
          ...(r.feature.hole ? { hole: rounded(r.feature.hole) } : {}),
          // The file's numbers, a bevel's angle off upright among them, with the included angle of the V-bit that cuts it beside.
          // A plain edge, sharp: its side alone, and that it is plain. Only a chamfer takes it, to the width typed.
          ...(r.feature.edge && isPlainEdge(r.feature)
            ? { edge: { side: r.feature.edge.side, plain: true as const } }
            : r.feature.edge
              ? { edge: { ...rounded(withoutAlong(r.feature.edge)), ...(bitAngle(r.feature.edge) !== undefined ? { vBitAngle: r3(bitAngle(r.feature.edge)!) } : {}), ...alongSaid(r) } }
              : {}),
          ...(r.feature.lost ? { lost: true } : {}),
        }
      : {}),
    // An open line: no area, and only a contour runs along it.
    ...(r.open
      ? {
          open: true,
          length: r3(
            r.outer.reduce(
              (sum, p, i) =>
                i === 0
                  ? 0
                  : sum +
                    Math.hypot(
                      p[0] - r.outer[i - 1][0],
                      p[1] - r.outer[i - 1][1],
                    ),
              0,
            ),
          ),
        }
      : {}),
  };
}

/** Every tool a step may name: the tool list's, and the copies the project carries of tools that are no longer in it. */
function everyTool(state: AppState): Tool[] {
  return [
    ...state.tools,
    ...state.project.tools.filter(
      (t) => !state.tools.some((own) => own.id === t.id),
    ),
  ];
}

/** The numbers of a cutting row, as a command takes them. */
const CUT_VALUES: Record<string, Schema> = {
  rpm: { type: "integer", minimum: 1, maximum: 1_000_000 },
  feed: { type: "number", exclusiveMinimum: 0, maximum: 1_000_000 },
  plunge: { type: "number", exclusiveMinimum: 0, maximum: 1_000_000 },
  stepover: {
    type: "number",
    exclusiveMinimum: 0,
    maximum: 1000,
    description: "mm, whatever stepoverUnit says",
  },
  stepoverUnit: { type: "string", enum: ["mm", "percent"] },
  stepdown: { type: "number", exclusiveMinimum: 0, maximum: 1000 },
  passes: { type: "integer", minimum: 1, maximum: 1000 },
};

/** A row's numbers, as a log entry records them. */
function rowValues(row: CuttingSettings): CutValues {
  const values: CutValues = {
    rpm: row.rpm,
    feed: row.feed,
    plunge: row.plunge,
    stepover: row.stepover,
    stepdown: row.stepdown,
  };
  if (row.stepoverUnit !== undefined) values.stepoverUnit = row.stepoverUnit;
  if (row.passes !== undefined) values.passes = row.passes;
  return values;
}

/** A row as a command answers it: its numbers, and the result that counts for it now. */
function rowAnswer(row: CuttingSettings) {
  return {
    row: row.profile ? `${row.material}@${row.profile}` : row.material,
    ...rowValues(row),
    result: currentResult(row) ?? null,
    logEntries: row.log?.length ?? 0,
  };
}

/** A tool of the user's own list, and the place of one of its rows. A copy that only a project carries is not changed here. */
function ownRow(state: AppState, toolId: string, key: string): [Tool, number] {
  const tool = state.tools.find((t) => t.id === toolId);
  if (!tool) {
    const inProject = state.project.tools.some((t) => t.id === toolId);
    throw new CommandError(
      "not_found",
      inProject
        ? `"${toolId}" is only in this project, not in the tool list: it cannot be changed here.`
        : `There is no tool "${toolId}". tools_list gives the tools and their ids.`,
    );
  }
  const [material, profile, ...more] = key.split("@");
  if (!material || profile === "" || more.length > 0)
    throw new CommandError(
      "invalid_input",
      `"${key}" is not a row: name it as a material key, or material@profile.`,
    );
  const index = tool.cutting.findIndex(
    (c) =>
      c.material === material &&
      (c.profile ?? undefined) === (profile || undefined),
  );
  if (index < 0) {
    const rows =
      tool.cutting
        .map((c) => (c.profile ? `${c.material}@${c.profile}` : c.material))
        .join(", ") || "none";
    throw new CommandError(
      "not_found",
      `"${shown(tool)}" has no cutting row "${key}". Its rows: ${rows}.`,
    );
  }
  return [tool, index];
}

/** The row the key names in the list as it is now, or undefined. */
function rowNow(
  state: AppState,
  toolId: string,
  key: string,
): CuttingSettings | undefined {
  const [material, profile] = key.split("@");
  return state.tools
    .find((t) => t.id === toolId)
    ?.cutting.find(
      (c) =>
        c.material === material &&
        (c.profile ?? undefined) === (profile || undefined),
    );
}

/** Checks a changed tool, and the list with it, as the tool sheet and a saved tool file are checked. */
async function checkedTools(state: AppState, changed: Tool): Promise<void> {
  const problem = await core.call("validateTool", changed);
  if (problem) throw new CommandError("invalid_input", problem);
  try {
    await core.call("libraryToFile", {
      ...state.lists,
      tools: state.tools.map((t) => (t.id === changed.id ? changed : t)),
    });
  } catch (e) {
    throw new CommandError("invalid_input", message(e));
  }
}

/** A tool's name as the tool list shows it, with its coating. */
const shown = (tool: Tool | undefined) =>
  tool ? displayName(tool.name, tool.coating) : null;

/** A step's tabs put where they are wanted and its free edges, each with where it lies on the stock; nothing for a step with none. */
function describePlaces(step: Step, state: AppState) {
  const design = state.project.design;
  const { tabsAt, tabsFree } = placesOf(step.task);
  if (!design || (tabsAt.length === 0 && tabsFree.length === 0)) return {};
  const regions = new Map(design.regions.map((r) => [r.id, r]));
  const xy = (shape: number, at: number, ring?: number) => {
    const region = regions.get(shape);
    const q = region && placeOnBoard(design, region, at, ring);
    return q ? { x: r3(q[0]), y: r3(q[1]) } : {};
  };
  return {
    ...(tabsAt.length > 0 ? { tabsAt: tabsAt.map((t) => ({ shape: t.shape, ...ringField(t.ring), at: t.at, ...xy(t.shape, t.at, t.ring) })) } : {}),
    ...(tabsFree.length > 0
      ? { tabsFree: tabsFree.map((f) => ({ shape: f.shape, ...ringField(f.ring), from: f.from, to: f.to, fromPoint: xy(f.shape, f.from, f.ring), toPoint: xy(f.shape, f.to, f.ring) })) }
      : {}),
  };
}

/** Every tab the step's last files on the page leave, by file: while the project is as it was when they were made. */
function describeTabsLeft(step: Step, state: AppState, said: SidesSaid) {
  const tabs = freshTabs(state.output, step.id, state.project);
  if (!tabs) return {};
  // Their places are in the drawing's frame, as the shapes' are, also for a step after a turn over.
  const drawn = tabsAsDrawn(state.project.steps, said, step.id, (part) => state.output!.parts[part]!.built.stock, tabs);
  return drawn ? { tabsLeft: drawn.map(({ part, tab }) => ({ file: partName(part, step), ...builtTab(tab) })) } : {};
}

function describeStep(step: Step, state: AppState, said: SidesSaid = UNASKED) {
  const { project } = state;
  const task = step.task;
  // Shapes of a face that is not up where the step stands: it waits, and gives no file.
  const waits = waitingFor(project, step, said.sides);
  return {
    id: step.id,
    name: step.name,
    type: task.type,
    kind: isInlay(task) ? "inlay" : task.type === "turn" && isAxisTurn(task) ? "turn on the axis" : isByHand(task) ? "by hand" : "operation",
    ...axisStepSaid(step, project),
    shapeIds: step.regionIds,
    ...(isInlay(task)
      ? { material: step.material, color: stepColor(step, project.steps) }
      : {}),
    task: taskSaid(task, holdsPlainEdge(step, project.design)),
    // How a contour's or flat inlay's tabs are set as it is cut, also where the task leaves it out: a plug on a backer evenly.
    ...(task.type === "contour" || task.type === "flat" ? { tabsBy: tabsByUsed(task) } : {}),
    ...describePlaces(step, state),
    ...describeTabsLeft(step, state, said),
    // The clearances, tabs, ramp and finishing allowance its files are cut with: its own, or the project's where it has none.
    setup: rounded(stepSetup(step, project)),
    // The angle each of its files ramps at, and in what material: what setup.rampByMaterial and the project's rampAngles come to.
    ...(isByHand(task)
      ? {}
      : { ramps: stepRamps(step, project, stepSetup(step, project)).map((r) => ({ file: r.name, material: r.material, angle: r3(r.angle) })) }),
    // Of a pocket on a part's outline, the levels it clears, by outline: an outline not named is cleared whole.
    ...(tieOf(step)?.levels ? { levels: tieOf(step)!.levels } : {}),
    ...(step.rowProfiles ? { rowProfiles: step.rowProfiles } : {}),
    ...(step.cutOverrides ? { cutOverrides: step.cutOverrides } : {}),
    ...(step.cutOutToolId ? { cutOutToolId: step.cutOutToolId } : {}),
    /** Left out of the files and of the stock: it is, or it is done by hand for an inlay that is. */
    ...(isSuppressed(step, project.steps)
      ? {
          suppressed: true,
          ...(step.suppressed ? {} : { suppressedWithInlay: true }),
        }
      : {}),
    tools: stepToolIds(step).map((id) => ({
      id,
      name: shown(resolveTool(id, state.tools, project)),
      numberInFiles: project.toolNumbers?.[id] ?? null,
    })),
    ...waitsSaid(waits),
    /** What has to be chosen before its files can be made, or null. */
    missing:
      missingFor(step, project.design, (id) => resolveTool(id, state.tools, project), thicknessSaid(said.sides, step.id, project), waits) ??
      lostLevelsSaid(step, project.design) ??
      missingSettings(step, everyTool(state), state.lists, project),
  };
}

/**
 * A step's settings as an agent is told them: the levels a pocket picks are said beside, as `levels`, and set so. A chamfer tied to
 * the model says no side: each edge's own, which the part gives under its shape, is cut; the step's is kept unused. It says its width
 * only where it holds a plain edge (`plain`), which it bevels to that width where none is typed for it; otherwise the width is unused.
 */
export function taskSaid(task: Task, plain = false): Partial<Task> {
  if (!canTie(task) || !task.fromModel) return task;
  const { levels: _beside, ...fromModel } = task.fromModel;
  const said = { ...task, fromModel } as Partial<Task> & { side?: unknown; width?: unknown };
  if (task.type === "chamfer") {
    delete said.side;
    if (!plain) delete said.width;
  }
  return said;
}

/** Whether a step holds a part's plain edge, not lost: a lost one is cut by nothing, and uses no width. */
const holdsPlainEdge = (step: Pick<Step, "regionIds">, design: Design | null | undefined): boolean =>
  design?.regions.some((r) => step.regionIds.includes(r.id) && isPlainEdge(r.feature) && !r.feature?.lost) ?? false;

const SHAPES_MOST = 400;

/** How many plain edges a part has, not lost, as `plainEdges` beside its shapes; nothing for none. */
function plainCount(design: Design | null | undefined, model: number): { plainEdges?: number } {
  const n = design ? partShapes(design, model).filter((r) => isPlainEdge(r.feature) && !r.feature?.lost).length : 0;
  return n > 0 ? { plainEdges: n } : {};
}

/** A placed part as an agent is told of it: where the box round it lies in the stock, and how it stands. */
function describeModel(model: PlacedModel) {
  const [x0, y0, x1, y1] = modelBox(model);
  return {
    id: model.id,
    name: model.name,
    x: r3(x0),
    y: r3(y0),
    width: r3(x1 - x0),
    height: r3(y1 - y0),
    tall: r3(model.size[2]),
    lift: r3(model.lift ?? 0),
    ...standingSaid(model),
    // Which body of a file with several, counted from 0. Not said for all of them together.
    ...(model.body === undefined ? {} : { body: model.body }),
  };
}

function describeProject(state: AppState, said: SidesSaid = UNASKED) {
  const { project } = state;
  const design = project.design;
  const owners = regionOwners(project.steps);
  const alikes = design ? alikeGroups(design.regions) : new Map<number, number[]>();
  return {
    project: { id: project.id, name: project.name },
    stock: design
      ? {
          // A bar's sizes are mm, whatever the drawing's scale: its width is its length.
          width: r3(design.width * (isOnAxis(project) ? design.scale : 1)),
          height: r3(design.height * (isOnAxis(project) ? design.scale : 1)),
          thickness: project.base.thickness,
          material: project.base.material,
          color: stockColor(project, state.lists),
          ...(isOnAxis(project) ? {} : { origin: originOf(project.base.origin) }),
        }
      : null,
    shapeCount: shapeCountOf(design),
    // A part's plain edges last, so that the most listed leaves them out first.
    shapes: design
      ? [...design.regions.filter((r) => !isPlainEdge(r.feature)), ...design.regions.filter((r) => isPlainEdge(r.feature))]
          .slice(0, SHAPES_MOST)
          .map((r) => {
            const alike = alikes.get(r.id) ?? [];
            // A shape's heights are measured with its own face up: an edge's, against the stock's size that way.
            const face = faceOfShape(r.feature);
            // How high the material is seen at a shape's direction is not the page's to say: no depths for it.
            const thickness = face === null ? undefined : thicknessLying(PAGE_LIE[face], design, project.base.thickness);
            return { ...describeShape(r, owners, thickness, said.sides), ...(alike.length > 0 ? { alike } : {}) };
          })
      : [],
    ...(design && design.regions.length > SHAPES_MOST
      ? { shapesNote: `Only the first ${SHAPES_MOST} shapes are listed.` }
      : {}),
    ...(design?.models?.length
      ? (() => {
          const last = describeLastCheck(state.timeline, project);
          return {
            // How the stock last worked out differed from the parts, and whether that is out of date.
            stockCheck: last.stockCheck,
            models: design.models.map((model) => ({
              ...describeModel(model),
              // Those it has: not the lost ones, which steps keep and nothing cuts, and not its plain edges, counted beside.
              shapes: countedShapes(partShapes(design, model.id)).filter((r) => !r.feature?.lost).length,
              ...plainCount(design, model.id),
              // What a turn over brings up of it: its underside's shapes counted apart, and what only the other side sees.
              ...partOtherSide(design, model, said.sides),
              // What the core found of it that is no shape, where it was worked out in this visit.
              ...foundOf(model, project, state.timeline),
              // What the last worked-out stock found of it, in short; null where the stock is not worked out.
              lastCheck: last.lastCheck?.get(model.id) ?? null,
            })),
          };
        })()
      : {}),
    steps: project.steps.map((step) => describeStep(step, state, said)),
    undo: { steps: state.undo.length, redoSteps: state.redo.length },
    screen: {
      view: state.view,
      stage: state.stage,
      openStepId: state.activeStepId,
      editingDrawing: state.arranging,
    },
    kept: state.saveError
      ? `not saved: ${state.saveError}`
      : state.home === "server"
        ? "on the server the page came from"
        : state.home === "folder"
          ? "in a folder on the user's computer"
          : "in this browser",
  };
}

/** Refuses a change the core would not write to a project file. A project that is invalid already is let through: the change is not what broke it. */
async function checked(host: Host, action: Action): Promise<void> {
  const next = host.preview(action).project;
  try {
    await core.call("projectToFile", next);
  } catch (e) {
    const wasValid = await core
      .call("projectToFile", host.state().project)
      .then(
        () => true,
        () => false,
      );
    if (wasValid) throw new CommandError("invalid_input", coreWords(message(e)));
  }
}

/** Makes a change to the project, once the core has no objection to it. */
async function change(host: Host, action: Action): Promise<AppState> {
  await checked(host, action);
  return host.apply(action);
}

const editDrawing = (update: (project: Project) => Project): Action => ({
  type: "editDrawing",
  update,
});

function leaveGuard() {
  if (hasUnsaved())
    throw new CommandError(
      "invalid_state",
      "A tool's sheet is open in the app with changes that are not saved. Ask the user to save or discard them first.",
    );
}

/** The keys of a step's settings that a default does not have, and may be set or taken away (null). */
const OPTIONAL_KEYS: Partial<Record<StepType, string[]>> = {
  vcarve: ["startDepth", "floorRidge", "reliefKeep", "trimDepth"],
  flat: ["startDepth", "tabsBy", "tabsAt", "tabsFree"],
  pocket: ["startDepth", "direction", "fromModel", "rest"],
  facing: ["startDepth", "aboveAuto", "marginAuto", "direction", "stop", "stopPast"],
  contour: ["startDepth", "fromModel", "tabsBy", "tabsAt", "tabsFree"],
  chamfer: ["startDepth", "tipClearance", "fromModel"],
  drill: ["startDepth", "depthOf", "pause", "fromModel"],
  thread: ["fromModel"],
  glue: [],
  saw: [],
  turn: ["moves", "up", "front", "to"], ...TURNING_KEYS,
};

/** What each setting of a step means, for step_settings. From the data model (core/types.ts). */
const SETTING_NOTES: Record<string, string> = {
  ...TURN_NOTES,
  engagementDepth: "How deep the plug's walls engage the pocket's. On the page: Plug goes in by.",
  glueGap: "Space left under the plug for glue. On the page: Glue gap.",
  sawGap:
    "Space between the stock's surface and the plug's backer, where the saw runs. On the page: Gap for the saw.",
  clearingToolIds:
    "Flat end mills that clear the area, in the order they are used. A list of tool ids.",
  vbitToolId: "The V-bit that cuts the walls. A tool id.",
  toolId:
    "The tool that cuts. A tool id: a flat end mill, for a contour a flat end mill, a ball end mill or a V-bit (each of the last two engraves a line as wide as its depth makes it, a round-bottomed groove for a ball, and takes a depth and no tabs: named without them, it gets a depth of 1 mm or what it reaches, and none; a finish takes a ball alone, and no other step takes one), for a chamfer a V-bit or corner-rounding bit, for a drilling a drill, or a flat end mill plunged straight down for a hole with a flat floor, for a thread a thread mill (one tooth row, 60°).",
  cutOut: "Cut the finished plug out of a larger board.",
  tabs: "Hold the part to the stock (a plug or insert to its board) with tabs across the cut, to be cut by hand afterwards. Meant for a cut right through; set false for a groove. Their width, spacing and thickness are not settings of task: they are the step's setup (tabWidth, tabSpacing, tabThickness). A contour's and a flat inlay's tabsBy says how they are set.",
  tabsBy:
    "Contour, and flat inlay of loose inserts, while tabs is true: how the tabs are set. \"spacing\" (default): worked out along each outline from the setup's tabSpacing, kept off tabsFree; tabsAt is kept and not used. \"hand\": only the tabs of tabsAt, none worked out, and an outline with none placed has none; tabsFree is kept and not used. A flat inlay on a backer is cut by spacing: a call that gives it \"hand\" is refused, and \"hand\" kept from before it was put on a backer is left in the task, not used, and project_get gives tabsBy \"spacing\". null puts back \"spacing\".",
  tabsAt:
    "Contour, and flat inlay of loose inserts: tabs put where they are wanted, the only tabs while tabsBy is \"hand\", a list of { shape, ring, at }. shape: one of the step's shapes; ring: 0 or absent for its outline, k for its k-th hole, counted from 1 in the order the shape keeps them (project_get gives it only where it is not 0); at: a place on that ring as its points give it, the whole part the edge (edge i runs from point i to the next, the last back to point 0), the fraction how far along it: 3.25 is a quarter of the way along the fourth edge. step_add and step_update also take { x, y }, mm on the stock: the nearest point of an outline or a hole of the step's shapes that the step cuts, within 5 mm (a drawn step cuts its shapes as one area: an outline inside another of its shapes, or a hole another fills, is not cut). A call that gives a list that is not empty is refused unless tabsBy is \"hand\" after that call; a list already kept is left as it is whatever tabsBy becomes. The list given replaces the one there; [] or null clears it. Absent: none.",
  tabsFree:
    "Contour, and flat inlay of loose inserts: stretches of outline kept free of worked-out tabs, used while tabsBy is \"spacing\", a list of { shape, ring, from, to }: from `from` forward along the points of the ring to `to`, ring and places as in tabsAt; from equal to to is the whole ring. No tabs are worked out on a hole: a stretch of one kept free changes nothing. step_add and step_update also take { x, y }, mm on the stock: the edge at the nearest point of an outline or a hole the step cuts, as in tabsAt, within 5 mm, from corner to corner (a turn of more than 20 degrees), so a straight side, a smooth arc, or a whole outline without corners. A worked-out tab moves off a free stretch, or is left out where it cannot stand. A call that gives a list that is not empty is refused if tabsBy is \"hand\" after that call; a list already kept is left as it is whatever tabsBy becomes. The list given replaces the one there; [] or null clears it. Absent: none.",
  plugMargin: "Width of blank left around the shapes on the plug. On the page: Blank beyond the shapes.",
  plugThickness: "Thickness of the plug's blank. On the page: Blank thickness.",
  relief:
    "Cut back the tips of the plug's narrow ridges by the glue gap, so they cannot hold it up.",
  floorRidge:
    "Highest ridge the V-bit may leave between passes on a flat floor. Default 0.1.",
  reliefKeep:
    "How far below the finished face a relief cut stays. Default 0.5.",
  trimDepth:
    "How far below the surface the fit check judges the finished face. Default 0.1.",
  pocketDepth: "Depth of the pocket.",
  allowance: "Gap all round between insert and pocket: half is taken off the insert and half added to the pocket. On the page: Gap all round.",
  insertStyle:
    '"loose": pieces cut right through their board; mirrored, to go in face down, where an end mill wider than the smallest has to cut them out. "backer": one mirrored plug on a backer.',
  insertThickness: "Thickness of the board the insert is cut from. On the page: Insert thickness (loose pieces) or Plug board thickness (one plug).",
  insertMargin: "Width of board left around the shapes on the insert's board. On the page: Board beyond the shapes (loose pieces) or Blank beyond the shapes (one plug).",
  depth:
    "How deep the cut goes below the surface. Thread: how far the thread goes from where it starts, null for right through the stock (on by the cut past it and a pitch). Contour: null cuts right through the stock (not with a V-bit or a ball end mill, which take a depth). Drilling: how deep the drill's point goes, or the full width of the hole when depthOf says so; null drills right through, on by the point's length so that the hole is full width at the bottom. Facing: how far below the surface the area ends up; step_add without it goes down to the top of the part in the facing's area (the highest of several), where that lies below the stock's top, else 0.5, and step_update that changes its shapes or margin and gives no depth keeps such a depth to the new area.",
  startDepth:
    "How deep the cut starts, where the material above is gone already. Absent: at the surface. Inlay: the surface its pocket is cut into, such as an earlier pocket's floor; the plug is cut as before. Facing: not with material above the surface. Thread: where the holes begin, as for a drilling.",
  pattern:
    '"offset": rings that follow the outline. "raster": straight passes side to side.',
  direction: 'Which way raster passes run: "longer" (default), "x" or "y".',
  side: 'Which side of the outline the tool runs on: "outside", "inside", or for a contour "on". A contour with an open line among its shapes runs on the line for all of them, whatever this says, and its build warns of it. For a chamfer: the side the material has been cut away on. A chamfer tied to the model takes each edge\'s side from the part, a plain edge\'s too, as project_get gives it under the shape\'s edge, and the step\'s own is left out of what it says.',
  above: "Facing: material standing above the surface that is milled away first.",
  aboveAuto: "Facing: take `above` from what was glued in before it. On the page: Start on the material left above the surface.",
  margin: "Facing: how far beyond the box around its shapes the area reaches. On the page: Face beyond the shapes.",
  marginAuto: "Facing: take the margin from the inlays its shapes belong to. On the page: Same as the inlay's plug blank.",
  stop:
    'Facing: where the tool stops at the edge of the area. "inside": its edge on the area\'s edge, so nothing beyond the area is cut and the corners are left round to its radius; an area it does not fit in is refused by the build. "edge" (default): its centre on the edge, so the area is flat to its corners and the tool cuts its radius beyond it. "past": its centre stopPast mm beyond the edge, cutting that and its radius beyond.',
  stopPast:
    'Facing with stop "past": how far past the edge of the area the tool\'s centre goes, mm, more than 0 and at most 50. 1 when stop is "past" without a distance above 0. With stop "past" only: given with another stop it is refused, and it is dropped when stop leaves "past".',
  width:
    "Chamfer: width of the bevel seen from above. A corner-rounding bit cuts its own radius. A chamfer tied to the model takes each bevelled edge's width from the part, as project_get gives it under the shape's edge; its own width is what it bevels each plain edge it holds to (a shape whose edge is { side, plain: true }) where task.fromModel.widths types none for that edge, and is said in its task only while it holds one. On the page: Bevel width or Width for plain edges (a tied chamfer).",
  tipClearance:
    "Chamfer: how far a V-bit's tip is kept beyond the edge. Default 0.2.",
  diameter:
    "Thread: the thread's outer width, mm, 1 to 30. With pitch it is the thread (M4 is 4 with a pitch of 0.7; the page's table has the usual ones, and an unusual pair is cut as typed). Default 3. Changing it with step_update changes the tool (toolId) to the thread mill sold for the new thread where the list has one and the call names no toolId; a mill whose pitch suits is kept; the answer's mill says which. The typed hole is kept: set it again if the new thread needs another.",
  pitch:
    "Thread: the distance from one turn to the next, mm, 0.2 to 4, and under half the diameter. Default 0.5. Changing it with step_update picks the tool as for the diameter, and keeps the typed hole.",
  hand:
    'Thread: "right" (default), cut as a helix from the bottom up, or "left", from the top down. Always climb milling.',
  holesThere:
    "Thread: true when the holes are made outside the app (drilled by hand or by another program): the stock is not asked for them, and the file's notes say to make sure each is there. false (default): the holes are looked for in the stock, and a hole not there refuses the step, with \"Run this after\" naming the step that makes it.",
  passes:
    "Thread: how many passes go round the hole, 1 to 10, each taking an equal area of the groove. null (default) takes the number of the tool's cutting row for the material, else 2.",
  hole:
    "Thread: how wide the hole was drilled, mm, more than 0. null (default) is the thread's usual drill, to a tenth of a mm. A thread mill that does not go into it, or a hole as wide as the thread, is refused.",
  spring:
    "Thread: true (default) runs the last pass twice, to cut what the cutter bent away from the wall left; false once.",
  looser:
    "Thread: mm added to the thread's width to tune the fit, -0.2 to 0.5, default 0. Positive is looser.",
  depthOf:
    'Drilling: what `depth` is the depth of. "point" (default): the drill\'s point, with the full width ending a point\'s length above. "full_width": the hole at its full width, with the point going on below. Nothing to a hole right through, or to an end mill.',
  pause:
    "Drilling: whole seconds the tool waits out of the hole after each lift between two pecks, 0 to 30. Default 0. For chips to fall off a small drill, or lubricant to run back in.",
  rest: "Pocket, drawn by hand or tied to a model: clear only what the stock still holds over the shapes, down to the depth, when the list of steps gets to it, and not what the steps above it have taken already. It is worked out from the stock at the step's place in the list, so again when a step above changes; first in the list it clears everything. true sets it; false or null takes it away (absent: off). No other type of step has it. On a pocket down to the part (fromModel.toModel) it clears, at each of its levels, only what the stock still holds there when the list gets to it; material thinner than two cells of the stock's grid along a wall an earlier step cut is not seen and is left. On the page: Only what is left.",
  inlayId: "The inlay this step is done for. Set by forInlay.",
  leave: "How far above the surface the saw leaves the plug standing.",
  fromModel:
    'Pocket, contour, chamfer, drilling, thread: present when the step takes its heights from the model, which it does on a model\'s shapes. Each shape is then cut from its own top to its own floor, and depth, startDepth, side, width and depthOf are kept but not used; a chamfer\'s side and width, which the edges give, are left out of what project_get, step_add and step_update say. A leave above the floors is gone since project file version 19 and is refused (null or 0 takes an old one away): type where each cut ends in its place, as depths, or as levelCuts for the levels of a pocket on a part\'s outline. { margin: of a pocket on the part\'s outline, mm, 0 to 1000, default 6, how far round the outline it clears, down to the part\'s lowest level open to the side, at least the tool\'s radius; 0 keeps the tool within the outline; a contour takes it only on an area open to the side from a project before version 8; toModel: of a pocket whose shapes are all a part\'s outlines or all its slopes (kind surface; the outline and slopes of one part may be together), down to the part instead of its flat levels, { allowance: mm left on the part sideways and above, 0 to 10, default 0; start: mm below the stock\'s top where the levels begin, 0 to 100000, default 0; deepest: the greatest depth, more than start, at most 100000, missing for as deep as the part goes (null takes it away) }; {} turns it on with those, null or false takes it away; may be set with rest (only what is left), which then clears at each level only what the earlier steps left; levels, levelCuts, starts and depths are kept and not used while it is there; starts: of a pocket, a contour, a drilling or a thread, by shape id, the start typed for a shape (its From on the page), mm below the stock\'s top, 0 or more and under the stock\'s thickness, as { "12": 3 }: where the cut starts, whatever lies above it, in place of where the part has its material begin; one equal to the part\'s own is none kept; null for a shape gives it the part\'s start again, and starts null all of them; not for a pocket on the part\'s outline (type the start of each level, in levelCuts) or a chamfer; levelCuts: of a pocket on a part\'s outline, by the outline\'s shape id and then the level\'s key as project_get lists it, { start, depth } typed for that level, each optional and each null to take it away, as { "13": { "area@…": { "start": 2, "depth": 11.5 } } }: a level cleared as typed in place of as the part has it, a start as for starts and a depth as for depths; it says nothing of which levels are cleared, which levels does; a level typed deeper than the part is cut into the part, which the check against the part says; null for an outline or a level gives the part\'s own again, and levelCuts null all of them; depths: of a pocket or a contour, by shape id, the depth typed for a shape, mm below the stock\'s top, where its cut ends in place of where the part has it end, as { "12": 9 }: nothing is left above it, and where it starts stays the part\'s unless starts says otherwise; at or past the stock\'s thickness it cuts right through, to that depth, at most 2 mm past the bottom; a cut the part has right through typed shorter is not through, and leaves no tabs; a floor typed below the part\'s cuts into the part, which the check against it says; kept to the thousandth of a mm, and one where the part ends the cut is none kept; null for a shape gives it the part\'s depth again, and depths null all of them; of a drilling, a hole ending in a point is moved whole, its point to the depth typed, a flat one has its floor there, one the part has right through has its full width end there, the point below; not for a pocket on the part\'s outline (pick its levels) or a chamfer; widths: of a chamfer, by shape id, the bevel\'s width typed for one edge, bevelled or plain, mm seen from above, in place of the part\'s, or of a plain edge in place of the step\'s width, as { "15": 2 }: the bevel keeps its top and slope and its foot goes deeper as it is wider; its passes, layers, how deep the tip runs and what to cut before follow it; a bevel typed wider than the part has it is asked for: the check against the part takes its band on the edge\'s own part, down to its slope and no lower than the chamfer cut, as no cut into the part, and the file\'s notes say so once, while a cut deeper than it, beside it, into another part or into a wall of the part above the bevel\'s top is still a fault; one typed narrower leaves material, no fault, said once in the notes; more than 0, at most as wide as keeps the bevel\'s foot above the stock\'s bottom and no wider than the stock (the refusal says the most), kept to the thousandth, one equal to the part\'s (of a plain edge, the step\'s width) is none kept; null for a shape gives it the part\'s width again (of a plain edge, the step\'s), and widths null all of them; not for a rounded edge, which is as wide as its bit\'s radius; a plain edge, sharp in the model, is bevelled at the V-bit\'s angle (45° while none is chosen) to its width typed or else the step\'s width, and a corner-rounding bit rounds it to its radius, any width typed for it then unused; a plain edge\'s bevel or rounding is always asked for, as a bevel typed wider is, and said once in the file\'s notes }. A plain edge is a chamfer\'s alone: a pocket, a contour, a drilling or a thread on one is refused. A pocket on the part\'s outline clears all the material above the part, level by level, never below its surface, or only the levels step_add\'s or step_update\'s levels names. With toModel it clears level by level down to the part\'s surface, slopes and curves left as stairs one pass high, never into the part and never through the stock (it stops the step\'s tab thickness above the part\'s bottom). With toModel on shapes of kind surface in place of the outline, it clears only over those slopes and as far beside them as the widest end mill of the step is wide (not a margin typed), level by level, no deeper than the lowest point of the slopes less the allowance, never into the part; all the surfaces picked of one part are cleared as one, and with the part\'s outline among the shapes the file is the outline\'s. A surface is for a pocket down to the part and a finish step alone: any other step, and a pocket not down to the part, refuses it in words. Material above the part further than the bit\'s width from the slope is not cleared by it: a pocket on the outline before it does that, and this one with rest true then takes only what is left; it has no finishing pass along the walls, and the part\'s STEP file must be read on the page. On the page: Down to the part. Set by choosing a model\'s shapes; null unties the step.',
};

/** What each of a step's clearances and tabs is, its unit and what it does: the `setup` of a step, apart from its `task`. */
const SETUP_NOTES: Record<SetupNumberKey, { unit: string; what: string }> = {
  safeHeight: { unit: "mm", what: "How high above the stock the tool moves between cuts." },
  plungeClearance: { unit: "mm", what: "The tool drops fast to this height above material already cut, then goes down at the plunge feed. Never above safeHeight." },
  throughCut: { unit: "mm", what: "How far into the spoilboard the tool goes where a cut goes right through." },
  tabWidth: { unit: "mm", what: "Width of material left in each tab of a cut that has tabs. The tool cuts half its width into both ends, so a tab takes this plus the tool's diameter along the outline." },
  tabSpacing: { unit: "mm", what: "About how far apart tabs are along an outline: it gets the length over this, rounded up, and at least three, but no more than leave as much cut as tab between them. An outline with room for only two gets two, and one with room for fewer none, which the build warns of. Not used while a step's tabsBy is \"hand\"." },
  tabThickness: { unit: "mm", what: "Thickness of a tab: never more than half the stock (for a plug or insert, half its board)." },
  cutOutBorder: { unit: "mm", what: "Board left around a plug that is cut out of it, beyond the width of the cut." },
  rampAngle: { unit: "degrees from level", what: "How steeply an end mill goes down into the material, along its path. 0 plunges straight down. V-bits, ball end mills (which only cut a contour as a groove, or finish) and corner-rounding bits, and so a chamfer, go straight down whatever it says. With rampByMaterial on, only for a material that has no angle of its own." },
  finishAllowance: { unit: "mm", what: "Material left on walls and edges while cutting down, and taken off at the end: in one light pass, or a stepdown at a time where it is more than a tenth of the tool's width. The first laps run this far off the finished wall, on the side of the material to be removed (outside for an outside contour, inside for an inside one); a contour on the line has none, and it is left out where it would close the way between shapes or leave the tool no room. 0 for none." },
  insertFitExtra: { unit: "mm", what: "Loose inserts cut out by an end mill wider than the pocket's smallest: how much further than the pocket is deep the smaller end mills cut the end that goes into it." },
};

/** Which of a step's setup each type of step takes, for step_settings. */
const SETUP_USES: Partial<Record<StepType, string>> = {
  vcarve: "safeHeight, plungeClearance, rampAngle, helix (where the end mills that clear go down round a helix) and finishAllowance for the end mills that clear; throughCut, cutOutBorder, tabWidth, tabSpacing and tabThickness where the plug is cut out of a board (tabs on).",
  flat: "safeHeight, plungeClearance, rampAngle, helix (where the end mills that clear go down round a helix) and finishAllowance for the end mills that clear; throughCut, cutOutBorder, insertFitExtra, tabWidth, tabSpacing and tabThickness where the inserts are cut out of their board.",
  pocket: "safeHeight, plungeClearance, rampAngle (the end mill ramps down at it), helix (it goes down round a helix where there is room) and finishAllowance (left on the walls, taken off in a last pass).",
  facing: "safeHeight, plungeClearance, rampAngle and helix (the end mill goes down round a helix where there is room).",
  contour:
    "tabWidth, tabSpacing and tabThickness: the size and number of the tabs come from the step's setup, and only where task.tabs is true (they are not settings of task); on a contour tied to a model, only the parts of the cut that go right through get tabs. finishAllowance: the first laps run this far off the finished wall, on the side of the material to be removed (outside for an outside contour, inside for an inside one), and a last lap takes it off; a contour on the line has none, and it is left out where it would close the way between shapes or leave the tool no room (0 for none). rampAngle: an end mill ramps down along the cut at this angle (0 plunges); a V-bit goes straight down, and so does a ball end mill. helix does not touch a contour: it ramps along its own outline. Also safeHeight, plungeClearance and, for a cut right through, throughCut.",
  chamfer: "safeHeight and plungeClearance. A chamfer goes straight down: rampAngle, helix and finishAllowance do not touch it, and its tip clearance is task.tipClearance.",
  drill: "safeHeight, plungeClearance and throughCut (a hole right through). rampAngle and helix do not touch it.",
  thread: "safeHeight, plungeClearance and throughCut (a thread right through). rampAngle, helix and finishAllowance do not touch it.",
  glue: "Nothing: it is done by hand.",
  saw: "Nothing: it is done by hand.",
  turn: "Nothing: a turn has no setup.", ...TURNING_SETUP,
};

/** What `helix` does, for the schema and step_settings. */
const HELIX =
  "true: an end mill that goes down into an area it clears (a pocket, an inlay's pocket, the clearing round a plug or insert, side-to-side clearing, a facing) goes down round a helix where there is room, at the ramp angle (rampAngle, or the material's), in place of ramping along a line. The circle of the tool's centre is 0.9 times the tool's width, smaller where room is short, down to 0.5 times; where there is less room it does what it does without the helix there (ramps along its path, or plunges where the way in is under 0.5 mm), and the file's notes say in how many places. The circle never takes the tool outside the area, and past 100 turns (a ramp angle near 0) it is not used. A ramp angle of 0 plunges and makes no helix. Not for contours and cut-outs (they ramp along their own outline), the finishing pass along walls, V-bits, chamfers or drills. false (the default): ramps along a line. A step has a setup of its own: setting helix in the user's Toolpath defaults changes new steps only, not those there. project_get shows `helix` only where it is on. A step of a type the helix does not apply to (contour, chamfer, drill) accepts it and does nothing with it.";

/** What `rampByMaterial` does, for the schema and step_settings. */
const RAMP_BY_MATERIAL =
  "true: each file ramps at the angle of the material it cuts (an inlay's pocket in the stock's, its plug or insert in its own), from the project's rampAngles, the copies of the angles of the materials in the tool list (the user's own, or a built-in one by the material's key in a project made with them; materials_list says which); a material with none ramps at rampAngle. false: rampAngle for every file. project_get gives each step's ramps; materials_list gives the angles of the materials, and material_ramp_set sets them when the user asks.";

/** The schema of a step's `setup` as a command takes it: any of the clearances, each within the core's limits. */
const SETUP_SCHEMA: Schema = {
  type: "object",
  nullable: true,
  description:
    "Clearances and tabs of this step's files (mm; rampAngle in degrees; rampByMaterial and helix true or false), over what it has: only what is named changes. null puts back the values new steps start with (the user's saved defaults). step_settings names each one with its default and limits.",
  properties: {
    ...Object.fromEntries(
      (Object.keys(SETUP_LIMITS) as SetupNumberKey[]).map((key) => [
        key,
        { type: "number", minimum: SETUP_LIMITS[key][0], maximum: SETUP_LIMITS[key][1] } as Schema,
      ]),
    ),
    rampByMaterial: { type: "boolean", description: RAMP_BY_MATERIAL },
    helix: { type: "boolean", description: HELIX },
  },
  additionalProperties: false,
};

/** A step's settings with a patch made to them: a key named is set, an optional one given as null is taken away. */
function patchTask(task: Task, patch: Input): Task {
  const type = task.type;
  const fixed = Object.keys(defaultInlay(type)).filter(
    (key) => key !== "type" && key !== "inlayId",
  );
  const optional = OPTIONAL_KEYS[type] ?? [];
  const out: Input = { ...task };
  for (const [key, value] of Object.entries(patch)) {
    if (key === "rest" && type !== "pocket")
      throw new CommandError("invalid_input", `task.rest is for a pocket: a ${STEP_LABELS[type].toLowerCase()} has no "only what is left". Leave it out.`);
    if (key === "rest") {
      if (value !== null && typeof value !== "boolean") throw new CommandError("invalid_input", "task.rest must be true or false, or null to take it away.");
      // Off is said by leaving it out, as the page keeps it.
      if (value === true) out.rest = true;
      else delete out.rest;
      continue;
    }
    if (key === "neck" && type === "lathe")
      throw new CommandError("invalid_input", 'task.neck is not a setting of a lathe profile: it cuts no neck, and leaves a stem at a held far end. Add a part_off step with task.end "far" and task.neck to part that end off.');
    if (!fixed.includes(key) && !optional.includes(key)) {
      throw new CommandError(
        "invalid_input",
        `task.${key} is not a setting of a ${STEP_LABELS[type].toLowerCase()}. It has: ${[...fixed, ...optional].join(", ")}.`,
      );
    }
    if (value === null && optional.includes(key)) delete out[key];
    else if (key === "fromModel") out[key] = fromModelPatch(out[key], value, type);
    else out[key] = value;
  }
  // A facing's task as the page keeps it: on the edge said by leaving it out; past it without a distance above 0
  // given, 1 mm; any other stop with no distance at all.
  if (type === "facing") {
    if (out.stop === "edge") delete out.stop;
    if (out.stop === "past") {
      const past = out.stopPast;
      if (!("stopPast" in patch) && !(typeof past === "number" && past > 0)) out.stopPast = DEFAULT_STOP_PAST;
    } else {
      if (patch.stopPast !== undefined && patch.stopPast !== null)
        throw new CommandError("invalid_input", 'task.stopPast goes with stop "past" only: give stop "past" with it, or leave it out.');
      delete out.stopPast;
    }
  }
  return out as Task;
}

/** What step_add and step_update say of the levels they take. */
const LEVELS_INPUT =
  'Pocket on a part\'s outline: by the outline\'s shape id, the keys of the levels it clears, as project_get lists them under the outline, as { "13": ["area@…"] }. An empty list, or all of them, clears the part whole.';

/**
 * A step with the levels an agent named, `asked`, set on it, by outline: an empty list or all the outline's levels make it whole,
 * and null makes every outline whole. Refused, with what to do instead, for any step but a pocket, for a shape not a part's outline
 * among the step's, and for a key the outline has not.
 */
function withLevelsAsked(step: Step, asked: unknown, design: Project["design"]): Step {
  const had = tieOf(step)?.levels ?? {};
  if (asked === null) return withLevels(step, {});
  if (step.task.type !== "pocket" && Object.keys(asked as Input).length > 0)
    throw new CommandError("invalid_input", `levels are for a pocket on a part's outline: a ${STEP_LABELS[step.task.type].toLowerCase()} takes each shape whole. Leave levels out.`);
  const levels: Record<string, string[]> = { ...had };
  for (const [id, keys] of Object.entries(asked as Input)) {
    const shape = Number(id);
    const region = design?.regions.find((r) => r.id === shape);
    if (!Number.isInteger(shape) || !region)
      throw new CommandError("not_found", `levels names shape ${id}, which the drawing has not. project_get lists the shapes.`);
    if (!Array.isArray(keys) || keys.some((key) => typeof key !== "string"))
      throw new CommandError("invalid_input", `levels.${id} must be a list of level keys.`);
    if (region.feature?.kind !== "outline" || region.feature.lost) {
      const outline = design ? wholePartOf(design, shape) : null;
      throw new CommandError(
        "invalid_input",
        outline === null
          ? `Shape ${id} is not a part's outline: levels are picked on a part's outline only.`
          : `Shape ${id} is not a part's outline: levels are picked on the outline, shape ${outline}, by the keys project_get lists under it.`,
      );
    }
    if (!step.regionIds.includes(shape))
      throw new CommandError("invalid_input", `Shape ${id} is not among the step's shapes: name it in shapeIds too.`);
    if (!tieOf(step))
      throw new CommandError("invalid_input", "This pocket is cut to its own numbers, and a level to the part's: tie it to the part first, with task.fromModel.");
    const all = keysOf(region);
    const named = [...new Set(keys as string[])];
    if (all.length === 0 && named.length > 0)
      throw new CommandError(
        "invalid_input",
        (region.feature.areas ?? []).some((area) => !area.key)
          ? `Shape ${id}'s levels cannot be picked until the part's STEP file is read again: ask the user to open the project with the file at hand, or leave levels out to clear the part whole.`
          : `Shape ${id} is a part of one level: leave levels out to clear it whole.`,
      );
    const unknown = named.filter((key) => !all.includes(key));
    if (unknown.length > 0)
      throw new CommandError("not_found", `Shape ${id} has no level ${unknown.map((key) => `"${key}"`).join(", ")}. Its levels: ${all.map((key) => `"${key}"`).join(", ")}.`);
    if (named.length === 0 || named.length === all.length) delete levels[id];
    else levels[id] = named;
  }
  return withLevels(step, levels);
}

/** What is said of a margin given to a step that clears nothing round a part. */
const MARGIN_IS_A_POCKETS = "task.fromModel.margin is for a pocket on a part's outline.";

/**
 * A step's tie to the model with what an agent named set over it: margin, starts, depths, levelCuts and widths, each checked as far as it can be
 * without the step's shapes (`depthsProblem` and `widthsProblem` check the rest). What was cut when it was last made stays.
 */
function fromModelPatch(had: unknown, value: unknown, type: StepType): Input {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new CommandError("invalid_input", "task.fromModel must be an object, { margin, starts, depths, levelCuts, widths, toModel }, or null.");
  const out: Input = { ...(typeof had === "object" && had !== null ? had : {}) };
  for (const [key, v] of Object.entries(value as Input)) {
    if (key === "leave") {
      // Gone since version 19: what it left above a floor is the floor typed shorter, by the shape or by the level.
      if (v !== null && v !== 0)
        throw new CommandError(
          "invalid_input",
          "task.fromModel.leave is gone: type where each cut ends instead, as depths by shape id, or as levelCuts by outline id and level key for a pocket on a part's outline (the part's end less what was to be left). null or 0 takes an old one away.",
        );
      delete out.leave;
    } else if (key === "margin") {
      if (type !== "pocket" && type !== "contour" && v !== null && v !== MARGIN)
        throw new CommandError("invalid_input", MARGIN_IS_A_POCKETS);
      if (v === null || v === MARGIN) delete out.margin;
      else if (typeof v === "number" && Number.isFinite(v) && v >= 0 && v <= MOST_MARGIN) out.margin = v;
      else throw new CommandError("invalid_input", `task.fromModel.margin must be a number from 0 to ${MOST_MARGIN}.`);
    } else if (key === "depths") {
      if (type !== "pocket" && type !== "contour" && type !== "drill" && type !== "thread" && v !== null)
        throw new CommandError("invalid_input", "task.fromModel.depths is for a pocket, a contour, a drilling or a thread: a chamfer shapes each edge from its own top, and takes a bevel's width in task.fromModel.widths.");
      if (v === null) {
        delete out.depths;
        continue;
      }
      if (typeof v !== "object" || Array.isArray(v))
        throw new CommandError("invalid_input", 'task.fromModel.depths must be an object of depths in mm by shape id, as { "12": 9 }, or null.');
      const depths: Record<string, unknown> = { ...((out.depths as Record<string, unknown> | undefined) ?? {}) };
      for (const [id, depth] of Object.entries(v as Input)) {
        // Before it is set: "__proto__" set on an object is no key of it.
        if (!isShapeKey(id)) throw new CommandError("invalid_input", notAShapeKey(id));
        if (depth === null) delete depths[id];
        // To the thousandth, as the page keeps it and the core judges it.
        else if (typeof depth === "number" && Number.isFinite(depth) && toThousandths(depth) > 0) depths[id] = toThousandths(depth);
        else throw new CommandError("invalid_input", `task.fromModel.depths.${id} must be a depth in mm, more than 0 and at most ${MOST_PAST} mm past the stock's bottom, or null for the part's own.`);
      }
      if (Object.keys(depths).length > 0) out.depths = depths;
      else delete out.depths;
    } else if (key === "starts") {
      if (type !== "pocket" && type !== "contour" && type !== "drill" && type !== "thread" && v !== null)
        throw new CommandError("invalid_input", "task.fromModel.starts is for a pocket, a contour, a drilling or a thread: a chamfer shapes each edge from its own top.");
      if (v === null) {
        delete out.starts;
        continue;
      }
      if (typeof v !== "object" || Array.isArray(v))
        throw new CommandError("invalid_input", 'task.fromModel.starts must be an object of starts in mm by shape id, as { "12": 3 }, or null.');
      const starts: Record<string, unknown> = { ...((out.starts as Record<string, unknown> | undefined) ?? {}) };
      for (const [id, start] of Object.entries(v as Input)) {
        if (!isShapeKey(id)) throw new CommandError("invalid_input", notAShapeKey(id));
        if (start === null) delete starts[id];
        else if (typeof start === "number" && Number.isFinite(start) && toThousandths(start) >= 0) starts[id] = toThousandths(start);
        else throw new CommandError("invalid_input", `task.fromModel.starts.${id} must be a start in mm, 0 or more and under the stock's thickness, or null for the part's own.`);
      }
      if (Object.keys(starts).length > 0) out.starts = starts;
      else delete out.starts;
    } else if (key === "levelCuts") {
      if (type !== "pocket" && v !== null) throw new CommandError("invalid_input", "task.fromModel.levelCuts is for a pocket on a part's outline: a level is cleared by a pocket only.");
      if (v === null) {
        delete out.levelCuts;
        continue;
      }
      if (typeof v !== "object" || Array.isArray(v))
        throw new CommandError("invalid_input", 'task.fromModel.levelCuts must be an object by outline id and level key, as { "13": { "area@…": { "start": 2, "depth": 11.5 } } }, or null.');
      const outlines: Record<string, Record<string, Record<string, unknown>>> = structuredClone((out.levelCuts as Record<string, Record<string, Record<string, unknown>>> | undefined) ?? {});
      for (const [id, levels] of Object.entries(v as Input)) {
        if (!isShapeKey(id)) throw new CommandError("invalid_input", notAShapeKey(id));
        if (levels === null) {
          delete outlines[id];
          continue;
        }
        if (typeof levels !== "object" || Array.isArray(levels))
          throw new CommandError("invalid_input", `task.fromModel.levelCuts.${id} must be an object by level key, as { "area@…": { "depth": 11.5 } }, or null.`);
        const mine = { ...(outlines[id] ?? {}) };
        for (const [levelKey, ends] of Object.entries(levels as Input)) {
          if (ends === null) {
            delete mine[levelKey];
            continue;
          }
          if (typeof ends !== "object" || Array.isArray(ends))
            throw new CommandError("invalid_input", `task.fromModel.levelCuts.${id}["${levelKey}"] must be { start, depth }, each a number in mm or null, or null for the part's own.`);
          const entry: Record<string, unknown> = { ...(mine[levelKey] ?? {}) };
          for (const [end, number] of Object.entries(ends as Input)) {
            if (end !== "start" && end !== "depth") throw new CommandError("invalid_input", `task.fromModel.levelCuts.${id}["${levelKey}"].${end} is not one of start and depth.`);
            if (number === null) delete entry[end];
            else if (typeof number === "number" && Number.isFinite(number) && (end === "start" ? toThousandths(number) >= 0 : toThousandths(number) > 0)) entry[end] = toThousandths(number);
            else throw new CommandError("invalid_input", `task.fromModel.levelCuts.${id}["${levelKey}"].${end} must be a number in mm (${end === "start" ? "0 or more" : "more than 0"}), or null for the part's own.`);
          }
          if (Object.keys(entry).length > 0) mine[levelKey] = entry;
          else delete mine[levelKey];
        }
        if (Object.keys(mine).length > 0) outlines[id] = mine;
        else delete outlines[id];
      }
      if (Object.keys(outlines).length > 0) out.levelCuts = outlines;
      else delete out.levelCuts;
    } else if (key === "widths") {
      if (type !== "chamfer" && v !== null) throw new CommandError("invalid_input", "task.fromModel.widths is for a chamfer: a bevel's width by shape id.");
      if (v === null) {
        delete out.widths;
        continue;
      }
      if (typeof v !== "object" || Array.isArray(v))
        throw new CommandError("invalid_input", 'task.fromModel.widths must be an object of widths in mm by shape id, as { "15": 2 }, or null.');
      const widths: Record<string, unknown> = { ...((out.widths as Record<string, unknown> | undefined) ?? {}) };
      for (const [id, width] of Object.entries(v as Input)) {
        if (!isShapeKey(id)) throw new CommandError("invalid_input", notAShapeKey(id));
        if (width === null) delete widths[id];
        else if (typeof width === "number" && Number.isFinite(width) && toThousandths(width) > 0 && width <= MOST_WIDTH) widths[id] = toThousandths(width);
        else throw new CommandError("invalid_input", `task.fromModel.widths.${id} must be a width in mm, more than 0 and at most ${MOST_WIDTH}, or null for the part's own.`);
      }
      if (Object.keys(widths).length > 0) out.widths = widths;
      else delete out.widths;
    } else if (key === "levels") throw new CommandError("invalid_input", "A pocket's levels are not a setting of task.fromModel: give them as levels, beside shapeIds.");
    else if (key === "toModel") {
      const next = toModelPatch(out.toModel, v, type);
      if (next === undefined) delete out.toModel;
      else out.toModel = next;
    }
    else throw new CommandError("invalid_input", `task.fromModel.${key} is not a setting: it has margin, starts, depths, levelCuts, widths and toModel.`);
  }
  // Written before version 8 and read by the core no more.
  delete out.openEdges;
  return out;
}

/**
 * A pocket's "down to the part" with what an agent named set over it: `{}` turns it on, null or false takes it away, and allowance,
 * start and deepest are numbers in the file's limits, null taking that one away. The page's own functions write and judge the numbers.
 */
function toModelPatch(had: unknown, value: unknown, type: StepType): ToModel | undefined {
  if (value === null || value === false) return undefined;
  if (type !== "pocket") throw new CommandError("invalid_input", "task.fromModel.toModel is for a pocket: only a pocket clears down to the part.");
  if (typeof value !== "object" || Array.isArray(value))
    throw new CommandError("invalid_input", "task.fromModel.toModel must be an object, { allowance, start, deepest }, {} for the defaults, or null to take it away.");
  const named = Object.entries(value as Input);
  for (const [key] of named)
    if (key !== "allowance" && key !== "start" && key !== "deepest")
      throw new CommandError("invalid_input", `task.fromModel.toModel.${key} is not a setting: it has allowance, start and deepest.`);
  const words: Record<ToModelKey, string> = {
    allowance: `task.fromModel.toModel.allowance must be a number of mm from 0 to ${MOST_ALLOWANCE}, or null.`,
    start: `task.fromModel.toModel.start must be a number of mm from 0 to ${MOST_START}, or null.`,
    deepest: `task.fromModel.toModel.deepest must be a number of mm, more than 0 and at most ${MOST_DEEPEST}, or null for as deep as the part goes.`,
  };
  const given: Partial<Record<ToModelKey, number | undefined>> = {};
  for (const [key, v] of named) {
    const k = key as ToModelKey;
    if (v === null) given[k] = undefined;
    else if (typeof v === "number" && Number.isFinite(v) && (k === "allowance" ? v >= 0 && v <= MOST_ALLOWANCE : k === "start" ? v >= 0 && v <= MOST_START : v > 0 && v <= MOST_DEEPEST)) given[k] = v;
    else throw new CommandError("invalid_input", words[k]);
  }
  const base = typeof had === "object" && had !== null && !Array.isArray(had) ? (had as ToModel) : {};
  // Judged as the numbers will stand, the start and the deepest named together as well as one beside the other's old value.
  const stands = { ...base, ...Object.fromEntries(Object.entries(given).filter(([, v]) => v !== undefined)) } as ToModel;
  for (const key of ["allowance", "start", "deepest"] as const) if (key in given && given[key] === undefined) delete stands[key];
  const problem = toModelProblem(stands);
  if (problem) throw new CommandError("invalid_input", problem);
  let step = { task: { type: "pocket", fromModel: { toModel: { ...base } } } } as unknown as Step;
  for (const key of ["allowance", "start", "deepest"] as const) if (key in given) step = withToModelNumber(step, key, given[key]);
  const made = toModelOf(step) ?? {};
  return made;
}

/** "a, b or c". */
const orList = (items: string[]): string => (items.length < 2 ? items.join("") : `${items.slice(0, -1).join(", ")} or ${items[items.length - 1]}`);

/** Checks that the tools a step names exist and are of the kind their place takes. */
function checkTools(step: Step, state: AppState, only?: readonly string[]): void {
  const task = step.task;
  const need = (id: string | null, kinds: ToolKind[], what: string) => {
    if (id === null) return;
    if (typeof id !== "string")
      throw new CommandError(
        "invalid_input",
        `${what} must be a tool's id, or null.`,
      );
    const tool = resolveTool(id, state.tools, state.project);
    if (!tool)
      throw new CommandError(
        "not_found",
        `There is no tool "${id}". tools_list gives the tools and their ids.`,
      );
    if (!kinds.includes(tool.kind)) {
      throw new CommandError(
        "invalid_input",
        `${what} takes ${orList(kinds.map((k) => TOOL_KIND_LABELS[k].toLowerCase()))}, and "${tool.name}" is ${TOOL_KIND_LABELS[tool.kind].toLowerCase()}.`,
      );
    }
  };
  const list = (value: unknown, what: string, kinds: ToolKind[] = ["flat_end"]) => {
    if (!Array.isArray(value))
      throw new CommandError(
        "invalid_input",
        `${what} must be a list of tool ids.`,
      );
    for (const id of value) need(id, kinds, what);
  };
  const numbers = taskSettingsProblem(task, only);
  if (numbers) throw new CommandError("invalid_input", `task.${numbers}`);
  if (task.type === "vcarve") {
    list(task.clearingToolIds, "task.clearingToolIds");
    need(task.vbitToolId, ["v_bit"], "task.vbitToolId");
  } else if (task.type === "flat" || task.type === "pocket" || task.type === "lathe")
    list(task.clearingToolIds, "task.clearingToolIds");
  else if (task.type === "grooves") list(task.clearingToolIds, "task.clearingToolIds", [...GROOVE_MILLS]);
  else if (task.type === "facing" || task.type === "part_off" || task.type === "bar_thread")
    need(task.toolId, [task.type === "bar_thread" ? "v_bit" : "flat_end"], "task.toolId");
  else if (task.type === "contour") {
    need(task.toolId, ["flat_end", "ball_end", "v_bit"], "task.toolId");
    const problem = contourSettingsProblem(
      task,
      typeof task.toolId === "string"
        ? resolveTool(task.toolId, state.tools, state.project)
        : undefined,
    );
    if (problem) throw new CommandError("invalid_input", `task.${problem}`);
  }
  else if (task.type === "chamfer")
    need(task.toolId, ["v_bit", "corner_round"], "task.toolId");
  else if (task.type === "thread") {
    need(task.toolId, ["thread_mill"], "task.toolId");
    const mill = typeof task.toolId === "string" ? resolveTool(task.toolId, state.tools, state.project) : undefined;
    const refused = mill ? threadMillProblems(mill)[0] : undefined;
    if (refused) throw new CommandError("invalid_input", `task.toolId: ${refused}`);
  } else if (task.type === "drill") {
    need(task.toolId, ["drill", "flat_end"], "task.toolId");
    const problem = drillSettingsProblem(task);
    if (problem) throw new CommandError("invalid_input", `task.${problem}`);
  }
  if (step.cutOutToolId !== undefined)
    need(step.cutOutToolId, ["flat_end"], "cutOutToolId");
}

/** An inlay's shapes are its own: one material per shape. */
function checkOwners(step: Step, state: AppState): void {
  const lines = linesRefused(state.project.design, step);
  if (lines.length > 0) {
    throw new CommandError(
      "invalid_input",
      `Shape ${lines.join(", ")} ${lines.length === 1 ? "is an open line" : "are open lines"}, which only a contour can run along.`,
    );
  }
  if (!isInlay(step.task)) return;
  const owners = regionOwners(
    state.project.steps.filter((j) => j.id !== step.id),
  );
  const taken = step.regionIds.filter((id) => owners.has(id));
  if (taken.length > 0) {
    throw new CommandError(
      "invalid_input",
      `Shape ${taken.join(", ")} already belongs to "${owners.get(taken[0])!.name}". A shape is one material, so it belongs to one inlay.`,
    );
  }
}

function describeStats(stats: BuildStats) {
  return {
    lines: stats.lines,
    cuttingLength: r3(stats.cuttingLength),
    minutes: r3(stats.minutes + stats.toolChangeMinutes),
    toolChanges: stats.toolChanges,
    tools: stats.perTool.map((t) => ({
      number: t.number,
      name: t.name,
      minutes: r3(t.minutes),
    })),
  };
}

const firstProblems = problemsSaid;

/** How the core is asked how wide each tool bevels from one track. */
const askWidths = (tools: Tool[], tipClearance: number) => core.call("oneTrackWidths", tools, tipClearance);

/** By chamfer's id, how wide the bits that could stand in for its bit bevel from one track, as the core says it: for `withBitsNamed`. */
const widthsOfSteps = (project: Project, tools: readonly Tool[]) => oneTrackWidthsOf(project.steps.map((j) => j.id), project, tools, askWidths);

/**
 * A made file with the V-bit named, in each chamfer's note of a bevel cut in layers, that the tool list has to cut it from one track,
 * as the page names it: for the steps whose file it is. `widths`: the core's, by step (`widthsOfSteps`).
 */
function withBitsNamed(built: Built, stepIds: readonly string[], project: Project, tools: readonly Tool[], widths: ReadonlyMap<string, OneTrackWidths>): Built {
  const notes = stepIds.reduce((now, id) => {
    const step = project.steps.find((j) => j.id === id);
    return step ? withOneTrackBit(now, step, project, tools, widths.get(id)) : now;
  }, built.notes);
  return notes === built.notes ? built : { ...built, notes };
}

/** A made file, as an agent is told it. `checks`: what its simulation found worth checking, said after its own warnings. */
function describeBuilt(built: Built, checks?: string[]) {
  return {
    fileName: built.fileName,
    board: rounded(built.stock) as Built["stock"] | undefined,
    ...describeStats(built.stats),
    /** What to do before the file is run. */
    before: built.before,
    ...turningBuiltSaid(built), ...(built.notGivenOut ? { notGivenOut: built.notGivenOut } : {}),
    /** Once the machine's collet is set in Settings: how far each bit must stick out of the collet, mm; a bound is null where nothing sets it, and `fits` is false where no seating works. */
    ...(built.stickOut ? { stickOut: built.stickOut } : {}),
    /** What may not come out as drawn or meant, and the pieces the simulation finds it cuts free. */
    warnings: fileChecks(built.warnings, checks),
    /** What the file does as asked: worth knowing, asking for nothing. */
    notes: built.notes,
    ...(built.flatFit ? { fit: built.flatFit } : {}),
    ...(built.narrow.length > 0
      ? { narrowStretches: built.narrow.length }
      : {}),
  };
}

/** What a command answers when the user ended its work on the page. */
const CALLED_OFF =
  "The user cancelled this on the page before it was done. Nothing was made. Ask them before trying again.";

/** Takes the stock through the list, shows it on the page, and answers with the result. */
async function workOut(
  host: Host,
): Promise<{ timeline: Timeline; result: StockTimeline }> {
  const project = host.state().project;
  if (!project.design)
    throw new CommandError("invalid_state", "The project has no stock yet.");
  let result: StockTimeline;
  try {
    result = await stockOf(project, "agent");
  } catch (e) {
    // Called off on the page: what there was of the stock is left as it is.
    if (isCancelled(e)) throw new CommandError("failed", CALLED_OFF);
    const timeline = { project, result: null, errors: message(e).split("\n") };
    await host.apply({ type: "setTimeline", timeline });
    throw new CommandError("failed", message(e));
  }
  const timeline = { project, result, errors: [] };
  await host.apply({ type: "setTimeline", timeline });
  return { timeline, result };
}

/** The stock's list as it was last worked out, if the project has not changed since; else worked out now. */
async function freshTimeline(
  host: Host,
): Promise<{ timeline: Timeline; result: StockTimeline }> {
  const { timeline, project } = host.state();
  if (timeline && timeline.result && timeline.project === project)
    return { timeline, result: timeline.result };
  return workOut(host);
}

/** The waiting of a step of the list by its id, for what a list says of each step. */
const waitingOfListed = (project: Project, id: string, sides: StepSide[]) => {
  const step = project.steps.find((j) => j.id === id);
  return step ? waitingFor(project, step, sides) : null;
};

function describeTimeline(result: StockTimeline, project: Project, tools: readonly Tool[], widths: ReadonlyMap<string, OneTrackWidths>, rapid: ReadonlyMap<string, RapidMoves>, sides: StepSide[] = []) {
  const name = (id: string) =>
    project.steps.find((j) => j.id === id)?.name ?? id;
  return {
    ...describeAgainst(result, project),
    steps: result.steps.map((step, index) => ({
      at: index + 1,
      stepId: step.stepId,
      name: name(step.stepId),
      byHand: step.byHand,
      ...stepBetweenAs(step, project),
      ...(project.steps.find((j) => j.id === step.stepId) ? sideSaid(project.steps.find((j) => j.id === step.stepId)!, sides, stockSizeOf(project)) : {}),
      ...axisStepSaid({ id: step.stepId }, project),
      ...(step.suppressed ? { suppressed: true } : {}),
      file: step.file === null ? null : step.file + 1,
      // A step that waits says why in the page's words: it has no file.
      errors: errorsOf(step.errors, waitingOfListed(project, step.stepId, sides)),
      warnings: step.warnings,
      ...(typeof step.feedMinutes === "number" ? { feedMinutes: r3(step.feedMinutes) } : {}),
      ...(typeof step.airMinutes === "number" ? { airMinutes: r3(step.airMinutes) } : {}),
      ...(step.restWithout && step.restWithout.length > 0 ? { restWithout: step.restWithout } : {}),
      ...firstProblems(step.problems, rapid.get(step.stepId)),
      ...(step.seat
        ? {
            seat: {
              height: r3(step.seat.height),
              proud: r3(step.seat.proud),
              above: r3(step.seat.above),
            },
          }
        : {}),
      ...(step.stats
        ? { minutes: r3(step.stats.minutes + step.stats.toolChangeMinutes) }
        : {}),
    })),
    /** The files for the stock, in the order they are run: the steps from one done by hand to the next share a file. */
    files: result.files.map((file, index) => ({
      file: index + 1,
      steps: file.stepIds.map(name),
      ...turnsOfFile(project, file.stepIds.filter((id) => result.steps.some((s) => s.stepId === id && s.stats !== null))),
      ...fileSide(project.steps, sides, file.stepIds, stockSizeOf(project)),
      complete: file.complete,
      errors: file.errors,
      ...firstProblems(file.problems),
      ...(file.built ? { ...describeBuilt(withBitsNamed(file.built, file.stepIds, project, tools, widths)), board: undefined, ...fileBoardSaid(project, file.stepIds, file.built.stock, sides) } : {}),
    })),
    /** The plug or insert file of each inlay, cut from a board of its own. */
    parts: result.parts.map((part) => ({
      stepId: part.stepId,
      name: name(part.stepId),
      errors: part.errors,
      ...firstProblems(part.problems),
      ...(part.built ? describeBuilt(part.built, part.checks) : {}),
    })),
  };
}

const widthSchema: Schema = {
  type: "integer",
  minimum: 300,
  maximum: 2000,
  description: "Width of the picture in pixels. Default 1000.",
};

/** Makes a step's files and shows them (`makeStepFiles`), refused while the step lacks a choice. */
async function buildStep(host: Host, step: Step): Promise<Output> {
  // A step that waits gives no file, and the core is not asked: by the sides the core says now, not the page's last.
  const project = host.state().project;
  const missing = filesMissing(host.state(), step, waitingFor(project, step, (await sidesFor(project)).sides));
  if (missing) throw new CommandError("invalid_state", missing);
  return makeStepFiles(host, step, "agent").catch((e) => {
    throw isCancelled(e) ? new CommandError("failed", CALLED_OFF) : e;
  });
}

/** A logged row as an agent is told of it. */
const runAnswer = (group: RunGroup) => ({
  toolId: group.toolId,
  tool: group.tool,
  row: group.row,
  // Null where they are counted with another row of the tool: one that clears on a profile row and cuts the plug out on its plain row.
  simulatedMinutes: group.minutes === null ? null : r3(group.minutes),
  ...(group.changed.length > 0 ? { stepChanged: group.changed } : {}),
  ...(group.cutOut ? { cutsPlugOut: true } : {}),
});

export const COMMANDS: Command[] = withFinishing([
  {
    name: "project_get",
    title: "Read the project",
    description:
      "The open project: its stock (width, height along Y, thickness, material, colour and the work origin of its files), every shape of the drawing (shapeCount: how many, the parts' plain edges not among them) with its id and its box on the stock (x, y of its lower left corner; mm; origin at the stock's lower left, Y up), a model's shape with model, the id of its part, kind (area, outline, hole, edge, surface: one group of the part's sloped or curved faces that hang together and can be seen from above, its outline from above its box, from its highest point and to its lowest, key surface@x,y,z; only a pocket down to the part (task.fromModel.toModel) and a finish step take one; a bevel or rounding has one beside its edge shape, and a click on its faces takes it while such a pocket is open), from and to, its heights in mm below the stock's surface (to is \"through\" for a cut right through), areas for an outline: how many areas at flat heights it keeps, which a pocket on it clears, and levels, those a pocket can pick one by one, the highest first, each with its key, from and to, open (to the side) and a label (an area split by height is kept as pieces: its separate floors, and what lies between them over something deeper, are levels of their own, lettered C1, C2 after its C, each with its own key), or levelsNote where they cannot be picked yet, openMargin for an area open to the side written before version 8, hole for a round hole, with how it ends (through, flat, or point, a shape of kind hole whose to is at its point and fullWidthTo where its full width ends), edge for a level edge bevelled or rounded all round, or along part of its rim only (side, where the material is cut away; width, seen from above; a bevel's angle off upright, as the file keeps it, with vBitAngle, the included angle of the V-bit that cuts it; or a rounding's radius; and for one along part of its rim only, along: from and to, the places on the shape's outer ring that the bevel runs between, forward along the ring's points from from to to, counted as tabsFree's are, edge index and fraction, round past the last point when to is less than from, with length, the stretch's length in mm, and fromPoint and toPoint, x, y of its two ends on the stock; the shape's own box and ring are the whole rim, and two bevels on one rim are two shapes of the same ring with different stretches, a chamfer cuts each along its stretch only), or for a plain edge, a sharp level edge all round a ring that the model neither bevels nor rounds (a hole's, a pocket's or the part's top rim), { side, plain: true }: only a chamfer cuts it, bevelled to the width typed for it or else the step's width, and the plain edges are listed after every other shape, and lost for one the part no longer has, and alike for a hole, a way through or an edge: the ids of the other shapes of the part that are alike to it (holes: the same diameter, depth or both right through, and kind of bottom; edges: the same bevel width, side, bit angle and size of outline, plain edges the same side, size of outline and height and never alike to a bevelled one; a bevel along part of its rim only the same as a bevelled edge and a stretch as long, and never alike to one all the way round; to 0.01 mm and 0.01 degrees), left out where none is, to pick them for one step together; the parts of 3D models, each with how it stands (sideUp and turn, or for a tilted one angles, as model_place takes them, and scale, how many times the size in its file it is, where that is not 1: model_scale), with how many shapes each has (its plain edges not among them: plainEdges counts those), `lastCheck`: what the stock last worked out found of it in a line (null if none; \"out of date:\" first where the project has changed since), and, where its shapes were worked out in this visit, found: what the core found of it that is no shape, and unreached: the area of its faces that nothing reaches from above, mm², those that look down or lie under what is higher (0 for none, and for a part read without faces); beside `models`, `stockCheck`: whether the stock is worked out, failed, up to date or out of date, and the smallest difference said (check_set sets it); and the steps in the order they are done, each with its settings (task; task.fromModel for a step tied to the model, with toModel where it clears down to the part; task.rest true for a pocket that clears only what is left of the stock when the list gets to it, absent otherwise), `levels` for a pocket that clears only some of a part's levels, by outline (an outline not named is cleared whole), its tools, `missing`: what must still be chosen before its files can be made, or a level it picked that the part's new file has not, and for a step tied to the model `cuts`, each shape's from and to in mm below the surface as the step cuts it, with end, where it really ends (a cut right through, its throughCut past the bottom), and for a shape with a depth typed (task.fromModel.depths) typed, that depth, and partTo, where the part alone would end it, and for one with a start typed (task.fromModel.starts) startTyped true and partFrom, where the part alone would start it, and for a pocket on a part's outline whose levels can be told apart `levels`, each level it clears with its key, its letter on the page (A, B, C... by place in the outline's list), from and to as the shape's (with end for a cut right through), typed and startTyped with partTo and partFrom where a depth or a start is typed for it (task.fromModel.levelCuts), and nothingToCut where there is nothing to cut of it, of a chamfer's edge width, its bevel's width as cut, and where one is typed (task.fromModel.widths) widthTyped true and partWidth, the part's own, of a plain edge widthFrom, whose the width is (row: typed for it, with stepWidth beside; step: the task's width; bit: a corner-rounding bit's radius, which it is rounded to), or `refused`, why it cannot be cut as it is, or `cutsError`, what the core said when it could not read the step, and `changedSinceBuilt`, the shapes it cuts otherwise than when its files were last made (by step_build, timeline_build, gcode_export or on the page), each with was and now, from and to (now null where it has nothing to cut now; depth beside to \"through\" for a cut through to a depth typed past the bottom), until they are made again. A contour or flat inlay gives tabsBy, \"spacing\" or \"hand\", as its tabs are set when cut (a plug on a backer \"spacing\"); one with tabs placed or edges kept free gives tabsAt, each with shape, ring (only for one on a hole: the hole's number from 1), at and x, y on the stock, and tabsFree, each with shape, ring as in tabsAt, from, to and the x, y of both ends (fromPoint, toPoint); and while the page holds the step's last files, made of the project as it is, tabsLeft: every tab they leave, by file, x, y of its middle on the drawing as the shapes are (also for a step after a turn over; left out where the core cannot tell how the material lies) and placed true or false. Once a turn over counts in the list, each step says the side it is cut from (`side`, its number, and `sideName`, \"Side 2\"; a turn also says itself in `turn`) and `sides` says for each side how the material lies against how it first lay; a list with no turn says none of this, and `sidesError` says why where the core could not tell the sides. Each step also says how the material lies there: `up` and `front` (faces as the material first lay), `size` as it lies and `lie` in the core's words, and a turn its `moves` and where it `ends`. Once a turn brings a part's other face up, each shape of a part says its `face` (top, bottom, front, back, left or right) and `sides`, the numbers of the sides that have that face up; the shapes of the face first underneath (bottom) are listed with from and to as the side that cuts them sees them (depths below the face then up), counted apart in their part's `undersideShapes`, and the shapes of an edge (front, back, left, right: kept on that edge's own page, not on the drawing) in its `edgeShapes`, a count for each edge (shapeCount and the part's shapes stay those of the face first up); the part says `fromOtherSide` (what only the other side brings up: sides, says, counts) and `noSideReaches` (its faces that no side of the list reaches, from the part's own geometry and not from what the steps cut; the files are still given: count, area mm², says, and for each face label, faceOfFile, at, lowMm and highMm above the bottom the material first lay on, area). A step that holds shapes of a face not up where it stands waits and gives no file: `waiting` says on which sides its shapes are and why, and `missing` says the same. A list with no turn says none of this. Read this before changing anything." + AXIS_SAID.project,
    inputSchema: object({}),
    readOnly: true,
    run: async (_input, host) => {
      const state = host.state();
      const said = await sidesFor(state.project);
      const { sides } = said;
      const described = describeProject(state, said);
      const lies = sidesOfList(sides);
      const parts = state.project.design?.models ?? [];
      return {
        ...described,
        // What no side reaches of each part, once a turn counts: asked of the core once for what it hangs on.
        ...(described.models ? { models: await Promise.all(described.models.map(async (m) => ({ ...m, ...(await noSideReaches(asTurned(state.timeline, state.project), parts.find((p) => p.id === m.id)!, sides)) }))) } : {}),
        ...(await holdingSaid(state.project)),
        // Sides are said only once a turn counts in the list: before it every step is cut from side 1, and a project with no turn reads as it did.
        ...(lies ? { sides: lies } : {}),
        ...sidesError(said),
        steps: await Promise.all(described.steps.map(async (step) => withSide(await withPicks(await withCuts(step, state), state.project), state.project.steps, sides, stockSizeOf(state.project)))),
      };
    },
  },
  {
    name: "check_set",
    title: "Set the smallest difference said",
    description:
      "Sets the smallest difference from a 3D part that the check says, mm: material left on a part, or a cut into it, under it is not told. 0.05 unless the project says otherwise, from 0.01 to 1; the usual is left out of the project file. One undo step, as the page's field. Where the number changes, the stock worked out before is out of date: work it out again with timeline_build. Where it is the one in force, nothing changes. Answers the number now in force.",
    inputSchema: object({ smallest: { type: "number", description: `mm, from ${SMALLEST_SAID_RANGE[0]} to ${SMALLEST_SAID_RANGE[1]}.` } }, ["smallest"]),
    run: async (input, host) => {
      // The core is asked first, with the number as given and whether or not the project was fine before, so that it refuses in its
      // own words what it would not write, and success is never answered of a project it refuses.
      const asked = host.preview(editDrawing((p) => ({ ...p, check: { ...p.check, smallest: input.smallest } }))).project;
      try {
        await core.call("projectToFile", asked);
      } catch (e) {
        throw new CommandError("invalid_input", message(e));
      }
      const before = host.state();
      if (smallestSaid(before.project) === input.smallest && withSmallestSaid(before.project, input.smallest) === before.project) {
        return { smallest: input.smallest, changed: false, note: "That is the number in force already: nothing changed.", undo: { steps: before.undo.length, redoSteps: before.redo.length } };
      }
      const state = await host.apply(editDrawing((p) => withSmallestSaid(p, input.smallest)));
      return { smallest: smallestSaid(state.project), changed: true, undo: { steps: state.undo.length, redoSteps: state.redo.length } };
    },
  },
  {
    name: "projects_list",
    title: "List the kept projects",
    description:
      "The projects kept where the app keeps them (this browser, a folder on the user's computer, or the server the page came from), last changed first, which one is open, and the folders they are filed in. A folder is its path, with / between nested ones (Gifts/Christmas); a project's folder is empty when it is in none.",
    inputSchema: object({}),
    readOnly: true,
    run: async (_input, host) => {
      const shelf = await db.readShelf();
      return {
        open: host.state().project.id,
        folders: shelf.folders,
        projects: shelf.projects.map((p) => ({
          id: p.id,
          name: p.name,
          folder: p.folder,
          modified: new Date(p.modified).toISOString(),
        })),
      };
    },
  },
  {
    name: "project_move",
    title: "File a project in a folder",
    description:
      "Files a kept project (the open one unless an id from projects_list is given) in a folder, which is made when it is not there, or in none with an empty folder. The project itself is not changed. A folder is up to four names with / between them.",
    inputSchema: object(
      {
        id: { type: "string", description: "Default: the open project." },
        folder: {
          type: "string",
          description: "Such as Gifts/Christmas. Empty for no folder.",
        },
      },
      ["folder"],
    ),
    run: async (input, host) => {
      const id = input.id ?? host.state().project.id;
      if (input.folder !== "" && !isFolderPath(input.folder))
        throw new CommandError(
          "invalid_input",
          `"${input.folder}" cannot be a folder: up to four names with / between them, each up to 60 characters, none of / \\ : * ? " < > | in a name, and no dot or space at either end of one.`,
        );
      if (!(await db.listProjects()).some((p) => p.id === id))
        throw new CommandError(
          "not_found",
          id === host.state().project.id
            ? "The open project is not kept yet: it is once it has a drawing."
            : `No project "${id}" is kept. projects_list lists them.`,
        );
      let folder: string;
      try {
        folder = await db.moveProject(id, input.folder);
      } catch (e) {
        throw new CommandError("failed", message(e));
      }
      const shelf = await db.readShelf();
      await host.apply({ type: "setProjects", ...shelf });
      return { project: { id, folder }, folders: shelf.folders };
    },
  },
  {
    name: "project_open",
    title: "Open a kept project",
    description:
      "Opens one of the kept projects by its id (from projects_list) in place of the open one, which stays kept.",
    inputSchema: object({ id: { type: "string" } }, ["id"]),
    run: async (input, host) => {
      leaveGuard();
      let project: Project;
      try {
        project = await loadStoredProject(input.id);
      } catch (e) {
        throw new CommandError("not_found", message(e));
      }
      return describeProject(
        await host.apply({ type: "openProject", project }),
      );
    },
  },
  {
    name: "project_new",
    title: "Start a new project",
    description:
      "Starts an empty project and shows it on the page in place of the open one, which stays kept and can be opened again. It has no stock yet: call stock_set or drawing_import next.",
    inputSchema: object({
      name: { type: "string", description: "Default: Untitled." },
    }),
    run: async (input, host) => {
      leaveGuard();
      return describeProject(
        await host.apply({
          type: "openProject",
          project: newProject(input.name || undefined),
        }),
      );
    },
  },
  {
    name: "project_rename",
    title: "Rename the project",
    description: "Gives the open project another name.",
    inputSchema: object({ name: { type: "string" } }, ["name"]),
    run: async (input, host) => {
      const state = await change(host, {
        type: "updateProject",
        update: (p) => ({ ...p, name: input.name }),
      });
      return { project: { id: state.project.id, name: state.project.name } };
    },
  },
  {
    name: "project_save",
    title: "Save the project to a file",
    description:
      "Writes the open project as a project file (.task.json), which the app opens again on any computer. The STEP files of its 3D models are written inside it; modelsMissing names those kept neither in this browser nor where the projects are kept, which the file goes without.",
    inputSchema: object({}),
    givesFiles: true,
    run: async (_input, host) => {
      const project = host.state().project;
      try {
        const { text, lacking } = await packed(
          await core.call("projectToFile", project),
          db.models,
        );
        return {
          files: [{ name: `${fileStem(project.name)}.task.json`, text }],
          project: { id: project.id, name: project.name },
          ...(lacking.length > 0 ? { modelsMissing: lacking } : {}),
        };
      } catch (e) {
        throw new CommandError("failed", message(e));
      }
    },
  },
  {
    name: "project_load",
    title: "Open a project file",
    description:
      "Opens a project file (.task.json) from disk in place of the open project, which stays kept. A file whose project is kept here already under the same id opens as a copy. openedNote says what has changed in how an older file is read: tell the user. The 3D models the file carries are kept with the projects: modelsLeftOut names those that are not the STEP files the project names, modelsMissing those the project uses and neither the file, this browser nor the place the projects are kept in has.",
    inputSchema: object(
      {
        file: object({ name: { type: "string" }, text: { type: "string" } }, [
          "name",
          "text",
        ]),
      },
      ["file"],
    ),
    takesFile: true,
    run: async (input, host) => {
      leaveGuard();
      let project: Project;
      try {
        project = await core.call("projectFromFile", input.file.text);
      } catch (e) {
        throw new CommandError(
          "invalid_input",
          `${input.file.name}: ${message(e)}`,
        );
      }
      const report = await unpacked(
        input.file.text,
        project,
        db.models,
        (bytes) => core.call("modelFingerprint", bytes),
      );
      report.taken.forEach(lookAgain);
      const clash =
        project.id !== host.state().project.id &&
        (await db.listProjects()).some((p) => p.id === project.id);
      await host.apply({
        type: "openProject",
        // Marked with what is said once as an older file is opened, as on the page.
        project: readFrom(input.file.text, clash ? { ...project, id: newId() } : project),
      });
      return {
        openedAsCopy: clash, ...openedNote(input.file.text),
        ...(report.bad.length > 0 ? { modelsLeftOut: report.bad } : {}),
        ...(report.lacking.length > 0 ? { modelsMissing: report.lacking } : {}),
        ...(report.failed !== undefined ? { modelsFailed: report.failed } : {}),
        // The shapes of a slant first, so that the answer lists them.
        ...(await shapesKept(host).then(() => describeProject(host.state()))),
      };
    },
  },
  {
    name: "stock_set",
    title: "Set the stock",
    description:
      "Sets the size, thickness, material, colour or work origin of the stock: what everything is cut into. Only what is named changes. The work origin is the point of the stock every G-code file counts from: x left, middle or right, y bottom, middle or top, and z, Z0 on the stock's top face or on the bed under it (bed: depths count on the thickness, and the build says to measure the stock). Plug and insert boards use the same point. The previews and drawings stay in the stock's own frame. On a project without a stock it makes one (200 × 150 mm unless given). Shapes stay where they are; the stock never grows by itself, and shapes may lie outside it." + AXIS_SAID.stockSet,
    inputSchema: object({
      width: {
        type: "number",
        exclusiveMinimum: 0,
        nullable: true,
        description: "Along X, mm. On the 4th axis, the bar's one length; null for not said.",
      },
      height: {
        type: "number",
        exclusiveMinimum: 0,
        description: "Along Y, mm.",
      },
      thickness: { type: "number", exclusiveMinimum: 0, description: "mm." },
      material: {
        type: "string",
        description:
          "A material key from tools_list's `materials`, such as hardwood.",
      },
      color: {
        type: "string",
        description: "The stock's colour in the app's pictures, as #rrggbb. Until one is set, the stock is shown in a colour its material suggests (a silver for aluminium, an off-white for plastic, a tan for wood); set to that colour, it is kept as none and follows the material. The answer's color is the colour shown.",
      },
      origin: object({
        x: { type: "string", enum: [...ORIGIN_XS], description: "Along X: left (the default), middle or right." },
        y: { type: "string", enum: [...ORIGIN_YS], description: "Along Y: bottom (the default), middle or top." },
        z: { type: "string", enum: [...ORIGIN_ZS], description: "Z0: top, the stock's top face (the default), or bed, the bed under the stock." },
      }),
      fitToShapes: {
        type: "number",
        minimum: 0,
        description:
          "Instead of width and height: make the stock the extent of the shapes plus this margin on every side, mm.",
      },
      ...AXIS_STOCK_FIELDS,
    }),
    run: async (input, host) => {
      if (
        input.material !== undefined &&
        !allMaterials(host.state().lists).some(
          (m) => m.value === input.material,
        )
      ) {
        throw new CommandError(
          "not_found",
          `There is no material "${input.material}". There are: ${allMaterials(
            host.state().lists,
          )
            .map((m) => m.value)
            .join(", ")}.`,
        );
      }
      if (input.color !== undefined && !/^#[0-9a-f]{6}$/i.test(input.color))
        throw new CommandError("invalid_input", "color must be #rrggbb.");
      if (input.origin !== undefined && Object.keys(input.origin).length === 0)
        throw new CommandError("invalid_input", "origin names none of x, y or z.");
      if (touchesAxis(host.state().project, input)) {
        const asked = await stockWithStartFace(host.state().project, input, () => host.state().lists);
        if ("refused" in asked) throw new CommandError("invalid_input", asked.refused);
        const { make } = asked;
        if (!host.state().project.design) await host.apply({ type: "addDrawing", design: emptyDesign(), replace: false });
        const now = host.state().project;
        const made = make(now);
        if ("refused" in made) throw new CommandError("invalid_input", made.refused);
        const drawn = "project" in made && made.project.design !== now.design;
        const update = (p: Project) => { const made = make(p); return "project" in made ? made.project : p; };
        // A call that gives a length says it, and one that fits the stock settles by itself whether it is said (`fitStock`). Any other change of it leaves it to be said (`lengthAsked`).
        const saysLength = input.width !== undefined || input.fitToShapes !== undefined;
        await change(host, { type: drawn ? "editDrawing" : "updateProject", update, saysLength });
        return { stock: describeProject(host.state()).stock, ...(await holdingSaid(host.state().project)), ...("fit" in made ? { fit: made.fit } : {}) };
      }
      if (!host.state().project.design)
        await host.apply({
          type: "addDrawing",
          design: emptyDesign(),
          replace: false,
        });
      const size = {
        ...(input.width !== undefined ? { width: input.width } : {}),
        ...(input.height !== undefined ? { height: input.height } : {}),
      };
      if (Object.keys(size).length > 0)
        await change(
          host,
          editDrawing((p) =>
            p.design ? { ...p, design: { ...p.design, ...size } } : p,
          ),
        );
      if (input.fitToShapes !== undefined) {
        if (designOf(host.state()).regions.length === 0)
          throw new CommandError(
            "invalid_state",
            "There are no shapes to fit the stock to.",
          );
        await change(
          host,
          editDrawing((p) =>
            p.design
              ? { ...p, design: trimBoard(p.design, input.fitToShapes) }
              : p,
          ),
        );
      }
      const base = {
        ...(input.thickness !== undefined
          ? { thickness: input.thickness }
          : {}),
        ...(input.material !== undefined ? { material: input.material } : {}),
      };
      const lists = host.state().lists;
      if (Object.keys(base).length > 0 || input.color !== undefined || input.origin !== undefined)
        await change(host, {
          type: "updateProject",
          update: (p) => {
            const next = { ...p, base: { ...p.base, ...base } };
            // The colour the material suggests is kept as none, as the page keeps it: it then follows the material.
            if (input.color !== undefined) {
              const picked = pickedStockColor(next.base.material, lists, input.color);
              if (picked) next.base.color = picked;
              else delete next.base.color;
            }
            if (input.origin !== undefined) {
              const kept = originToKeep({ ...originOf(p.base.origin), ...input.origin });
              if (kept) next.base.origin = kept;
              else delete next.base.origin;
            }
            return next;
          },
        });
      return { stock: describeProject(host.state()).stock };
    },
  },
  {
    name: "drawing_import",
    title: "Bring in a drawing",
    description:
      "Reads an SVG or DXF drawing (text or binary DXF) from disk and puts its shapes on the stock: the closed ones as areas, and outlines that do not close as open lines, which only a contour can run along. The first drawing of a project sets the stock to its page; a later one is added in the middle of the stock, beside what is there, and shapes_move then puts it in place. With replace, it takes the place of the whole drawing, and every step made from the old one goes, those on a part's shapes too; the parts stay, with their shapes. Answers the new shapes and what of the file was not read. Ends of lines are joined where they meet within 0.01 mm; when outlines were left open, notRead.joinable names a larger gap that would close them: call again with joinGap and replace to bring the drawing in that way, after telling the user.",
    inputSchema: object(
      {
        file: object(
          {
            name: { type: "string" },
            text: { type: "string" },
            base64: {
              type: "string",
              description: "The file's bytes, for a binary DXF.",
            },
          },
          ["name"],
        ),
        replace: { type: "boolean" },
        joinGap: {
          type: "number",
          exclusiveMinimum: 0,
          maximum: 2,
          description: "Join ends of open outlines across gaps up to this, mm.",
        },
      },
      ["file"],
    ),
    takesFile: true,
    run: async (input, host) => {
      const before = host.state();
      if (
        typeof input.file.text !== "string" &&
        typeof input.file.base64 !== "string"
      )
        throw new CommandError(
          "invalid_input",
          "file needs its text, or its bytes as base64.",
        );
      const bytes = (): Uint8Array =>
        typeof input.file.base64 === "string"
          ? Uint8Array.from(atob(input.file.base64), (c) => c.charCodeAt(0))
          : new TextEncoder().encode(input.file.text);
      // By its name, or else by how it starts: a binary DXF, or a text one's first section.
      const head = new TextDecoder("latin1")
        .decode(bytes().slice(0, 64))
        .replace(/^\uFEFF|^\u00EF\u00BB\u00BF/, "");
      const dxf =
        input.file.name.toLowerCase().endsWith(".dxf") ||
        head.startsWith("AutoCAD Binary DXF") ||
        /^\s*0\s*\r?\n\s*(SECTION|EOF)\b/.test(head);
      let read;
      try {
        read = dxf
          ? await core.call(
              "importDxf",
              bytes(),
              input.file.name,
              input.joinGap,
            )
          : await core.call(
              "importSvg",
              input.file.text ?? new TextDecoder().decode(bytes()),
              input.file.name,
              input.joinGap,
            );
      } catch (e) {
        throw new CommandError(
          "invalid_input",
          `${input.file.name}: ${message(e)}`,
        );
      }
      if (read.design.regions.length === 0) {
        const joinable = read.report.joinable;
        const hint = joinable
          ? ` ${read.report.openOutlines} outline${read.report.openOutlines === 1 ? " does" : "s do"} not close; joinGap ${joinable.gap} would close ${joinable.closes}.`
          : read.report.openOutlines > 0
            ? ` ${read.report.openOutlines} outline${read.report.openOutlines === 1 ? " does" : "s do"} not close, also with gaps up to 2 mm joined.`
            : "";
        throw new CommandError(
          "invalid_input",
          `No shapes or lines were found in ${input.file.name}.${hint}`,
        );
      }
      const had = new Set(before.project.design?.regions.map((r) => r.id));
      const replace = input.replace === true;
      let state = await host.apply({
        type: "addDrawing",
        design: read.design,
        replace,
      });
      await host.apply({ type: "setImportReport", report: read.report });
      // Adding to a drawing leaves the page editing it, with the new shapes picked. An agent places them by number.
      if (state.arranging && !before.arranging)
        state = await host.apply({ type: "setArranging", on: false });
      const design = designOf(state);
      const owners = regionOwners(state.project.steps);
      const added =
        replace || had.size === 0
          ? // The parts' shapes, which stay with their parts, did not come with the drawing.
            design.regions.filter((r) => r.feature === undefined)
          : design.regions.filter((r) => !had.has(r.id));
      return {
        added: added.length,
        shapes: added
          .slice(0, SHAPES_MOST)
          .map((r) => describeShape(r, owners)),
        ...(added.length > SHAPES_MOST
          ? {
              shapesNote: `Only the first ${SHAPES_MOST} of the ${added.length} shapes added are listed.`,
            }
          : {}),
        stock: describeProject(state).stock,
        notRead: read.report,
      };
    },
  },
  {
    name: "shape_add",
    title: "Draw a shape",
    description:
      "Adds one shape to the drawing and answers its id: a closed one, or an open line. circle: cx, cy of its middle and diameter. rectangle and ellipse: x, y of the lower left corner of its box, width, height (corner rounds a rectangle's corners). polygon: cx, cy of its middle, radius to its corners, sides, and angle of the first corner in degrees counter-clockwise from +X (default 90: a corner at the top). outline: points, a list of [x, y] around it. line: points, a list of two or more [x, y] from one end to the other, left open: it has no area, and only a contour can run along it, on the line. A closed shape wholly inside another becomes a hole in it, as in the app. One undo step.",
    inputSchema: object(
      {
        shape: {
          type: "string",
          enum: ["circle", "rectangle", "ellipse", "polygon", "outline", "line"],
        },
        x: {
          type: "number",
          description: "rectangle, ellipse: left of its box.",
        },
        y: {
          type: "number",
          description: "rectangle, ellipse: bottom of its box.",
        },
        diameter: {
          type: "number",
          exclusiveMinimum: 0,
          description: "circle.",
        },
        width: { type: "number", exclusiveMinimum: 0 },
        height: { type: "number", exclusiveMinimum: 0 },
        corner: { type: "number", minimum: 0 },
        cx: { type: "number", description: "circle, polygon: its middle." },
        cy: { type: "number", description: "circle, polygon: its middle." },
        radius: { type: "number", exclusiveMinimum: 0 },
        sides: { type: "integer", minimum: 3, maximum: 100 },
        angle: { type: "number" },
        points: {
          type: "array",
          minItems: 2,
          items: {
            type: "array",
            minItems: 2,
            maxItems: 2,
            items: { type: "number" },
          },
        },
      },
      ["shape"],
    ),
    run: async (input, host) => {
      designOf(host.state());
      const need = (...keys: string[]) => {
        const lacking = keys.filter((key) => input[key] === undefined);
        if (lacking.length > 0)
          throw new CommandError(
            "invalid_input",
            `A ${input.shape} needs ${lacking.join(", ")}.`,
          );
      };
      let ring: Ring;
      if (input.shape === "circle") {
        need("cx", "cy", "diameter");
        const r = input.diameter / 2;
        ring = ellipseRing(
          input.cx - r,
          input.cy - r,
          input.cx + r,
          input.cy + r,
        );
      } else if (input.shape === "rectangle") {
        need("x", "y", "width", "height");
        ring = rectangleRing(
          input.x,
          input.y,
          input.x + input.width,
          input.y + input.height,
          input.corner ?? 0,
        );
      } else if (input.shape === "ellipse") {
        need("x", "y", "width", "height");
        ring = ellipseRing(
          input.x,
          input.y,
          input.x + input.width,
          input.y + input.height,
        );
      } else if (input.shape === "polygon") {
        need("cx", "cy", "radius", "sides");
        ring = polygonRing(
          input.cx,
          input.cy,
          input.radius,
          input.sides,
          ((input.angle ?? 90) * Math.PI) / 180,
        );
      } else {
        need("points");
        ring = input.points as Ring;
        if (input.shape === "outline" && ring.length < 3)
          throw new CommandError(
            "invalid_input",
            "An outline needs 3 points or more. Two make a line.",
          );
      }
      const line = input.shape === "line" ? drawnLine(ring) : null;
      if (input.shape === "line" && !line)
        throw new CommandError(
          "invalid_input",
          `A line needs two points or more that are not on top of each other, ${SMALLEST_DRAWN} mm or more from end to end along it.`,
        );
      let id = -1;
      const state = await change(
        host,
        editDrawing((p) => {
          if (!p.design) return p;
          const onto = activeLayerOf(p.design, null).id;
          const added = line
            ? addLine(p.design, line, onto)
            : addShape(p.design, ring, onto);
          id = added.id;
          return { ...p, design: added.design };
        }),
      );
      const shape = designOf(state).regions.find((r) => r.id === id);
      if (!shape)
        throw new CommandError("failed", "The shape could not be added.");
      return { shape: describeShape(shape, regionOwners(state.project.steps)) };
    },
  },
  {
    name: "model_import",
    title: "Bring in a 3D model",
    description:
      "Reads a STEP file (.step, .stp) from disk, keeps it with the projects and places its part in the stock: stood on its thinnest side, in the middle of the stock, on the stock's bottom. A project without a stock gets one from the part, with 5 mm round it. The part comes with its shapes, written from the model on a locked layer of its own: the outline, which keeps the part's areas at flat heights for a pocket on it, each way through, each round hole, each bevelled or rounded edge, and each group of sloped or curved faces seen from above, as a shape of kind surface with its highest point as from and its lowest as to (a pocket down to the part takes it; no other step does. A bevel or rounding has its faces as a slope too, beside its edge shape: a chamfer takes the edge, a pocket down to the part the slope). They are listed among the shapes with model and kind, and move with the part. model_place puts the part where it belongs. Answers how it went (placed; awaited, when a part of the project was waiting for this file, which is then not placed again; kept, when another project was opened meanwhile), the part as placed, what the app says of it, and found: what the core found of the part that is no shape, such as a round hole that opens downward under the part, which nothing reaches from above, and unreached: the area of its faces that nothing reaches from above, mm², those that look down or lie under what is higher (0 for none, and for a part read without faces).",
    inputSchema: object(
      {
        file: object(
          {
            name: { type: "string" },
            text: { type: "string" },
            base64: { type: "string", description: "The file's bytes." },
          },
          ["name"],
        ),
      },
      ["file"],
    ),
    takesFile: true,
    run: async (input, host) => {
      if (
        typeof input.file.text !== "string" &&
        typeof input.file.base64 !== "string"
      )
        throw new CommandError(
          "invalid_input",
          "file needs its bytes as base64, or its text.",
        );
      let bytes: Uint8Array;
      try {
        bytes =
          typeof input.file.base64 === "string"
            ? Uint8Array.from(atob(input.file.base64), (c) => c.charCodeAt(0))
            : new TextEncoder().encode(input.file.text);
      } catch {
        throw new CommandError(
          "invalid_input",
          `${input.file.name}: its bytes are not base64.`,
        );
      }
      let brought;
      try {
        brought = await loadPart(
          { name: input.file.name, bytes },
          bringingTo(host),
          "agent",
        );
      } catch (e) {
        if (isCancelled(e)) throw new CommandError("failed", CALLED_OFF);
        throw new CommandError("invalid_input", message(e));
      }
      if (brought.how === "awaited") lookAgain(brought.fingerprint);
      return {
        how: brought.how,
        ...(brought.how === "placed"
          ? { model: describeModel(brought.placed) }
          : {}),
        said: brought.text,
        ...(brought.how === "placed" ? foundOf(brought.placed, host.state().project, host.state().timeline) : {}),
      };
    },
  },
  {
    name: "model_replace",
    title: "Bring a new version of a model's file",
    description:
      "Reads a new version of the STEP file of a part already placed (id from project_get), keeps it with the projects, and makes the part of it as one undo step. The part keeps its side up, turn, lift, scale and body (where the new file has that body; else it is all of the file, as said then says), and is placed so that the file's origin stays where it was in the stock. Its shapes are worked out for the new file and matched to the old: a shape found again keeps its id, so a step keeps it and cuts it as the new file has it; one not found again that a step uses stays, marked lost, cut by nothing, and the step is not ready until it is taken out (project_get: missing); one no step uses goes; a new one gets a new id. Only this part is replaced, also where another part is of the same file. The same file changes nothing. Answers how it went (replaced; same; dropped, when the part was changed meanwhile), the part as it lies, the ids of the shapes changed (inSteps: those of them a step holds whose cut is not as it was: heights, through or not, a hole's or an edge's numbers), the same, new, lost in steps and gone, what the app says of it (said: with the part's new size and how far its box moved, where the new file changed them), found: what the core found of it that is no shape, and unreached: the area of its faces that nothing reaches from above, mm², those that look down or lie under what is higher (0 for none, and for a part read without faces).",
    inputSchema: object(
      {
        id: { type: "integer", description: "The part's model id, from project_get." },
        file: object(
          {
            name: { type: "string" },
            text: { type: "string" },
            base64: { type: "string", description: "The file's bytes." },
          },
          ["name"],
        ),
      },
      ["id", "file"],
    ),
    takesFile: true,
    run: async (input, host) => {
      if (!host.state().project.design?.models?.some((model) => model.id === input.id))
        throw new CommandError("not_found", `There is no model ${input.id}. project_get lists the models.`);
      if (typeof input.file.text !== "string" && typeof input.file.base64 !== "string")
        throw new CommandError("invalid_input", "file needs its bytes as base64, or its text.");
      let bytes: Uint8Array;
      try {
        bytes = typeof input.file.base64 === "string" ? Uint8Array.from(atob(input.file.base64), (c) => c.charCodeAt(0)) : new TextEncoder().encode(input.file.text);
      } catch {
        throw new CommandError("invalid_input", `${input.file.name}: its bytes are not base64.`);
      }
      let replaced;
      try {
        replaced = await replaceModel({ name: input.file.name, bytes }, input.id, replacingTo(host));
      } catch (e) {
        throw new CommandError("invalid_input", message(e));
      }
      if (replaced.how !== "replaced") return { how: replaced.how, said: replaced.text };
      return {
        how: replaced.how,
        model: describeModel(replaced.placed),
        shapes: replaced.what,
        said: replaced.text,
        ...(replaced.notes.length > 0 ? { found: replaced.notes } : {}),
        ...(replaced.unreached !== undefined ? { unreached: r3(replaced.unreached) } : {}),
      };
    },
  },
  {
    name: "model_place",
    title: "Place a model's part",
    description:
      "Puts the part of a 3D model where it belongs in the stock. x and y are the lower left corner of the box round it, mm from the stock's lower left corner (Y up); lift is how far its bottom is off the stock's bottom, mm; sideUp is which side of the model is up, in the axes of its file; turn is degrees about the upright axis, counter-clockwise seen from above, and is kept within half a turn either way, so 270 comes back as -90; body is which body of a STEP file with several the part is, counted from 0 in the file's order, or -1 for all of them together, and the answer says under bodies how many the file has. Only what is named changes. sideUp and turn are made about the middle of the part's box; x and y, given with them, are of the box as it then is. The part's shapes go with it: moved, turned and lifted at once; for another sideUp or body they are worked out anew from the model first, which takes a moment, and the call waits for them. One undo step. Answers the part as it lies, how many shapes it has (not counting lost ones), the ids of shapes that steps use and that the part no longer has (lostShapes: kept, and cut by nothing), what the app says of it, such as that it is higher than the stock is thick, and found, where its shapes were worked out in this visit: what the core found of it that is no shape, and unreached: the area of its faces that nothing reaches from above, mm², those that look down or lie under what is higher (0 for none, and for a part read without faces)." + ANGLES_SAID,
    inputSchema: object(
      {
        id: { type: "integer", description: "The model's id, from project_get." },
        x: { type: "number", minimum: -MOST_AWAY, maximum: MOST_AWAY },
        y: { type: "number", minimum: -MOST_AWAY, maximum: MOST_AWAY },
        lift: { type: "number", minimum: 0, maximum: MOST_AWAY },
        sideUp: { type: "string", enum: [...UPS] },
        turn: { type: "number", minimum: -360, maximum: 360 },
        body: { type: "integer", minimum: -1, description: "Which body of the file, from 0; -1 for all of them together." },
        ...ANGLES_SCHEMA,
      },
      ["id"],
    ),
    run: async (input, host) => {
      const there = (state: AppState) =>
        state.project.design?.models?.find((model) => model.id === input.id);
      if (!there(host.state()))
        throw new CommandError(
          "not_found",
          `There is no model ${input.id}. project_get lists the models.`,
        );
      const no = anglesRefused(input);
      if (no) throw new CommandError("invalid_input", no);
      // Which body is a question to the model itself, which has to be at hand for it; so is standing a tilted part on a side.
      let part: ReadPart | undefined;
      if (input.sideUp !== undefined && there(host.state())!.tilt && input.body === undefined) {
        try {
          part = await partOf(there(host.state())!);
        } catch (e) {
          throw new CommandError("failed", `The side cannot be chosen: ${message(e)}`);
        }
      }
      if (input.body !== undefined) {
        try {
          part = await partOf(there(host.state())!);
          // Asked here, so that a body the file does not have is refused before anything is changed.
          ofBody(there(host.state())!, input.body === -1 ? undefined : input.body, part);
        } catch (e) {
          throw new CommandError("invalid_input", `The body cannot be chosen: ${message(e)}`);
        }
      }
      const place = (model: PlacedModel): PlacedModel => {
        let next = model;
        if (part && input.body !== undefined) next = ofBody(next, input.body === -1 ? undefined : input.body, part);
        if (input.sideUp !== undefined) next = stoodOn(next, input.sideUp, part);
        if (input.turn !== undefined) next = turnedTo(next, input.turn);
        if (input.lift !== undefined) next = liftedTo(next, input.lift);
        if (input.x !== undefined || input.y !== undefined)
          next = movedTo(next, [input.x ?? next.at[0], input.y ?? next.at[1]]);
        return next;
      };
      let state: AppState;
      let lost: number[] = [];
      let angles: object | undefined;
      const before = there(host.state())!;
      if (input.angles !== undefined) {
        const turned = await turnByAngles(host, before, input.angles, input.about);
        if ("failed" in turned) throw new CommandError("failed", turned.failed);
        ({ lost, angles } = turned);
        state = host.state();
      } else if (carriable(before, place(before))) {
        // Moved, turned or lifted: its shapes go with it.
        state = await change(
          host,
          editDrawing((p) => inDrawing(p, (d) => withModel(d, input.id, place))),
        );
      } else {
        // Another side up or another body: other shapes, worked out first, then written with the change as one step.
        const written = await rewriteShapes(
          {
            project: () => host.state().project,
            find: async (model) => featuresOf(await partOf(model), model),
            change: async (update) => (await change(host, editDrawing(update))).project,
          },
          input.id,
          place,
        );
        if (written.how === "failed")
          throw new CommandError("failed", `Nothing was changed: the part's shapes could not be worked out. ${written.why}`);
        if (written.how === "dropped")
          throw new CommandError("failed", "Nothing was changed: the part was changed or taken away while its shapes were worked out.");
        lost = written.lost;
        state = host.state();
      }
      const placed = there(state);
      if (!placed)
        throw new CommandError("failed", "The part is no longer there.");
      return {
        model: describeModel(placed),
        ...(angles ? { angles } : {}),
        ...(part ? { bodies: bodyCount(part) } : {}),
        shapes: countedShapes(partShapes(designOf(state), placed.id)).filter((r) => !r.feature?.lost).length,
        ...plainCount(designOf(state), placed.id),
        ...(lost.length > 0 ? { lostShapes: lost } : {}),
        notes: await modelNotes(state.project, placed.id, state.timeline),
        ...foundOf(placed, state.project, state.timeline),
      };
    },
  },
  facesCommand((code, text) => new CommandError(code, text)),
  {
    name: "model_remove",
    title: "Take a model's part away",
    description:
      "Takes the part of a 3D model off the stock, with its shapes and their layer. The steps that used its shapes lose them, and a step left without shapes is removed, as is a lathe, grooves, bar_thread or part_off step of the part: the answer names both (stepsLosingShapes, removedSteps). Its STEP file stays kept, so taking it away can be undone, steps and all. One undo step.",
    inputSchema: object(
      { id: { type: "integer", description: "The model's id, from project_get." } },
      ["id"],
    ),
    run: async (input, host) => {
      if (
        !host
          .state()
          .project.design?.models?.some((model) => model.id === input.id)
      )
        throw new CommandError(
          "not_found",
          `There is no model ${input.id}. project_get lists the models.`,
        );
      const losing = shapesLost(host.state().project, input.id);
      const turning = turningSteps(host.state().project.steps, input.id);
      const state = await change(
        host,
        editDrawing((p) => removeModel(p, input.id)),
      );
      return {
        models: (state.project.design?.models ?? []).map(describeModel),
        stepsLosingShapes: losing.map((step) => ({ step: step.id, name: step.name, shapes: step.shapes })),
        removedSteps: [...losing.filter((step) => step.emptied), ...turning].map((step) => step.id),
      };
    },
  },
  {
    name: "shapes_move",
    title: "Move shapes",
    description: "Moves shapes by dx and dy, mm (Y up). One undo step. A model's shape is refused: it moves with its part.",
    inputSchema: object(
      {
        ids: ids("The shapes' ids."),
        dx: { type: "number" },
        dy: { type: "number" },
      },
      ["ids", "dx", "dy"],
    ),
    run: (input, host) =>
      transformShapes(host, input.ids, (design, picked) =>
        moveOnBoard(design, picked, input.dx, input.dy),
      ),
  },
  {
    name: "shapes_rotate",
    title: "Turn shapes",
    description:
      "Turns shapes together about the middle of their box, counter-clockwise, in degrees. One undo step. A model's shape is refused: it moves with its part.",
    inputSchema: object(
      { ids: ids("The shapes' ids."), degrees: { type: "number" } },
      ["ids", "degrees"],
    ),
    run: (input, host) =>
      transformShapes(host, input.ids, (design, picked) =>
        rotateOnBoard(design, picked, input.degrees),
      ),
  },
  {
    name: "shapes_scale",
    title: "Scale shapes",
    description:
      "Scales shapes together by a factor (2 doubles them), keeping the lower left corner of their box where it is. One undo step. A model's shape is refused: model_scale makes its part another size.",
    inputSchema: object(
      {
        ids: ids("The shapes' ids."),
        factor: { type: "number", exclusiveMinimum: 0 },
      },
      ["ids", "factor"],
    ),
    run: (input, host) =>
      transformShapes(host, input.ids, (design, picked) =>
        scaleOnBoard(design, picked, input.factor),
      ),
  },
  {
    name: "shapes_mirror",
    title: "Mirror shapes",
    description:
      'Mirrors shapes together within their box: axis "x" swaps left and right, "y" swaps top and bottom; the tabs placed and edges kept free on them by steps are mirrored with them. One undo step. A model\'s shape is refused: it moves with its part.',
    inputSchema: object(
      {
        ids: ids("The shapes' ids."),
        axis: { type: "string", enum: ["x", "y"] },
      },
      ["ids", "axis"],
    ),
    // The steps' tabs and free edges on the shapes are mirrored with them, in the same undo step.
    run: (input, host) =>
      transformShapes(host, input.ids, (design, picked) =>
        mirrorOnBoard(design, picked, input.axis),
        (project, picked) => mirrorProject(project, picked, input.axis),
      ),
  },
  {
    name: "shapes_duplicate",
    title: "Copy shapes",
    description:
      "Copies shapes and puts the copy to the right of the originals, `gap` mm away (default 5). Answers the copies, which belong to no inlay. One undo step. A model's shape is refused: it moves with its part.",
    inputSchema: object(
      { ids: ids("The shapes' ids."), gap: { type: "number", minimum: 0 } },
      ["ids"],
    ),
    run: async (input, host) => {
      const picked = drawnShapesOf(host.state(), input.ids);
      let made: number[] = [];
      const state = await change(
        host,
        editDrawing((p) => {
          if (!p.design) return p;
          const copy = duplicateShapes(p.design, picked, input.gap ?? 5);
          made = copy.ids;
          return { ...p, design: copy.design };
        }),
      );
      const owners = regionOwners(state.project.steps);
      return {
        shapes: designOf(state)
          .regions.filter((r) => made.includes(r.id))
          .map((r) => describeShape(r, owners)),
      };
    },
  },
  {
    name: "shapes_offset",
    title: "Offset shapes",
    description:
      `Makes new shapes at a distance from shapes: distance in mm on the stock, positive outwards, negative inwards, at most ${OFFSET_MOST} either way. Each shape is offset on its own as a filled area: outwards its outline grows and its holes shrink, and a hole that closes is gone; inwards its outline shrinks and its holes grow. Corners the outline moves away from come out round, to the distance's radius. The originals stay. The new shapes belong to no inlay and go on the layer the page draws on: its active layer, or the first that can be drawn on where none is chosen; refused where that layer is hidden or locked. The answer names it in layer. They lie where they fall, over what is there: no hole is cut for them or in them, and none is cut later while one is moved about inside the other. Answers them, each with from, the shape it came from. Inwards, a shape that splits gives a shape for each piece, and one of which nothing is left gives none: the answer names it in vanished. A shape whose outline crosses itself, or of which nothing else came, is named in notOffset with why. When nothing comes of any, it is refused and nothing changes; so too when a shape changed while it was offset. A model's shape may be offset: the new shape is a drawn one and does not move with the part. An open line is refused: it has no inside. One undo step.`,
    inputSchema: object(
      {
        ids: ids("The shapes' ids."),
        distance: { type: "number", minimum: -OFFSET_MOST, maximum: OFFSET_MOST, description: `mm on the stock: positive outwards, negative inwards. Not 0; at most ${OFFSET_MOST} either way.` },
      },
      ["ids", "distance"],
    ),
    run: async (input, host) => {
      const distance: number = input.distance;
      if (!Number.isFinite(distance) || distance === 0)
        throw new CommandError("invalid_input", "distance must not be 0: positive offsets outwards, negative inwards.");
      const before = host.state();
      const picked = shapesOf(before, input.ids);
      const design = designOf(before);
      const asked = offsetAreas(design, picked);
      const { lines } = asked;
      if (lines.length > 0)
        throw new CommandError(
          "invalid_input",
          lines.length === 1
            ? `Shape ${lines[0]} is an open line: it has no inside to offset.`
            : `Shapes ${lines.join(", ")} are open lines: they have no inside to offset.`,
        );
      const onto = offsetLayer(design, before.activeLayer);
      if ("refused" in onto) throw new CommandError("invalid_state", onto.refused);
      let pieces: { outer: Ring; holes: Ring[] }[][];
      try {
        pieces = await core.call("offsetShapes", asked.areas, offsetDelta(design, distance));
      } catch (e) {
        throw new CommandError("failed", `The shapes could not be offset: ${message(e)}`);
      }
      const changedWhile = (ids: number[]) =>
        new CommandError("failed", `${ids.length === 1 ? `Shape ${ids[0]} was` : `Shapes ${ids.join(", ")} were`} changed or taken away while being offset. Nothing was changed.`);
      // Held against the drawing as it is now, which may have changed while the core worked.
      const now = host.state().project.design;
      const first = now ? offsetOutcome(now, asked, pieces, distance, onto.layer) : { changed: asked.ids };
      if ("changed" in first) throw changedWhile(first.changed);
      if (first.made.length === 0) throw new CommandError("invalid_input", offsetRefusal(first, distance));
      let out = first;
      let changed: number[] = [];
      const state = await change(
        host,
        editDrawing((p) => {
          if (!p.design) return p;
          const again = offsetOutcome(p.design, asked, pieces, distance, onto.layer);
          if ("changed" in again) {
            changed = again.changed;
            return p;
          }
          changed = [];
          out = again;
          return { ...p, design: again.design };
        }),
      );
      if (changed.length > 0) throw changedWhile(changed);
      const owners = regionOwners(state.project.steps);
      const regions = new Map(designOf(state).regions.map((r) => [r.id, r]));
      const notOffset = [
        ...out.crossing.map((id) => ({ id, why: "its outline crosses itself" })),
        ...out.none.map((id) => ({ id, why: "nothing came of it" })),
      ];
      return {
        shapes: out.made.map(({ id, from }) => ({ ...describeShape(regions.get(id)!, owners), from })),
        layer: { id: onto.layer, name: onto.name },
        ...(out.vanished.length > 0 ? { vanished: out.vanished } : {}),
        ...(notOffset.length > 0 ? { notOffset } : {}),
      };
    },
  },
  {
    name: "shapes_remove",
    title: "Delete shapes",
    description:
      "Deletes shapes from the drawing and from the steps that used them. A step left without shapes is removed too: the answer names them. Deleting every shape is refused; replace the drawing instead. One undo step, which also brings those steps back. A model's shape is refused: it moves with its part.",
    inputSchema: object({ ids: ids("The shapes' ids.") }, ["ids"]),
    run: async (input, host) => {
      const before = host.state();
      const picked = drawnShapesOf(before, input.ids);
      if (picked.length === designOf(before).regions.length) {
        throw new CommandError(
          "invalid_input",
          "This would leave the stock without shapes. To start over, bring in another drawing with replace.",
        );
      }
      const removedSteps = emptiedSteps(before.project, picked);
      const state = await change(
        host,
        editDrawing((p) => removeShapes(p, picked)),
      );
      return {
        removed: picked,
        removedSteps,
        shapeCount: shapeCountOf(designOf(state)),
      };
    },
  },
  {
    name: "history_undo",
    title: "Undo",
    description:
      "Takes back the last change to the drawing (shapes and stock size), as the app's Undo does. Settings of steps are not part of this history, but for their shapes and the tabs placed and edges kept free on them, which go back with the drawing.",
    inputSchema: object({}),
    run: async (_input, host) => {
      if (host.state().undo.length === 0)
        throw new CommandError("invalid_state", "There is nothing to undo.");
      const state = await host.apply({ type: "undoDrawing" });
      return {
        undo: { steps: state.undo.length, redoSteps: state.redo.length },
        shapeCount: shapeCountOf(state.project.design),
      };
    },
  },
  {
    name: "history_redo",
    title: "Redo",
    description:
      "Makes the change to the drawing again that the last undo took back.",
    inputSchema: object({}),
    run: async (_input, host) => {
      if (host.state().redo.length === 0)
        throw new CommandError("invalid_state", "There is nothing to redo.");
      const state = await host.apply({ type: "redoDrawing" });
      return {
        undo: { steps: state.undo.length, redoSteps: state.redo.length },
        shapeCount: shapeCountOf(state.project.design),
      };
    },
  },
  {
    name: "tools_list",
    title: "List the tools",
    description:
      "The user's tools, each with its id, kind (flat_end, ball_end, v_bit, corner_round, drill, thread_mill), sizes (mm; diameter is the widest a tool cuts; a ball end mill is a ball as wide as its diameter, and a tipAngle it shows is only kept for the Makera apps; a thread mill shows teethRows, tipFlat and neckDiameter where it gives them, the rows of teeth, the flat on a tooth's tip and the neck's width, all mm but the first, and shoulderLength (how far it reaches), threadDiameter and pitch (the thread it is sold for)) and `rows`: the materials it has cutting settings for (material, or material@profile). A step can only cut with a tool that has a row for what it cuts. Also answers the material keys (materials_list gives them with their ramp angles). `query` words must all appear in a tool's name, kind, group or coating.",
    inputSchema: object({
      query: { type: "string" },
      kind: { type: "string", enum: Object.keys(TOOL_KIND_LABELS) },
    }),
    readOnly: true,
    run: async (input, host) => {
      const state = host.state();
      const words = String(input.query ?? "")
        .toLowerCase()
        .split(/\s+/)
        .filter(Boolean);
      const tools = everyTool(state).filter((t) => {
        if (input.kind && t.kind !== input.kind) return false;
        const hay =
          `${t.name} ${displayName(t.name, t.coating)} ${TOOL_KIND_LABELS[t.kind]} ${t.group ?? ""} ${t.coating ?? ""}`.toLowerCase();
        return words.every((word) => hay.includes(word));
      });
      return {
        count: tools.length,
        materials: allMaterials(state.lists).map((m) => m.value),
        profiles: (state.lists.profiles ?? []).map((p) => p.key),
        tools: tools.map((t) => ({
          id: t.id,
          name: shown(t),
          kind: t.kind,
          diameter: t.diameter,
          ...(t.tipAngle !== undefined ? { tipAngle: t.tipAngle } : {}),
          ...(t.tipDiameter !== undefined
            ? { tipDiameter: t.tipDiameter }
            : {}),
          ...(t.cornerRadius !== undefined
            ? { cornerRadius: t.cornerRadius }
            : {}),
          ...(t.fluteLength !== undefined
            ? { fluteLength: t.fluteLength }
            : {}),
          ...(t.flutes !== undefined ? { flutes: t.flutes } : {}),
          ...(t.kind === "thread_mill" && t.teethRows !== undefined ? { teethRows: t.teethRows } : {}),
          ...(t.kind === "thread_mill" && t.tipFlat !== undefined ? { tipFlat: t.tipFlat } : {}),
          ...(t.kind === "thread_mill" && t.neckDiameter !== undefined ? { neckDiameter: t.neckDiameter } : {}),
          ...(t.kind === "thread_mill" && t.shoulderLength !== undefined ? { shoulderLength: t.shoulderLength } : {}),
          ...(t.kind === "thread_mill" && t.threadDiameter !== undefined ? { threadDiameter: t.threadDiameter } : {}),
          ...(t.kind === "thread_mill" && t.pitch !== undefined ? { pitch: t.pitch } : {}),
          ...(t.group ? { group: t.group } : {}),
          rows: t.cutting.map((c) =>
            c.profile ? `${c.material}@${c.profile}` : c.material,
          ),
          ...(state.project.toolNumbers?.[t.id] !== undefined
            ? { numberInProject: state.project.toolNumbers[t.id] }
            : {}),
          ...(state.tools.some((own) => own.id === t.id)
            ? {}
            : { onlyInProject: true }),
        })),
      };
    },
  },
  {
    name: "tool_get",
    title: "Read one tool",
    description:
      "One tool in full, by its id, as the tool list holds it: its sizes and its cutting rows (rpm; feed and plunge in mm/min; stepdown in mm; stepover in mm whatever stepoverUnit says, which is only how it was typed) with their logs of real cuts (a row's `log` is oldest first, and an entry's place in it, counted from 0, is what tool_log_cut's `entry` names to correct it). These are the numbers the user runs: quote them, and change them only with tool_row_set when the user asks for it. `number` is the tool's own in the list; the T number in a project's files is numberInFiles of a step's tools. Keys such as ids, apps, camFlag and camExtra are for other programs.",
    inputSchema: object({ id: { type: "string" } }, ["id"]),
    readOnly: true,
    run: async (input, host) => {
      const tool = everyTool(host.state()).find((t) => t.id === input.id);
      if (!tool)
        throw new CommandError(
          "not_found",
          `There is no tool "${input.id}". tools_list gives the tools and their ids.`,
        );
      return { tool };
    },
  },
  {
    name: "tool_log_cut",
    title: "Log a cut with a tool",
    description:
      "Adds one entry to a cutting row's log, as the tool sheet's \"Log a cut\" does: what came of a real cut with that row. With `entry`, corrects an entry already there (outcome null makes it a plain remark again) instead, as the sheet's \"Correct\" does, in place: a provisional result that is confirmed becomes ok, and the row does not carry both. `entry` is the entry's place in the row's log as tool_get gives it, counted from 0 (the oldest first); what is named (outcome, text, date, at, minutes) replaces what the entry had, and the rest, its numbers (`at`) and a run's source (`run`, see step_log_run) among them, stays as it was; a run's entry may have its text emptied. An entry that is not there is refused, with the entries that are. An agent cannot take an entry out. `row` is a material key, or material@profile, as tools_list gives a tool's rows. `outcome` is ok, provisional (it worked, still to confirm) or failed; leave it out for a plain remark. `at` holds the numbers the cut was made at, and is the row's present numbers when left out, which is right for a cut made with the row as it is. Log only what the user tells you came of a cut. With dryRun, answers the entry as it would be kept and changes nothing.",
    inputSchema: object(
      {
        toolId: { type: "string" },
        row: { type: "string", description: "material, or material@profile" },
        text: {
          type: "string",
          description: "What happened, in the user's words. Needed for a new entry; with entry, the entry's new text.",
        },
        entry: {
          type: "integer",
          minimum: 0,
          description: "Correct this entry of the row's log, counted from 0 as tool_get lists the log, instead of adding one. Give outcome, text, date or at, whichever is to change.",
        },
        outcome: { type: "string", enum: ["ok", "provisional", "failed"], nullable: true, description: "With entry, null makes the entry a plain remark again." },
        date: { type: "string", description: "YYYY-MM-DD. Default: today; with entry, the entry's own." },
        minutes: { type: "number", minimum: LEAST_RUN_MINUTES, maximum: MOST_RUN_MINUTES, nullable: true, description: "Running time, minutes, kept to a tenth. With entry, null takes it away." },
        at: object(CUT_VALUES, [
          "rpm",
          "feed",
          "plunge",
          "stepover",
          "stepdown",
        ]),
        dryRun: { type: "boolean" },
      },
      ["toolId", "row"],
    ),
    run: async (input, host) => {
      await host.freshTools?.();
      const state = host.state();
      const [tool, index] = ownRow(state, input.toolId, input.row);
      const place: number | undefined = input.entry;
      if (input.date !== undefined && !/^\d{4}-\d{2}-\d{2}$/.test(input.date))
        throw new CommandError(
          "invalid_input",
          `"${input.date}" is not a date written as YYYY-MM-DD.`,
        );
      const row = tool.cutting[index];
      // Only a run, logged with step_log_run, may be left without a note.
      if (input.text !== undefined && String(input.text).trim() === "" && !(place !== undefined && row.log?.[place]?.run))
        throw new CommandError(
          "invalid_input",
          "text is needed: what came of the cut.",
        );
      let entry: CutResult;
      let was: CutResult | undefined;
      if (place === undefined) {
        if (input.text === undefined)
          throw new CommandError(
            "invalid_input",
            "text is needed: what came of the cut.",
          );
        if (input.outcome === null)
          throw new CommandError("invalid_input", "outcome null is for correcting an entry (entry): leave outcome out for a plain remark.");
        if (input.minutes === null)
          throw new CommandError("invalid_input", "minutes null is for correcting an entry (entry): leave minutes out.");
        entry = {
          date: input.date ?? today(),
          ...(input.outcome ? { outcome: input.outcome } : {}),
          at: input.at ?? rowValues(row),
          ...(input.minutes !== undefined ? { minutes: entryMinutes(input.minutes) } : {}),
          text: String(input.text).trim(),
        };
      } else {
        const log = row.log ?? [];
        was = log[place];
        if (!was)
          throw new CommandError(
            "not_found",
            `The ${input.row} row of "${shown(tool)}" has no log entry ${place}. ${
              log.length === 0
                ? "Its log is empty."
                : `Its entries, counted from 0: ${log.map((e, i) => `${i}: ${e.date} ${e.outcome ?? "note"}, "${e.text}"`).join("; ")}.`
            }`,
          );
        if (
          input.text === undefined &&
          input.outcome === undefined &&
          input.date === undefined &&
          input.at === undefined &&
          input.minutes === undefined
        )
          throw new CommandError(
            "invalid_input",
            "Name what to correct: outcome, text, date, at or minutes.",
          );
        // A run's source stays as it was: what ran is not corrected, only what came of it.
        entry = correctedLog(log, place, {
          ...(input.outcome ? { outcome: input.outcome } : {}),
          ...(input.outcome === null ? { outcome: undefined } : {}),
          ...(input.text !== undefined ? { text: String(input.text).trim() } : {}),
          ...(input.date !== undefined ? { date: input.date } : {}),
          ...(input.at !== undefined ? { at: input.at } : {}),
          ...(typeof input.minutes === "number" ? { minutes: entryMinutes(input.minutes) } : {}),
        })[place];
        if (input.outcome === null) delete entry.outcome;
        if (input.minutes === null) delete entry.minutes;
      }
      // The entry is put in the place it was read from, and only if it is still there: a log that shifted meanwhile is read again.
      const replaced = (now: CutResult[], at: number, read: CutResult, next: CutResult): CutResult[] => {
        if (JSON.stringify(now[at]) !== JSON.stringify(read))
          throw new CommandError(
            "failed",
            "The entry was not corrected: the row's log was changed somewhere else since it was read, and nothing was overwritten. Read the tool again with tool_get, then correct the entry again.",
          );
        return now.map((e, i) => (i === at ? next : e));
      };
      const logged = (t: Tool): Tool => ({
        ...t,
        cutting: t.cutting.map((c, i) =>
          i === index
            ? {
                ...c,
                log:
                  place === undefined
                    ? [...(c.log ?? []), entry]
                    : replaced(c.log ?? [], place, was!, entry),
              }
            : c,
        ),
      });
      const changed = logged(tool);
      await checkedTools(state, changed);
      if (input.dryRun)
        return {
          dryRun: true,
          logged: entry,
          ...(place !== undefined ? { entry: place, was } : {}),
          row: rowAnswer(changed.cutting[index]),
        };
      await host.apply({
        type: "setTools",
        tools: host
          .state()
          .tools.map((t) => (t.id === tool.id ? logged(t) : t)),
      });
      await host.toolsSaved?.();
      // Written, or merged with a change made elsewhere at the same moment: what the list holds now.
      const now = rowNow(host.state(), tool.id, input.row);
      const same = (e: CutResult) =>
        e.date === entry.date &&
        e.text === entry.text &&
        (e.outcome ?? null) === (entry.outcome ?? null) &&
        (e.minutes ?? null) === (entry.minutes ?? null);
      const kept = place === undefined ? now?.log?.some(same) : now?.log?.[place] !== undefined && same(now.log[place]);
      if (!now || !kept) {
        throw new CommandError(
          "failed",
          place === undefined
            ? "The cut was not logged: the tool list was changed somewhere else at the same moment, and the change made there was kept. Read the tool again with tool_get, then log the cut again."
            : "The entry was not corrected: the tool list was changed somewhere else at the same moment, and the change made there was kept. Read the tool again with tool_get, then correct the entry again.",
        );
      }
      return {
        logged: entry,
        entry: place ?? (now.log ?? []).map(same).lastIndexOf(true),
        ...(place !== undefined ? { was } : {}),
        tool: shown(host.state().tools.find((t) => t.id === tool.id)),
        row: rowAnswer(now),
      };
    },
  },
  {
    name: "tool_row_set",
    title: "Change a cutting row's numbers",
    description:
      "Changes the numbers of one cutting row of a tool: rpm, feed and plunge (mm/min), stepover (mm), stepoverUnit (how it is shown: mm or percent), stepdown (mm) and passes. Only what is given changes. These are the numbers the user runs, so the page asks the user to allow the change before it is made, showing it, and the answer says when they did not. Call it only when the user asks for the change. The row's log stays: its entries keep the numbers they were cut at, so a result logged at the old numbers no longer counts for the row. The answer holds the feeds model's check of the new numbers (chip load, power, warnings), as the tool sheet shows it. With dryRun, answers the row as it would be, and its check, without asking or changing anything.",
    inputSchema: object(
      {
        toolId: { type: "string" },
        row: { type: "string", description: "material, or material@profile" },
        values: {
          ...object(CUT_VALUES),
          description: "The numbers to change.",
        },
        dryRun: { type: "boolean" },
      },
      ["toolId", "row", "values"],
    ),
    run: async (input, host) => {
      await host.freshTools?.();
      const state = host.state();
      const [tool, index] = ownRow(state, input.toolId, input.row);
      const row = tool.cutting[index];
      const values = input.values as Partial<CutValues>;
      if (Object.keys(values).length === 0)
        throw new CommandError(
          "invalid_input",
          "values names nothing to change.",
        );
      if (values.rpm !== undefined && values.rpm > state.machine.maxRpm) {
        throw new CommandError(
          "invalid_input",
          `${values.rpm} rpm is over the machine's top speed, ${state.machine.maxRpm} rpm.`,
        );
      }
      for (const key of ["feed", "plunge"] as const) {
        const value = values[key];
        if (value !== undefined && value > state.machine.rapidRate) {
          throw new CommandError(
            "invalid_input",
            `A ${key} of ${value} mm/min is over the machine's rapid speed, ${state.machine.rapidRate} mm/min, the fastest it moves.`,
          );
        }
      }
      const unit = values.stepoverUnit ?? row.stepoverUnit;
      if (
        values.stepover !== undefined &&
        unit !== "percent" &&
        values.stepover > tool.diameter
      ) {
        throw new CommandError(
          "invalid_input",
          `A stepover of ${values.stepover} mm is wider than the tool, ${tool.diameter} mm.`,
        );
      }
      if (
        values.stepdown !== undefined &&
        tool.fluteLength !== undefined &&
        values.stepdown > tool.fluteLength
      ) {
        throw new CommandError(
          "invalid_input",
          `A stepdown of ${values.stepdown} mm is deeper than the tool's flutes, ${tool.fluteLength} mm.`,
        );
      }
      const next = { ...row, ...values };
      const changed: Tool = {
        ...tool,
        cutting: tool.cutting.map((c, i) => (i === index ? next : c)),
      };
      await checkedTools(state, changed);
      const profile = row.profile
        ? state.lists.profiles?.find((p) => p.key === row.profile)
        : undefined;
      const check = await core
        .call(
          "checkRow",
          changed,
          feedMaterial(row.material, state.lists),
          {
            rpm: next.rpm,
            feed: next.feed,
            plunge: next.plunge,
            stepover: next.stepover,
            stepdown: next.stepdown,
            adaptive:
              row.profile !== undefined && isAdaptive(row.profile, profile),
          },
          state.machine,
        )
        .catch(() => null);
      const before = rowValues(row);
      const differs = (Object.keys(values) as (keyof CutValues)[]).filter(
        (key) => before[key] !== next[key],
      );
      if (differs.length === 0)
        return { unchanged: true, row: rowAnswer(row), check };
      if (input.dryRun)
        return { dryRun: true, before, row: rowAnswer(next), check };
      const label = `${materialLabel(row.material, state.lists)}${profile ? ` (${profile.label})` : ""}`;
      const change = differs
        .map((key) => `${key} ${before[key] ?? "none"} → ${next[key]}`)
        .join(", ");
      const warned = check?.warnings.length
        ? `\n\nThe feeds model says: ${check.warnings.join(" ")}`
        : "";
      if (
        !confirm(
          `An AI agent asks to change the ${label} row of "${shown(tool)}":\n\n${change}${warned}\n\nAllow it?`,
        )
      ) {
        throw new CommandError(
          "failed",
          "The user did not allow the change. Nothing was changed.",
        );
      }
      // The row may have been changed elsewhere while the user was asked: what they allowed was a change from `before`.
      await host.freshTools?.();
      const asked = rowNow(host.state(), tool.id, input.row);
      if (
        !asked ||
        JSON.stringify(rowValues(asked)) !== JSON.stringify(before)
      ) {
        throw new CommandError(
          "failed",
          `Nothing was changed: the row was changed somewhere else while the user was asked.${asked ? ` Its numbers now: ${JSON.stringify(rowValues(asked))}.` : ""} Read the tool again with tool_get.`,
        );
      }
      const set = (c: CuttingSettings) =>
        c === asked ? { ...c, ...values } : c;
      await host.apply({
        type: "setTools",
        tools: host
          .state()
          .tools.map((t) =>
            t.id === tool.id ? { ...t, cutting: t.cutting.map(set) } : t,
          ),
      });
      await host.toolsSaved?.();
      const kept = rowNow(host.state(), tool.id, input.row);
      const wanted = rowValues({ ...asked, ...values });
      if (!kept || JSON.stringify(rowValues(kept)) !== JSON.stringify(wanted)) {
        throw new CommandError(
          "failed",
          `The change was not kept: the row was changed somewhere else at the same moment, and the change made there was kept.${kept ? ` Its numbers now: ${JSON.stringify(rowValues(kept))}.` : ""} Read the tool again with tool_get.`,
        );
      }
      return {
        tool: shown(host.state().tools.find((t) => t.id === tool.id)),
        before,
        row: rowAnswer(kept),
        check,
      };
    },
  },
  {
    name: "materials_list",
    title: "List the materials with their ramp angles",
    description:
      "Every material the tool list knows, hardwood and softwood, which are always there, and the others: its `key` (as tools_list's `materials` and a step's material give it), `label`, `builtIn`, and `rampAngle` where it has one (degrees from level; left out where it has none, and a step then ramps at its own rampAngle). A material has the user's own angle, or else a built-in one by its key (softwood, hardwood, epoxy_tooling and plastic 5, bakelite 4, pcb, carbon_fiber and synthetic_stone 3, aluminum, brass and copper 2, titanium 1): `rampAngleIs` says `own` or `default`. The user's angle is the one the library holds; the built-in one is never held in it. `cutByProject` is true for the materials the open project cuts: the stock's and each inlay's own material. `projectUsesDefaults` is false for a project made before the built-in angles: there a material with no angle of the user's ramps at the step's rampAngle, not at its built-in one (project_get's ramps say what each step does). Changes nothing. material_ramp_set changes the angles.",
    inputSchema: object({}),
    readOnly: true,
    run: async (_input, host) => {
      await host.freshTools?.();
      const state = host.state();
      const cut = cutMaterials(state.project);
      const materials = allMaterials(state.lists).map((m) => {
        const angle = rampAngleOf(state.lists, m.value);
        return {
          key: m.value,
          label: m.label,
          builtIn: isBuiltInMaterial(m.value),
          ...(angle ? { rampAngle: angle.angle, rampAngleIs: angle.own ? "own" : "default" } : {}),
          cutByProject: cut.includes(m.value),
        };
      });
      return {
        count: materials.length,
        projectUsesDefaults: state.project.rampDefaults === true,
        materials,
      };
    },
  },
  {
    name: "material_ramp_set",
    title: "Set the ramp angles of materials",
    description:
      "Sets the ramp angle of several materials at once, as the Ramp column of Settings, Materials does: `angles` maps a material key (from materials_list) to degrees from level, 0 to 45, or to null to take the user's angle away. 0 plunges straight down. A number makes the angle the user's own even where it equals the built-in one (it then stays whatever the built-in table says); null takes the user's own angle away, and a material with a built-in angle has that again. A number equal to the user's own angle already there, or null where there is none, changes nothing. These are the user's own numbers, so call it only when the user asks for them, and the page asks the user to allow the change before it is made, naming each one; the answer says when they did not. It only has effect on steps with setup.rampByMaterial on: a step ramps each file at the angle of the material it cuts, and at its own rampAngle where the material has none. In a project made before the built-in angles (materials_list's projectUsesDefaults false) a material with no angle of the user's ramps at the step's rampAngle, whatever built-in angle is shown for it. The open project's copies of the angles of the materials it cuts follow, as they do in the page. The page marks the files made before as out of date only where the project's copies of the angles change, that is, for a material the project cuts (materials_list's cutByProject); then build again. An angle for a material it does not cut is kept in the library and leaves its files as they are. The answer gives `before` and `after`, the materials that changed, each as {key, label, rampAngle, rampAngleIs} with rampAngle a number or null for none (materials_list leaves it out instead) and rampAngleIs `own` or `default` (left out for none); `unchanged` lists the keys that already had what was asked, and they are not shown to the user; `projectUsesDefaults` is as in materials_list. With nothing to change it answers `unchanged: true`, `materials` and `projectUsesDefaults`. With dryRun, answers what would change without asking or changing anything.",
    inputSchema: object(
      {
        angles: {
          type: "object",
          additionalProperties: true,
          description:
            "Material key to degrees from level (0 to 45), or null for the built-in angle, or none (the user's own angle taken away). For example {\"oak\": 8, \"brass\": 2, \"zinc\": null}.",
        },
        dryRun: { type: "boolean" },
      },
      ["angles"],
    ),
    run: async (input, host) => {
      await host.freshTools?.();
      const state = host.state();
      const asked = input.angles as Record<string, unknown>;
      const keys = Object.keys(asked);
      if (keys.length === 0)
        throw new CommandError("invalid_input", "angles names nothing to change.");
      const known = allMaterials(state.lists).map((m) => m.value);
      const unknown = keys.filter((k) => !known.includes(k));
      if (unknown.length > 0)
        throw new CommandError(
          "invalid_input",
          `There is no material ${unknown.map((k) => `"${k}"`).join(", ")}. The materials are: ${known.join(", ")}.`,
        );
      const angles: Record<string, number | null> = {};
      for (const key of keys) {
        const v = asked[key];
        if (v !== null && (typeof v !== "number" || !Number.isFinite(v) || v < 0 || v > MOST_RAMP_ANGLE))
          throw new CommandError(
            "invalid_input",
            `The ramp angle of "${key}" must be a number of degrees from 0 to ${MOST_RAMP_ANGLE}, or null for the built-in angle or none; got ${JSON.stringify(v)}.`,
          );
        angles[key] = v;
      }
      type Angle = { angle: number; own: boolean } | undefined;
      const shows = (a: Angle, other?: Angle) =>
        a === undefined
          ? "none"
          : `${a.angle}°${a.own ? (other?.angle === a.angle && !other.own ? " (your own)" : "") : " (default)"}`;
      const entry = (lists: ToolLists, k: string, a: Angle) => ({
        key: k,
        label: materialLabel(k, lists),
        rampAngle: a?.angle ?? null,
        ...(a ? { rampAngleIs: a.own ? "own" : "default" } : {}),
      });
      const usesDefaults = state.project.rampDefaults === true;
      const now = (lists: ToolLists, k: string) => entry(lists, k, rampAngleOf(lists, k));
      // What a key comes to once the angle asked for is set: a number is the user's own, equal to the built-in one or not; null leaves the built-in one, or none.
      const wanted = (k: string): Angle => {
        const v = angles[k];
        if (v === null) {
          const built = defaultRampAngle(k);
          return built === undefined ? undefined : { angle: built, own: false };
        }
        return { angle: v, own: true };
      };
      // As the Ramp column decides: against the user's own angle, not the one in force.
      const differs = keys.filter((k) => rampAngleChanged(libraryRampAngle(state.lists, k), angles[k]));
      if (differs.length === 0)
        return { unchanged: true, materials: keys.map((k) => now(state.lists, k)), projectUsesDefaults: usesDefaults };
      const already = keys.filter((k) => !differs.includes(k));
      const before = differs.map((k) => now(state.lists, k));
      const after = differs.map((k) => entry(state.lists, k, wanted(k)));
      const unchanged = { projectUsesDefaults: usesDefaults, ...(already.length > 0 ? { unchanged: already } : {}) };
      if (input.dryRun) return { dryRun: true, before, after, ...unchanged };
      const change = differs
        .map(
          (k) =>
            `${materialLabel(k, state.lists)}: ${shows(rampAngleOf(state.lists, k))} → ${shows(wanted(k), rampAngleOf(state.lists, k))}`,
        )
        .join("\n");
      if (
        !confirm(
          `An AI agent asks to change the ramp angles of materials:\n\n${change}\n\nAllow it?`,
        )
      ) {
        throw new CommandError(
          "failed",
          "The user did not allow the change. Nothing was changed.",
        );
      }
      // The library may have been changed elsewhere while the user was asked: what they allowed was a change from `before`.
      await host.freshTools?.();
      const fresh = host.state();
      if (
        JSON.stringify(differs.map((k) => now(fresh.lists, k))) !==
        JSON.stringify(before)
      ) {
        throw new CommandError(
          "failed",
          `Nothing was changed: the angles were changed somewhere else while the user was asked. They are now: ${JSON.stringify(differs.map((k) => now(fresh.lists, k)))}. Read them again with materials_list.`,
        );
      }
      // The path of the Ramp column: the whole list is set, so the project's copies follow as they do there.
      const set: Record<string, number | null> = {};
      for (const k of differs) set[k] = angles[k];
      await host.apply({
        type: "setTools",
        tools: fresh.tools,
        lists: {
          ...fresh.lists,
          materials: withRampAngles(fresh.lists.materials ?? [], set),
        },
      });
      await host.toolsSaved?.();
      const kept = host.state().lists;
      if (
        JSON.stringify(differs.map((k) => now(kept, k))) !==
        JSON.stringify(after)
      ) {
        throw new CommandError(
          "failed",
          `The change was not kept: the angles were changed somewhere else at the same moment, and the change made there was kept. They are now: ${JSON.stringify(differs.map((k) => now(kept, k)))}. Read them again with materials_list.`,
        );
      }
      return { before, after: differs.map((k) => now(kept, k)), ...unchanged };
    },
  },
  {
    name: "defaults_get",
    title: "The toolpath defaults and the project's setup",
    description:
      "The setups that stand behind the steps' own, to read. `defaults`: the user's toolpath defaults (Settings, Toolpath defaults), kept for every project: the setup a new step starts with, and what step_add's and step_update's `setup: null` puts back; `appDefaults` is the app's own, and `own` names the settings where the user's differ from it. `projectSetup`: the open project's setup, which only a step with no setup of its own is cut with, that is, a step of a file written before each step had one; `projectSetupUsedBy` lists those steps (id and name), and is empty in a project made since. The settings are those step_settings names under `setup`, with their units and limits; `helix` is given only where it is on. Changes nothing. defaults_set changes the defaults when the user asks, and project_setup_set the project's setup.",
    inputSchema: object({}),
    readOnly: true,
    run: async (_input, host) => {
      const state = host.state();
      return {
        defaults: rounded(state.defaults),
        appDefaults: DEFAULT_SETUP,
        own: setupDifferences(DEFAULT_SETUP, state.defaults).map((d) => d.key),
        projectSetup: rounded(state.project.setup),
        projectSetupUsedBy: onProjectSetup(state.project),
      };
    },
  },
  {
    name: "defaults_set",
    title: "Set the toolpath defaults",
    description:
      "Sets the user's toolpath defaults, as Settings, Toolpath defaults does: `setup` names the settings to change, each within the limits step_settings gives and kept to the thousandth, and only what is named changes; `setup: null` puts all of them back to the app's own. They are the user's own settings, kept for every project and not in the open one, so call it only when the user asks for it, and the page asks the user to allow the change before it is made, naming each setting; the answer says when they did not. Only steps added afterwards start with them: no step there is changed, and no file is out of date. plungeClearance above safeHeight is refused. The answer gives `before` and `after`, the settings that changed, and `defaults`, all of them as they are now. With nothing to change it answers `unchanged: true` and `defaults`, and asks nothing. With dryRun, answers what would change without asking or changing anything. Read them with defaults_get. To change one step, use step_update's `setup`.",
    inputSchema: object(
      {
        setup: {
          ...SETUP_SCHEMA,
          description:
            "The settings to change (mm; rampAngle in degrees; rampByMaterial and helix true or false): only what is named changes. null puts every one back to the app's own. step_settings names each one with its limits.",
        },
        dryRun: { type: "boolean" },
      },
      ["setup"],
    ),
    run: async (input, host) => {
      const had = host.state().defaults;
      const wanted = setupAsked(had, input.setup, DEFAULT_SETUP);
      const differs = setupDifferences(had, wanted);
      if (differs.length === 0) return { unchanged: true, defaults: rounded(had) };
      const keys = differs.map((d) => d.key);
      const answer = { before: settingsOf(had, keys), after: settingsOf(wanted, keys) };
      if (input.dryRun) return { dryRun: true, ...answer, defaults: rounded(wanted) };
      if (
        !confirm(
          `An AI agent asks to change your toolpath defaults, which every new step starts with, in this and every later project:\n\n${differencesSaid(differs, setupUnit)}\n\nAllow it?`,
        )
      ) {
        throw new CommandError(
          "failed",
          "The user did not allow the change. Nothing was changed.",
        );
      }
      // They may have been changed in the page while the user was asked: what they allowed was a change from `had`.
      const fresh = host.state().defaults;
      if (setupDifferences(had, fresh).length > 0) {
        throw new CommandError(
          "failed",
          `Nothing was changed: the defaults were changed somewhere else while the user was asked. They are now: ${JSON.stringify(rounded(fresh))}. Read them again with defaults_get.`,
        );
      }
      const state = await host.apply({ type: "setDefaults", defaults: wanted });
      return { ...answer, defaults: rounded(state.defaults) };
    },
  },
  {
    name: "project_setup_set",
    title: "Set the project's setup",
    description:
      "Sets the open project's setup: the clearances and tabs a step with no setup of its own is cut with, which only steps of a file written before each step had one are (defaults_get lists them as projectSetupUsedBy). `setup` names the settings to change, each within the limits step_settings gives and kept to the thousandth, and only what is named changes; `setup: null` makes it the user's toolpath defaults. It is part of the project and saved with it, so the page does not ask the user. plungeClearance above safeHeight is refused. The files made before are out of date once it changes: build again. A step with a setup of its own is not touched: change that with step_update's `setup`. The answer gives `before` and `after`, the settings that changed, `projectSetup`, all of them as they are now, and `usedBy`, the steps cut with it; with nothing to change, `unchanged: true`. With dryRun, answers what would change without changing anything.",
    inputSchema: object(
      {
        setup: {
          ...SETUP_SCHEMA,
          description:
            "The settings to change (mm; rampAngle in degrees; rampByMaterial and helix true or false): only what is named changes. null makes it the user's toolpath defaults. step_settings names each one with its limits.",
        },
        dryRun: { type: "boolean" },
      },
      ["setup"],
    ),
    run: async (input, host) => {
      const state = host.state();
      const had = state.project.setup;
      const wanted = setupAsked(had, input.setup, state.defaults);
      const usedBy = onProjectSetup(state.project);
      const differs = setupDifferences(had, wanted);
      if (differs.length === 0) return { unchanged: true, projectSetup: rounded(had), usedBy };
      const keys = differs.map((d) => d.key);
      const answer = { before: settingsOf(had, keys), after: settingsOf(wanted, keys) };
      if (input.dryRun) return { dryRun: true, ...answer, projectSetup: rounded(wanted), usedBy };
      const action: Action = { type: "updateProject", update: (p) => ({ ...p, setup: wanted }) };
      await checked(host, action);
      // The core was asked meanwhile: a change made to the setup since then is not to be written over.
      const now = host.state().project.setup;
      if (setupDifferences(had, now).length > 0) {
        throw new CommandError(
          "failed",
          `Nothing was changed: the project's setup was changed somewhere else at the same moment. It is now: ${JSON.stringify(rounded(now))}. Read it again with defaults_get.`,
        );
      }
      const next = await host.apply(action);
      return { ...answer, projectSetup: rounded(next.project.setup), usedBy: onProjectSetup(next.project) };
    },
  },
  {
    name: "step_settings",
    title: "The settings of each type of step",
    description:
      "For each type of step, or for one: what it is, its settings with their defaults (what `task` takes in step_add and step_update), the optional ones, and what each means. Also the setup every step has apart from its task, which step_add and step_update take as `setup`: tab width, spacing and thickness, ramp angle, finishing allowance, heights and more, each with its unit, default and limits, and for each type which of them it takes. Changes nothing.",
    inputSchema: object({ type: { type: "string", enum: STEP_TYPES } }),
    readOnly: true,
    run: async (input, host) => ({
      types: (input.type ? [input.type as StepType] : STEP_TYPES).map(
        (type) => isTurningType(type) ? turningSettings(type) : type === "turn" && isOnAxis(host.state().project) ? turnSettings(STEP_LABELS[type], SETTING_NOTES.to, SETTING_NOTES.face) : ({
          type,
          what: STEP_LABELS[type],
          ...(type === "turn" ? { note: TURN_WHAT } : {}),
          defaults: defaultInlay(type),
          optional: OPTIONAL_KEYS[type] ?? [],
          settings: Object.fromEntries(
            [...Object.keys(defaultInlay(type)), ...(OPTIONAL_KEYS[type] ?? [])]
              .filter((key) => key !== "type" && SETTING_NOTES[key])
              .map((key) => [key, SETTING_NOTES[key]]),
          ),
          // Not in `task`: the step's own `setup`, set apart from it.
          setupUsed: SETUP_USES[type],
        }),
      ),
      setup: {
        note: "Each step has its own setup of clearances and tabs, set apart from `task`: step_add and step_update take `setup` for it, and project_get shows it as the step's `setup`. A new step starts with the user's own saved defaults (Settings, Toolpath defaults), given here as `default`; `appDefault` is the app's own, which they start from. Lengths are mm; rampAngle is degrees. Glue and saw have no setup.",
        settings: {
          ...Object.fromEntries(
            (Object.keys(SETUP_LIMITS) as SetupNumberKey[]).map((key) => [
              key,
              { ...SETUP_NOTES[key], default: host.state().defaults[key], appDefault: DEFAULT_SETUP[key], min: SETUP_LIMITS[key][0], max: SETUP_LIMITS[key][1] },
            ]),
          ),
          rampByMaterial: { unit: "true or false", what: RAMP_BY_MATERIAL, default: host.state().defaults.rampByMaterial, appDefault: DEFAULT_SETUP.rampByMaterial },
          helix: { unit: "true or false", what: HELIX, default: host.state().defaults.helix ?? false, appDefault: DEFAULT_SETUP.helix ?? false },
        },
      },
      note: "Lengths are mm. Tools are named by id from tools_list; a step can be added without them and is then `missing` them.",
    }),
  },
  {
    name: "step_add",
    title: "Add an inlay or operation",
    description:
      "Adds a step to the list and opens it on the page. Read step_settings first: it names each type's settings and their defaults. Types: vcarve and flat are inlays (a pocket in the stock and a plug or insert of another material; each shape belongs to one inlay); pocket, facing, contour, chamfer, drill, thread and finish are plain operations on the stock (a facing without shapes mills the whole stock; a drill, or a plunged end mill, makes a hole as wide as itself at the centre of each shape; a thread mills a screw thread with a thread mill in the hole at the centre of each shape, to a depth or right through, the hole drilled before by a drill step or outside the app (task.holesThere); a finish goes over a part's slopes and curves with a ball end mill); glue and saw are done by hand and take forInlay, the inlay's step id, in place of shapes; turn is done by hand too, with no shapes, tools or setup: it turns the material to any way it can lie (a turn over, a quarter turn onto an edge, a spin on the bed) as one step: task.about (x, y, z) with task.angle (90, 180, 270), or task.moves in order, or task.up and task.front (step_settings turn says how); it is written as its fewest moves, over about y by 180 by default, at the end of the list (above a parting off that ends it) or after `after`, and every step after it is cut from the next side (Side 2, then Side 3 after a second turn; project_get gives each step's `side`), a shape drawn keeping its place in the material. The answer says where the material ends up (`ends`) and its moves in the core's words (`moves`). A facing with forInlay is the trim that mills a glued-in plug flush. A pocket, contour, chamfer, drilling or thread on a model's shapes (project_get lists them with model) is tied to the model: it cuts each shape from its own top to its own floor, or of a pocket, a contour, a drilling or a thread to a depth typed for the shape in task.fromModel.depths and from a start typed in task.fromModel.starts, of a pocket on a part's outline each level to the start and the depth typed for it in task.fromModel.levelCuts, and of a chamfer to a bevel's width typed for an edge in task.fromModel.widths (see step_settings), and its depth and start are not used (a chamfer's side and width too: each edge's own side, and its own width unless one is typed, are cut, project_get gives them under its shape, and the step's are left out of its task; but a plain edge, which has no width of its own, is bevelled to the step's width where none is typed for it, and the step's width is then said); a plain edge, and a bevel or rounding along part of a rim only (project_get gives its edge.along), are a chamfer's alone, and a pocket, a contour, a drilling or a thread on one is refused; a model's shapes and drawn shapes are refused in one step, and an inlay takes drawn shapes only. A pocket on a part's outline is how a part is pocketed: it clears all the material above the part, at every level, and a ring of task.fromModel.margin mm round the outline (default 6; 0 stays within it) down to the part's lowest level open to the side; never below the part's surface, or with task.fromModel.toModel level by level down to it (see step_settings); with toModel the shapes may be the part's slopes (kind surface) in place of the outline: it then clears only over them and as far beside them as the step's widest end mill is wide, no deeper than their lowest point, and leaves stairs one pass high on them until a finish step goes over them. `levels` has it clear only some of the part's levels, named by the keys project_get lists under the outline (a level's separate floors are levels of their own, C1, C2 after its C, picked by key as any level): the others are left standing, and the margin's ring goes only beside the picked levels open to the side, down to the lowest of them. Freeing the part is a contour's. `task` sets any of the type's settings over its defaults; a step's tools are among them. `setup` sets the step's tabs, ramp angle, finishing allowance and heights over the app's defaults, which a new step starts with. Only where the tool list has a single tool of the kind a step needs is that one chosen, and for a drilling the drill as wide as the circles it is to drill are drawn, else the only drill, else an end mill of that width, and for a thread the thread mill sold for its width and pitch, else the only thread mill: otherwise name it. The answer's `missing` says what is still to choose. A contour's or flat inlay's task.tabsBy sets its tabs worked out (\"spacing\", the default, kept off task.tabsFree) or only those placed (\"hand\", task.tabsAt); task.tabsAt and task.tabsFree take { x, y } too, mm on the stock: see step_settings. A pocket's task.rest true has it clear only what the stock still holds over its shapes when the list gets to it, not what the steps above took, also on a pocket down to the part (task.fromModel.toModel), which then clears at each level only what the stock still holds there; no other type takes it. Shapes of a part after a turn over: a step on the shapes of a face goes where the page puts it, at the end of the side that has that face up (the first side for the face first up), unless `after` names a place; where that face is not up at the place, the step waits and gives no file, and the answer's `waiting` says why. A step holds shapes of one face. Facing, saw and inlays on a part's shapes after a turn are refused in the core's words, and so are glue-ups, sawing off and inlays with an edge up. Drawn shapes cannot be cut with an edge up: the step waits, and `waiting` says so. Where the core cannot tell the sides, `sidesError` says why and the side lines are left out." + AXIS_SAID.stepTurn + TURNING_ADD_SAID,
    inputSchema: object(
      {
        type: { type: "string", enum: STEP_TYPES },
        shapeIds: {
          type: "array",
          items: { type: "integer", minimum: 0 },
          description: "The shapes it works on.",
        },
        forInlay: {
          type: "string",
          description:
            "For glue, saw and a trimming facing: the inlay's step id.",
        },
        name: { type: "string" },
        material: {
          type: "string",
          description:
            "Inlays: the material of the plug or insert, a material key.",
        },
        color: {
          type: "string",
          description: "Inlays: its colour in the pictures, #rrggbb. Without it: a colour that stands out from the stock's and that no other inlay has.",
        },
        task: {
          type: "object",
          description: "Settings to set over the defaults.",
        },
        levels: {
          type: "object",
          description: LEVELS_INPUT,
        },
        setup: SETUP_SCHEMA,
        after: {
          type: "string",
          description:
            "The step id to put it after. Default: at the end, or for forInlay where it belongs.",
        },
      },
      ["type"],
    ),
    run: async (input, host) => {
      const state = host.state();
      const { project } = state;
      const type = input.type as StepType;
      let step: Step;
      let after: string | undefined = input.after;
      // Where a step on a part's shapes goes once a turn counts, where no place was named: as the page puts it.
      let index: number | undefined;
      if (after !== undefined) stepOf(state, after);
      if (type === "turn") {
        const refused = turnAddRefused(input, isOnAxis(project));
        if (refused) throw new CommandError("invalid_input", refused);
        index = placeAbove(project.steps, type, undefined, after);
        const at = after === undefined ? (index ?? project.steps.length) : project.steps.findIndex((s) => s.id === after) + 1;
        const given = await withFaceAngle(input, project, at, (why) => new CommandError("invalid_input", why));
        step = newTurn(given, project.steps.slice(0, index), project.base.material, after, isOnAxis(project));
        const why = await coreRefuses(project, listWith(project.steps, step, index, after));
        if (why) throw new CommandError("invalid_input", why);
      } else if (input.forInlay !== undefined) {
        const owner = stepOf(state, input.forInlay);
        if (!isInlay(owner.task))
          throw new CommandError(
            "invalid_input",
            `"${owner.name}" is not an inlay.`,
          );
        if (type === "glue") {
          if (glueOf(owner, project.steps))
            throw new CommandError(
              "invalid_state",
              `"${owner.name}" has a glue-up already.`,
            );
          step = glueStep(owner, project.steps)!;
          after ??= owner.id;
        } else if (type === "saw") {
          if (sawOf(owner, project.steps))
            throw new CommandError(
              "invalid_state",
              `The backer of "${owner.name}" is sawn off already.`,
            );
          const made = sawStep(owner, project.steps);
          if (!made)
            throw new CommandError(
              "invalid_input",
              hasBacker(owner.task)
                ? `The backer of "${owner.name}" lies below the stock's surface: there is no room to saw it off.`
                : `"${owner.name}" has no backer to saw off.`,
            );
          step = made;
          after ??= glueOf(owner, project.steps)?.id ?? owner.id;
        } else if (type === "facing") {
          const made = trimFacing(owner, project.steps, state.defaults);
          if (!made)
            throw new CommandError(
              "invalid_input",
              `"${owner.name}" has no plug standing above the surface to trim.`,
            );
          step = made;
          after ??= (
            sawOf(owner, project.steps) ?? glueOf(owner, project.steps)
          )?.id;
        } else
          throw new CommandError(
            "invalid_input",
            "forInlay goes with glue, saw or facing.",
          );
      } else {
        if (type === "glue" || type === "saw")
          throw new CommandError(
            "invalid_input",
            `A ${type} step needs forInlay: the inlay's step id.`,
          );
        const shapeIds = input.shapeIds?.length
          ? shapesOf(state, input.shapeIds)
          : [];
        const placed = project.design ? placeNewStep(type, project.design, project.steps, (await sidesFor(project)).sides, shapeIds, after) : {};
        if ("refused" in placed) throw new CommandError("invalid_input", placed.refused);
        index = placed.index;
        step = isTurningType(type) ? turningAdded(type, input, project, state.defaults, state.tools, (why) => new CommandError("invalid_input", why)) : newStep(type, shapeIds, project.steps, state.defaults, stockColor(project, state.lists));
      }
      // Where the tool list leaves no choice, make it, as the app does.
      const only = (kind: ToolKind) => {
        const ofKind = state.tools.filter((t) => t.kind === kind);
        return ofKind.length === 1 ? ofKind[0].id : null;
      };
      const task = step.task;
      const endMill = only("flat_end");
      if (
        (task.type === "vcarve" ||
          task.type === "flat" ||
          task.type === "pocket" || task.type === "lathe") &&
        endMill
      )
        task.clearingToolIds = [endMill];
      if (task.type === "facing" || task.type === "contour" || task.type === "part_off")
        task.toolId = endMill;
      if (task.type === "vcarve") task.vbitToolId = only("v_bit");
      if (task.type === "chamfer")
        task.toolId = only("v_bit") ?? only("corner_round");
      if (task.type === "drill")
        task.toolId = drillingTool(
          state.project.design,
          step.regionIds,
          state.tools,
        );
      index = placeAbove(project.steps, type, index, after, step.task);
      // A new step lies as the one before it where it goes: its depths are held to the stock as the material lies there.
      const where = stepWhereNew((await sidesFor(project)).sides, project.steps, { index, after }, project);
      // Picked faces are named by their ids, and made what the step keeps of them.
      input = await picksGiven(input, step, project, (code, text) => new CommandError(code, text));
      step = await withoutOwnDepths(applyStepInput(step, input, state, true, where.thickness), input, state);
      // Where the agent named no thread mill, the one sold for its thread, else the only one.
      if (step.task.type === "thread" && input.task?.toolId === undefined) {
        const sold = threadMillFor(state.tools, step.task.diameter, step.task.pitch);
        if (sold) step = { ...step, task: { ...step.task, toolId: sold.id } };
      }
      // Without a depth of the agent's, a facing goes down to the part in its area, as one made on the page does.
      if (input.forInlay === undefined && input.task?.depth === undefined) step = withDepthToPart(step, project.design, where.thickness, where.lie);
      const added = await turningRead(step, (s) => listWith(project.steps, s, index, after), project, coreRefuses, (why) => new CommandError("invalid_input", why));
      const next = await change(host, {
        type: "updateProject",
        update: (p) => ({
          ...p,
          steps: listWith(p.steps, added, index, after),
        }),
      });
      await host.apply({ type: "setActiveStep", id: added.id });
      const said = await sidesFor(next.project);
      return {
        step: withSide(await withPicks(await withCuts(describeStep(stepOf(next, added.id), next, said), next), next.project), next.project.steps, said.sides, stockSizeOf(next.project)),
        ...sidesError(said),
        ...(isTied(added) ? { became: "tied to the model" } : {}),
        ...placedAboveSaid(project.steps, added, index, input.after),
      };
    },
  },
  {
    name: "step_update",
    title: "Change an inlay or operation",
    description:
      "Changes a step: only what is named changes. `task` sets settings of its type (an optional one given as null is taken away; for a turn it replaces the turn: about and angle, or moves, or up and front, never mixed); tools are named by id (clearingToolIds, vbitToolId, toolId). rowProfiles names, by tool id, the toolpath profile whose cutting row the tool runs here; cutOverrides changes, by tool id, numbers of that row for this step only (rpm, feed, plunge, stepover, stepdown). Give either as null to clear it. `suppressed` true leaves the step out of the files and of the stock while it keeps its place and settings; an inlay's plug, glue-up and sawing are left out with it. `setup` changes the step's own clearances and tabs (tabWidth, tabSpacing, tabThickness, rampAngle, rampByMaterial, helix, finishAllowance, safeHeight, plungeClearance, throughCut, cutOutBorder, insertFitExtra), each within its limits; null puts back the user's saved defaults. A step with none of its own (one from an old file) gets its own from then on, starting from the project's. Glue and saw take none. A step's type cannot change. shapeIds of a model's shapes tie a pocket, contour, chamfer, drilling or thread to the model, drawn ones untie it, and the two are refused together. task.fromModel sets how a tied step cuts: starts, levelCuts and depths (where each shape or level starts and ends; a leave above the floors is gone and refused: type the ends instead) and, for a pocket on the part's outline, margin (mm, 0 to 1000, default 6: how far round the outline it clears, down to the part's lowest level open to the side, at least the tool's radius; 0 keeps the tool within the outline; a contour takes it only on an area open to the side from a project before version 8), toModel (a pocket clears down to the part, on the part's outline or on its slopes, shapes of kind surface: { allowance, start, deepest }, {} for the defaults, null or false takes it away; see step_settings) and, for a pocket, a contour, a drilling or a thread, starts: by shape id, the start typed for a shape, mm below the stock's top, 0 or more and under its thickness, where its cut starts in place of the part's, as { \"12\": 3 }, merged as depths are (null takes one away; one equal to the part's is none kept), and, for a pocket on a part's outline, levelCuts: by the outline's shape id and the level's key (a level's separate floors, C1, C2 after its C, are levels of their own), { start, depth } typed for that level, each optional and null to take it away, merged as depths are, and depths: by shape id, the depth typed for a shape, mm below the stock's top, where its cut ends in place of the part's (of a hole ending in a point, where its point ends), as { \"12\": 9 }, merged over those there (null for a shape gives it the part's depth again; depths null all of them), kept to the thousandth of a mm (one where the part ends the cut is none kept), more than 0 and at most 2 mm past the stock's bottom, where at or past its thickness it cuts right through; not for a pocket on the part's outline; and, for a chamfer, widths: by shape id, the bevel's width typed for an edge, mm, merged over those there as depths are, more than 0 and at most as wide as keeps the bevel's foot above the stock's bottom and no wider than the stock (not for a rounded edge; one equal to the part's is none kept): a bevel typed wider than the part's is asked for, and no cut into the part. A pocket on the part's outline clears all the material above the part, never below its surface; levels makes it clear only some of the part's levels, and null makes it clear them all again. A step on a model's shapes stays tied: take the shapes out to untie it. A tied contour that cuts right through the stock takes an end mill, not a V-bit or a ball end mill. A tied chamfer cuts each edge to its own side and width, which project_get gives under its shape, or to the width typed in task.fromModel.widths: the step's side is kept, unused, and left out of its task, and so is its width, unless it holds a plain edge, which it bevels to the step's width (task.width) where none is typed for it. A plain edge, and a bevel or rounding along part of a rim only, are a chamfer's alone: a pocket, a contour, a drilling or a thread on one is refused. The answer's became says when the step became tied or untied. Changing a thread's diameter or pitch without naming task.toolId picks its thread mill as the page does, and the answer's mill says what became of it. task.tabsBy sets a contour's or flat inlay's tabs worked out (\"spacing\") or only those placed (\"hand\"); task.tabsAt and task.tabsFree, its tabs placed and edges kept free, each replace the list there, take { x, y } too, mm on the stock, and null or [] clears them; placing tabs takes tabsBy \"hand\", keeping edges free \"spacing\": see step_settings. task.rest of a pocket, true or false (false or null takes it away), sets whether it clears only what the stock still holds when the list gets to it; no other type takes it. The files made before are out of date after this: build again. shapeIds of a part follow the same refusals as step_add; shapes of a face not up where the step stands make it wait (`waiting` in the answer says why). Where the core cannot tell the sides, `sidesError` says why and the side lines are left out." + AXIS_SAID.stepTurn + TURNING_UPDATE_SAID,
    inputSchema: object(
      {
        id: { type: "string" },
        name: { type: "string" },
        shapeIds: { type: "array", items: { type: "integer", minimum: 0 } },
        material: { type: "string" },
        color: { type: "string" },
        task: { type: "object" },
        levels: {
          type: "object",
          nullable: true,
          description: `${LEVELS_INPUT} An outline not named keeps the levels it has.`,
        },
        setup: SETUP_SCHEMA,
        rowProfiles: { type: "object", nullable: true },
        cutOverrides: { type: "object", nullable: true },
        cutOutToolId: {
          type: "string",
          nullable: true,
          description:
            "The end mill that cuts a plug out of its board; null for the usual one.",
        },
        suppressed: {
          type: "boolean",
          description: "Left out of the files and of the stock, or back in.",
        },
      },
      ["id"],
    ),
    run: async (input, host) => {
      const state = host.state();
      const was = stepOf(state, input.id);
      // Shapes of a part's other face on a step that cannot take them where it stands, or of two faces, are refused as the page's control does.
      const refusedShapes = input.shapeIds && state.project.design ? updateRefused(was.task.type, state.project.design, (await sidesFor(state.project)).sides, was.id, input.shapeIds) : null;
      if (refusedShapes) throw new CommandError("invalid_input", refusedShapes);
      if (was.task.type === "turn") {
        const refused = turnUpdateRefused(input, isOnAxis(state.project));
        if (refused) throw new CommandError("invalid_input", refused);
      }
      // Held to the stock as the material lies where the step is cut.
      const where = stepWhereBy((await sidesFor(state.project)).sides, was.id, state.project);
      if (was.task.type === "turn") input = await withFaceAngle(input, state.project, state.project.steps.indexOf(was), (why) => new CommandError("invalid_input", why));
      input = await picksGiven(input, was, state.project, (code, text) => new CommandError(code, text));
      let updated = await withoutOwnDepths(applyStepInput(was, input, state, false, where.thickness), input, state);
      const picked = withThreadMillPicked(was, updated, input.task, state.tools);
      updated = picked.step;
      const why = was.task.type === "turn" || isTurningType(was.task.type) ? await coreRefuses(state.project, state.project.steps.map((j) => (j.id === was.id ? updated : j))) : null;
      if (why) throw new CommandError("invalid_input", why);
      // A facing's depth from the part follows its shapes and margin, as on the page, unless the agent gives one.
      if (input.task?.depth === undefined) updated = withDepthFollowing(was, updated, state.project.design, where.thickness, DEFAULT_FACING_DEPTH, where.lie);
      const next = await change(host, {
        type: "updateStep",
        id: input.id,
        update: () => updated,
      });
      await host.apply({ type: "setActiveStep", id: input.id });
      const said = await sidesFor(next.project);
      return {
        step: withSide(await withPicks(await withCuts(describeStep(stepOf(next, input.id), next, said), next), next.project), next.project.steps, said.sides, stockSizeOf(next.project)),
        ...sidesError(said),
        ...(picked.mill ? { mill: picked.mill } : {}),
        ...(isTied(was) !== isTied(updated) ? { became: isTied(updated) ? "tied to the model" : "cut to its own numbers" } : {}),
      };
    },
  },
  {
    name: "step_move",
    title: "Reorder the list",
    description:
      "Moves a step to another place in the list: `index` counts from 0. The order is the order things are cut and done in, and the steps between two done by hand (a glue-up, a sawing off, a turn over) share a file; moving a turn changes the side each step is cut from. Steps that now hold shapes of a face not up where they stand wait, with no file, and are listed in `waiting`." + AXIS_SAID.move,
    inputSchema: object(
      { id: { type: "string" }, index: { type: "integer", minimum: 0 } },
      ["id", "index"],
    ),
    run: async (input, host) => {
      const from = host
        .state()
        .project.steps.indexOf(stepOf(host.state(), input.id));
      const next = await change(host, {
        type: "updateProject",
        update: (p) => {
          const steps = [...p.steps];
          steps.splice(
            Math.min(input.index, steps.length - 1),
            0,
            ...steps.splice(from, 1),
          );
          return { ...p, steps };
        },
      });
      return {
        steps: next.project.steps.map((j) => ({ id: j.id, name: j.name })),
        // A step moved across a turn may hold shapes of a face that is not up where it stands now: it waits, with no file.
        ...(await waitingSteps(next.project)),
      };
    },
  },
  {
    name: "step_remove",
    title: "Delete an inlay or operation",
    description:
      "Removes a step from the list. The steps done by hand for an inlay (its glue-up, sawing off) go with it. A turn over can be removed like any step: the steps after it are then cut from the side before it. Its shapes stay in the drawing. This is not undone by history_undo.",
    inputSchema: object({ id: { type: "string" } }, ["id"]),
    run: async (input, host) => {
      const step = stepOf(host.state(), input.id);
      const before = host.state().project.steps;
      const next = await change(host, {
        type: "updateProject",
        update: (p) => ({ ...p, steps: withoutStep(p.steps, step.id) }),
      });
      const left = new Set(next.project.steps.map((j) => j.id));
      return {
        removed: before
          .filter((j) => !left.has(j.id))
          .map((j) => ({ id: j.id, name: j.name })),
      };
    },
  },
  {
    name: "step_build",
    title: "Make and simulate one step's files",
    description:
      "Makes the G-code of one step, cut on its own, and simulates it, without writing anything to disk; for an inlay both parts (pocket, and plug or insert), and for a V-carve inlay the plug is then fitted into the pocket. Shows the result on the page. Answers, per part: the file's name, running time, tools, what to do before running it (`before`), `warnings` (what may not come out as drawn or meant, and the pieces the simulation finds the file cuts free: loose, they can be thrown by the tool), `notes` (what the file does as asked), and `problems` the simulation found (a file with problems must not be run; a tool's shank meeting material is one, said once per tool per file; each has its `kind`, and a rapid move through material comes with its place (`at`: its two ends, the tool, and where it went deepest, how high the material stood there and how low the bit came, mm from the board's lower-left corner and from its top face), what it lies over (`over`, as the depth table names it, for example Level D) and, on the list, the cause (`cause`) where it is certain); `errors` say why a part could not be made; `fit` how the plug sits; `tabs` each tab a part's file leaves, x, y of its middle on the drawing as the shapes are, and whether it was placed (a step after a turn over is cut from the material as it lies: its tabs are taken back to the drawing, and a problem's place `at` is of its file, as the material lies). Where the core cannot tell the sides, `sidesError` says why and the side lines and the tabs are left out. Takes seconds to a minute. A file says how far each bit must stick out of the collet (`stickOut`: per bit, `least` and `most` in mm, null where nothing sets that bound, and `said`, the line also in `before`) once the machine's collet is set in Settings. `fits` is false where no seating of the bit works (then `said` is null, and least and most need not cross); a problem (in a file of some steps of the list, a warning) names it: report it to the user. For the files as they are run, in the order of the list, use timeline_build and gcode_export. Making the files of a step tied to the model records in the project what each of its shapes is cut from and to; until it is made again, project_get gives in changedSinceBuilt what cuts otherwise since, and the next files' notes say it once, beginning \"Since it was last generated:\". A step that waits (its shapes are of a face not up where it stands) is refused in words and the core is not asked for its file." + STOCK_LIST_ABOUT + AXIS_SAID.stepBuild + TURNING_BUILD_SAID,
    inputSchema: object({ id: { type: "string" } }, ["id"]),
    run: async (input, host) => {
      const step = stepOf(host.state(), input.id);
      if (isByHand(step.task))
        throw new CommandError(
          "invalid_input",
          isAxisTurn(step.task) ? axisTurnHasNoFile(step.name) : `"${step.name}" is done by hand: it has no file.`,
        );
      // Taken before the build, which records what it cut and so points the list at a newer project than `out.project`.
      const listed = host.state().timeline;
      const out = await buildStep(host, step);
      // A chamfer's bevel cut in layers is told the V-bit of the tool list that would cut it from one track, as the page tells it.
      const tools = host.state().tools;
      const widths = (await widthsOfSteps(out.project, tools)).get(step.id);
      const named = (built: Built): Built => ({ ...built, notes: withOneTrackBit(built.notes, step, out.project, tools, widths) });
      // What each part's rapid moves through material lie over, as the page says it.
      const rapids = new Map(await Promise.all(partsOf(step).map(async (p) => [p, await rapidAbout(out.parts[p]?.problems ?? [], out.project, step.id)] as const)));
      const said = await sidesFor(out.project);
      const part = (preview: PocketPreview | undefined, rapid: RapidMoves | null | undefined, list: ListSays) =>
        preview
          ? {
              ...describeBuilt(named(preview.built), listChecks(preview.checks, list)),
              stockList: stockListSaid(saysOfFile(list, preview)),
              ...boardSaid(out.project, step.id, preview.built.stock, said.sides),
              ...firstProblems(preview.problems, rapid),
              // Each tab the file leaves: its middle, mm on the drawing as the shapes are (taken back for a step after a turn), and whether it was placed.
              ...tabsOfBuilt(preview.built, said, step.id, out.project.steps),
            }
          : undefined;
      return {
        step: { id: step.id, name: step.name, ...sideSaid(step, said.sides, stockSizeOf(out.project)) },
        ...sidesError(said),
        parts: Object.fromEntries(
          partsOf(step).flatMap((p) =>
            out.parts[p] ? [[partName(p, step), part(out.parts[p], rapids.get(p), listSays(listed, out.project, step.id, p))]] : [],
          ),
        ),
        errors: out.errors,
        ...(out.fit
          ? {
              fit: {
                verdict: out.fit.verdict,
                report: out.fit.report,
                ...fitListSaid(listed, out.project, step.id),
                simulationProblems: out.fit.problems,
              },
            }
          : {}),
        ...(out.fitErrors.length > 0 ? { fitErrors: out.fitErrors } : {}),
      };
    },
  },
  {
    name: "step_log_run",
    title: "Log a run of a step's files",
    description:
      "Logs that one step's files were run on the machine, with each cutting row of the tool list that cut in them: one entry in the row's log (see tool_get) with the minutes it ran (moves between cuts included), the numbers it cut at, and `run`, the names of the project, the step and the files. The same row in both files of an inlay is one entry, its minutes summed. The minutes are the simulation's unless `minutes` gives the user's own for a row. The numbers are the row's with the step's changes (cutOverrides) worked in, so a run at numbers the step changed says nothing about the row as it is (`stepChanged` names them). Makes the step's files first, as step_build does, unless those shown are of the project as it is. A file that could not be made, whose simulation found problems, or that the stock, step by step, says not to run, is refused, unless `files` names only the other part." + AXIS_SAID.logRun + " A row whose tool is only in the project, or that the tool list's tool lacks, is skipped and said in `skipped`. Answers each logged row with its tool, row, files, minutes as logged and as simulated, and `entry`, its place in the row's log, which tool_log_cut's `entry` names to correct it. Log only what the user tells you was run. With dryRun, answers the same and changes no log: it is how to see the rows first. It still makes the files when those shown are not of the project as it is, as step_build would. A run logged without an outcome does not hide an earlier failed or provisional result of the row: ask the user how it went.",
    inputSchema: object(
      {
        id: { type: "string", description: "The step." },
        files: {
          type: "array",
          items: { type: "string" },
          minItems: 1,
          description: "The parts that ran, named as step_build names them: pocket, plug or insert of an inlay, the operation's name for another step. Default: every part.",
        },
        minutes: {
          type: "array",
          items: object(
            {
              toolId: { type: "string" },
              row: { type: "string", description: "material, or material@profile, as the answer gives it" },
              minutes: { type: "number", minimum: LEAST_RUN_MINUTES, maximum: MOST_RUN_MINUTES },
            },
            ["toolId", "row", "minutes"],
          ),
          minItems: 1,
          description: "Running time the user gives for a row, minutes, in place of the simulated. Kept to a tenth.",
        },
        outcome: { type: "string", enum: ["ok", "provisional", "failed"], description: "What came of the run, for every row it logs. Left out: the entries say only the run." },
        text: { type: "string", description: "What happened, in the user's words, for every row it logs. May be left out." },
        date: { type: "string", description: "YYYY-MM-DD. Default: today." },
        dryRun: { type: "boolean" },
      },
      ["id"],
    ),
    run: async (input, host) => {
      await host.freshTools?.();
      const step = stepOf(host.state(), input.id);
      if (isByHand(step.task))
        throw new CommandError("invalid_input", isAxisTurn(step.task) ? axisTurnHasNoFile(step.name) : `"${step.name}" is done by hand: no tool ran.`);
      if (isSuppressed(step, host.state().project.steps))
        throw new CommandError("invalid_state", `"${step.name}" is suppressed: there is no file for it.`);
      if (input.date !== undefined && !/^\d{4}-\d{2}-\d{2}$/.test(input.date))
        throw new CommandError("invalid_input", `"${input.date}" is not a date written as YYYY-MM-DD.`);
      const names = partsOf(step).map((p) => partName(p, step));
      const asked: string[] = input.files ?? names;
      const unknown = asked.filter((name) => !names.includes(name));
      if (unknown.length > 0)
        throw new CommandError("invalid_input", `"${step.name}" has no part ${unknown.map((n) => `"${n}"`).join(", ")}. Its parts: ${names.join(", ")}.`);
      const made = await stepRun(host, step, () => buildStep(host, step));
      const { out, step: built } = made;
      const state = host.state();
      const files = made.files.filter((f) => asked.includes(f.name));
      const refused = files.filter((f) => f.refused !== null);
      if (refused.length > 0) {
        // The parts asked for that could be logged on their own.
        const others = asked.filter((n) => !refused.some((f) => f.name === n));
        throw new CommandError(
          "invalid_state",
          `Nothing was logged. ${refusedSaid(files)}${others.length > 0 ? ` To log a run of the ${others.join(" and ")} alone, name it in files.` : ""}`,
        );
      }
      const { logged, skipped } = runGroups(files);
      const skippedSaid = skipped.map((g) => ({ toolId: g.toolId, tool: g.tool, row: g.row, files: g.files, why: g.why }));
      if (logged.length === 0)
        throw new CommandError(
          "invalid_state",
          `Nothing was logged: no row of the tool list ran in ${files.map((f) => f.file).join(" and ")}. ${skippedSaid.map((g) => g.why).join(" ")}`.trim(),
        );
      for (const m of (input.minutes ?? []) as { toolId: string; row: string }[]) {
        if (!logged.some((g) => g.toolId === m.toolId && g.row === m.row))
          throw new CommandError(
            "invalid_input",
            `minutes names the ${m.row} row of "${m.toolId}", which is not logged in this run. The rows: ${logged.map((g) => `${g.toolId} ${g.row}`).join(", ")}.`,
          );
      }
      const said = {
        project: out.project.name,
        step: built.name,
        date: input.date ?? today(),
        ...(input.outcome ? { outcome: input.outcome } : {}),
        text: String(input.text ?? "").trim(),
        ...(input.minutes ? { minutes: input.minutes } : {}),
      };
      const refusedNow = runRefused(state.tools, logged, said);
      if (refusedNow) throw new CommandError("invalid_state", `Nothing was logged: ${refusedNow}`);
      const { tools: changed, entries } = withRun(state.tools, logged, said);
      for (const tool of changed.filter((t) => !state.tools.includes(t))) {
        const problem = await core.call("validateTool", tool);
        if (problem) throw new CommandError("invalid_input", problem);
      }
      try {
        await core.call("libraryToFile", { ...state.lists, tools: changed });
      } catch (e) {
        throw new CommandError("invalid_input", message(e));
      }
      const answer = (place: (e: (typeof entries)[number]) => number) => ({
        step: { id: step.id, name: built.name },
        files: files.map((f) => f.file),
        logged: entries.map((e) => ({ ...runAnswer(e.group), ...(e.entry.minutes !== undefined ? { minutes: e.entry.minutes } : {}), entry: place(e), logged: e.entry })),
        ...(skippedSaid.length > 0 ? { skipped: skippedSaid } : {}),
      });
      if (input.dryRun) return { dryRun: true, ...answer((e) => e.place) };
      // Each run's entry goes on the end of its row's log as the list is now; written, or merged with a change made elsewhere.
      let written: Awaited<ReturnType<typeof writeRun>>;
      try {
        written = await writeRun(host, logged, said);
      } catch (e) {
        if (e instanceof RunRefused) throw new CommandError("invalid_state", `Nothing was logged: ${e.message}`);
        if (!(e instanceof RunNotKept)) throw e;
        throw new CommandError(
          "failed",
          "The run was not logged, or not with every row: the tool list was changed somewhere else at the same moment, and the change made there was kept. Read the tools again with tool_get, then log the run again with the rows that lack it.",
        );
      }
      return answer((e) => written.find((w) => w.group === e.group)?.place ?? -1);
    },
  },
  {
    name: "timeline_build",
    title: "Take the stock through the list",
    description:
      "Cuts the stock, in simulation, through every step in the order of the list, and makes the files as they are run: one file for each stretch of steps between two done by hand, and one for each inlay's plug or insert. Shows the stock step by step on the page. Answers every step with its errors, warnings (among them the pieces the step cuts free of the stock: loose, they can be thrown by the tool) and simulation problems (a tool's shank meeting material is one, said once per tool per file; a rapid move through material comes with its place (`at`), what it lies over (`over`) and, on the step's list, the cause (`cause`) where it is certain), each with feedMinutes (minutes of its cutting moves) and airMinutes (minutes of those that removed nothing, the material being gone already; a long time in air is warned of), and for a pocket that clears only what is left, restWithout: the steps above it that could not be made, and each file with its name, time, tools, what to do before it is run (`before`), what may not come out as drawn or meant (`warnings`; a plug's or an insert's file also the pieces it cuts free of its board) and what it does as asked (`notes`). Report all of them to the user. A file says how far each bit must stick out of the collet (`stickOut`: per bit, `least` and `most` in mm, null where nothing sets that bound, and `said`, the line also in `before`) once the machine's collet is set in Settings. `fits` is false where no seating of the bit works (then `said` is null, and least and most need not cross); a problem (in a file of some steps of the list, a warning) names it: report it to the user. With 3D parts in the project it also gives `againstModels`: how the stock differs from each part at the end of the list, with `againstMeaning` to read it by. A cut into a part by a step tied to the model, or by a Facing (`tookOutByFacing`, though a Facing is tied to nothing), is a fault: report it to the user. A bevel a chamfer has typed wider than the part has it (task.fromModel.widths), and a plain edge's bevel or rounding, are asked for: the band on its own part, down to its slope and no lower than the chamfer cut, is no cut into the part and is not counted, and the chamfer's file says so once in its notes; say that it is cut as typed, not as a fault. A depth typed deeper than the part's is cut as typed and is still told as a cut into the part, with a sentence saying so. Takes seconds to minutes. Making the files of a step tied to the model records in the project what each of its shapes is cut from and to; until it is made again, project_get gives in changedSinceBuilt what cuts otherwise since, and the next files' notes say it once, beginning \"Since it was last generated:\". Once a turn counts in the list, each step and each file says the side it is cut from (`side`, `sideName`), a file the turn before it in words (`turnBefore`) and how the material lies (`up`, `front`, `size`, `lie`), and a turn says itself (`turn`, `moves`, `ends`); a problem's place `at` is of its file, as the material lies. Where the core cannot tell the sides, `sidesError` says why and the side lines are left out. In a list with a turn over, each part in `againstModels` also has `sides` (what each side did to it: its steps' cuts into it, and on the last side of each face what stands over it), `leftBetweenSides` where material stands between the cuts of two sides and joins the part to the rest of the stock (a FAULT to report, the file is still given: places, the thickest and where, the thinnest where a cut standing on an edge made an end, thickestSaidTo and thickestAt where the thickest is read from such a cut, brokenIntoBeside on a place beside which the cut has already met the edge's cut, no step being warned of it, the later step that stops short and the depth that would meet it, against an edge's cut only first meet it) and `stillJoined` (what holds the part after the last step, place by place: tabs, with what a later side left of each, and other material), and a step has `shortOf` where it stops short of another side's cut and `tabsHeld` where its tabs are cut into; `againstMeaning` says how to read them. Once a turn counts, `noSideReaches` lists for each part with some the faces no side of the list reaches (from the part's own geometry, not from what the steps cut; the files are still given). A step that waits (its shapes are of a face not up where it stands) has no file: its errors say why. Where the material stood on an edge, each part also has `notChecked` of a part, apart from what was found: the sides whose cuts were made standing on an edge, whose cuts are not checked because the part as that edge sees it was not at hand (nothing found there is not \"nothing there\"; cuts on an edge are otherwise checked, with places on that edge's page), and `betweenSidesUnsaid` only where the list ends with an edge up, so that what is left between the sides, what still joins the part and the tabs held cannot be said; with the material on a face again they are said, after a cut on an edge only to a cell (`saidTo`, `perhapsCutThrough`: see `againstMeaning`). A list with no turn has none of these names." + AXIS_SAID.build,
    inputSchema: object({}),
    run: async (_input, host) => {
      // Asked to build: its files are generated, and what each tied step cut is recorded.
      const begun = buildBegins();
      const { result, timeline } = await workOut(host);
      // Nothing is recorded as made of a file that is not given out.
      await recordBuilt(timeline.project, stepsGivenIn(result), (action) => host.apply(action), begun);
      await host.apply({ type: "setTimelineAt", at: result.steps.length });
      await host.apply({ type: "setStage", stage: "timeline" });
      const tools = host.state().tools;
      const said = await sidesFor(timeline.project);
      return { ...describeTimeline(result, timeline.project, tools, await widthsOfSteps(timeline.project, tools), await rapidAboutSteps(result.steps, timeline.project), said.sides), ...(await noSideReachesOfParts(asTurned(timeline, timeline.project), said.sides)), ...sidesError(said) };
    },
  },
  {
    name: "gcode_export",
    title: "Write the G-code files",
    description:
      "Writes the G-code files to disk: the files for the stock and, unless parts is false, each inlay's plug or insert file. With stepIds, only those steps: the picked steps of one stretch come to one file. The list is worked out first if the project changed since timeline_build. A file whose simulation found problems is withheld and named in `withheld` unless withProblems is true: such a file must not be run, and the user decides. Answers `made` (each file with what to do before it is run, and its `stickOut` once the machine's collet is set in Settings: `fits` is false where no seating of a bit works, and a problem or warning names it: report it), `saved` (where each was written) and `notSaved` (a file of that name is there already: pass overwrite), `notMade` and why. After a change to the project, export again with overwrite. Making the files of a step tied to the model records in the project what each of its shapes is cut from and to; until it is made again, project_get gives in changedSinceBuilt what cuts otherwise since, and the next files' notes say it once, beginning \"Since it was last generated:\". Once a turn counts in the list, each file in `made` and `withheld` says the side it is cut from (`side`, `sideName`), the turn before it in words (`turnBefore`) and how the material lies (`up`, `front`, `size`, `lie`; `onEdge` where an edge is up: the file's name names the side, not the edge, and its header says the edge), and `turns` lists the turns between the files, each with the side it leaves and the side it turns to; its file names and header say the side too. Where the core cannot tell the sides, `sidesError` says why and the side lines are left out." + AXIS_SAID.export,
    inputSchema: object({
      stepIds: {
        type: "array",
        items: { type: "string" },
        minItems: 1,
        description: "Default: every step.",
      },
      parts: {
        type: "boolean",
        description:
          "Also the plug or insert files of the inlays. Default true.",
      },
      withProblems: {
        type: "boolean",
        description:
          "Also write files the simulation found problems in. Default false.",
      },
    }),
    givesFiles: true,
    run: async (input, host) => {
      const begun = buildBegins();
      const { result, timeline } = await freshTimeline(host);
      const project = timeline.project;
      const widths = await widthsOfSteps(project, host.state().tools);
      const said = await sidesFor(project);
      const { sides } = said;
      // The steps of the files given: what each tied one cut is recorded, once they are all made.
      const given: string[] = [];
      const wanted: Set<string> | null = input.stepIds
        ? new Set(input.stepIds as string[])
        : null;
      for (const id of wanted ?? []) stepOf(host.state(), id);
      const name = (id: string) =>
        project.steps.find((j) => j.id === id)?.name ?? id;
      const files: { name: string; text: string }[] = [];
      const made: unknown[] = [];
      const notMade: unknown[] = [];
      const withheld: unknown[] = [];
      const notGivenOut: unknown[] = [];
      // `checks`: what the simulation found worth checking, as the steps of the file or its board say it.
      // Of the steps' warnings only what they cut free belongs to the file: the rest is of how each step went on the stock.
      const cutFreeOf = (steps: TimelineStep[]) => steps.flatMap((s) => s.warnings).filter(isCutThrough);
      const put = (
        built: Built,
        steps: string[],
        problems: SimProblem[],
        checks?: string[],
        stepIds: readonly string[] = [],
      ) => {
        // The file as it is said: its angles on the axis, and its board as the core has it at a slant.
        const told = () => ({
          steps,
          ...fileSide(project.steps, sides, stepIds, stockSizeOf(project)),
          ...turnsOfFile(project, stepIds),
          ...describeBuilt(withBitsNamed(built, stepIds, project, host.state().tools, widths), checks),
          ...(isOnAxis(project) && stepIds.length > 0 ? { board: undefined, ...fileBoardSaid(project, stepIds, built.stock, sides) } : {}),
          ...firstProblems(problems),
        });
        // No text, no file: the core's line stands where the file would.
        if (built.notGivenOut) {
          notGivenOut.push(told());
          return false;
        }
        if (problems.length > 0 && input.withProblems !== true) {
          withheld.push({
            fileName: built.fileName,
            steps,
            ...fileSide(project.steps, sides, stepIds, stockSizeOf(project)),
            ...firstProblems(problems),
          });
          return false;
        }
        files.push({ name: built.fileName, text: built.gcode });
        made.push(told());
        return true;
      };
      // Left out of the list: there is no file to give.
      for (const s of result.steps)
        if (s.suppressed && wanted?.has(s.stepId))
          notMade.push({
            step: name(s.stepId),
            errors: ["It is suppressed: there is no file for it."],
          });
      for (const file of result.files) {
        const entries = file.stepIds
          .map((id) => result.steps.find((s) => s.stepId === id))
          .filter((s) => s !== undefined);
        const asked = entries.filter((s) => !wanted || wanted.has(s.stepId));
        for (const s of asked)
          if (s.stats === null && !isTurnOnAxis(project, s.stepId))
            notMade.push({ step: name(s.stepId), errors: errorsOf(s.errors, waitingOfListed(project, s.stepId, sides)) });
        const picked = asked.filter((s) => s.stats !== null);
        if (picked.length === 0) continue;
        const names = picked.map((s) => name(s.stepId));
        const cuts = (of: readonly string[]) => of.filter((id) => !isTurnOnAxis(project, id)).length;
        // A turn on the axis is in the run and in no file of its own.
        if (
          picked.length === cuts(file.stepIds) &&
          file.complete &&
          file.built
        ) {
          if (put(file.built, names, file.problems, cutFreeOf(picked), picked.map((s) => s.stepId))) given.push(...picked.map((s) => s.stepId));
          continue;
        }
        // Less than the whole stretch: its picked steps are joined into a file of their own.
        try {
          const ids = picked.map((s) => s.stepId);
          if (
            put(
              await exportStepsOf(project, ids),
              names,
              picked.flatMap((s) => s.problems),
              cutFreeOf(picked),
              ids,
            )
          )
            given.push(...ids);
        } catch (e) {
          // A file the core holds back is refused in its line rather than made: said as one not given out.
          if (isHeld(null, [message(e)])) notGivenOut.push({ steps: names, ...turnsOfFile(project, picked.map((s) => s.stepId)), notGivenOut: message(e) });
          else notMade.push({ steps: names, errors: message(e).split("\n") });
        }
      }
      if (input.parts !== false) {
        for (const part of result.parts) {
          if (wanted && !wanted.has(part.stepId)) continue;
          const inlay = project.steps.find((j) => j.id === part.stepId);
          const what = `${name(part.stepId)}, ${inlay ? partName("plug", inlay) : "plug"}`;
          if (part.built) put(part.built, [what], part.problems, part.checks);
          else notMade.push({ step: what, errors: part.errors });
        }
      }
      await recordBuilt(project, given, (action) => host.apply(action), begun);
      const turns = turnsBetween(project.steps, sides);
      if (wanted && [...wanted].every((id) => isTurnOnAxis(project, id))) for (const id of wanted) notMade.push({ step: name(id), errors: [axisTurnHasNoFile(name(id))] });
      return { files, made, notMade, withheld, ...(notGivenOut.length > 0 ? { notGivenOut } : {}), ...(turns ? { turns } : {}), ...sidesError(said), project: { id: project.id, name: project.name } };
    },
  },
  {
    name: "drawing_render",
    title: "Picture of the drawing",
    description:
      "A picture of the drawing from above: the stock in its colour, every shape with its id on it, shapes of an inlay in that inlay's colour. Look at it to see where shapes lie and which is which. Shapes of a part's edges (front, back, left, right) are not drawn: they lie on their edge's own page, and the picture's caption says how many are left out. Shapes of a part's face first underneath, once a turn over brings it up, are dashed with ↓ before their id, where they lie: they are for steps cut from the side that has that face up, and a step takes shapes of one face.",
    inputSchema: object({ width: widthSchema }),
    readOnly: true,
    run: async (input, host) => {
      const state = host.state();
      const design = designOf(state);
      const picture = drawingSvg(state.project, input.width ?? 1000, state.lists);
      return {
        stock: { width: r3(design.width), height: r3(design.height) },
        shapeCount: shapeCountOf(design),
        ...(design.regions.some((r) => isEdgeShape(r.feature)) ? { edgeShapesNotDrawn: design.regions.filter((r) => isEdgeShape(r.feature)).length } : {}),
        images: [
          {
            mimeType: "image/png",
            data: await svgToPng(picture.svg, picture.width, picture.height),
            label: "The drawing. Numbers are shape ids.",
          },
        ],
      };
    },
  },
  {
    name: "stock_render",
    title: "Picture of the cut stock",
    description:
      "A picture from above of the stock as the simulation leaves it, in its colour, darker the deeper it is cut, each inlay in its colour, and clear where it is cut right through (`cutThrough` says so; `deepest` leaves that out). Without input: the stock after the whole list (worked out first if need be). `at`: the stock after that many steps of the list (0 is the fresh stock). `stepId` with `part`: that part of a step as step_build last made it, on its own board. part is pocket (default; for a plain operation, its one cut) or plug (an inlay's plug or insert). With 3D parts in the project (not with `stepId`): at the end of the list the answer also gives `againstModels` and `againstMeaning`, as timeline_build does, and `lastStepTook`, what the last step took out of each part; at an earlier point, `heldAtThisPoint`, what the stock holds over each part there. `against: true` draws the difference in colour; the answer's `against` names the colours, chosen to stand out from the stock's (as a rule blue material left, violet material left on sloped or curved faces, red a cut by a step tied to the model, by a Facing or by none known: a fault, yellow a cut by any other drawn step), or says why none is drawn. `from`: \"above\" (the default) or \"below\": below draws the underside of the stock, the face now down (`sideUp` says which side is up), as the cuts from the other sides leave it, with left and right as one sees them looking up, darker where it is cut further; it is for a list in which a turn over has been done by the point `at`, and says so in words where there is none or the underside is not available; it shows the cuts of the face now down, and the cells open right through as clear (`shows`); it is not for a step's own board (stepId) or for `against`. Where the core cannot tell the sides, `sidesError` says why and the side lines are left out. With `at` at the end of the list, the answer also carries `againstModels` as timeline_build gives it, `sides`, `leftBetweenSides` and `stillJoined` of each part among them where the list turns the material over (`againstMeaning` says how to read them); also `noSideReaches` and `notChecked` as timeline_build gives them. `seenFrom`: a face of the material as it first lay (top, bottom, front, back, left, right): the stock as the cuts made standing on that face left it, on that face's own grid (call timeline_build first); it is for an edge cut and is not for `from`, `stepId` or `against`." + AXIS_SAID.render,
    inputSchema: object({
      at: { type: "integer", minimum: 0 },
      stepId: { type: "string" },
      part: { type: "string", enum: ["pocket", "plug"] },
      from: {
        type: "string",
        enum: ["above", "below"],
        description: "The side to look from. above (default): the top as the side now up sees it. below: the underside, after a turn over (see the description).",
      },
      seenFrom: {
        type: "string",
        enum: [...SEEN_FROM_FACES],
        description: "A face of the material, as it first lay, to look from: the stock as the cuts made standing on that face left it, for an edge cut. Call timeline_build first. Not with from, stepId or against.",
      },
      seenAtAngle: {
        type: "number",
        description: "On the 4th axis, in a list that turns to a slant: the angle of the bar, degrees, to look at the stock with, an angle a step has cut at by `at`. Not with from, stepId, seenFrom or against.",
      },
      against: {
        type: "boolean",
        description: "Draw the difference from the 3D parts over the stock: material left, material left on sloped faces, cuts into a part by a step tied to the model or by a Facing, and by any other drawn step. Only for the stock, not a step's own board. Said so where no part is checked.",
      },
      width: widthSchema,
    }),
    readOnly: true,
    run: async (input, host) => {
      const state = host.state();
      const width = input.width ?? 1000;
      const below = input.from === "below";
      if (input.seenFrom !== undefined && (input.from !== undefined || input.stepId !== undefined || input.against === true))
        throw new CommandError("invalid_input", "seenFrom is a view of its own: leave from, stepId and against out.");
      if (input.seenAtAngle !== undefined && (input.from !== undefined || input.stepId !== undefined || input.seenFrom !== undefined || input.against === true))
        throw new CommandError("invalid_input", "seenAtAngle is a view of its own: leave from, seenFrom, stepId and against out.");
      if (below && input.stepId !== undefined)
        throw new CommandError("invalid_input", "from: below is for the stock, not for a step's own board: leave stepId out.");
      if (below && input.against === true)
        throw new CommandError("invalid_input", "against is for the stock seen from above: the difference from the parts is not drawn on the underside. Leave one of from and against out.");
      if (input.stepId !== undefined) {
        const step = stepOf(state, input.stepId);
        const part = (input.part ?? "pocket") as "pocket" | "plug";
        const preview =
          state.output?.stepId === step.id
            ? state.output.parts[part]
            : undefined;
        if (!preview)
          throw new CommandError(
            "invalid_state",
            `There is no ${partName(part, step)} of "${step.name}" to show. Call step_build for it first.`,
          );
        const color =
          part === "plug" && isInlay(step.task)
            ? stepColor(step, state.project.steps)
            : stockColor(state.project, state.lists);
        const picture = reliefPng(
          {
            nx: preview.nx,
            ny: preview.ny,
            cell: preview.cell,
            heights: preview.heights,
            colors: [color],
            thickness: preview.built.stock.thickness,
          },
          width,
        );
        return {
          ...(input.against === true ? { against: "Only the stock is held against the 3D parts, not a step's own board: this picture is drawn without." } : {}),
          what: `${partName(part, step)} of "${step.name}"`,
          upToDate: state.output?.project === state.project,
          ...boardSaid(state.project, step.id, preview.built.stock, (await sidesFor(state.project)).sides),
          deepest: r3(-picture.lowest),
          ...(picture.through ? { cutThrough: true } : {}),
          images: [
            {
              mimeType: "image/png",
              data: picture.data,
              label: `The ${partName(part, step)} from above, as simulated.`,
            },
          ],
        };
      }
      const { result, timeline } = await freshTimeline(host);
      const at = Math.min(
        input.at ?? result.steps.length,
        result.snapshots.length - 1,
      );
      const snapshot = result.snapshots[at];
      if (input.seenFrom !== undefined) {
        const seen = await seenFromSaid(result, timeline.project, state.lists, at, width, input.seenFrom as import("../core/types").Face);
        if ("why" in seen) throw new CommandError("invalid_state", seen.why);
        return seen.said;
      }
      if (input.seenAtAngle !== undefined) {
        const seen = await seenAtAngleSaid(result, timeline.project, state.lists, at, width, input.seenAtAngle);
        if ("why" in seen) throw new CommandError("invalid_state", seen.why);
        return seen.said;
      }
      if (below) {
        const seen = await belowSaid(result, timeline.project, state.lists, at, width);
        if ("why" in seen) throw new CommandError("invalid_state", seen.why);
        return seen.said;
      }
      const colors = [
        stockColor(timeline.project, state.lists),
        ...result.glued.map((id) => {
          const inlay = timeline.project.steps.find((j) => j.id === id);
          return inlay ? stepColor(inlay, timeline.project.steps) : "#888888";
        }),
      ];
      const smallest = typeof result.smallest === "number" && result.smallest > 0 ? result.smallest : smallestSaid(timeline.project);
      const why = input.against === true ? whyNoColours(result, timeline.project, at, smallest) : null;
      const drawn = input.against === true && why === null;
      const end = at === result.steps.length;
      // The snapshot's own grid and thickness: after a quarter spin or with an edge up they are not the first lie's.
      const grid = snapshotGrid(result, at);
      const picture = reliefPng(
        {
          nx: grid.nx,
          ny: grid.ny,
          cell: result.cell,
          heights: snapshot.heights,
          owners: snapshot.owners,
          colors,
          thickness: grid.thickness,
          ...(drawn ? { against: { diff: snapshot.against!, bits: snapshot.againstKinds, smallest } } : {}),
        },
        width,
      );
      const done =
        at === 0
          ? "the fresh stock"
          : `the stock after "${timeline.project.steps.find((j) => j.id === result.steps[at - 1].stepId)?.name ?? at}"`;
      return {
        what: done,
        at,
        of: result.steps.length,
        ...(input.against === true
          ? { against: drawn ? againstLegend(smallest, colors[0]) : why }
          : {}),
        // The numbers of the end of the list go with a picture of the end only: a picture of another point has its own.
        ...(end
          ? { ...describeAgainst(result, timeline.project), ...(await noSideReachesOfParts(asTurned(timeline, timeline.project), (await sidesFor(timeline.project)).sides)) }
          : (result.models?.length ?? 0) > 0
            ? { againstModelsNote: `The numbers for how the stock differs from each part at the end of the list come with timeline_build, or with stock_render at ${result.steps.length}.` }
            : {}),
        // At the end of the list the numbers are those of `againstModels`: only what the last step itself took is added.
        ...(end ? describeLastStep(result, timeline.project, at) : describeHeldAt(result, timeline.project, at)),
        deepest: r3(-picture.lowest),
        ...(picture.through ? { cutThrough: true } : {}),
        standsAbove: r3(Math.max(0, picture.highest)),
        images: [
          {
            mimeType: "image/png",
            data: picture.data,
            label: `From above: ${done}, as simulated${drawn ? ", with the difference from the 3D parts in colour" : ""}.`,
          },
        ],
      };
    },
  },
  {
    name: "view_show",
    title: "Show something on the page",
    description:
      "Turns the page to what the user should look at: a view (projects, design, tools, settings), a step's panel (stepId; null for the list), or what the large area shows (drawing, pocket, plug, fit, timeline). Changes nothing in the project.",
    inputSchema: object({
      view: {
        type: "string",
        enum: ["projects", "design", "tools", "settings"],
      },
      stepId: { type: "string", nullable: true },
      stage: {
        type: "string",
        enum: ["drawing", "pocket", "plug", "fit", "timeline"],
      },
    }),
    run: async (input, host) => {
      if (input.view !== undefined) {
        leaveGuard();
        await host.apply(
          input.view === "design" || input.view === "projects"
            ? { type: "setView", view: input.view }
            : {
                type: "setView",
                view: "settings",
                page: input.view === "tools" ? "tools" : "materials",
              },
        );
      }
      if (input.stepId !== undefined) {
        if (input.stepId !== null) stepOf(host.state(), input.stepId);
        await host.apply({ type: "setActiveStep", id: input.stepId });
      }
      if (input.stage !== undefined)
        await host.apply({ type: "setStage", stage: input.stage });
      return { screen: describeProject(host.state()).screen };
    },
  },
  ...machineCommands((code, text) => new CommandError(code, text)),
  barReachCommand((code, text) => new CommandError(code, text)),
  ...sizeCommands((code, text) => new CommandError(code, text), describeModel),
], (code, text) => new CommandError(code, text));

/** Moves, turns, scales or mirrors shapes as one undo step, and answers where they lie now. */
async function transformShapes(
  host: Host,
  wanted: number[],
  update: (
    design: NonNullable<Project["design"]>,
    picked: number[],
  ) => NonNullable<Project["design"]>,
  /** In place of `update`, where the change is to the steps as well as to the drawing. */
  whole?: (project: Project, picked: number[]) => Project,
) {
  const picked = drawnShapesOf(host.state(), wanted);
  const state = await change(
    host,
    editDrawing((p) =>
      whole ? whole(p, picked) : p.design ? { ...p, design: update(p.design, picked) } : p,
    ),
  );
  const owners = regionOwners(state.project.steps);
  return {
    shapes: designOf(state)
      .regions.filter((r) => picked.includes(r.id))
      .map((r) => describeShape(r, owners)),
  };
}

/** How far from an outline of a step's shapes a point given for a tab or a free edge may be, mm. */
const PLACE_WITHIN = 5;

/**
 * A step's task with the tabs placed and the edges kept free that a step_add or step_update names, each list in place of the one
 * there; null or [] clears it. An entry is { shape, at } (or { shape, from, to }), or { x, y }, mm on the stock: the nearest point
 * of an outline of the step's shapes, within 5 mm, and for a free edge the edge there (`edgeAround`).
 */
function withPlacesGiven(step: Step, givenAt: unknown, givenFree: unknown, state: AppState) {
  const task = step.task;
  const key = givenAt !== undefined ? "tabsAt" : "tabsFree";
  if (task.type !== "contour" && task.type !== "flat")
    throw new CommandError("invalid_input", `task.${key} is for a contour or a flat inlay, which hold what they cut free with tabs on their shapes' outlines. A ${STEP_LABELS[task.type].toLowerCase()} has no tabs to place.`);
  if (!takesPlaces(task))
    throw new CommandError("invalid_input", `task.${key} is for loose inserts. A flat inlay made as one plug on a backer is cut out round a rectangle, and keeps the tabs worked out for it.`);
  const design = designOf(state);
  const outlines = stepOutlines(design, step);
  const regions = new Map(outlines.map((r) => [r.id, r]));
  const fail = (text: string): never => {
    throw new CommandError("invalid_input", text);
  };
  const list = (given: unknown, name: string): Input[] => {
    if (given === null) return [];
    if (!Array.isArray(given)) return fail(`task.${name} must be a list, or null.`);
    return given.map((item, i) => (typeof item === "object" && item !== null && !Array.isArray(item) ? item : fail(`task.${name}[${i}] must be an object.`)));
  };
  /** The nearest place to a point given as x, y. */
  const near = (item: Input, at: string) => {
    if (Object.keys(item).some((k) => k !== "x" && k !== "y") || typeof item.x !== "number" || typeof item.y !== "number" || !Number.isFinite(item.x) || !Number.isFinite(item.y))
      return fail(`${at} must be { x, y } as two numbers, mm on the stock.`);
    const uncut = uncutPlace(design, step, [item.x, item.y], PLACE_WITHIN);
    if (uncut)
      return fail(
        `${at}: (${r3(item.x)}, ${r3(item.y)}) is by ${uncut.ring ? `hole ${uncut.ring} of shape ${uncut.shape}` : `the outline of shape ${uncut.shape}`}, which the step does not cut, as it cuts its shapes as one area; give a point by an outline it cuts.`,
      );
    const found = stepNearest(design, step, [item.x, item.y]);
    if (!found) return fail(`${at}: the step has no shapes with an outline to place it on.`);
    if (found.distance > PLACE_WITHIN)
      return fail(`${at}: (${r3(item.x)}, ${r3(item.y)}) is ${r3(found.distance)} mm from the nearest outline of the step's shapes (shape ${found.shape}); give a point within ${PLACE_WITHIN} mm of one.`);
    return found;
  };
  /** A shape of the step and its outline, named by id. */
  const shapeOf = (item: Input, at: string) => {
    if (!Number.isInteger(item.shape)) return fail(`${at}.shape must be a shape's id.`);
    const region = regions.get(item.shape);
    if (!region && step.regionIds.includes(item.shape) && design.regions.find((r) => r.id === item.shape)?.open)
      return fail(`${at}.shape: shape ${item.shape} is an open line, which takes no tabs.`);
    if (!region) return fail(`${at}.shape: shape ${item.shape} is not one of this step's shapes (${step.regionIds.join(", ") || "none"}).`);
    return region;
  };
  /** The ring named, 0 when it is not. */
  const ringGiven = (region: DesignRegion, value: unknown, at: string): number => {
    if (value === undefined || value === 0) return 0;
    if (!Number.isInteger(value) || (value as number) < 0 || (value as number) > region.holes.length)
      return fail(`${at} must be 0 for the outline or a hole's number from 1: shape ${region.id} has ${region.holes.length === 1 ? "1 hole" : `${region.holes.length} holes`}.`);
    return value as number;
  };
  const place = (region: DesignRegion, ring: number, value: unknown, at: string) => {
    const outline = ringOutline(region, ring)!;
    const what = ring === 0 ? `shape ${region.id}` : `hole ${ring} of shape ${region.id}`;
    if (typeof value !== "number" || !isPlace(outline, value)) {
      return fail(`${at} must be a number from 0 to below ${outline.outer.length}: ${what} has ${outline.outer.length} points and ${edgeCount(outline)} edges, edge i from point i to the next.`);
    }
    return value;
  };
  let { tabsAt, tabsFree } = placesOf(task);
  if (givenAt !== undefined)
    tabsAt = list(givenAt, "tabsAt").map((item, i) => {
      const at = `task.tabsAt[${i}]`;
      if ("x" in item || "y" in item) {
        const found = near(item, at);
        return { shape: found.shape, ...ringField(found.ring), at: found.at };
      }
      if (Object.keys(item).some((k) => k !== "shape" && k !== "ring" && k !== "at")) return fail(`${at} must be { shape, ring, at } or { x, y }.`);
      const region = shapeOf(item, at);
      const ring = ringGiven(region, item.ring, `${at}.ring`);
      return { shape: region.id, ...ringField(ring), at: place(region, ring, item.at, `${at}.at`) };
    });
  if (givenFree !== undefined)
    tabsFree = list(givenFree, "tabsFree").map((item, i) => {
      const at = `task.tabsFree[${i}]`;
      if ("x" in item || "y" in item) {
        const found = near(item, at);
        return { shape: found.shape, ...ringField(found.ring), ...edgeAround(ringOutline(regions.get(found.shape)!, found.ring)!, found.at) };
      }
      if (Object.keys(item).some((k) => k !== "shape" && k !== "ring" && k !== "from" && k !== "to")) return fail(`${at} must be { shape, ring, from, to } or { x, y }.`);
      const region = shapeOf(item, at);
      const ring = ringGiven(region, item.ring, `${at}.ring`);
      return { shape: region.id, ...ringField(ring), from: place(region, ring, item.from, `${at}.from`), to: place(region, ring, item.to, `${at}.to`) };
    });
  return withPlaces(task, tabsAt, tabsFree);
}

/**
 * A contour's or flat inlay's task with its tabsBy as a step_add or step_update leaves it checked: "spacing", which is left out as
 * in the file, or "hand", which only loose inserts and a contour take; and the places named fit it: tabs placed only by hand, edges
 * kept free only worked out. Only what the call gives is refused: "hand" kept from before on a flat inlay since made on a backer,
 * which is cut evenly, is left as it is.
 */
function withTabsByChecked(task: Task, givenBy: unknown, givenAt: unknown, givenFree: unknown): Task {
  if (task.type !== "contour" && task.type !== "flat") return task;
  const by: unknown = task.tabsBy;
  if (by !== undefined && by !== "spacing" && by !== "hand") throw new CommandError("invalid_input", 'task.tabsBy must be "spacing" or "hand".');
  if (givenBy === "hand" && !takesPlaces(task))
    throw new CommandError("invalid_input", 'task.tabsBy "hand" is for loose inserts. A flat inlay made as one plug on a backer keeps the tabs worked out for it.');
  if (Array.isArray(givenAt) && givenAt.length > 0 && by !== "hand")
    throw new CommandError("invalid_input", 'task.tabsAt places tabs by hand: give task.tabsBy "hand" with it.');
  if (Array.isArray(givenFree) && givenFree.length > 0 && by === "hand")
    throw new CommandError("invalid_input", 'task.tabsFree keeps edges free of tabs worked out, and the tabs are put by hand: give task.tabsBy "spacing" with it.');
  if (by !== "spacing") return task;
  const { tabsBy: _by, ...rest } = task;
  return rest as Task;
}

/** A step with what a step_add or step_update names made to it, checked as far as the page can. */
function applyStepInput(step: Step, input: Input, state: AppState, added = false, thickness: number = state.project.base.thickness): Step {
  let out: Step = { ...step };
  if (input.name !== undefined) {
    if (input.name.trim() === "")
      throw new CommandError("invalid_input", "name must not be empty.");
    out.name = input.name;
  }
  if (input.shapeIds !== undefined && input.forInlay === undefined) {
    if (isByHand(out.task))
      throw new CommandError(
        "invalid_input",
        "A step done by hand has no shapes.",
      );
    out.regionIds =
      input.shapeIds.length > 0 ? shapesOf(state, input.shapeIds) : [];
    // A model's shapes tie a pocket, contour, chamfer, drilling or thread to the model; drawn ones untie it; the two together are refused.
    // By the rule of a click: a step made before steps were tied, on a part's shapes and untied, stays untied.
    const chosen = withShapesChosen(out, state.project.design, added ? undefined : step);
    if ("refused" in chosen) throw new CommandError("invalid_input", chosen.refused);
    // The levels of an outline taken out go with it, and the depth or width typed for a shape taken out.
    out = widthsHeld(depthsHeld(withLevels(chosen.step, tieOf(chosen.step)?.levels ?? {})));
  }
  if (input.material !== undefined) {
    if (!allMaterials(state.lists).some((m) => m.value === input.material)) {
      throw new CommandError(
        "not_found",
        `There is no material "${input.material}". There are: ${allMaterials(
          state.lists,
        )
          .map((m) => m.value)
          .join(", ")}.`,
      );
    }
    out.material = input.material;
  }
  if (input.color !== undefined) {
    if (!/^#[0-9a-f]{6}$/i.test(input.color))
      throw new CommandError("invalid_input", "color must be #rrggbb.");
    out.color = input.color;
  }
  if (input.task !== undefined && isTurn(out.task)) {
    // A turn's task replaces the turn, written as its fewest moves: it is never merged, so that about and moves are not both kept.
    // A turn just added was written from this very task by `newTurn`.
    if (!added) out = { ...out, task: updatedTurn(out, state.project.steps, input.task).task };
  } else if (input.task !== undefined) {
    // A tied step on a model's shapes is not untied: it would cut them to its typed numbers.
    if (input.task.fromModel === null && isTied(step)) {
      const kind = state.project.design ? shapeKinds(state.project.design) : () => "drawn";
      if (state.project.design?.regions.some((r) => out.regionIds.includes(r.id) && kind(r) === "model"))
        throw new CommandError(
          "invalid_input",
          "A step on a model's shapes takes its heights from the model: take the shapes out, with shapeIds, to make it a step on drawn shapes.",
        );
    }
    // Tabs placed and edges kept free are read against the step's shapes as they are now, shapeIds named with them taken.
    const { tabsAt: givenAt, tabsFree: givenFree, ...settings } = input.task as Input;
    out.task = stretchForPart(step.task, patchTask(out.task, settings), settings);
    out.task = partEndAsSaid(step, out.task, settings, state.project, (why) => new CommandError("invalid_input", why));
    if (givenAt !== undefined || givenFree !== undefined) out.task = withPlacesGiven(out, givenAt, givenFree, state);
    out.task = withTabsByChecked(out.task, (settings as Input).tabsBy, givenAt, givenFree);
    // Tied by hand: only on a model's shapes.
    if (input.task.fromModel !== undefined && input.task.fromModel !== null && canTie(out.task)) {
      const chosen = withShapesChosen(out, state.project.design);
      if ("refused" in chosen) throw new CommandError("invalid_input", chosen.refused);
      const drawn = state.project.design?.regions.some((r) => out.regionIds.includes(r.id) && r.feature === undefined);
      if (drawn) throw new CommandError("invalid_input", "task.fromModel is for a model's shapes, and this step has drawn shapes: choose the model's shapes.");
    }
    // Down to the part is for a pocket whose shapes are all a part's outlines or sloped faces (surfaces).
    if ((input.task.fromModel as Input | null | undefined)?.toModel && !offersDownToPart(out, state.project.design))
      throw new CommandError("invalid_input", "task.fromModel.toModel is for a pocket on a part's outline or on its slopes (shapes of kind surface) only: every shape of the step must be one of them.");
    // A contour takes a margin only on an area open to the side, written before version 8: on an outline it would mean nothing.
    const margin = (input.task.fromModel as Input | null | undefined)?.margin;
    if (out.task.type === "contour" && margin !== undefined && margin !== null && margin !== MARGIN && !takesMargin(out, state.project.design))
      throw new CommandError("invalid_input", MARGIN_IS_A_POCKETS);
    if (out.task.type === "contour")
      out.task = contourAsSaid(
        out.task,
        typeof out.task.toolId === "string"
          ? resolveTool(out.task.toolId, state.tools, state.project)
          : undefined,
        Object.keys(input.task),
        thickness,
      );
  }
  // Taking a level out of the step takes what was typed for it, as on the page.
  if (input.levels !== undefined) out = depthsHeld(withLevelsAsked(out, input.levels, state.project.design));
  // The depths, starts and levels' ends typed, held against the step's shapes as they are now and the stock.
  const named = input.task?.fromModel as Input | null | undefined;
  for (const [field, check] of [
    ["depths", depthsProblem],
    ["starts", startsProblem],
    ["levelCuts", levelCutsProblem],
  ] as const) {
    if (named?.[field] === undefined) continue;
    // What a new STEP file left typed for levels it no longer has is dropped; only the keys named in the patch are judged.
    if (field === "levelCuts") {
      const given = typeof named.levelCuts === "object" && named.levelCuts !== null ? (named.levelCuts as Record<string, unknown>) : {};
      out = withStaleLevelCutsDropped(out, state.project.design, Object.fromEntries(Object.entries(given).map(([id, keys]) => [id, typeof keys === "object" && keys !== null ? Object.keys(keys) : []])));
    }
    const problem = check(out, state.project.design, thickness);
    if (problem) throw new CommandError("invalid_input", problem);
  }
  // The widths typed, held against the step's edges, when they are typed or when what holds them changes: the step's own width, which
  // a plain edge takes where none is typed, and its bit, whose slope bevels it. One that is its edge's own is none kept, as on the page.
  const typedWidths = (input.task?.fromModel as Input | null | undefined)?.widths !== undefined;
  const heldBy = input.task !== undefined && (Object.hasOwn(input.task, "width") || Object.hasOwn(input.task, "toolId")) && Object.keys(widthsOf(out)).length > 0;
  if (out.task.type === "chamfer" && (typedWidths || heldBy)) {
    // A plain edge is bevelled at the step's bit's angle, and a corner-rounding bit takes no width of it.
    const plainCut = plainCutOf(out.task.toolId, state.project, state.tools);
    const after = widthsAfter(out, state.project.design, thickness, "bevel" in plainCut ? plainCut.bevel : null);
    if (after.problem) throw new CommandError("invalid_input", after.problem);
    out = after.step;
  } else if (typedWidths) {
    const problem = widthsProblem(out, state.project.design, thickness);
    if (problem) throw new CommandError("invalid_input", problem);
  }
  // A plain edge is a chamfer's alone: a contour, a pocket or a drilling tied to the model on one is refused, in the core's words.
  const plainRefused = isTied(out) ? plainEdgeRefused(out, state.project.design) : null;
  if (plainRefused) throw new CommandError("invalid_input", plainRefused);
  // So is a bevel or rounding along part of a rim.
  const partialRefused = isTied(out) ? partialEdgeRefused(out, state.project.design) : null;
  if (partialRefused) throw new CommandError("invalid_input", partialRefused);
  // A V-bit or a ball end mill does not cut right through, and a tied contour has no depth to give it.
  if (out.task.type === "contour") {
    const vbit = vbitProblem(out, state.project.design, typeof out.task.toolId === "string" ? resolveTool(out.task.toolId, state.tools, state.project) : undefined, thickness);
    if (vbit) throw new CommandError("invalid_input", vbit);
  }
  for (const key of ["rowProfiles", "cutOverrides", "cutOutToolId"] as const) {
    if (input[key] === undefined) continue;
    if (input[key] === null) {
      const { [key]: _gone, ...rest } = out;
      out = rest as Step;
    } else out = { ...out, [key]: input[key] };
  }
  for (const id of Object.keys({ ...out.rowProfiles, ...out.cutOverrides })) {
    if (!resolveTool(id, state.tools, state.project))
      throw new CommandError(
        "not_found",
        `There is no tool "${id}". tools_list gives the tools and their ids.`,
      );
  }
  if (input.setup !== undefined) {
    if (SETUP_USES[out.task.type]?.startsWith("Nothing"))
      throw new CommandError("invalid_input", `A ${STEP_LABELS[out.task.type].toLowerCase()} step has no setup settings: it is done by hand.`);
    if (input.setup === null) out.setup = { ...state.defaults };
    else {
      try {
        out.setup = withSetupChange(stepSetup(out, state.project), input.setup);
      } catch (e) {
        throw new CommandError("invalid_input", message(e));
      }
    }
  }
  if (input.suppressed !== undefined)
    out = withSuppressed([out], out.id, input.suppressed === true)[0];
  // Down to the part holds only while the step's shapes are all a part's outlines: a change of shapes that would leave it on
  // others is refused, as setting it on them is. Only what an agent set is judged, so that a step an older file left so can still be changed.
  if (toModelOf(out) !== undefined && out.task.type === "pocket") {
    const touched = input.shapeIds !== undefined || (input.task?.fromModel as Input | null | undefined)?.toModel !== undefined;
    if (touched && out.regionIds.length > 0 && !downToPartShapes(out, state.project.design))
      throw new CommandError("invalid_input", "task.fromModel.toModel is for a pocket on a part's outline or on its slopes (shapes of kind surface) only: every shape of the step must be one of them. Take toModel away (task.fromModel.toModel null) before choosing other shapes.");
  }
  // A new step is checked whole; a changed one only in what is set, so that a stored value an older build allowed does not lock it.
  checkTools(out, state, added ? undefined : Object.keys(input.task ?? {}));
  checkOwners(out, state);
  return turningChecked(out, state.project, (why) => new CommandError("invalid_input", why));
}

/** A setup as a command asks for it: the settings named set over what it has, each within the core's limits; null is `whole`. */
function setupAsked(had: AppState["defaults"], asked: unknown, whole: AppState["defaults"]): AppState["defaults"] {
  if (asked === null) return { ...whole };
  const change = asked as Parameters<typeof withSetupChange>[1];
  // Nothing named changes nothing, also of a setup an old file holds with its plunge height above its travel height.
  if (Object.keys(change).length === 0) return had;
  try {
    // Checked as given, so that a number just past a limit is refused, and then kept to the thousandth, as it is answered.
    withSetupChange(had, change);
    return withSetupChange(had, rounded(change));
  } catch (e) {
    throw new CommandError("invalid_input", message(e));
  }
}

/** The unit a setting of a setup is in, for what the user is asked. */
const setupUnit = (key: string): string => (SETUP_NOTES as Record<string, { unit: string } | undefined>)[key]?.unit ?? "";

/** The steps cut with the project's setup: those with none of their own, which files written before each step had one hold. */
function onProjectSetup(project: Project): { id: string; name: string }[] {
  return project.steps.filter((s) => !s.setup && !isByHand(s.task)).map((s) => ({ id: s.id, name: s.name }));
}

/** What the page tells the relay about each command: everything but how it is run. */
export function listCommands() {
  return COMMANDS.map(({ run: _run, ...described }) => described);
}

/** Runs a command by name. Throws a CommandError for whatever is in the way. */
export async function runCommand(
  name: string,
  input: unknown,
  host: Host | null,
): Promise<unknown> {
  const command = COMMANDS.find((c) => c.name === name);
  if (!command)
    throw new CommandError("unknown_command", `There is no command "${name}".`);
  if (!host || !host.state().ready)
    throw new CommandError(
      "busy",
      "The app is still loading. Try again in a moment.",
    );
  const given = input ?? {};
  const problem = problemWith(given, command.inputSchema);
  if (problem) throw new CommandError("invalid_input", problem);
  const guardedHost = guarded(host, (why) => new CommandError("invalid_input", why));
  try {
    // A part's shapes of a slant are written by a hook on the page, which a command does not wait for: before it and after it.
    await shapesKept(guardedHost);
    const answer = await command.run(given as Input, guardedHost);
    await shapesKept(guardedHost);
    return answer;
  } catch (e) {
    if (e instanceof CommandError) throw e;
    throw new CommandError("failed", message(e));
  }
}

/**
 * The step without the depths typed that are the part's own end, where the input typed depths: as the page keeps none, so that a
 * depth that changes nothing is not said to have changed what is cut. The core says where the part ends each cut; where it cannot,
 * the step is as it is.
 */
async function withoutOwnDepths(step: Step, input: Input, state: AppState): Promise<Step> {
  const given = input.task?.fromModel as Input | null | undefined;
  const typed = [given?.depths, given?.starts, given?.levelCuts].some((named) => typeof named === "object" && named !== null);
  if (!typed || Object.keys({ ...depthsOf(step), ...startsOf(step), ...levelCutsOf(step) }).length === 0) return step;
  const steps = state.project.steps.some((j) => j.id === step.id) ? state.project.steps.map((j) => (j.id === step.id ? step : j)) : [...state.project.steps, step];
  try {
    const said = await core.call("stepCuts", { ...state.project, steps }, step.id);
    return said && "cuts" in said ? withOwnDepthsDropped(step, said.cuts) : step;
  } catch {
    return step;
  }
}

/**
 * Of a chamfer's cut: its bevel's width as cut, and where a width is typed for it (`task.fromModel.widths`), that it is typed and the
 * part's own. Of a plain edge, whose width is (`widthFrom`: "row", "step" or "bit", a corner-rounding bit's radius), and of one typed,
 * the step's width beside it in place of the part's.
 */
function widthSaid(step: Step, cut: ShapeCut, design: Design | null | undefined): { width?: number; widthFrom?: string; widthTyped?: true; partWidth?: number; stepWidth?: number } {
  if (step.task.type !== "chamfer" || cut.width === undefined) return {};
  const edge = design?.regions.find((r) => r.id === cut.shape)?.feature?.edge;
  if (cut.widthFrom !== undefined)
    return { width: r3(cut.width), widthFrom: cut.widthFrom, ...(cut.widthFrom === "row" ? { widthTyped: true as const, stepWidth: r3(stepWidth(step) ?? 0) } : {}) };
  const typed = Object.hasOwn(widthsOf(step), String(cut.shape));
  return { width: r3(cut.width), ...(typed && edge ? { widthTyped: true as const, partWidth: r3(edge.width) } : {}) };
}

/**
 * A level of a part's outline as an agent is told its cut: its key and the letter the page gives it, from and to (a cut right through
 * says "through", with `end` where it goes), and where a start or a depth is typed for it, that, with the part's own beside it.
 */
function levelSaid(step: Step, shape: number, level: LevelCut, prefixed: boolean) {
  const member = { shape, key: level.key };
  const [start, depth] = [endTyped(step, member, "start"), endTyped(step, member, "depth")];
  return {
    key: level.key,
    letter: letterWords(level.letter, shape, prefixed),
    from: r3(level.start),
    to: level.through ? ("through" as const) : r3(level.depth),
    ...(level.through ? { end: r3(level.depth) } : {}),
    ...(depth !== undefined && level.part ? { typed: r3(depth), partTo: level.part.nothing ? null : level.part.through ? ("through" as const) : r3(level.part.depth ?? 0) } : {}),
    ...(start !== undefined && level.part ? { startTyped: true as const, partFrom: r3(level.part.start) } : {}),
    ...(level.nothingToCut ? { nothingToCut: level.nothingToCut } : {}),
  };
}

/** A step as an agent is told of it, with, for one tied to the model, what the core says it cuts: each shape's from and to, mm below the surface, or why it cannot be cut as it is. */
async function withCuts<D extends { id: string }>(described: D, state: AppState): Promise<D> {
  const step = state.project.steps.find((j) => j.id === described.id);
  if (!step || !tieOf(step)) return described;
  try {
    const said = await core.call("stepCuts", state.project, step.id);
    if (!said) return described;
    if ("refused" in said) return { ...described, refused: said.refused };
    return {
      ...described,
      cuts: said.cuts.map((cut) => ({
        shape: cut.shape,
        from: r3(cut.start),
        to: cut.through ? "through" : cut.depth === null ? null : r3(cut.depth),
        // Where it really ends, a cut right through past the bottom.
        ...(cut.end !== undefined ? { end: r3(cut.end) } : {}),
        // A depth typed: it, and where the part alone would end the cut; a start typed: where the part alone would start it.
        ...(cut.part && endTyped(step, { shape: cut.shape }, "depth") !== undefined
          ? { typed: r3(cut.depth ?? 0), partTo: cut.part.nothing ? null : cut.part.through ? ("through" as const) : r3(cut.part.depth ?? 0) }
          : {}),
        ...(cut.part && endTyped(step, { shape: cut.shape }, "start") !== undefined ? { startTyped: true as const, partFrom: r3(cut.part.start) } : {}),
        // Of a pocket on a part's outline whose levels can be told apart: each level it clears, with the letter the page gives it.
        ...(cut.levels && cut.levels.length > 0 ? { levels: cut.levels.map((level) => levelSaid(step, cut.shape, level, said.cuts.filter((c) => (c.levels?.length ?? 0) > 0).length > 1)) } : {}),
        // A chamfer's bevel as wide as it is cut, and of a width typed, the part's own beside it.
        ...widthSaid(step, cut, state.project.design),
        ...(cut.nothingToCut ? { nothingToCut: cut.nothingToCut } : {}),
      })),
      // What cuts otherwise than when the step was last generated: until it is generated again.
      ...(changedCuts(said.cuts).length > 0 ? { changedSinceBuilt: changedSinceBuilt(said.cuts) } : {}),
    };
  } catch (e) {
    // The project as it is cannot be read by the core: what it said is said.
    return { ...described, cutsError: message(e) };
  }
}
