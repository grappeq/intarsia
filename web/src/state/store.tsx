// App state: the open project, the tool list, and what is selected.
// Changes are saved automatically: to browser storage, or to the server when
// the app is served by one (storage/home.ts).

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useReducer,
  useRef,
  useSyncExternalStore,
  type Dispatch,
  type ReactNode,
} from "react";
import { core } from "../core/client";
import type {
  Design,
  FitCheck,
  ImportReport,
  MakeraImportPlan,
  Step,
  Machine,
  Part,
  PocketPreview,
  Project,
  Setup,
  StockTimeline,
  Tool,
  ToolLists,
} from "../core/types";
import type { RingedPlace } from "../model/joinedRings";
import * as db from "../storage/home";
import { keepsOnlyHere, startProblem } from "../storage/places";
import { sweepModels } from "../storage/db";
import { sweepAtStart } from "../model/sweep";
import { loadView } from "../storage/view";
import * as server from "../storage/server";
import { axisKept, lengthAfterUndo, lengthAsked, newSetUp } from "./axis";
import { openedSaid, readFrom } from "./barRecounted";
import { TYPE_AGAIN } from "./barWords";
import { scopeThatIs, startOf, started, type Scope } from "./folders";
import { thumbOf } from "./thumbs";
import { keepTabProject, readAddress, tabProject, useAddress } from "./address";
import { applyRoute, projectAtStart, type Restore, type Route } from "./route";
import { pickable } from "./layers";
import { onOtherFace, shapeHidden } from "../model/tiedLook";
import { pickViewNow } from "./pickViewNow";
import { shownBy } from "../model/pickingFace";
import { shownAngle } from "../model/shapeFaces";
import { withUndersidesKept } from "./undersideKept";
import { partOfShape, partPickable, partsKept, splitShapes } from "./arrangeParts";
import { chooseShape, tieOf } from "../model/tie";
import { pickedFloorClick } from "../model/floorPieces";
import { chooseLevel, chooseWhole, keysOf, levelsHeld, pickedLevel, pickedWhole, sameTargets, withLevels, withLevelsPruned, type How, type Levels, type Target } from "../model/levels";
import { turnedPart } from "../model/features";
import { isTurningType } from "../model/turningNew";
import { withBuilt, withBuiltPruned, type BuiltLevelPairs, type BuiltPairs } from "../model/built";
import { boxIntoSelection, boxIntoStep } from "../model/boxPick";
import { withDepthsPruned, type Member } from "../model/depths";
import { withDepthFollowing } from "../model/facingDepth";
import { stepWhereNow } from "./stepWhere";
import { withOwnWidthsPruned, withWidthsPruned } from "../model/widths";
import {
  DEFAULT_DRAW_OPTIONS,
  type DrawOptions,
  type DrawTool,
} from "./shapes";
import { bindHost } from "../agent/host";
import { mergeLibraries } from "./merge";
import {
  DEFAULT_FACING_DEPTH,
  DEFAULT_MACHINE,
  DEFAULT_SETUP,
  addDrawing,
  asDrawn,
  isByHand,
  isInlay,
  newProject,
  normaliseDesign,
  withModelsOf,
  profileSnapshots,
  readMachine,
  readSetup,
  saveMachine,
  regionOwners,
  relinkTools,
  sameToolsButLogs,
  toolNumbers,
  toolSnapshots,
  withoutOrphans,
} from "./model";
import { rampSnapshots } from "./ramp";
import { droppedWords, followPlaces, modeOffered, placesAfterUndo, placesNormalised, stepsWithPlacesKept } from "./tabPlaces";

/** What the page shows: the list of projects, the open one, or what all projects share. */
export type View = "projects" | "design" | "settings";
/** The pages of the settings view. */
export type SettingsPage =
  | "tools"
  | "materials"
  | "profiles"
  | "machine"
  | "defaults"
  | "storage"
  | "agent";
/** What the large area beside the panel shows. */
export type Stage = "drawing" | "pocket" | "plug" | "fit" | "timeline";
/** What the panel shows while no inlay or operation is open: the list to work on, its tools, or what of it to export. */
export type PanelPage = "list" | "tools" | "export";
/**
 * A line under the header. `action` is a button on it, as Undo after a move: the notice goes when it is pressed. `untilUndo`: it
 * is of the last change of the drawing, and goes when that is undone.
 */
export type Notice = { kind: "info" | "error"; text: string; action?: { label: string; run: () => void }; untilUndo?: boolean };
/** The open project as it was saved from somewhere else, over what this page last read or wrote. */
export interface ProjectConflict {
  id: string;
  /** The project file as it is kept now. */
  text: string;
  token?: string;
}

export interface AppState {
  /** False until stored data has been loaded. */
  ready: boolean;
  tools: Tool[];
  /** The materials, profiles and groups the tools refer to. Kept with the tools. */
  lists: ToolLists;
  /** Where everything is kept: in this browser, in a folder on this computer, or on the server the app came from, shared by everyone who opens it. Never some of it in one and some in another. */
  home: db.Home;
  /** The machine the files are for. Like the tools, it is copied into the open project. */
  machine: Machine;
  /** The clearances and tabs a new step starts with. */
  defaults: Setup;
  project: Project;
  projects: db.ProjectSummary[];
  /** The folders projects are filed in, each with `/` between nested ones, a folder before the ones in it. Empty ones too. */
  folders: string[];
  view: View;
  settingsPage: SettingsPage;
  /** What the Projects tab lists: every project, the ones in no folder, or a folder's. */
  scope: Scope;
  /** The tool whose sheet the tool list shows; null for none. */
  toolId: string | null;
  /** A step's pocket, plug or fit that the address named when the page was loaded: made again, since it is not kept. */
  restore: Restore | null;
  /** The point of the list an address named before the stock was worked out: shown once it is. */
  stockAt: number | null;
  /** Regions picked for a new inlay; while the drawing is edited, the drawn shapes selected. */
  selection: number[];
  /**
   * Of the parts' outlines in `selection`, the levels picked when not all, by the outline's id: as a step's `levels`. An outline
   * without an entry is picked whole. Empty while the drawing is edited.
   */
  selectedLevels: Levels;
  /**
   * A shape, or one level of a part's outline, pointed at outside the drawing, as at a row of a step's card: the drawing and the
   * 3D view mark it. Not kept, and no step to undo.
   */
  hovered: Target | null;
  /**
   * Of the open step's depth table, the group (row) picked: by clicking its row or focusing its From or To field. The members of it,
   * shapes, or levels by their key, and the step the table is of. For the side view and the marks in the drawing to show it. Not
   * kept, no step to undo, and null while no table is shown.
   */
  pickedGroup: { stepId: string; members: Member[] } | null;
  /**
   * While the drawing is edited, the parts selected beside the shapes, by their models' ids: a part is selected as a whole, and its
   * shapes are never in `selection` then. Empty while shapes are picked: there a click picks one of a part's shapes.
   */
  selectedParts: number[];
  /** The inlay being edited; region clicks then add to or remove from it. */
  activeStepId: string | null;
  importReport: ImportReport | null;
  /** The file the drawing was last brought in from, when that set or replaced the drawing: to bring it in again with gaps joined. */
  importAgain: {
    file: { name: string; text: string; bytes?: Uint8Array };
    replace: boolean;
  } | null;
  /** A Makera export being taken values from, picked or dropped: the dialog shows while it is set. */
  makeraImport: { plan: MakeraImportPlan; fileName: string } | null;
  notice: Notice | null;
  saveError: string | null;
  /** The open project is being saved right now. */
  saving: boolean;
  /** The open project was saved from another window or browser while it was changed here too. Until it is settled, it is not saved. */
  projectConflict: ProjectConflict | null;
  /** Counts the times the server came back after it was out of reach, so that what waits is saved again. */
  reconnects: number;
  /** The last generated output. Not saved: it is rebuilt on demand. */
  output: Output | null;
  /** The stock as it was last taken through the list, step by step, with the files that cut it. Not saved. */
  timeline: Timeline | null;
  /** The point of the list the stock is shown at: 0 for the fresh stock, n for the stock after the nth entry. */
  timelineAt: number;
  /** The stock's 3D view compares the stock with the parts, in colours: on unless unticked, and it starts on. Unticked, the address says so. */
  stockAgainst: boolean;
  /** The place that still joins a part which a row of the part's table asked to have ringed in the stock's 3D view; null for none. Not kept. */
  ringedPlace: RingedPlace | null;
  /**
   * The rapid move through material in hand, which the alert lists and the 3D view shows: where it is (`scope`, the file the 3D view
   * shows it in), its number among the file's rapid problems from 1, and the line it is at, to tell that the file is the one. `tick`
   * counts the times one was put in hand, so that the same one again turns the view to it again. Not kept.
   */
  rapidHand: RapidHand | null;
  stage: Stage;
  panelPage: PanelPage;
  /** The drawing is being edited (the screens' "Edit"): shapes are drawn, and clicks select shapes to move, resize or delete. */
  arranging: boolean;
  /** While arranging, the shape a drag on the stock draws. Without one, a drag selects, or in the Move mode moves. */
  drawTool: DrawTool | null;
  /** What the drawing tools take besides the drag: corner radius, sides. */
  drawOptions: DrawOptions;
  /**
   * While a step that takes them is open with its tabs on, what a click on the drawing does: put a tab where it is wanted or take
   * one away ("place"), or keep an edge free or let it go ("free"). Null for the usual: a click picks shapes.
   */
  tabMode: TabMode | null;
  /** The id of the layer that newly drawn shapes go on. Without one, or when it is gone, the top layer. */
  activeLayer: number | null;
  /** Which set-up of a bar on the 4th axis the project is in, counted up as one ends. Not kept in the project file. */
  setUp: number;
  /** Projects as they were before each change to the drawing, oldest first. */
  undo: Project[];
  /** Projects as they were before each undo, oldest first. */
  redo: Project[];
  /** The kind and time of the last change to the drawing, to fold a run of small ones into one undo step. */
  lastEdit: { tag: string; at: number } | null;
  /**
   * By step id: when the making of the files whose cuts were last recorded in the step began, as this page counts (`buildBegins`
   * in work.ts). A recording of files begun earlier, which ends later, is not written over it. Not kept in the project.
   */
  builtBegun: Record<string, number>;
}

/** Everything generated for one inlay in one go: both files and their fit. */
export interface Output {
  stepId: string;
  /** The project exactly as it was when this was generated, to tell when it is out of date. */
  project: Project;
  /** The parts that could be built. */
  parts: Partial<Record<Part, PocketPreview>>;
  /** Reasons a part could not be built. */
  errors: string[];
  /** V-carve inlays: how the simulated plug sits in the simulated pocket. */
  fit: FitCheck | null;
  fitErrors: string[];
}

/** The stock taken through the whole list. */
export interface Timeline {
  /** The project exactly as it was when this was worked out. */
  project: Project;
  result: StockTimeline | null;
  errors: string[];
}

/** The rapid move in hand: see `AppState.rapidHand`. */
export interface RapidHand {
  scope: string;
  n: number;
  line: number;
  tick: number;
}

/** What a click on the drawing does to the open step's tabs: see `AppState.tabMode`. */
export type TabMode = "place" | "free";

export type Action =
  | { type: "setTabMode"; mode: TabMode | null }
  | {
      type: "loaded";
      tools: Tool[];
      lists: ToolLists;
      home: db.Home;
      machine: Machine;
      defaults: Setup;
      project: Project;
      projects: db.ProjectSummary[];
      folders: string[];
      /** Where the address says the page was. */
      route?: Route | null;
    }
  | {
      type: "openProject";
      project: Project;
      importReport?: ImportReport | null;
    }
  /** `saysLength`: the change says how long a bar is (`setBarLength`, a Fit). Any other change of its length leaves it to be said. */
  | { type: "updateProject"; update: (project: Project) => Project; saysLength?: boolean }
  | { type: "updateStep"; id: string; update: (step: Step) => Step }
  | { type: "setTools"; tools: Tool[]; lists?: ToolLists }
  | { type: "setMachine"; machine: Machine }
  | { type: "setDefaults"; defaults: Setup }
  | { type: "setProjects"; projects: db.ProjectSummary[]; folders: string[] }
  /** Shows projects in another folder at once, while they are moved there: what is kept is read again afterwards. */
  | { type: "refileProjects"; ids: string[]; folder: string }
  | { type: "setView"; view: View; page?: SettingsPage }
  | { type: "setScope"; scope: Scope }
  | { type: "showTool"; id: string | null }
  /** Turns the page to where an address leads. `rebuild`: see applyRoute. */
  | { type: "goTo"; route: Route; rebuild?: boolean }
  | { type: "restored" }
  | { type: "clickRegion"; id: number; add?: boolean }
  /**
   * The shapes in a box dragged over the drawing while shapes are picked: they join the selection, or go into the step open. None is
   * taken out; those that cannot go in are said. See `boxIntoSelection` and `boxIntoStep`.
   */
  | { type: "boxShapes"; ids: number[] }
  /**
   * A click on one level of a part's outline `shape`, outside the drawing's editing. With no step open the selection becomes that
   * level; `add` (Shift) adds it, `take` (Ctrl) takes it out. With a Pocket open it goes into the step, or out when it is in;
   * `add` only puts in and `take` only takes out. Any other step takes a part whole, and says so.
   */
  | { type: "clickLevel"; shape: number; key: string; add?: boolean; take?: boolean }
  /**
   * A click on a part whole, by its outline `shape`, as on the outline's line, outside the drawing's editing: in or out as a shape
   * is, with the levels of a part picked in part made all of them; `add` only puts in, `take` only takes out. `sure` (a double
   * click) makes it picked whole, whatever it was.
   */
  | { type: "clickWholePart"; shape: number; add?: boolean; take?: boolean; sure?: boolean }
  /** Points at a shape or a level from outside the drawing, or at nothing: see `hovered`. */
  | { type: "hoverTarget"; target: Target | null }
  /** Picks a group of the open step's depth table, or none: see `pickedGroup`. */
  | { type: "pickGroup"; stepId: string; members: Member[] | null }
  /** A click on a part, its outline or its name, while the drawing is edited: it is selected as a whole; with `add`, added or taken away. */
  | { type: "clickPart"; id: number; add?: boolean }
  /**
   * Makes the selection these shapes, and while the drawing is edited these parts: a part's shape among `ids` stands for its part
   * then. Without `parts`, no part but those.
   */
  | { type: "setSelection"; ids: number[]; parts?: number[] }
  | { type: "setActiveStep"; id: string | null }
  | {
      type: "setImportReport";
      report: ImportReport | null;
      again?: AppState["importAgain"];
    }
  | { type: "setMakeraImport"; incoming: AppState["makeraImport"] }
  | { type: "notice"; notice: Notice | null }
  | { type: "saving" }
  | { type: "saveResult"; error: string | null }
  | { type: "projectConflict"; conflict: ProjectConflict | null }
  | { type: "reconnected" }
  | { type: "setOutput"; output: Output | null }
  | { type: "setStage"; stage: Stage }
  | { type: "setTimeline"; timeline: Timeline | null }
  /** Shows the stock at a point of the list. With `open`, the panel turns to the entry it is shown after, or to the list for the fresh stock. */
  | { type: "setTimelineAt"; at: number; open?: boolean }
  /** Ticks the stock's 3D view to be coloured by its difference from the 3D models, or not. */
  | { type: "setStockAgainst"; on: boolean }
  | { type: "setRingedPlace"; place: RingedPlace | null }
  /** Puts a rapid move through material in hand, or none: see `rapidHand`. */
  | { type: "setRapidHand"; hand: Omit<RapidHand, "tick"> | null }
  | { type: "setPanelPage"; page: PanelPage }
  /** Brings in a drawing: onto the stock beside what is there, or in place of it. */
  | { type: "addDrawing"; design: Design; replace: boolean }
  | { type: "setArranging"; on: boolean }
  | { type: "setDrawTool"; tool: DrawTool | null }
  | { type: "setDrawOptions"; options: DrawOptions }
  /**
   * Changes the drawing, as one step to undo. `select` are the shapes selected afterwards and `selectParts` the parts, while the
   * drawing is edited: with either, the selection is those and no more. `layer` becomes the active layer.
   */
  | {
      type: "editDrawing";
      update: (project: Project) => Project;
      tag?: string;
      at?: number;
      select?: number[];
      selectParts?: number[];
      layer?: number;
      saysLength?: boolean;
    }
  | { type: "setActiveLayer"; id: number }
  | { type: "undoDrawing" }
  | { type: "redoDrawing" }
  /**
   * What tied steps cut when their files were just generated, by step id, written into project `projectId`'s steps: see
   * `recordBuilt` in work.ts. Not a step of the drawing to undo, and the files just made stay fresh.
   */
  | { type: "recordBuilt"; projectId: string; built: Record<string, BuiltPairs>; builtLevels?: Record<string, BuiltLevelPairs>; stock: number | Record<string, number>; begun: number };

/** The state before anything is loaded. */
export const initial: AppState = {
  ready: false,
  tools: [],
  lists: {},
  home: "browser",
  machine: DEFAULT_MACHINE,
  defaults: DEFAULT_SETUP,
  project: newProject(),
  projects: [],
  folders: [],
  view: "design",
  settingsPage: "tools",
  scope: { kind: "all" },
  toolId: null,
  restore: null,
  stockAt: null,
  selection: [],
  selectedLevels: {},
  hovered: null,
  pickedGroup: null,
  selectedParts: [],
  activeStepId: null,
  importReport: null,
  importAgain: null,
  makeraImport: null,
  notice: null,
  saveError: null,
  saving: false,
  projectConflict: null,
  reconnects: 0,
  output: null,
  timeline: null,
  timelineAt: 0,
  stockAgainst: true,
  ringedPlace: null,
  rapidHand: null,
  stage: "drawing",
  panelPage: "list",
  arranging: false,
  drawTool: null,
  drawOptions: DEFAULT_DRAW_OPTIONS,
  tabMode: null,
  activeLayer: null,
  undo: [],
  redo: [],
  lastEdit: null,
  builtBegun: {},
  setUp: 0,
};

/** Keeps the project's copies of the tools and the machine in step with its steps, the tool list and the machine. */
function withSnapshots(state: AppState, listsBefore?: ToolLists): AppState {
  // A glue-up goes with its inlay, however the inlay went: deleted, or taken along by a shape or an undo.
  const steps = withoutOrphans(state.project.steps);
  if (steps !== state.project.steps)
    state = { ...state, project: { ...state.project, steps } };
  // Every tool a step uses has a number, and keeps it.
  const numbers = toolNumbers(
    state.project,
    state.tools,
    state.machine.firstTool,
  );
  const tools = toolSnapshots(
    { ...state.project, toolNumbers: numbers },
    state.tools,
  );
  const profiles = profileSnapshots(state.project, state.lists);
  const rampAngles = rampSnapshots(state.project, state.lists, listsBefore);
  const same = (a: unknown, b: unknown) =>
    JSON.stringify(a) === JSON.stringify(b);
  // The copies the project carries of its tools are the same though their rows' logs differ: a project file carries no logs,
  // and nothing is cut otherwise for them. So a result logged, a run among them, leaves the project as it was, and the files,
  // the stock and the tabs made from it stay its own.
  const toolsSame = sameToolsButLogs(tools, state.project.tools);
  if (
    rampAngles === state.project.rampAngles &&
    numbers === state.project.toolNumbers &&
    toolsSame &&
    same(profiles, state.project.profiles ?? []) &&
    same(state.machine, state.project.machine)
  )
    return state;
  return {
    ...state,
    project: {
      ...state.project,
      tools: toolsSame ? state.project.tools : tools,
      toolNumbers: numbers,
      rampAngles,
      profiles: profiles.length > 0 ? profiles : undefined,
      machine: state.machine,
    },
  };
}

/**
 * By a project on the undo or redo list: the project it was changed into when it was put there, with the steps as that change left
 * them. An undo puts back the places that change rewrote, and only those (`placesAfterUndo`).
 */
const leftFor = new WeakMap<Project, Project>();

/** By a project on the undo or redo list: the set-up of the bar it was in (`AppState.setUp`). */
const setUpOf = new WeakMap<Project, number>();

export function reducer(state: AppState, action: Action): AppState {
  const made = withPickedHeld(withTabModeKept(state, withPlacesKept(state, withBuiltKept(state, withUndersidesKept(state, withAxisKept(state, step(state, action), action), action), action), action)));
  const next = made.project !== state.project && newSetUp(state.project, made.project) ? { ...made, setUp: state.setUp + 1 } : made;
  // What a project put on the undo or redo list was changed into, for the undo or redo that comes back to it.
  if (next.project !== state.project && (next.undo.at(-1) === state.project || next.redo.at(-1) === state.project) && (next.undo !== state.undo || next.redo !== state.redo)) {
    leftFor.set(state.project, next.project);
    setUpOf.set(state.project, state.setUp);
  }
  // What was said of one view is not said on another, however the view changed:
  // an Undo on it would act on a view that is gone. An error stays until it is dismissed.
  return next.view !== state.view &&
    next.notice !== null &&
    next.notice === state.notice &&
    next.notice.kind === "info"
    ? { ...next, notice: null }
    : next;
}

/**
 * The one place a bar on the 4th axis is kept readable, whatever changed the project (`axisKept`): a round bar's page follows its
 * diameter, and a change that would leave a project the core refuses is not made, and said. A length changed by a change that says
 * none is to be said again (`lengthAsked`); an undo or redo has its own rule. Not on loading or opening a project.
 */
function withAxisKept(before: AppState, next: AppState, action: Action): AppState {
  if (next.project === before.project || action.type === "loaded" || action.type === "openProject") return next;
  const says = action.type === "undoDrawing" || action.type === "redoDrawing" || ((action.type === "editDrawing" || action.type === "updateProject") && action.saysLength);
  const asked = says ? next.project : lengthAsked(before.project, next.project);
  const kept = axisKept(before.project, asked);
  if ("refused" in kept) return { ...before, notice: { kind: "error", text: kept.refused } };
  if (kept.project === next.project) return next;
  // Said where a length that had been said is one no more (`lengthAsked`), and the change says nothing of its own.
  const again = !says && !before.project.base.lengthNotSaid && next.notice === before.notice && asked !== next.project;
  return { ...next, project: kept.project, ...(again ? { notice: { kind: "info" as const, text: TYPE_AGAIN, untilUndo: true } } : {}) };
}

/**
 * The mode of the drawing for tabs, ended where it has nothing to act on: another step opened, none open that takes places with its
 * tabs on, its tabs set another way (placing is by hand's, keeping edges free evenly's), or the drawing being edited.
 */
function withTabModeKept(before: AppState, state: AppState): AppState {
  if (state.tabMode === null) return state;
  if (state.activeStepId !== before.activeStepId) return { ...state, tabMode: null };
  const step = state.project.steps.find((j) => j.id === state.activeStepId);
  return step && modeOffered(step.task, state.tabMode) && !state.arranging ? state : { ...state, tabMode: null };
}

/**
 * The one place a step's tabs put where they are wanted, and its edges kept free, are held to its shapes and the drawing, whatever
 * changed them: on a model's shape written anew they follow its outline where it is the old one moved, and are dropped otherwise,
 * which is said; on a shape the step no longer has, or that is gone, they go. An undo or redo puts back the places it had with the
 * drawing (`stepsAfterUndo`), which are not followed again. Not on loading or opening a project, which is as its file has it.
 */
function withPlacesKept(before: AppState, next: AppState, action: Action): AppState {
  if (next.project === before.project || action.type === "loaded" || action.type === "openProject") return next;
  const undoing = action.type === "undoDrawing" || action.type === "redoDrawing";
  const followed = undoing ? { project: next.project, dropped: { tabs: 0, free: 0 } } : followPlaces(before.project, next.project);
  const steps = stepsWithPlacesKept(followed.project.steps, followed.project.design);
  const project = steps === followed.project.steps ? followed.project : { ...followed.project, steps };
  const said = droppedWords(followed.dropped);
  if (project === next.project && !said) return next;
  return { ...next, project, ...(said ? { notice: { kind: "info" as const, text: said, untilUndo: true } } : {}) };
}

/**
 * The one place a tied step's record of what it cut is held to the shapes it holds and the drawing has, whatever took a shape out
 * of a step or the drawing: a click, an agent, a deleted layer or part, an undo. Ids are given again after a shape is deleted, and
 * an entry left for one would speak for a new one. Not on loading or opening a project, which is as its file has it.
 */
function withBuiltKept(before: AppState, next: AppState, action: Action): AppState {
  if (next.project === before.project || action.type === "loaded" || action.type === "openProject") return next;
  // And a step's levels, and depths and widths typed, to the shapes it holds, by the same reasoning; and a chamfer's widths typed
  // to what they are not already: one typed for a plain edge as the step's width, when that width changes to it, is none.
  const project = withOwnWidthsPruned(withWidthsPruned(withDepthsPruned(withLevelsPruned(withBuiltPruned(next.project)))));
  return project === next.project ? next : { ...next, project };
}

/**
 * The levels selected held to the selection, however it changed: an entry for an outline no longer selected goes, and none is
 * kept while the drawing is edited, where a part is selected whole.
 */
function withPickedHeld(state: AppState): AppState {
  const levels = state.arranging ? {} : levelsHeld(state.selectedLevels, state.selection, state.project.design);
  return levels === state.selectedLevels || (Object.keys(levels).length === 0 && Object.keys(state.selectedLevels).length === 0) ? state : { ...state, selectedLevels: levels };
}

function step(state: AppState, action: Action): AppState {
  switch (action.type) {
    case "loaded": {
      const loaded = withSnapshots({
        ...state,
        ready: true,
        tools: action.tools,
        lists: action.lists,
        home: action.home,
        machine: action.machine,
        defaults: action.defaults,
        project: relinkTools(normalised(action.project), action.tools),
        projects: action.projects,
        folders: action.folders,
      });
      const routed = action.route ? applyRoute(loaded, action.route, true) : loaded;
      const said = openedSaid(action.project);
      return said ? { ...routed, notice: { kind: "info", text: said } } : routed;
    }
    case "openProject": {
      const opened = withSnapshots({
        ...state,
        project: relinkTools(normalised(action.project), state.tools),
        selection: [],
        selectedParts: [],
        activeStepId: null,
        importReport: action.importReport ?? null,
        importAgain: null,
        panelPage: "list",
        output: null,
        timeline: null,
        timelineAt: 0,
        stockAgainst: true,
        ringedPlace: null,
        rapidHand: null,
        stage: "drawing",
        restore: null,
        stockAt: null,
        view: "design",
        arranging: false,
        drawTool: null,
        activeLayer: null,
        undo: [],
        redo: [],
        lastEdit: null,
        builtBegun: {},
      });
      const said = openedSaid(action.project);
      return said ? { ...opened, notice: { kind: "info", text: said } } : opened;
    }
    case "updateProject":
      return withSnapshots({ ...state, project: action.update(state.project) });
    case "updateStep":
      return withSnapshots({
        ...state,
        project: {
          ...state.project,
          steps: state.project.steps.map((j) =>
            j.id === action.id ? action.update(j) : j,
          ),
        },
      });
    case "setTools":
      // A tool that comes into the list may be one the project carries a copy of under another id.
      return withSnapshots({
        ...state,
        tools: action.tools,
        lists: action.lists ?? state.lists,
        project: relinkTools(state.project, action.tools),
      }, state.lists);
    case "setMachine":
      return withSnapshots({ ...state, machine: action.machine });
    case "setDefaults":
      return { ...state, defaults: action.defaults };
    case "setProjects":
      // A folder shown that is gone since, renamed, moved or deleted from somewhere else, gives way to all projects.
      return {
        ...state,
        projects: action.projects,
        folders: action.folders,
        scope: scopeThatIs(state.scope, action.folders),
      };
    case "refileProjects":
      return {
        ...state,
        projects: state.projects.map((p) =>
          action.ids.includes(p.id) ? { ...p, folder: action.folder } : p,
        ),
      };
    case "setView":
      return {
        ...state,
        view: action.view,
        settingsPage: action.page ?? state.settingsPage,
      };
    case "setScope":
      return { ...state, scope: action.scope };
    case "showTool":
      return { ...state, toolId: action.id };
    case "goTo": {
      const next = applyRoute(state, action.route, action.rebuild);
      // A step come to by its address is opened as from the list: nothing picked, the drawing not being edited.
      const opened =
        next.view === "design" && next.activeStepId !== state.activeStepId;
      return {
        ...next,
        selection: opened ? [] : next.selection,
        selectedParts: opened ? [] : next.selectedParts,
        arranging: opened && next.activeStepId ? false : next.arranging,
        drawTool: opened && next.activeStepId ? null : next.drawTool,
      };
    }
    case "restored":
      return { ...state, restore: null };
    case "clickRegion":
      return clickRegion(state, action.id, action.add ?? false);
    case "boxShapes":
      return boxShapes(state, action.ids);
    case "clickPart":
      return clickPart(state, action.id, action.add ?? false);
    case "clickLevel":
      return clickLevel(state, action.shape, action.key, action.add ?? false, action.take ?? false);
    case "clickWholePart":
      return clickWholePart(state, action.shape, action.sure ? "add" : action.take ? "take" : action.add ? "add" : "toggle");
    case "hoverTarget":
      return sameTargets(state.hovered, action.target) ? state : { ...state, hovered: action.target };
    case "pickGroup": {
      const next = action.members && action.members.length > 0 ? { stepId: action.stepId, members: action.members } : null;
      const was = state.pickedGroup;
      if (!next || !was) return next === was || (!next && !was) ? state : { ...state, pickedGroup: next };
      // The same members of the same step: nothing to do.
      const same = was.stepId === next.stepId && was.members.length === next.members.length && was.members.every((m, i) => m.shape === next.members[i].shape && m.key === next.members[i].key);
      return same ? state : { ...state, pickedGroup: next };
    }
    case "setSelection": {
      const design = state.project.design;
      // Shapes on a hidden layer are not picked, nor those on a locked one while the drawing is edited.
      const can = design ? pickable(design, state.arranging) : () => true;
      // While the drawing is edited a part's shapes stand for their part; while shapes are picked they are shapes like any other.
      // The shapes are selected whole: a part's outline with all its levels.
      if (!state.arranging || !design) return { ...state, selection: action.ids.filter((id) => can(id) && !hiddenNow(state, id)), selectedParts: [], selectedLevels: {} };
      const split = splitShapes(design, action.ids);
      return selected(state, split.shapes.filter(can), partsKept(design, [...(action.parts ?? []), ...split.parts]));
    }
    case "setActiveLayer":
      return { ...state, activeLayer: action.id };
    case "setActiveStep":
      // Going back to the list from the stock step by step leaves the stock on the stage.
      return {
        ...state,
        activeStepId: action.id,
        selection: [],
        selectedParts: [],
        restore: null,
        stage:
          action.id === null && state.stage === "timeline"
            ? "timeline"
            : "drawing",
      };
    case "setImportReport":
      return {
        ...state,
        importReport: action.report,
        importAgain: action.again ?? null,
      };
    case "setMakeraImport":
      return { ...state, makeraImport: action.incoming };
    case "notice":
      return { ...state, notice: action.notice };
    case "saving":
      return { ...state, saving: true };
    case "saveResult":
      return { ...state, saveError: action.error, saving: false };
    case "projectConflict":
      // A save that ran into the other version is over: nothing is saved until one is chosen.
      return { ...state, projectConflict: action.conflict, saving: action.conflict ? false : state.saving };
    case "reconnected":
      return { ...state, reconnects: state.reconnects + 1 };
    case "setOutput":
      return { ...state, output: action.output };
    case "recordBuilt": {
      if (action.projectId !== state.project.id) return state;
      // A step whose files were made since this began, and recorded, keeps what those cut.
      const later = (id: string) => (state.builtBegun[id] ?? -Infinity) > action.begun;
      const built = Object.fromEntries(Object.entries(action.built).filter(([id]) => !later(id)));
      if (Object.keys(built).length === 0) return state;
      const builtBegun = { ...state.builtBegun, ...Object.fromEntries(Object.keys(built).map((id) => [id, action.begun])) };
      const project = withBuilt(state.project, built, action.stock, action.builtLevels);
      if (project === state.project) return Object.keys(built).every((id) => state.builtBegun[id] === action.begun) ? state : { ...state, builtBegun };
      // Staleness is told by identity: what was made of the project as it was is of it as it is, the record aside. What was made
      // of an older project stays stale. Undo and redo are left as they are: they keep the steps, and so what they cut when generated.
      const repoint = <T extends { project: Project }>(made: T | null): T | null => (made && made.project === state.project ? { ...made, project } : made);
      return { ...state, project, builtBegun, output: repoint(state.output), timeline: repoint(state.timeline) };
    }
    case "setStage":
      return { ...state, stage: action.stage };
    case "setTimeline":
      return {
        ...state,
        timeline: action.timeline,
        ringedPlace: null,
        stockAt: null,
        timelineAt: Math.min(
          state.timelineAt,
          action.timeline?.result?.steps.length ?? 0,
        ),
      };
    case "setRapidHand":
      return { ...state, rapidHand: action.hand ? { ...action.hand, tick: (state.rapidHand?.tick ?? 0) + 1 } : null };
    case "setStockAgainst":
      return state.stockAgainst === action.on ? state : { ...state, stockAgainst: action.on };
    case "setRingedPlace": {
      const was = state.ringedPlace;
      const now = action.place;
      return was === now || (was && now && was.model === now.model && was.place === now.place) ? state : { ...state, ringedPlace: now };
    }
    case "setPanelPage":
      return { ...state, panelPage: action.page };
    case "setTimelineAt": {
      const at = Math.max(
        0,
        Math.min(action.at, state.timeline?.result?.steps.length ?? 0),
      );
      // Another point of the list is another picture: a place ringed on the first is not asked for on it.
      const ringedPlace = at === state.timelineAt ? state.ringedPlace : null;
      if (!action.open) return { ...state, timelineAt: at, ringedPlace };
      // The entry as the project has it now; one that is gone since leaves the list.
      const id =
        at > 0 ? state.timeline?.result?.steps[at - 1]?.stepId : undefined;
      const step = state.project.steps.find((j) => j.id === id);
      return {
        ...state,
        timelineAt: at,
        ringedPlace,
        activeStepId: step?.id ?? null,
        selection: [],
        selectedParts: [],
      };
    }
    case "addDrawing": {
      const current = state.project.design;
      if (!current || action.replace) {
        return withSnapshots({
          ...state,
          project: {
            ...state.project,
            // The parts of 3D models are not of the drawing that goes: they stay where they lie.
            design: withModelsOf(normaliseDesign(asDrawn(action.design)), current),
            steps: action.replace ? [] : state.project.steps,
          },
          selection: [],
          selectedParts: [],
          activeStepId: null,
          output: null,
          timeline: null,
          timelineAt: 0,
          ringedPlace: null,
          stage: "drawing",
          view: "design",
          arranging: false,
          drawTool: null,
          activeLayer: null,
          undo: [],
          redo: [],
          lastEdit: null,
        });
      }
      // The new shapes come in selected, ready to be moved to their place.
      const { design, ids } = addDrawing(current, action.design);
      return withSnapshots({
        ...state,
        project: { ...state.project, design },
        undo: [...state.undo.slice(-49), state.project],
        redo: [],
        lastEdit: null,
        selection: ids,
        selectedParts: [],
        activeStepId: null,
        stage: "drawing",
        view: "design",
        arranging: true,
        drawTool: null,
      });
    }
    case "setArranging":
      return {
        ...state,
        arranging: action.on,
        drawTool: null,
        selection: [],
        selectedParts: [],
        activeStepId: null,
        stage: "drawing",
        lastEdit: null,
      };
    case "setDrawTool":
      // A drawing tool starts with nothing selected: the selection's frame would be in its way.
      return {
        ...state,
        drawTool: action.tool,
        selection: action.tool ? [] : state.selection,
        selectedParts: action.tool ? [] : state.selectedParts,
        lastEdit: null,
      };
    case "setDrawOptions":
      return { ...state, drawOptions: action.options };
    case "setTabMode":
      return { ...state, tabMode: action.mode };
    case "editDrawing": {
      const project = action.update(state.project);
      if (project === state.project) return state;
      const at = action.at ?? 0;
      // A run of the same small change, such as nudging with the arrow keys, is one step to undo.
      const folds =
        action.tag !== undefined &&
        state.lastEdit?.tag === action.tag &&
        at - state.lastEdit.at < 1000 &&
        state.undo.length > 0;
      const left = new Set(project.design?.regions.map((r) => r.id));
      // A layer that is hidden or locked lets go of its shapes.
      const can = project.design
        ? pickable(project.design, state.arranging)
        : () => true;
      // Either named, the selection is what is named; neither, it is what it was, but for what is gone or hidden.
      const named = action.select !== undefined || action.selectParts !== undefined;
      const parts = named ? (action.selectParts ?? []) : state.selectedParts;
      return withSnapshots({
        ...state,
        project,
        undo: folds ? state.undo : [...state.undo.slice(-49), state.project],
        redo: [],
        lastEdit: action.tag !== undefined ? { tag: action.tag, at } : null,
        selection: (named ? (action.select ?? []) : state.selection).filter(
          (id) => left.has(id) && can(id),
        ),
        selectedParts: state.arranging ? partsKept(project.design, parts) : [],
        activeLayer: action.layer ?? state.activeLayer,
      });
    }
    case "undoDrawing":
    case "redoDrawing": {
      const [from, to] =
        action.type === "undoDrawing"
          ? [state.undo, state.redo]
          : [state.redo, state.undo];
      const other = from[from.length - 1];
      if (!other) return state;
      const rest = from.slice(0, -1);
      const kept = [...to, state.project];
      return withSnapshots({
        ...state,
        // The drawing goes back, and with it the inlays a deleted shape took along. What was done to inlays since stays:
        // an inlay keeps its present settings, and one made since is kept where its shapes are still in the drawing.
        // The smallest difference said is changed as the drawing is, and goes back with it.
        project: withCheckOf(
          {
            ...state.project,
            base: lengthAfterUndo(state.project, other, setUpOf.get(other) === state.setUp),
            design: other.design,
            steps: stepsAfterUndo(state.project.steps, other, leftFor.get(other)),
          },
          other,
        ),
        undo: action.type === "undoDrawing" ? rest : kept,
        redo: action.type === "undoDrawing" ? kept : rest,
        // What was said of the change undone is not so any more.
        notice: action.type === "undoDrawing" && state.notice?.untilUndo ? null : state.notice,
        lastEdit: null,
        activeStepId: state.activeStepId,
        selection: state.selection.filter(
          (id) =>
            other.design?.regions.some((r) => r.id === id) &&
            (!other.design || pickable(other.design, state.arranging)(id)),
        ),
        selectedParts: partsKept(other.design, state.selectedParts),
      });
    }
  }
}

/** The project with the check settings `other` has; where it has none, the project has no `check` key at all. */
function withCheckOf(project: Project, other: Project): Project {
  if (project.check === other.check) return project;
  const { check: _gone, ...rest } = project;
  return other.check === undefined ? rest : { ...rest, check: other.check };
}

/**
 * The steps after the drawing goes back to `other`: the steps there are keep the order they have now, with their present
 * settings; one made since is kept where its shapes are still in the drawing, and the part it turns; one `other` has and the list lost goes back
 * after the step that stood before it.
 */
function stepsAfterUndo(now: Project["steps"], other: Project, left: Project | undefined): Project["steps"] {
  const out = now.flatMap((step) => {
    const old = other.steps.find((j) => j.id === step.id);
    // Its tabs placed and its free edges go back where the change taken back rewrote them, and only there.
    // A step's levels go back with its shapes: they say which of them it cuts.
    if (old) return [withLevels({ ...step, regionIds: old.regionIds, task: placesAfterUndo(step.task, old.task, left?.steps.find((j) => j.id === step.id)?.task) }, tieOf(old)?.levels ?? {})];
    // One that turns a part goes where the part does: its id would be given to the next part placed.
    const part = turnedPart(step);
    if (part !== null && !other.design?.models?.some((model) => model.id === part)) return [];
    return step.regionIds.every((id) => other.design?.regions.some((r) => r.id === id)) ? [step] : [];
  });
  other.steps.forEach((old, i) => {
    if (out.some((j) => j.id === old.id)) return;
    let at = 0;
    for (let k = i - 1; k >= 0; k--) {
      const found = out.findIndex((j) => j.id === other.steps[k].id);
      if (found >= 0) { at = found + 1; break; }
    }
    out.splice(at, 0, old);
  });
  return out;
}

/** The project with the drawing's scale and mirroring worked into its shapes. */
function normalised(project: Project): Project {
  if (!project.design) return project;
  const design = normaliseDesign(project.design);
  // A drawing mirrored as a whole has its outlines run the other way round once normalised: the places on them follow.
  return design === project.design ? project : { ...project, design, steps: placesNormalised(project.steps, project.design) };
}

function clickRegion(state: AppState, id: number, add: boolean): AppState {
  if (state.arranging && state.project.design) {
    // A part's shape is not to be had by itself: a click on it is a click on its part.
    const part = partOfShape(state.project.design, id);
    if (part !== null) return clickPart(state, part, add);
    // One outline is picked, without what lies inside it.
    if (!add) return selected(state, [id], []);
    return selected(state, state.selection.includes(id) ? state.selection.filter((r) => r !== id) : [...state.selection, id], state.selectedParts);
  }
  const owner = regionOwners(state.project.steps).get(id);
  const active = state.project.steps.find((j) => j.id === state.activeStepId);
  // A shape not shown, a plain edge with no chamfer open, is not there to be clicked; one the step holds can still be taken out.
  if (hiddenNow(state, id) && !active?.regionIds.includes(id)) return state;

  // A step done by hand has no shapes of its own, nor one that turns the bar: it names its part.
  if (active && (isByHand(active.task) || isTurningType(active.task.type))) return state;
  if (active) {
    // An open line has no area: only a contour runs along it.
    const line = state.project.design?.regions.find((r) => r.id === id)?.open === true;
    if (line && active.task.type !== "contour" && !active.regionIds.includes(id)) {
      return {
        ...state,
        notice: {
          kind: "info",
          text: "That is an open line. Only a contour can run along it.",
        },
      };
    }
    // A shape is one material, so one inlay; a plain operation takes any shape.
    if (isInlay(active.task) && owner && owner.id !== active.id) {
      return {
        ...state,
        notice: {
          kind: "info",
          text: `That shape already belongs to "${owner.name}".`,
        },
      };
    }
    // A part's shape ties a pocket, contour, chamfer or drilling to the model; it and a drawn shape are never in one step.
    const chosen = state.project.design
      ? chooseShape(active, state.project.design, id)
      : { step: { ...active, regionIds: active.regionIds.includes(id) ? active.regionIds.filter((r) => r !== id) : [...active.regionIds, id] } };
    if ("refused" in chosen)
      return { ...state, notice: { kind: "info", text: chosen.refused } };
    return reducer(state, {
      type: "updateStep",
      id: active.id,
      update: () => withDepthFollowing(active, chosen.step, state.project.design, stepWhereNow(state.project, active.id).thickness, DEFAULT_FACING_DEPTH, stepWhereNow(state.project, active.id).lie),
    });
  }
  // A shape that already has an inlay opens that inlay; with Shift it is selected, for an operation.
  if (owner && !add)
    return {
      ...state,
      activeStepId: owner.id,
      selection: [],
      stage: "drawing",
    };
  const selection = state.selection.includes(id)
    ? state.selection.filter((r) => r !== id)
    : [...state.selection, id];
  return { ...state, selection };
}

/** The shapes in a box dragged while shapes are picked: see the action `boxShapes`. Not while the drawing is edited, which has a box of its own. */
function boxShapes(state: AppState, ids: number[]): AppState {
  const design = state.project.design;
  if (state.arranging || !design) return state;
  const say = (next: AppState, left: string | null): AppState => (left === null ? next : { ...next, notice: { kind: "info", text: left } });
  const active = state.project.steps.find((j) => j.id === state.activeStepId);
  if (active) {
    const { step, left } = boxIntoStep(active, design, ids, regionOwners(state.project.steps), faceNow(state));
    return say(intoStep(state, active, { step }), left);
  }
  const { picked, left } = boxIntoSelection({ ids: state.selection, levels: state.selectedLevels }, design, ids, faceNow(state));
  return say({ ...state, selection: [...picked.ids], selectedLevels: picked.levels }, left);
}

/**
 * Whether shape `id` is not there to be clicked as the page stands: hidden (`shapeHidden`), a part's plain edge with no chamfer
 * open; or a part's shape of another face than the one shapes are picked for (`pickViewNow`): a step holds shapes of one face.
 */
function hiddenNow(state: AppState, id: number): boolean {
  const feature = state.project.design?.regions.find((r) => r.id === id)?.feature;
  const open = state.project.steps.find((j) => j.id === state.activeStepId);
  let face = faceNow(state);
  // A facing takes its area from any shape, at a slant too: the core then says what it does not cut.
  if (open?.task.type === "facing" && shownAngle(face) !== null) face = "top";
  return shapeHidden(feature, open && { type: open.task.type }, state.arranging, face) || (!state.arranging && onOtherFace(feature, face));
}

/** The face shapes are picked for as the page stands: the open step's, or the switch's. */
function faceNow(state: AppState) {
  return shownBy(pickViewNow(state.project, state.arranging ? null : state.activeStepId));
}

/** At a slant, a part's shape of anything but that angle is not picked by a level or a whole part either; one the step holds can still be taken out. */
function notAtSlant(state: AppState, shape: number): boolean {
  const view = pickViewNow(state.project, state.arranging ? null : state.activeStepId);
  return view.angle !== undefined && hiddenNow(state, shape) && !state.project.steps.find((j) => j.id === state.activeStepId)?.regionIds.includes(shape);
}

/** What a click on a level or on a part whole does to the step open: put into it or taken out, or why not, said. */
function intoStep(state: AppState, active: Step, chosen: ReturnType<typeof chooseLevel>): AppState {
  if ("refused" in chosen) return { ...state, notice: { kind: "info", text: chosen.refused } };
  if (chosen.step === active) return state;
  return reducer(state, { type: "updateStep", id: active.id, update: () => withDepthFollowing(active, chosen.step, state.project.design, stepWhereNow(state.project, active.id).thickness, DEFAULT_FACING_DEPTH, stepWhereNow(state.project, active.id).lie) });
}

/** A click on one level of a part's outline: see the action `clickLevel`. Not while the drawing is edited, nor on a level that cannot be picked. */
function clickLevel(state: AppState, shape: number, key: string, add: boolean, take: boolean): AppState {
  const design = state.project.design;
  if (state.arranging || !design) return state;
  const all = keysOf(design.regions.find((region) => region.id === shape));
  if (!all.includes(key) && !take) return state;
  if (!pickable(design, false)(shape) || notAtSlant(state, shape)) return state;
  const active = state.project.steps.find((j) => j.id === state.activeStepId);
  if (active) {
    if (isByHand(active.task) || isTurningType(active.task.type)) return state;
    return intoStep(state, active, chooseLevel(active, design, { shape, key }, take ? "take" : add ? "add" : "toggle"));
  }
  const how: How = take ? "take" : add ? "add" : "only";
  const now = { ids: state.selection, levels: state.selectedLevels };
  // A plain click on the one piece picked of a split floor picks the whole floor.
  const picked = how === "only" ? pickedFloorClick(now, all, { shape, key }) : pickedLevel(now, all, { shape, key }, how);
  return { ...state, selection: [...picked.ids], selectedLevels: picked.levels };
}

/** A click on a part whole, by its outline: see the action `clickWholePart`. */
function clickWholePart(state: AppState, shape: number, how: How): AppState {
  const design = state.project.design;
  if (state.arranging || !design || !pickable(design, false)(shape) || notAtSlant(state, shape)) return state;
  const active = state.project.steps.find((j) => j.id === state.activeStepId);
  if (active) {
    if (isByHand(active.task) || isTurningType(active.task.type)) return state;
    return intoStep(state, active, chooseWhole(active, design, shape, how));
  }
  const picked = pickedWhole({ ids: state.selection, levels: state.selectedLevels }, shape, how);
  return { ...state, selection: [...picked.ids], selectedLevels: picked.levels };
}

/** A part clicked while the drawing is edited: selected alone, or with `add` added to the selection or taken out of it. Not a part on a hidden layer. */
function clickPart(state: AppState, id: number, add: boolean): AppState {
  const design = state.project.design;
  if (!state.arranging || !design || !partPickable(design, id)) return state;
  if (!add) return selected(state, [], [id]);
  const had = state.selectedParts.includes(id);
  return selected(state, state.selection, had ? state.selectedParts.filter((one) => one !== id) : [...state.selectedParts, id]);
}

/**
 * The selection made these shapes and parts while the drawing is edited. Another selection ends a run of nudges: those of what was
 * selected before and of what is selected now are two steps to undo.
 */
function selected(state: AppState, selection: number[], parts: number[]): AppState {
  const same = (a: readonly number[], b: readonly number[]) => a.length === b.length && a.every((id, i) => id === b[i]);
  if (same(selection, state.selection) && same(parts, state.selectedParts)) return { ...state, selection, selectedParts: parts };
  return { ...state, selection, selectedParts: parts, lastEdit: null };
}

/** Whether the tool list is still the one read at start: it is written only once it is changed here. */
export function toolsAsLoaded(
  now: { tools: Tool[]; lists: ToolLists },
  loaded: { tools?: Tool[]; lists?: ToolLists },
): boolean {
  return now.tools === loaded.tools && now.lists === loaded.lists;
}

const StateContext = createContext<AppState>(initial);
const DispatchContext = createContext<Dispatch<Action>>(() => {});
const NowContext = createContext<() => AppState>(() => initial);

export function useApp(): AppState {
  return useContext(StateContext);
}

/** The state as last drawn, asked for by work that finishes later than the render it began in. */
export function useStateNow(): () => AppState {
  return useContext(NowContext);
}

export function useDispatch(): Dispatch<Action> {
  return useContext(DispatchContext);
}

// Each project as this page last read or wrote it, by id: what a save is
// made over. When what is kept is neither that nor what this page has, the
// project was saved from somewhere else in the meantime.
const bases = new Map<string, { text: string; token?: string }>();

/** Loads a kept project, upgrading it if an older version of the app wrote it. */
export async function loadStoredProject(id: string): Promise<Project> {
  const stored = await db.getProject(id);
  if (!stored) throw new Error("That project is no longer kept.");
  bases.set(id, { text: stored.text, token: stored.token });
  // Its models go to the place it is kept in, as for one kept there before models were.
  db.settleOpened(stored.text);
  return readFrom(stored.text, await core.call("projectFromFile", stored.text));
}

/** After a conflict, the version saved elsewhere is what this page's next save is made over. */
export function settleConflict(conflict: ProjectConflict) {
  bases.set(conflict.id, { text: conflict.text, token: conflict.token });
}

/** A tool list read from the server: the token that names its version, and its text as this app writes it. */
interface SharedList {
  tools: Tool[];
  lists: ToolLists;
  token: string;
  text: string;
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [state, dispatch] = useReducer(reducer, initial);
  // The state as last drawn, for work that finishes later than the render it began in.
  const live = useRef(state);

  // The tool list as the server has it: the token that names that version,
  // and its text as this app writes it, to tell a change from none. Without
  // a token the list was never read, and must not be written over.
  const shared = useRef<{ token: string | null; text: string | null }>({
    token: null,
    text: null,
  });
  /** Reads the server's tool list; null when it is still the version held. It is not held until `hold` is given it. */
  const readShared = useCallback(async (): Promise<SharedList | null> => {
    const read = await server.readLibrary(shared.current.token ?? undefined);
    if (!read) return null;
    const { tools, ...lists } = await core.call("libraryFromFile", read.text);
    return {
      tools,
      lists,
      token: read.token,
      text: await core.call("libraryToFile", { ...lists, tools }),
    };
  }, []);
  // Counts the lists taken from the server. A change waiting to be written
  // was made to the list before, and is let go when another has been taken.
  const taken = useRef(0);
  // What was read at start. Until it is changed here it is not written
  // back: what could not be read would go over what the server holds.
  const asLoaded = useRef<{
    tools?: Tool[];
    lists?: ToolLists;
    machine?: Machine;
    defaults?: Setup;
  }>({});
  /** Makes a list read from the server the one this page works on. */
  const hold = useCallback((read: SharedList) => {
    taken.current++;
    shared.current = { token: read.token, text: read.text };
    dispatch({ type: "setTools", tools: read.tools, lists: read.lists });
  }, []);
  // Counts the changes to the list waiting to be written, or on their way.
  const toolWritesWaiting = useRef(0);
  /** Takes the server's list when it changed there, unless a change made here waits: that one finds out by being refused. */
  const refreshShared = useCallback(async (): Promise<SharedList | null> => {
    if (live.current.home !== "server" || toolWritesWaiting.current > 0)
      return null;
    const had = shared.current.token;
    const read = await readShared();
    // Not when a change went out meanwhile: this list is older than it.
    if (!read || toolWritesWaiting.current > 0 || shared.current.token !== had)
      return null;
    hold(read);
    return read;
  }, [readShared, hold]);

  // Load stored tools and the last open project once.
  useEffect(() => {
    let cancelled = false;
    (async () => {
      let tools: Tool[] = [];
      let lists: ToolLists = {};
      let project = newProject();
      let problem: string | null = null;
      const home = await db.findHome();
      await loadView();
      try {
        if (home === "server") {
          const read = await readShared();
          if (read) {
            ({ tools, lists } = read);
            shared.current = { token: read.token, text: read.text };
          }
        } else {
          const toolsText = await db.getSetting("tools");
          if (toolsText)
            ({ tools, ...lists } = await core.call(
              "libraryFromFile",
              toolsText,
            ));
        }
      } catch (e) {
        problem =
          home === "server"
            ? `The tool list could not be read from the server, and changes to it will not be kept: ${message(e)}`
            : `Your stored tool list could not be read: ${message(e)}`;
      }
      // The project the address names, else the one this tab had open, else
      // the one last saved from anywhere.
      const opened = await projectAtStart(
        readAddress(),
        tabProject(),
        () => db.getSetting("lastProjectId"),
        loadStoredProject,
      );
      if (opened.project) project = opened.project;
      const route = opened.route;
      // The models nothing uses any more are taken away, now that nothing is being brought in. Not waited for, and not said when
      // it fails: it is tidying, and is tried again at the next start.
      // With a folder or a server in use, it is that place that is swept.
      void sweepAtStart({ onlyHere: keepsOnlyHere(), place: home, open: project, now: Date.now() }, sweepModels, db.sweepPlaceModels).catch(() => undefined);
      problem ??= opened.problem ?? startProblem();
      const { projects, folders } = await db
        .readShelf()
        .catch((): db.Shelf => ({ projects: [], folders: [] }));
      const machine = readMachine(
        await db.getSetting("machine").catch(() => undefined),
      );
      const defaults = readSetup(
        await db.getSetting("inlayDefaults").catch(() => undefined),
      );
      if (cancelled) return;
      asLoaded.current = { tools, lists, machine, defaults };
      dispatch({
        type: "loaded",
        tools,
        lists,
        home,
        machine,
        defaults,
        project,
        projects,
        folders,
        route,
      });
      if (problem)
        dispatch({ type: "notice", notice: { kind: "error", text: problem } });
    })();
    return () => {
      cancelled = true;
    };
  }, [readShared]);

  // Save the project shortly after every change. Saves run one at a time, in
  // order, so an older save can never overwrite a newer one.
  //
  // A project open in two places is not written over by the one that has
  // not seen the other's change: when what is kept is neither what this page
  // last read or wrote nor what it has now, saving stops until the user
  // chooses (projectConflict). On a server the write names the version it
  // was made over, so that two saves at the same moment are told apart too.
  const saving = useRef<Promise<void>>(Promise.resolve());
  const conflictId = state.projectConflict?.id;
  useEffect(() => {
    if (!state.ready || conflictId === state.project.id) return;
    const project = state.project;
    const timer = setTimeout(() => {
      saving.current = saving.current.then(async () => {
        try {
          const text = await core.call("projectToFile", project);
          const stored = await db.getProject(project.id);
          const base = bases.get(project.id);
          const conflict = (kept: { text: string; token?: string }) =>
            dispatch({
              type: "projectConflict",
              conflict: { id: project.id, text: kept.text, token: kept.token },
            });
          if (
            stored &&
            base &&
            stored.text !== base.text &&
            stored.text !== text
          )
            return conflict(stored);
          // A blank project that was never stored is not worth keeping, and
          // opening a project must not change its "last modified" time.
          const blank =
            !stored && project.design === null && project.steps.length === 0;
          if (!blank && stored?.text !== text) {
            // Said only now: most changes are checked and found kept already.
            dispatch({ type: "saving" });
            const token = await db.putProject(
              {
                id: project.id,
                name: project.name,
                modified: Date.now(),
                text,
                steps: project.steps.length,
                thumb: await thumbOf(project.design),
                // One that is not kept: the folder it was started in, or,
                // deleted somewhere else while open here, the one it was in.
                folder: stored
                  ? undefined
                  : (startOf(project.id) ??
                    live.current.projects.find((p) => p.id === project.id)
                      ?.folder),
              },
              stored?.token,
            );
            if (token !== "conflict") started(project.id);
            if (token === "conflict") {
              const kept = await db.getProject(project.id);
              if (kept) return conflict(kept);
            }
            bases.set(project.id, {
              text,
              token: token === "conflict" ? undefined : token,
            });
            dispatch({ type: "setProjects", ...(await db.readShelf()) });
          } else if (stored) {
            bases.set(project.id, { text: stored.text, token: stored.token });
          }
          if (!blank) {
            keepTabProject(project.id);
            await db.putSetting("lastProjectId", project.id);
          }
          dispatch({ type: "saveResult", error: null });
        } catch (e) {
          dispatch({ type: "saveResult", error: message(e) });
        }
      });
    }, 300);
    return () => clearTimeout(timer);
  }, [state.ready, state.project, conflictId, state.reconnects]);

  // The open project, saved from another window or browser: looked for when
  // the page is come back to, and once a minute while it is shown. When
  // nothing was changed here, the version saved there is shown; when both
  // changed it, the user chooses.
  useEffect(() => {
    if (!state.ready) return;
    let looking = false;
    const look = async () => {
      const now = live.current;
      const base = bases.get(now.project.id);
      if (
        looking ||
        !base ||
        now.projectConflict ||
        document.visibilityState !== "visible"
      )
        return;
      looking = true;
      try {
        const stored = await db.getProject(now.project.id);
        if (
          !stored ||
          stored.text === base.text ||
          live.current.project !== now.project
        )
          return;
        const text = await core.call("projectToFile", now.project);
        if (text === stored.text) {
          bases.set(now.project.id, { text: stored.text, token: stored.token });
        } else if (text === base.text) {
          bases.set(now.project.id, { text: stored.text, token: stored.token });
          const project = readFrom(stored.text, await core.call("projectFromFile", stored.text));
          if (live.current.project !== now.project) return;
          dispatch({ type: "openProject", project });
          dispatch({ type: "setView", view: now.view, page: now.settingsPage });
          dispatch({
            type: "notice",
            notice: {
              kind: "info",
              text: "This project was saved from another window or browser. It is shown as it was saved there.",
            },
          });
        } else {
          dispatch({
            type: "projectConflict",
            conflict: {
              id: now.project.id,
              text: stored.text,
              token: stored.token,
            },
          });
        }
      } catch {
        // Out of reach, or not readable: the next save says so.
      } finally {
        looking = false;
      }
    };
    const timer = setInterval(look, 60_000);
    window.addEventListener("focus", look);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", look);
      document.removeEventListener("visibilitychange", look);
    };
  }, [state.ready]);

  // Save the tool list after every change. On a server, shortly after, one
  // write at a time: each names the version it changed, and a write over a
  // version that someone else has changed since is refused. The server's
  // list is then read again, and the change made here is given up.
  const toolWrites = useRef<Promise<void>>(Promise.resolve());

  // A write refused because the list changed on the server: the changes
  // made here since the version last held are made to the server's list,
  // and written. Where both changed the same thing, the server's is kept,
  // and said. A change made here while this was on its way is merged in the
  // same way after.
  const mergeShared = useCallback(async () => {
    const lost = (text: string) =>
      dispatch({ type: "notice", notice: { kind: "error", text } });
    const theirs = await readShared();
    if (!theirs)
      throw new Error(
        "the server refused the change, but has the version it was made to",
      );
    const before = live.current;
    const mine = { ...before.lists, tools: before.tools };
    const base = shared.current.text
      ? await core.call("libraryFromFile", shared.current.text)
      : null;
    if (!base) {
      hold(theirs);
      return lost(
        "The tool list was changed somewhere else in the meantime. It was read again from the server, and your last change to it was not kept.",
      );
    }
    const merged = mergeLibraries(base, mine, {
      ...theirs.lists,
      tools: theirs.tools,
    });
    let text: string;
    let token: string | "conflict";
    try {
      text = await core.call("libraryToFile", merged.library);
      token = await server.writeLibrary(text, theirs.token);
    } catch (e) {
      hold(theirs);
      return lost(
        `The tool list was changed somewhere else in the meantime, and your changes could not be put with that one (${message(e)}). It was read again from the server, and your last changes to it were not kept.`,
      );
    }
    if (token === "conflict") {
      const again = await readShared();
      if (again) hold(again);
      return lost(
        "The tool list was changed somewhere else twice in a row. It was read again from the server, and your last change to it was not kept.",
      );
    }
    const { tools, ...lists } = await core.call("libraryFromFile", text);
    hold({ tools, lists, token, text });
    // Changed here while the merge was on its way: made to the merged list.
    const after = live.current;
    if (after.tools !== before.tools || after.lists !== before.lists) {
      const again = mergeLibraries(
        mine,
        { ...after.lists, tools: after.tools },
        { ...lists, tools },
      );
      const { tools: againTools, ...againLists } = again.library;
      dispatch({ type: "setTools", tools: againTools, lists: againLists });
    }
    if (merged.lost.length > 0) {
      const one = merged.lost.length === 1;
      lost(
        `The tool list was changed somewhere else too. Both changes were kept, except that ${listed(merged.lost)} ${one ? "was" : "were"} changed in both places, and the change made there was kept. Make yours again if it is still wanted.`,
      );
    } else {
      dispatch({
        type: "notice",
        notice: {
          kind: "info",
          text: "The tool list was changed somewhere else too. Both changes were kept.",
        },
      });
    }
  }, [readShared, hold]);
  useEffect(() => {
    if (!state.ready) return;
    const library = { ...state.lists, tools: state.tools };
    const failed = (e: unknown) => {
      // Out of reach is said once, at the top, and the list is written when the server is back.
      if (state.home === "server" && server.getReach() === "unreachable")
        return;
      dispatch({
        type: "notice",
        notice: {
          kind: "error",
          text: `The tool list could not be saved: ${message(e)}`,
        },
      });
    };
    // Not until it is changed here: a list that could not be read would be written over by none.
    if (toolsAsLoaded(state, asLoaded.current)) return;
    if (state.home !== "server") {
      (async () =>
        db.putSetting(
          "tools",
          await core.call("libraryToFile", library),
        ))().catch(failed);
      return;
    }
    const base = taken.current;
    toolWritesWaiting.current++;
    let begun = false;
    const timer = setTimeout(() => {
      begun = true;
      toolWrites.current = toolWrites.current
        .then(async () => {
          // Another list was taken while this change waited, after a
          // refusal that has said so: written now, it would go over the
          // change someone else made.
          if (taken.current !== base) return;
          const text = await core.call("libraryToFile", library);
          if (text === shared.current.text) return;
          if (shared.current.token === null) {
            // Never read: read now, and the change made on nothing is given up.
            const read = await readShared();
            if (read) hold(read);
            throw new Error(
              "it had not been read from the server. It has been read now, and your last change to it was not kept.",
            );
          }
          const token = await server.writeLibrary(text, shared.current.token);
          if (token !== "conflict") {
            shared.current = { token, text };
            return;
          }
          await mergeShared();
        })
        .catch(failed)
        .finally(() => {
          toolWritesWaiting.current--;
        });
    }, 300);
    return () => {
      clearTimeout(timer);
      if (!begun) toolWritesWaiting.current--;
    };
  }, [
    state.ready,
    state.home,
    state.tools,
    state.lists,
    state.reconnects,
    readShared,
    hold,
    mergeShared,
  ]);

  // A shared list changes without this page: look again when the page is
  // come back to, and once a minute while it is shown. Not while a change
  // made here is on its way, and a list that arrives after such a change
  // was made is let go: the change then finds out by being refused, and
  // says so, where taking the list would drop it without a word.
  useEffect(() => {
    if (!state.ready || state.home !== "server") return;
    let looking = false;
    const look = async () => {
      if (looking || document.visibilityState !== "visible") return;
      looking = true;
      try {
        await refreshShared();
      } catch {
        // Out of reach for now: the next look, or the next save, will say.
      } finally {
        looking = false;
      }
    };
    const timer = setInterval(look, 60_000);
    window.addEventListener("focus", look);
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", look);
      document.removeEventListener("visibilitychange", look);
    };
  }, [state.ready, state.home, refreshShared]);

  // The server out of reach: said at the top (Header), and what waits is
  // saved when it is back. The browser's own word that it is offline or
  // online is taken as a hint.
  const reach = useSyncExternalStore(server.subscribeReach, server.getReach);
  const wasOut = useRef(false);
  useEffect(() => {
    if (reach === "unreachable") wasOut.current = true;
    else if (wasOut.current) {
      wasOut.current = false;
      dispatch({ type: "reconnected" });
    }
  }, [reach]);
  useEffect(() => {
    if (!state.ready || state.home !== "server") return;
    const offline = () => server.lostReach();
    const online = () => server.checkReach();
    window.addEventListener("offline", offline);
    window.addEventListener("online", online);
    return () => {
      window.removeEventListener("offline", offline);
      window.removeEventListener("online", online);
    };
  }, [state.ready, state.home]);
  const waiting = state.home === "server" && reach === "unreachable";
  useEffect(() => {
    if (!waiting) return;
    const ask = (e: BeforeUnloadEvent) => e.preventDefault();
    window.addEventListener("beforeunload", ask);
    return () => window.removeEventListener("beforeunload", ask);
  }, [waiting]);

  // A model that could not be kept in the folder or on the server in use is said, once: it is tried again.
  useEffect(
    () =>
      db.subscribeModelTrouble((text) =>
        dispatch({ type: "notice", notice: { kind: "error", text } }),
      ),
    [],
  );

  useEffect(() => {
    if (!state.ready || state.machine === asLoaded.current.machine) return;
    saveMachine(db.putSetting, state.machine).catch((e) => {
      if (state.home === "server" && server.getReach() === "unreachable")
        return;
      dispatch({
        type: "notice",
        notice: {
          kind: "error",
          text: `The machine could not be saved: ${message(e)}`,
        },
      });
    });
  }, [state.ready, state.home, state.machine, state.reconnects]);

  useEffect(() => {
    if (!state.ready || state.defaults === asLoaded.current.defaults) return;
    db.putSetting("inlayDefaults", JSON.stringify(state.defaults)).catch(
      (e) => {
        if (state.home === "server" && server.getReach() === "unreachable")
          return;
        dispatch({
          type: "notice",
          notice: {
            kind: "error",
            text: `The toolpath defaults could not be saved: ${message(e)}`,
          },
        });
      },
    );
  }, [state.ready, state.home, state.defaults, state.reconnects]);

  // For an agent's commands (agent/host.ts), which run outside the screens:
  // the state as last drawn, and a dispatch that answers once it is drawn.
  const drawn = useRef<(() => void)[]>([]);
  useEffect(() => {
    live.current = state;
    for (const done of drawn.current.splice(0)) done();
  }, [state]);
  useEffect(
    () =>
      bindHost({
        state: () => live.current,
        preview: (action) => reducer(live.current, action),
        apply: (action) =>
          reducer(live.current, action) === live.current
            ? Promise.resolve(live.current)
            : new Promise((resolve) => {
                drawn.current.push(() => resolve(live.current));
                dispatch(action);
              }),
        freshTools: async () => {
          const read = await refreshShared();
          // Drawn, so that state() has it.
          for (
            let waited = 0;
            read && live.current.tools !== read.tools && waited < 2000;
            waited += 10
          ) {
            await new Promise((resolve) => setTimeout(resolve, 10));
          }
        },
        toolsSaved: async () => {
          // A change is written 300 ms after it is made, one at a time.
          for (
            let waited = 0;
            toolWritesWaiting.current > 0 && waited < 30_000;
            waited += 50
          ) {
            await new Promise((resolve) => setTimeout(resolve, 50));
          }
          await toolWrites.current;
        },
      }),
    [refreshShared],
  );

  useAddress(state, dispatch, loadStoredProject);

  const value = useMemo(() => state, [state]);
  const stateNow = useCallback(() => live.current, []);
  return (
    <StateContext.Provider value={value}>
      <DispatchContext.Provider value={dispatch}>
        <NowContext.Provider value={stateNow}>{children}</NowContext.Provider>
      </DispatchContext.Provider>
    </StateContext.Provider>
  );
}

/** "a, b and c". */
function listed(items: string[]): string {
  return items.length < 2
    ? items.join("")
    : `${items.slice(0, -1).join(", ")} and ${items[items.length - 1]}`;
}

export function message(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}
