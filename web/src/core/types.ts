// TypeScript mirror of the core's data model. The Rust definitions in
// crates/inlay-core (tools.rs, project.rs, import/) are the source of truth;
// keep these in step with them. Lengths are mm, angles degrees, feeds mm/min.

/** What is cut, as a key. Hardwood and softwood are always known; others come from the tool library's material list. */
export type Material = string;
/** A contour is cut with a flat end mill, a ball end mill or a V-bit; the other operations take no ball. Thread mills are kept in the tool list; no operation cuts with them. */
export type ToolKind = "flat_end" | "v_bit" | "corner_round" | "ball_end" | "drill" | "thread_mill";

/** Ids a group, tool or cutting row has in the Makera apps. */
export interface AppIds {
  cam?: string;
  studio?: string;
}

/** The numbers of a cutting row, as they were for one cut. */
export interface CutValues {
  rpm: number;
  feed: number;
  plunge: number;
  /** mm, whatever the unit. */
  stepover: number;
  /** How the stepover was entered. Absent means mm. */
  stepoverUnit?: "mm" | "percent";
  stepdown: number;
  passes?: number;
}

export interface CutResult {
  /** YYYY-MM-DD. */
  date: string;
  outcome?: "ok" | "provisional" | "failed";
  at?: CutValues;
  /** Of a run logged from a project's files: how long the row ran, minutes (moves between cuts included), above 0 and at most `log.minutes.max` of the core's values. */
  minutes?: number;
  /** Of a run logged from a project's files: where it came from. */
  run?: CutRun;
  /** What happened. Empty only for a run, which may have no note. */
  text: string;
}

/** Where a run logged with a row came from: the names, as they were then, of the project, the step and the files that ran (at least one). */
export interface CutRun {
  project: string;
  step: string;
  files: string[];
}

export interface CuttingSettings extends CutValues {
  material: Material;
  /** Key of the toolpath profile the row is tuned for. Absent for the plain row, which any toolpath may use. */
  profile?: string;
  log?: CutResult[];
  ids?: AppIds;
  camFlag?: number;
  camExtra?: string;
  modified?: string;
}

export interface Tool {
  id: string;
  name: string;
  kind: ToolKind;
  diameter: number;
  /** V-bit: diameter of the flat at the tip. Corner-rounding bit: diameter of the tip below the rounded edge. */
  tipDiameter?: number;
  /** Corner-rounding bit only: radius of the rounded edge it cuts. */
  cornerRadius?: number;
  /** V-bit only: included angle. */
  tipAngle?: number;
  fluteLength?: number;
  shankDiameter: number;
  length?: number;
  flutes?: number;
  shoulderLength?: number;
  threadDiameter?: number;
  pitch?: number;
  drillDiameter?: number;
  /** Thread mill only: rows of teeth. Absent means 1. */
  teethRows?: number;
  /** Thread mill only: the width of the flat on a tooth's tip. Absent means not given. */
  tipFlat?: number;
  /** Thread mill only: the width of the neck above the teeth. Absent means not given. */
  neckDiameter?: number;
  studioUnknown1?: number;
  /** Where the tool is filed, with "/" between nested groups. */
  group?: string;
  number?: number;
  coating?: string;
  style?: string;
  note?: string;
  /** Longer remarks, of any number of lines. */
  description?: string;
  recommendedFor?: Material[];
  /** The Makera libraries the tool goes into. Absent means both. */
  apps?: ("cam" | "studio")[];
  fusionType?: "chamfer_mill" | "radius_mill";
  ids?: AppIds;
  source?: { url?: string; invoice?: string; sizeNote?: string };
  inventory?: {
    quantity?: number;
    price?: number;
    currency?: string;
    purchased?: string;
    log?: { date: string; kind: "broken" | "worn"; material?: Material; note?: string }[];
  };
  verify?: { field: string; note?: string }[];
  /** At most one row per material and profile. */
  cutting: CuttingSettings[];
}

export interface MaterialInfo {
  key: Material;
  /** What the material is called. Without one, its name in the Makera apps is shown, or its key. */
  label?: string;
  /** The material whose suggested feeds and speeds this one takes, when the feeds model does not know it by its own key. */
  feedsAs?: Material;
  /** How steeply an end mill goes down into this material, degrees from level, 0 to 45. Absent: none, and a setup's own ramp angle is used. */
  rampAngle?: number;
  cam?: { id: string; name: string };
  studio?: { id: string; categoryId: string; name: string; builtin?: boolean; modified?: string }[];
}

/** A kind of toolpath a tool can keep a second row per material for, such as adaptive clearing. */
export interface Profile {
  key: string;
  label: string;
  note?: string;
  level?: "gentle" | "slot_safe" | "standard" | "firm" | "aggressive";
  ramping?: boolean;
  adaptive?: boolean;
  lubricated?: boolean;
  slot?: boolean;
}

export interface Group {
  path: string;
  ids?: AppIds;
}

/** How hard a suggested cut is: the feeds model's five stops. */
export type FeedLevel = "gentle" | "slot_safe" | "standard" | "firm" | "aggressive";

/** What shapes a suggestion besides its stop. */
export interface FeedFlags {
  /** The tool goes down along a ramp, not straight. */
  ramping: boolean;
  /** For adaptive clearing, which this app has no toolpath for. */
  adaptive: boolean;
  /** The cut gets light lubrication. */
  lubricated: boolean;
}

/** Which suggestion is asked of the feeds model. */
export interface FeedOptions extends FeedFlags {
  level: FeedLevel;
}

/** What a cutting row's own numbers come to, and what the feeds model has against them. */
export interface RowCheck {
  /** Whether the model knows the material at all. */
  covered: boolean;
  lubricationMatters: boolean;
  classLabel: string | null;
  /** mm per tooth. */
  chipLoad: number | null;
  /** m/min. */
  surfaceSpeed: number | null;
  /** W, were the row run as a full-width slot; for an adaptive row, at its own stepover. */
  powerW: number | null;
  chipFloor: number | null;
  chipMax: number | null;
  powerCapW: number | null;
  warnings: string[];
}

/** The feeds model's starting point for one tool and material. */
export interface FeedSuggestion {
  /** "none": no values, and `reason` says why. "caution": values, and `reason` says why to distrust them. */
  status: "ok" | "caution" | "none";
  reason: string | null;
  values: { rpm: number; feed: number; plunge: number; stepoverPct: number; stepoverMm: number; stepdown: number } | null;
  /** Which of the values the model stands behind: a drill's are only spindle and plunge. */
  fields: ("rpm" | "feed" | "plunge" | "stepover" | "stepdown")[];
  classLabel: string | null;
  /** mm per tooth. */
  chipLoad: number | null;
  /** m/min. */
  surfaceSpeed: number | null;
  powerW: number | null;
  powerLimitW: number | null;
  spindleW: number;
  notes: string[];
  untested: boolean;
  options: FeedOptions;
}

/** What a row's own values are checked against, outside any stop. */
export interface FeedLimits {
  classLabel: string;
  /** mm per tooth: the band a chip load should stay in at this tool's cutting diameter. */
  chipFloor: number;
  chipMax: number;
  /** The diameter the band is for: a V-bit's is halfway between its tip and its body. */
  cutDiameter?: number;
  energy: number;
  /** The cross-section of a full slot: depth × (width + depth × tan), or round × depth² for a corner rounder. */
  slot: { width: number; tan: number; round: number };
  /** The hardest stop's cap at `rpmMax`; proportionally less below it. */
  powerCapW: number;
  rpmMax: number;
}

/** Everything the feeds model has for one cutting row. */
export interface FeedEntry {
  /** Whether the model knows the material at all. */
  covered: boolean;
  /** The combination to start from, as a key of `combos`: the profile's, or the plain Slot-safe. */
  default: string;
  /** Every stop, with and without a ramped entry, adaptive clearing and (where it matters) lubrication, by keys such as `firm+ramp+adaptive+lube`. */
  combos: Record<string, FeedSuggestion>;
  limits: FeedLimits | null;
  /** Whether lubrication changes anything for this material. */
  lubrication: boolean;
}

/** One thing about one tool that wants looking at. */
export interface Attention {
  toolId: string;
  toolName: string;
  /** Worst first: a failed row, one still to confirm, something to check, no cutting settings, an unknown flute length. */
  kind: "failed" | "provisional" | "verify" | "no_cutting" | "flute_length";
  /** For a row's result: the row. */
  material: Material | null;
  profile: string | null;
  date: string | null;
  text: string | null;
}

/** What a tool library holds besides its tools. */
export interface ToolLists {
  materials?: MaterialInfo[];
  profiles?: Profile[];
  groups?: Group[];
}

/** Everything a tool-library file holds. */
export interface ToolLibrary extends ToolLists {
  tools: Tool[];
}

export type Point = [number, number];
export type Ring = Point[];

export interface DesignRegion {
  id: number;
  color?: string;
  /** The id of the layer it is on. Missing for layer 0. */
  layer?: number;
  /** The outline; of an open line, its points from one end to the other. */
  outer: Ring;
  holes: Ring[];
  /** An open line and not a filled area: it has no inside, and only a contour runs along it. Missing for an area. */
  open?: boolean;
  /** A shape of a model's part, written by the app from the model and never changed by hand: which feature it is, and its heights. Missing for a drawn shape. */
  feature?: Feature;
}

/**
 * What a shape of a model's part is. A surface, a "slope" on the page, is sloped or curved faces that hang together, seen from
 * above, its top their highest point and its floor their lowest: only a pocket down to the part cuts one.
 */
export type FeatureKind = "area" | "outline" | "hole" | "edge" | "surface";

/** A shape of a model's part. Heights are mm above the stock's bottom; a step makes them into depths. */
export interface Feature {
  /** The id of the placed model it is a feature of. */
  model: number;
  /** Which feature of the part it is, in the axes of the model's file, so that it is known again after a move or a new export. */
  key: string;
  kind: FeatureKind;
  /** Where its material begins: the floor of the shape it lies in. Missing for the stock's surface. */
  top?: number;
  /** The lowest a flat-floored cut may go without cutting into the part. For a hole ending in a point, the bottom of its cylinder. */
  floor: number;
  /** Of an area written before version 8: open to the side, and how far it ran into the waste past the part, mm. */
  open?: number;
  /** Of an area or a hole: a round hole. */
  hole?: HoleShape;
  /** Of an edge: its bevel or rounding. */
  edge?: EdgeShape;
  /** Not in the model's present file: cut by nothing. Missing for false. */
  lost?: boolean;
  /** Of the outline: the part's areas at flat heights, which a Pocket on it clears. They are no shapes of their own. */
  areas?: FlatArea[];
}

/** An area of a part at a flat height, kept by its outline: what lies within it, with its floor, its top and whether it is open to the side. */
export interface FlatArea {
  /** Which level of the part it is, in the axes of the model's file, unique among the outline's areas: what a step's `levels` name. Missing for an area written before version 10, until the part's shapes are worked out anew. */
  key?: string;
  outer: Ring;
  holes?: Ring[];
  /** Where its material begins: the floor of the area round it. Missing for the stock's surface. */
  top?: number;
  floor: number;
  /** Open to the side: a Pocket on the outline runs on past it into the margin. Missing for false. */
  open?: boolean;
}

/** A shape of a model's part as the core finds it: a `DesignRegion` but for its id and layer, which the page gives. */
export interface FoundShape {
  outer: Ring;
  holes: Ring[];
  feature: Feature;
}

/** A round hole of a model's part: its diameter, how it ends, and of a point its angle (degrees) and the height of its tip above the stock's bottom. */
export interface HoleShape {
  diameter: number;
  end: "through" | "flat" | "point";
  angle?: number;
  tip?: number;
}

/**
 * A bevel or rounding along a level edge of a model's part: where the material is cut away, its width seen from above, and a bevel's
 * angle off upright (degrees) or a rounding's radius, one of the two. A plain edge, sharp, has a width of 0 and neither (`isPlainEdge`).
 */
export interface EdgeShape {
  side: "outside" | "inside";
  width: number;
  angle?: number;
  radius?: number;
  /**
   * The stretch of the shape's outer ring the bevel or rounding runs along, where it is not all the way round: places as for
   * `TabFree`. Missing: all the way round. Never of a plain edge. Two bevels on one rim are two shapes of the one ring with different
   * stretches.
   */
  along?: EdgeAlong;
}

/** A stretch of a ring, `from` forward along the stored points to `to`, round past the last point when `to` < `from` (see `TabFree`). */
export interface EdgeAlong {
  from: OutlinePlace;
  to: OutlinePlace;
}

/**
 * A layer of the drawing: shapes that are named, shown, locked and coloured
 * together. An outline that lies wholly inside another is a hole in it only
 * when both are on the same layer.
 */
export interface Layer {
  id: number;
  name: string;
  /** Not drawn. Its shapes are cut all the same by the steps that use them. */
  hidden?: boolean;
  /** Its shapes are not moved, resized or deleted. */
  locked?: boolean;
  /** The colour of its shapes' lines, as `#rrggbb`. Without one it is chosen by the layer's id. */
  color?: string;
  /** The layer of a part's shapes: the id of the placed model whose shapes are on it, and nothing else is. One to a part. Missing for a layer of drawn shapes. */
  model?: number;
}

export interface Design {
  sourceName: string;
  width: number;
  height: number;
  scale: number;
  mirror: boolean;
  regions: DesignRegion[];
  /** The layers, the top one first. A drawing without any is one layer, with the id 0. */
  layers?: Layer[];
  /** The 3D models placed in the stock, each a part to be cut from it. Missing for none. */
  models?: PlacedModel[];
}

/** Which side of a model is up in the stock, by the axes of its file. */
export type Up = "+z" | "-z" | "+y" | "-y" | "+x" | "-x";

/**
 * A 3D model placed in the stock: a part to be cut from it. The model itself, a STEP file, is not in the project: it is kept beside the
 * projects under its fingerprint, and put into a project file when one is written to be passed on.
 */
export interface PlacedModel {
  /** Unique within the design. */
  id: number;
  /** The fingerprint of the model's file: the SHA-256 of its bytes as 64 digits of 0 to 9 and a to f. */
  fingerprint: string;
  /** The name of the file it was read from. */
  name: string;
  /** Which body of the file, counted from 0. Missing for all of its bodies together. */
  body?: number;
  up: Up;
  /**
   * Turned about the stock's X and then Y by so many degrees once it stands, for a part no side of which is squarely up; `up` is
   * then "+z". Missing for none (version 26).
   */
  tilt?: [number, number];
  /** How many times the size in its file the part is, the same each way, from 0.1 to 10. Missing for 1 (version 27). `size` is of the part so scaled. */
  scale?: number;
  /** How far the part is turned about the upright axis once it stands, degrees, counter-clockwise seen from above. Missing for 0. */
  turn?: number;
  /** The lower left corner of the box round the part, turned as it is, in mm from the stock's lower left corner. */
  at: [number, number];
  /** How far the part's bottom is above the stock's bottom, mm. Missing for a part that stands on it. */
  lift?: number;
  /** The part's size as it stands, tilted, before it is turned about the upright axis: along x, along y and its height, mm. */
  size: [number, number, number];
}

/** What is to be said of how a part sits in the stock. */
export interface ModelCheck {
  /** The id of the model it is about. */
  model: number;
  /** Which thing it says: the part stands higher than the stock is thick, its box reaches past the stock's edge, or it is lifted off the bottom. */
  kind: "tooHigh" | "pastEdge" | "lifted";
  /** True for what cannot be cut as it is; false for what is to be known. */
  refused: boolean;
  text: string;
}

export interface VcarveInlay {
  type: "vcarve";
  engagementDepth: number;
  glueGap: number;
  sawGap: number;
  /** How deep the surface the pocket is cut into lies, as the floor of an earlier cut: the material above it, over the plug's blank, is gone already. Absent means the stock's surface. */
  startDepth?: number;
  clearingToolIds: string[];
  vbitToolId: string | null;
  /** Cut the finished plug out of a larger board, as one piece. */
  cutOut: boolean;
  /** When cutting the plug out, hold it to the board with tabs. */
  tabs: boolean;
  /** Width of blank left around the shapes on the plug, mm. */
  plugMargin: number;
  /** Thickness of the plug blank, mm. */
  plugThickness: number;
  /** Cut back the tips of the plug's narrow ridges and corner edges by the glue gap, so that they cannot hold the plug up. */
  relief: boolean;
  /** The highest ridge the V-bit may leave between passes on a flat floor, mm. Absent: 0.1. */
  floorRidge?: number;
  /** How far below the finished face a relief cut stays, mm. Absent: 0.5. */
  reliefKeep?: number;
  /** How far below the surface the fit check judges the finished face, mm. Absent: 0.1. */
  trimDepth?: number;
}

export interface FlatInlay {
  type: "flat";
  pocketDepth: number;
  /** How deep the surface the pocket is cut into lies, as the floor of an earlier cut: the material above it, over the insert or the plug's blank, is gone already. Absent means the stock's surface. */
  startDepth?: number;
  allowance: number;
  tabs: boolean;
  /** End mills that cut the pocket, in the order they are used. The smallest that reaches through the insert board cuts loose inserts out; the smaller ones then cut the end that goes into the pocket. */
  clearingToolIds: string[];
  /** Loose pieces cut right through the board, or one mirrored plug on a backer. */
  insertStyle: "loose" | "backer";
  /** Backer plugs: space between the surface and the backer, mm. */
  sawGap: number;
  /** Backer plugs: cut the finished plug out of a larger board. */
  cutOut: boolean;
  /** Thickness of the board the insert is cut from, mm. */
  insertThickness: number;
  /** Width of board left around the shapes on the insert board, mm. */
  insertMargin: number;
  /** Loose inserts: how the tabs are set (`TabsBy`). Absent: "spacing". A plug on a backer keeps worked-out tabs only. */
  tabsBy?: TabsBy;
  /** Loose inserts: tabs put where they are wanted, the only tabs with `tabsBy` "hand". Left out while empty; kept, and not used, otherwise. */
  tabsAt?: TabAt[];
  /** Loose inserts: stretches of outline kept free of worked-out tabs, with `tabsBy` "spacing". Left out while empty; kept, and not used, by hand. */
  tabsFree?: TabFree[];
}

/** How a contour's or a flat inlay's tabs are set while it has them: worked out along each outline from the tab spacing, or only those put by hand (`tabsAt`). */
export type TabsBy = "spacing" | "hand";

/**
 * A place on a ring of a shape, its outer outline or one of its holes, as the ring's stored points give it: the whole part is the
 * edge's index (edge i runs from point i to point i + 1, the last back to point 0), the fraction how far along that edge.
 * 0 <= value < number of points of the ring.
 */
export type OutlinePlace = number;

/**
 * Which ring of a shape a place is on: 0, or left out as in the file, its outer outline; k its k-th hole, counted from 1 in the order
 * of `holes`. Since version 13 of the project file.
 */
export type PlaceRing = number;

/** A tab put where it is wanted: on shape `shape` (an id of the step's `regionIds`), at a place of its outline or of a hole (`ring`). */
export interface TabAt {
  shape: number;
  ring?: PlaceRing;
  at: OutlinePlace;
}

/** A stretch of a ring of a shape kept free of worked-out tabs: from `from` forward along the points to `to`, round past the last point when `to` < `from`; `from` == `to` is the whole ring. */
export interface TabFree {
  shape: number;
  ring?: PlaceRing;
  from: OutlinePlace;
  to: OutlinePlace;
}

/** A tab as a file leaves it, in the drawing's board coordinates (mm, Y up). */
export interface BuiltTab {
  /** Its true shape seen from above: the strip of the cut over the tab's stretch, less the tool's round at both ends. */
  outline: [number, number][];
  /** Its middle. */
  at: [number, number];
  /** Put where it was wanted (`tabsAt`), not worked out. */
  placed: boolean;
}

/** Which side of the shapes' outlines a tool runs on. */
export type Side = "outside" | "inside" | "on";

/**
 * A pocket, contour, chamfer or drilling tied to the model: it cuts each of its shapes, a model's, from the top to the floor the
 * model gives it. The depths typed into the task are kept, and not used while it is tied. Every field is left out at its usual value.
 */
export interface FromModel {
  /** Material left above each floor, mm, 0 to 10. A cut right through goes through all the same. Absent: 0. */
  leave?: number;
  /** Of a Pocket on the part's outline: how far round the outline it clears, mm, 0 to 1000, down to the part's lowest level open to the side, or with `levels`, beside the picked ones open to the side, down to the lowest of them; 0 keeps within the outline. Absent: 6. */
  margin?: number;
  /**
   * Of a Pocket on a part's outline: the levels it clears, by the outline's shape id, each the `key` of an area the outline keeps. An
   * outline without an entry has all its levels cleared; an entry is never empty. A key no area has is a level lost, cut by nothing.
   */
  levels?: Record<string, string[]>;
  /**
   * Of a Pocket, a Contour or a drilling: by shape id, the depth typed for the shape, mm below the stock's top, where its cut ends in
   * place of where the part has it end; nothing is left above it. At or past the stock's thickness the cut goes right through, to
   * the depth typed, at most 2 mm past the bottom. Of a hole ending in a point, where its point ends. Not for a Pocket on a part's
   * outline or a chamfer. Never empty. Since version 14; a drilling's since 15.
   */
  depths?: Record<string, number>;
  /**
   * Of a Pocket, a Contour or a drilling: by shape id, the start typed for the shape ("From"), mm below the stock's top, where its
   * cut starts whatever lies above, in place of where the part has its material begin. 0 up to under the stock's thickness. Not for
   * a Pocket on a part's outline (see `levelCuts`) or a chamfer. Never empty. Since version 19.
   */
  starts?: Record<string, number>;
  /**
   * Of a Pocket on a part's outline: by the outline's shape id, by a level's `key`, the start and the end typed for that level, each
   * optional and never both missing. It says nothing of which levels are cleared: that stays `levels`. Never empty. Since version 19.
   */
  levelCuts?: Record<string, Record<string, LevelEnds>>;
  /**
   * Of a chamfer: by shape id, the bevel's width typed for an edge, mm seen from above, in place of the part's; kept to the
   * thousandth, more than 0. Not for a rounded edge. A bevel typed wider than the part's is asked for, and no cut into the part.
   * Never empty. Since version 15.
   */
  widths?: Record<string, number>;
  /** By shape id: where its cut started and ended when the step was last generated, mm below the surface, the stock's thickness for a cut right through, or the depth typed past it. */
  built?: Record<string, [number, number]>;
  /** As `built`, of each level a Pocket on a part's outline cleared: by outline id, by level key, `[start, end]`. Since version 19. */
  builtLevels?: Record<string, Record<string, [number, number]>>;
  /** The stock's thickness, mm, when `built` was written: what tells, with it, whether an old cut went right through. */
  builtStock?: number;
  /**
   * Of a Pocket on a part's outline: present, also as `{}`, where it clears down to the part, level by level, in place of its flat
   * levels alone; `leave`, `levels` and `depths` are kept and not used while it is there. Not for a Contour, a chamfer or a drilling.
   * With `rest` ("only what is left") it clears, at each level, only what the steps before it left there. Since version 18.
   */
  toModel?: ToModel;
}

/** The start and the end typed for a level of a part's outline (`FromModel.levelCuts`), mm below the stock's top. */
export interface LevelEnds {
  start?: number;
  depth?: number;
}

/** How a Pocket clears down to the part (`FromModel.toModel`). Depths are mm below the stock's surface. */
export interface ToModel {
  /** Material left on the part, sideways and above, mm, 0 to 10. Absent: 0. */
  allowance?: number;
  /** Where the levels begin: the material above it is taken to be gone. 0 to 100000. Absent: 0. */
  start?: number;
  /** The greatest depth: no level lies below it, though the part does. More than `start`, at most 100000. Absent: as deep as the part goes. */
  deepest?: number;
}

/** Where a step cuts one of its shapes, mm below the stock's surface. */
export interface ShapeCut {
  shape: number;
  start: number;
  /** Null where it has no depth of its own: a cut right through the stock, and a chamfer on drawn shapes, which its bit gives. Null alone does not say that a cut goes through: `through` does. */
  depth: number | null;
  /** What says that the cut goes right through the stock: `throughCut` past its bottom where `depth` is null, else to `depth`, a depth typed at or past the stock's thickness. */
  through: boolean;
  /** Which side of the shape's outline the tool runs on, for a step to which it matters. */
  side?: Side;
  /** For a chamfer: how wide its bevel is seen from above; of a plain edge rounded by a corner-rounding bit, the bit's radius. */
  width?: number;
  /**
   * Of a part's plain edge in a chamfer tied to the model: whose its `width` is. "row": typed for it (`fromModel.widths`); "step": the
   * task's own `width`, where none is typed; "bit": a corner-rounding bit's radius, which it is rounded to, any width typed unused.
   * Missing for every other shape.
   */
  widthFrom?: "row" | "step" | "bit";
  /**
   * Of a chamfer's edge tied to the model that takes a width, bevelled or plain: the most its width may be typed, mm to the thousandth,
   * its foot no lower than the stock's bottom and no wider than the stock (`heights::widest_typed`). Missing for a rounded edge, for a
   * plain edge while a corner-rounding bit is chosen, and for other steps.
   */
  widest?: number;
  /** Of a shape of a step tied to the model that has nothing to cut, why, in words. The step leaves it out with a warning. */
  nothingToCut?: string;
  /**
   * Of a step tied to the model: what a Generate records of this cut in `fromModel.built`, its start and end mm below the surface,
   * the stock's thickness for a cut right through; null where there is nothing to cut. Slice 3.8; missing from a core before it.
   */
  recorded?: [number, number] | null;
  /** The pair `built` held, where it differs from `recorded` by more than a thousandth: what the step cut when it was last generated. */
  was?: [number, number];
  /** Where there is a `was`: the old cut went right through the stock as it was then. Missing for false. */
  wasThrough?: boolean;
  /** Where the old cut went right through: how far past the stock's bottom it went, mm, to a depth typed. Missing for none past it. */
  wasPast?: number;
  /** Of a shape with a depth typed for it (`fromModel.depths`), whose `depth` is that depth: what the part alone cuts of it. */
  part?: PartCut;
  /**
   * Of a Pocket on a part's outline: how each level it clears is cut, in the order the outline keeps them, for those with a key;
   * missing for an outline without keys and for a step with `toModel`. `start` and `depth` of the shape are then from where the
   * highest starts to where the deepest ends.
   */
  levels?: LevelCut[];
  /** Where the cut ends, mm below the surface: a cut right through as the part has it `throughCut` past the bottom. Of a step tied to the model; missing for a cut with no depth of its own. */
  end?: number;
  /** Of a shape with a depth typed: where the part alone ends its cut, as `end` says it. */
  partEnd?: number;
}

/** What the part alone cuts of a shape or a level that has a start or a depth typed: the row's cut with nothing typed. */
export interface PartCut {
  start: number;
  depth: number | null;
  through: boolean;
  nothing?: boolean;
}

/** How a Pocket cuts one level of a part's outline (`ShapeCut.levels`). Depths are mm below the stock's surface. */
export interface LevelCut {
  key: string;
  /** What the level is called, from the core's own rule: "A", "B", ... after "Top", the part's own top; "Top 2" where another is a top too. */
  letter: string;
  start: number;
  /** Where it ends, a cut right through included (`through`). */
  depth: number;
  through: boolean;
  /** Why nothing of it is cut. */
  nothingToCut?: string;
  /** Where a start or a depth is typed for it: what the part alone would cut. */
  part?: PartCut;
  /** What a Generate records of it in `fromModel.builtLevels`; null where there is nothing to cut. */
  recorded: [number, number] | null;
  /** What `builtLevels` held of it, where that differs from `recorded`. */
  was?: [number, number];
  /** Where there is a `was`: the old cut went right through. */
  wasThrough?: true;
}

/** The wood that stands over a shape or a level before its step cuts, mm below the surface, larger is deeper (`stepWood`). */
export interface WoodAt {
  /** The highest wood over it before the step. */
  over: number;
  /** The wood a bit's reach is measured from there, as the build measures it, the step's own earlier bands counted. */
  reachFrom: number;
}

/** What `stepWood` answers for a tied pocket, contour or drilling: null where the stock cannot be worked out. */
export interface StepWood {
  /** By shape id. */
  shapes: Record<string, WoodAt>;
  /** By outline id, by level key. */
  levels: Record<string, Record<string, WoodAt>>;
  /** Of a line across the stock, where one was asked for: the wood's heights at even places from its first point to its last. */
  line?: { length: number; wood: number[] };
  /** The steps whose cuts lowered the wood there, by name. */
  after: string[];
}

/** The shapes cleared to a flat floor. */
/** The shape of the path a tool clears an area along: rings that follow its outline, or straight passes side to side. */
export type Pattern = "offset" | "raster";
/** Which way side-to-side passes run: along the longer side of the area, along X (left and right) or along Y (to and from the front). */
export type PassDirection = "longer" | "x" | "y";

export interface PocketOp {
  type: "pocket";
  depth: number;
  /** How deep the clearing starts, where the material above is gone already. Absent means at the surface. */
  startDepth?: number;
  pattern: Pattern;
  /** Which way side-to-side passes run, in each shape. Absent: along its longer side. */
  direction?: PassDirection;
  /** End mills, in the order they are used. */
  clearingToolIds: string[];
  /** Tied to the model: each shape cleared from its top to its floor. Absent for a pocket cut to its own numbers. */
  fromModel?: FromModel;
  /** Clear only what the stock still holds over the shapes, down to the depth, when the list gets to the step. Absent (never written when off): clear all of it. */
  rest?: boolean;
}

/** An area milled flat: the whole stock when the step has no shapes, else the rectangle around the shapes grown by the margin. */
export interface FacingOp {
  type: "facing";
  /** Material standing above the stock's surface that is milled away first, such as a plug's backer. */
  above: number;
  /** Take that height from the list instead: how far what was glued in before this facing, where it cuts, stands above the surface. `above` is then not used. */
  aboveAuto?: boolean;
  /** How far below the stock's surface the area ends up. Less than 0: that far above it. Never less than `-above`. */
  depth: number;
  /** How deep the first pass starts, where the material above, over the area, is gone already. Absent means at the surface, or on the material above it. Not with material above the surface. */
  startDepth?: number;
  /** How far beyond the rectangle around the chosen shapes the area reaches. */
  margin: number;
  /** Take the margin from the inlays instead: the widest plug margin of the inlays the shapes belong to. `margin` is used while they belong to none with a plug. */
  marginAuto?: boolean;
  pattern: Pattern;
  /** Which way side-to-side passes run. Absent: along the longer side of the area. */
  direction?: PassDirection;
  /** Where the tool stops at the edge of the area: inside it, its centre on the edge, or its centre past it by `stopPast`. Absent: on the edge. */
  stop?: FacingStop;
  /** How far past the edge the tool's centre goes, mm, with `stop` past: more than 0, at most 50. Absent: 0. */
  stopPast?: number;
  toolId: string | null;
}

/** Where a facing's tool stops at the edge of its area: its edge on the area's edge, its centre on it, or its centre past it. */
export type FacingStop = "inside" | "edge" | "past";

/** A cut along the outlines of the shapes. */
export interface ContourOp {
  type: "contour";
  side: Side;
  /** How deep the cut goes; null for right through the stock. */
  depth: number | null;
  /** How deep the cut starts, where the material above is gone already. Absent means at the surface. */
  startDepth?: number;
  tabs: boolean;
  /** How the tabs are set (`TabsBy`). Absent: "spacing". */
  tabsBy?: TabsBy;
  /** Tabs put where they are wanted, the only tabs with `tabsBy` "hand". Left out while empty; kept, and not used, otherwise. */
  tabsAt?: TabAt[];
  /** Stretches of outline kept free of worked-out tabs, with `tabsBy` "spacing". Left out while empty; kept, and not used, by hand. */
  tabsFree?: TabFree[];
  toolId: string | null;
  /** Tied to the model: each shape cut round from its top to its floor, on the side the shape gives. Absent for a contour cut to its own numbers. */
  fromModel?: FromModel;
}

/** The top edge along the outlines of the shapes, bevelled with a V-bit or rounded over with a corner-rounding bit. */
export interface ChamferOp {
  type: "chamfer";
  /** Where the material has been cut away. */
  side: "outside" | "inside";
  /** Width of the bevel, seen from above. A corner-rounding bit cuts its own radius instead. */
  width: number;
  /** How deep the edge lies, where the material above it is gone already. Absent means the top edge of the stock. */
  startDepth?: number;
  /** How far beyond its tip flat a V-bit's axis is kept from the edge, so that the tip runs in the air. Absent: 0.2 mm. Not used with a corner-rounding bit. */
  tipClearance?: number;
  /** The V-bit or corner-rounding bit. */
  toolId: string | null;
  /** Tied to the model: each edge shaped at its own height, width and side. Absent for a chamfer cut to its own numbers. */
  fromModel?: FromModel;
}

/** A hole drilled at the centre of each shape, as wide as the drill. */
export interface DrillOp {
  type: "drill";
  /** How deep the hole goes; null for right through the stock, far enough for the hole to be full width at the bottom. */
  depth: number | null;
  /** What `depth` is the depth of: the drill's point (absent), or the hole at its full width, with the point going on below. Nothing to a hole right through, or to an end mill. */
  depthOf?: "point" | "full_width";
  /** How deep the holes start, where the material above is gone already. Absent means at the surface. */
  startDepth?: number;
  /** How long the tool waits out of the hole after each lift between two pecks, whole seconds, at most 30. Absent: no wait. */
  pause?: number;
  /** The drill, or a flat end mill plunged straight down for a hole with a flat floor. */
  toolId: string | null;
  /** Tied to the model: each hole from its top to its floor, or to its point. Absent for a drilling cut to its own numbers. */
  fromModel?: FromModel;
}

/** A part's slopes and curves gone over with a ball end mill, down to the part. The stepover is not kept: it follows from the ridge and the ball. */
export interface FinishOp {
  type: "finish";
  /** Which way the passes side by side run, where a face is gentle. */
  along: "x" | "y";
  /** How high a ridge may stand between two passes, mm, more than 0. */
  ridge: number;
  /** Goes over everything inside its shapes, flat floors and upright walls too. */
  everything: boolean;
  /** The ball end mill. */
  toolId: string | null;
  /** Always `{ toModel: {} }` in a step the page writes: such a step is always tied to the model and goes down to the part. */
  fromModel?: FromModel;
}

/** A line of a table of threads: the name it is known by, the major diameter, the pitch and the usual drill for its hole, mm. */
export interface ThreadLine {
  name: string;
  diameter: number;
  pitch: number;
  drill: number;
}

/** The standards the tables are of. */
export type ThreadStandard = "metricCoarse" | "metricFine" | "unc" | "unf";

/** What a thread is, worked out from its width and pitch (`threadNumbers`), mm. */
export interface ThreadFacts {
  /** What it is called: its table's name, else "M4.2×0.6". */
  name: string;
  /** A line of a table is this thread. */
  fromTable: boolean;
  /** The smallest bore: the minor diameter. */
  minor: number;
  /** The largest bore the thread's class allows, 6H or 2B, or one worked out alike for a pitch of no standard; null for none known. */
  largest: number | null;
  /** How deep the thread is in the radius. */
  depth: number;
  /** The usual drill for the hole. */
  drill: number;
  /** The flat at the bottom of the groove: the widest a tooth's point may have. */
  rootFlat: number;
}

/** One pass of a thread mill round a hole. */
export interface ThreadPass {
  /** The radius the tool's centre runs on. */
  radius: number;
  /** How far out the teeth reach: the radius and the cutter's own. */
  reach: number;
  /** The feed at the centre, mm/min; null while the tool's row gives none. */
  feed: number | null;
  /** The last pass run once more. */
  again: boolean;
}

/** The circle of a thread mill's last pass, and what was done about the flanks a round cutter thins, mm. */
export interface ThreadCircle {
  radius: number;
  before: number;
  reach: number;
  loss: number;
  takenBack: number;
  leftAcross: number;
  leftAlong: number;
  warns: boolean;
}

/** A thread mill in a thread: the circle and passes it runs, or why it can run none. */
export type ThreadCutter = { error: "toothTooFlat"; finest: number } | { error: "tooWide" } | { circle: ThreadCircle; teethFeed: number | null; passes: ThreadPass[] };

/** What the thread step's panel shows before anything is built. */
export interface ThreadNumbers {
  thread: ThreadFacts;
  /** The drilled hole's width: the step's, else the thread's usual drill. */
  hole: number;
  cutter: ThreadCutter | null;
}

/** What `threadNumbers` is asked. */
export interface ThreadAsk {
  diameter: number;
  pitch: number;
  looser: number;
  hole: number | null;
  passes: number;
  spring: boolean;
  cutter: { diameter: number; tipFlat?: number; threadDiameter?: number; feed?: number } | null;
}

/** Which way a screw turns in. */
export type Hand = "right" | "left";

/** A screw thread milled in the hole at the centre of each shape, with a thread mill going round the wall one pitch to a turn. Lengths mm. */
export interface ThreadOp {
  type: "thread";
  /** The thread's outer (major) diameter, from a table or typed. */
  diameter: number;
  /** mm from one turn to the next. */
  pitch: number;
  hand: Hand;
  /** How far below the start the tool's end goes; null for right through the stock. */
  depth: number | null;
  /** How deep the holes start, where the material above is gone already. 0 at the surface. */
  startDepth: number;
  /** How wide the hole was drilled; null for the thread's usual drill. */
  hole: number | null;
  /** The holes were made outside the app: the stock is not asked whether they are there. */
  holesThere: boolean;
  /** Passes in the radius; null for the tool's cutting row's, else 2. */
  passes: number | null;
  /** The last pass is run again. */
  spring: boolean;
  /** Added to the thread's diameter, to tune the fit: the last pass goes out by half of it. */
  looser: number;
  /** The thread mill. */
  toolId: string | null;
  /** Tied to the part's holes: each as wide as the part has it, from where its material begins; depth, startDepth and hole are then not used. Absent for a thread cut to its own numbers. */
  fromModel?: FromModel;
}

/** A step done by hand, with no file: the plug or the inserts of an inlay glued into its pocket. */
export interface GlueStep {
  type: "glue";
  /** The id of the step whose plug or inserts are glued in. */
  inlayId: string;
}

/** A step done by hand, with no file: the backer of a glued-in plug sawn off. */
export interface SawStep {
  type: "saw";
  /** The id of the step whose plug is sawn off. */
  inlayId: string;
  /** How far above the stock's surface the saw leaves the plug standing, mm. */
  leave: number;
}

/** The machine's axis a move of a turn is about: X to the right, Y to the back, Z up. */
export type TurnAxis = "x" | "y" | "z";

/** One move of a turn by hand, as the file writes it: about the machine's axis as the material lies when it is made, right-handed, by 90, 180 or 270 degrees. */
export interface TurnMove {
  about: TurnAxis;
  angle: 90 | 180 | 270;
}

/**
 * A step done by hand, with no file: the material is turned to another way it lies (version 24). One move is `about` and `angle`, as
 * a turn over always was (about X or Y by 180); more is `moves`, done in order, never beside `about` or `angle`. How the material
 * lies after it is the core's to say (`StepSide`), not read from these.
 */
export interface TurnStep {
  type: "turn";
  /** One move: the line the material turns about. Not with `moves`. */
  about?: TurnAxis;
  /** One move: degrees, 90, 180 or 270. Not with `moves`. */
  angle?: number;
  /** Two moves, or more: each as the material lies when it is made. Not with `about` or `angle`. */
  moves?: TurnMove[];
  /**
   * A turn on the 4th axis (version 25), made by the machine inside a file: the angle the bar is turned to, degrees from how it
   * first lay, whatever turns stand above. Any angle; none of 0, 90, 180 and 270 is a slant. Never with `about`, `angle` or `moves`; only where the stock is held
   * on the axis, where a turn by hand is refused.
   */
  to?: number;
}

/** A part's outline turned with flat end mills, the bar turning as they cut (version 31). Its panel adds it. Lengths mm. */
export interface LatheStep {
  type: "lathe";
  /** The placed part's id among the drawing's models. */
  model: number;
  /** Where the stretch begins and ends, from the part's low end, the one towards the chuck. Absent for the part's own end. */
  from?: number;
  to?: number;
  /** Flat end mills, in the order they are used. */
  clearingToolIds: string[];
  /** Left for the finish, on radii and on shoulders. */
  allowance: number;
  /** The most the finish leaves standing on a cone or a dome. */
  ridge: number;
  /** The faces it cuts, the bar turned only as far as they need (version 33). Absent for all round. */
  faces?: LatheFaces;
}

/** The picked faces of a lathe profile. */
export interface LatheFaces {
  /** Along the bar, held still for each line, or round it, the bar rocking under the mill. */
  moves: "along" | "round";
  picked: PickedFace[];
}

/** A picked face: its run of the triangles of the body placed, and that run's area, mm², and middle in the axes of the file, at the size the part is placed at. */
export interface PickedFace {
  first: number;
  count: number;
  area: number;
  middle: [number, number, number];
}

/** Picked grooves of a part, cut while the bar turns (version 34). Its panel adds it. */
export interface GroovesStep {
  type: "grooves";
  /** The placed part's id among the drawing's models. */
  model: number;
  /** A point of the middle of each groove, in the axes of the model's file, at the size the part is placed at. */
  picked: [number, number, number][];
  /** Flat end mills, ball end mills and V-bits, in the order they are used. */
  clearingToolIds: string[];
  /** The most that may stand between ways side by side, mm. */
  ridge: number;
  /** Whether the last pass of each way is run twice. */
  twice?: boolean;
}

/** The grooves of a part on the 4th axis (`modelGrooves`). Lengths mm. */
export interface GrooveList {
  grooves: {
    /** A point of its middle: what a step's `picked` holds of it. */
    at: [number, number, number];
    /** Where it lies along the bar, from the part's low end. */
    from: number;
    to: number;
    length: number;
    width: number;
    depth: number;
    /** The number of its kind, from 0: any grooves of one number are cut in one step. */
    alike: number;
  }[];
  /** For each triangle the groove it is of, counted from 1, or 0 for none. */
  of: number[];
  /** The hollows that are not cut. */
  cannot: { from: number; to: number; why: string }[];
  /** The threads drawn on the part. */
  threads: DrawnThread[];
}

/** A thread drawn on a part, as `modelGrooves` lists it. Lengths mm. */
export interface DrawnThread {
  /** What a thread step's `drawn` holds of it; the point of any of its grooves picks it too. */
  at: [number, number, number];
  /** Its grooves in the list, from 0: one for each start. */
  grooves: number[];
  /** Where its crests begin and end, from the part's low end. */
  from: number;
  to: number;
  lead: number;
  pitch: number;
  starts: number;
  hand: Hand;
  /** How thick it is at the root and at the crest. */
  root: number;
  crest: number;
  /** The table's thread that it is, as "M6×1", or null. */
  name: string | null;
}

/** An outside thread cut while the bar turns: by its numbers on a peg, or as drawn on the part (version 36). Its panel adds it. */
export interface BarThreadStep {
  type: "bar_thread";
  /** The placed part's id among the drawing's models. */
  model: number;
  /** The drawn thread that is cut, by a point of one of its grooves; left out where it is cut by its numbers. */
  drawn?: [number, number, number];
  /** Where it begins and ends, mm from the part's low end; left out until a peg is picked or the two are typed. */
  from?: number;
  to?: number;
  diameter: number;
  pitch: number;
  hand: Hand;
  /** Grooves side by side, 1 to 8. */
  starts: number;
  fit: "as_bought" | "exact";
  /** How much thinner it is cut besides, mm across. */
  thinner: number;
  /** A V cutter. */
  toolId: string | null;
  /** The most that may stand between passes side by side, mm. */
  ridge: number;
  twice?: boolean;
}

/** The pegs of a part that a thread by its numbers may go on (`modelPegs`). Lengths mm. */
export interface PegList {
  pegs: Peg[];
  /** For each triangle its peg, counted from 1, or 0 for none. */
  of: number[];
}

export interface Peg {
  /** From the part's low end, what a step's `from` and `to` hold. */
  from: number;
  to: number;
  across: number;
  /** Of each table that has one, the thread it may be for. */
  threads: { standard: ThreadStandard; name: string; diameter: number; pitch: number }[];
}

/** What a thread on the bar's step comes to as it stands (`barThreadFacts`); unknown is null. Places from the part's low end, mm. */
export interface BarThreadFacts {
  numbers: { pitch: number; starts: number; lead: number; hand: Hand; root: number; pitchDiameter: number; wideAtRoot: number; wideAtSkin: number | null } | null;
  peg: { from: number; to: number; across: number } | null;
  v: { root: number; down: [number, number] | null; whole: [number, number] | null } | null;
  /** For each groove, the last one run twice counted once. */
  passes: number | null;
  depths: number | null;
  /** Why what is null is null, in the step's words. */
  why: string[];
  /** What the file will warn of the peg and of the root, known before it is built. */
  warnings: string[];
}

/** A part cut off the bar at one of its ends, the bar turning as the mill cuts (version 31). Its panel adds it. */
export interface PartOffStep {
  type: "part_off";
  /** The placed part's id among the drawing's models. */
  model: number;
  /** A flat end mill. */
  toolId: string | null;
  /** How thick the bar is left at the part's end face, mm. 0 is right through; at the far end also below 0, to -1: the tip that far past the axis. */
  neck: number;
  /** The end it is at (version 35). Absent for the one by the chuck. */
  end?: "far";
}

/** The face of the material, as it first lay, that is up as a step is cut, or that a shape is of: the six faces. */
export type Face = "top" | "bottom" | "front" | "back" | "left" | "right";

/**
 * What no side of a list with a turn reaches of a part (`modelUnreached`): faces of the part that a tool straight down cannot touch
 * from any face that comes up, largest first.
 */
export interface Unreached {
  /** The part's id among the drawing's models. */
  model: number;
  /** The faces of the material the part was asked from, the face first up first. */
  from: Face[];
  /** Whether each entry is a face of the part's file (`face` is its index among them) or, without faces, a patch of triangles joined along their edges. */
  byFaces: boolean;
  faces: UnreachedFace[];
  /** The area of all of them, mm². */
  area: number;
}

/** A face of a part, or a patch of its triangles, that no side reaches all of. */
export interface UnreachedFace {
  /** The face's index among the part's faces as its file gives them. Missing for a patch of triangles. */
  face?: number;
  /** The area not reached, mm². */
  area: number;
  /** The centre of what is not reached, in the stock as the material first lay, mm. */
  at: [number, number];
  /** How high what is not reached lies above the bottom as the material first lay: its lowest and its highest, mm. */
  low: number;
  high: number;
}

/** One move of a turn as the core says it: as the file writes it, and in the operator's words ("Tip it away: the front edge comes up."). */
export interface MoveSaid {
  about: TurnAxis;
  angle: 90 | 180 | 270;
  words: string;
}

/** Which side of the material a step is cut from, as the core counts them (`stepSides`), and how the material lies there. */
export interface StepSide {
  stepId: string;
  /** The side's number: the turns that count at or above the step, plus one. 1, 2, then 3 after a second turn. */
  side: number;
  /** What the core calls it: "side 2". */
  sideName: string;
  /** The face of the material, as it first lay, that is up. Null at a slant (the bar on the 4th axis at none of 0, 90, 180, 270), where none is. */
  face: Face | null;
  /** The face up and the face at the front, as the material first lay. Missing from an older core. */
  up?: Face | null;
  front?: Face | null;
  /** How many turns that count stand at or above the step: 0 before the first. */
  stretch: number;
  /** How the material lies in words against how it first lay; null for the first lie. */
  lie: string | null;
  /** The rotation of the first lie into this one, row by row: a direction v of the first lie is rotation x v. Whole numbers but at a slant. */
  rotation: number[][];
  /** How large the material is as it lies: width, depth and thickness, mm. Missing from an older core. */
  size?: [number, number, number];
  /** Of a turn alone: the turn in words, "turned over about Y". */
  turn?: string;
  /** Of a turn alone: its fewest moves in order, each with its words; empty for a turn of no change. */
  moves?: MoveSaid[];
  /** Of a turn alone: where the material ends up, "Up: the front edge. At the front: the face first underneath." */
  ends?: string;
  /** On the 4th axis alone, the next three. The angle the bar is at as the step is cut, degrees, 0 up to 360; of a turn, once it is done. */
  angle?: number;
  /** True for a turn on the axis, which the machine makes inside a file: not done by hand, and it cuts nothing. */
  turnsOnAxis?: boolean;
  /** Of a turn on the axis: the angle it turns to, suppressed or not. */
  turnsTo?: number;
}

/** The page of a face of the material (`facePage`): the top and the bottom have the drawing's; an edge has the material stood on it, seen from above. */
export interface FacePage {
  face: Face;
  width: number;
  depth: number;
  thickness: number;
  /** The lie whose page it is, row by row. */
  rotation: number[][];
}

/** The nearest face of the material to a direction, and the turn by hand that brings it up (`nearestFace`). */
export interface Nearest {
  face: Face;
  /** How far the direction is off the face, degrees; 0 for a face square to the material. */
  degreesOff: number;
  /** The turn that brings the face up from the lie given; null where it is up already. */
  turn: { moves: MoveSaid[]; ends: string } | null;
}

/** What places the heights of the stock seen from a face at a point of the list (`seenFrom`); the heights come with it. */
export interface SeenFrom {
  face: Face;
  /** "above": the view of the face, seen with it up; "below": the underside as the face up sees it. */
  from: "above" | "below";
  nx: number;
  ny: number;
  cell: number;
  /** Where the first cell begins, [x, y] mm, as the material lies so. */
  start: [number, number];
  /** How thick the material is so, mm. */
  thickness: number;
  /** The lie the heights are in, row by row. */
  rotation: number[][];
}

/** What places the heights of the bar seen turned to an angle (`seenAtAngle`): as `SeenFrom`, the angle in place of the face. */
export type SeenAtAngle = Omit<SeenFrom, "face" | "from"> & { angle: number; from: "above" };

/** The page of the bar turned to an angle (`anglePage`): as `FacePage`, the angle in place of the face. */
export type AnglePage = Omit<FacePage, "face"> & { angle: number };

/**
 * The angle that brings a direction straight up (`angleBringingUp`), `there` where the bar lies so already; or, where the direction
 * leans along the bar, why none does, in words, the angle that comes nearest and how far off level the face then stays, degrees.
 */
export type BroughtUp = { angle: number; there: boolean } | { refused: string; nearest: number; degreesOff: number };

/** An inlay proper: a pocket in the stock and the plug or insert that fills it. */
export type TrueInlay = VcarveInlay | FlatInlay;
/** A plain operation on the stock: one file, no second part. */
export type Operation = PocketOp | FacingOp | ContourOp | ChamferOp | DrillOp | ThreadOp | FinishOp;
/** What a step does to the stock. The name is from when the app made inlays only. */
export type Task = TrueInlay | Operation | GlueStep | SawStep | TurnStep | LatheStep | PartOffStep | GroovesStep | BarThreadStep;
export type StepType = Task["type"];

/** The numbers of a tool's cutting row that one step changes. A number left out is the row's own. Lengths mm, feeds mm/min. */
export interface CutOverride {
  rpm?: number;
  feed?: number;
  plunge?: number;
  stepover?: number;
  stepdown?: number;
}

export interface Step {
  id: string;
  name: string;
  /** For an inlay: the material of its plug or insert. Any other step cuts the stock, in the stock's material. */
  material: Material;
  regionIds: number[];
  /** The colour of the inlay's material in the app's pictures, as #rrggbb. */
  color?: string;
  /** Clearances and tabs for this inlay's files. An inlay from an older file has none and uses the project's. */
  setup?: Setup;
  /** The end mill that cuts a plug out of its board. Without one, the largest of the inlay's end mills that reaches through. */
  cutOutToolId?: string;
  /** By tool id: the toolpath profile whose cutting row the tool runs in this step. A tool without an entry runs its plain row. */
  rowProfiles?: Record<string, string>;
  /** By tool id: the numbers of the tool's cutting row that this step changes. Cutting a plug out of its board runs the plain row as it is. */
  cutOverrides?: Record<string, CutOverride>;
  /** Left out of the stock's files and of taking the stock through the list, while it keeps its place and its settings. An inlay's plug or inserts are not made either, and its steps done by hand are left out with it. */
  suppressed?: boolean;
  task: Task;
}

/** The machine the files are for: the limits they are checked against. */
export interface Machine {
  name: string;
  /** Lowest spindle speed the feeds model suggests, rpm. */
  minRpm: number;
  /** Top spindle speed, rpm. The feeds model runs woods and plastics at it. */
  maxRpm: number;
  /** Rapid speed, mm/min, for time estimates. */
  rapidRate: number;
  /** How far the tool can move in X and Y. */
  travel: [number, number];
  /** Number of the first tool in a file. */
  firstTool: number;
  /** Time one tool change takes, seconds, for the time estimates. 0 or absent leaves tool changes out of them. */
  toolChangeSeconds?: number;
  /** The collet and what is round it, as wide as this, mm. Until it is set, files do not say how far a bit must stick out on the bed; on the 4th axis 16 is read. */
  holderDiameter?: number;
  /** How tall the holder is, mm. Absent: 20 on the 4th axis. */
  holderHeight?: number;
  /** The housing above the collet, as wide as this, mm. Absent: as wide as the collet on the bed, and by its sides' defaults on the 4th axis. */
  spindleDiameter?: number;
  /** How far the spindle's housing reaches from the tool's middle along X, seen from the front of the machine, mm: to the left, where the
   *  first chuck is, and to the right, where the far end is. Read on the 4th axis alone. Absent: half of spindleDiameter, and where that is
   *  not typed either the Carvera Air's housing, as measured on one machine. */
  spindleLeft?: number;
  spindleRight?: number;
  /** The least of a bit that must be inside the collet, mm. */
  minGrip?: number;
  /** The sizes of the 4th-axis module. Missing where none is typed. */
  axis?: MachineAxis;
}

/** How far one bit must stick out of the holder for a file, once the machine's holder is set. */
export interface StickOut {
  /** The bit's number in the file. */
  number: number;
  toolId: string;
  name: string;
  /** The least, mm, with the bit's cutting edges kept out of the holder; null where nothing sets it. */
  least: number | null;
  /** The most, mm; null where nothing sets it. */
  most: number | null;
  /** The line put among what to do before a run, or null. */
  said: string | null;
  /** False where no seating of the bit works: `said` is then null, and the numbers need not cross. */
  fits: boolean;
}

/** Clearances and tabs: how the files of an inlay are cut. */
export interface Setup {
  /** Height above the board at which the tool travels between cuts. */
  safeHeight: number;
  /** Height above already-cut material at which the plunge feed takes over. */
  plungeClearance: number;
  /** How far past the bottom of its board a part is cut. */
  throughCut: number;
  tabWidth: number;
  tabSpacing: number;
  /** Never more than half the board. */
  tabThickness: number;
  /** Board left around a plug that is cut out of it, beyond the width of the cut. */
  cutOutBorder: number;
  /** How steeply an end mill goes down into material along its path, in degrees from level. 0 plunges straight down. */
  rampAngle: number;
  /** Each file ramps at the angle of the material it cuts (the project's `rampAngles`); a material with none ramps at `rampAngle`. False: `rampAngle` everywhere. */
  rampByMaterial: boolean;
  /** An end mill that goes down into an area it clears goes down round a helix where there is room, at the ramp angle, and ramps along a line where there is not. Off when missing; never written when off. */
  helix?: boolean;
  /** Material left on walls while clearing or cutting out, and taken off in one light pass at the end. 0 leaves none. */
  finishAllowance: number;
  /** Loose inserts cut out by a longer end mill than the pocket's smallest: how much further than the pocket is deep the smaller ones cut the end that goes into it. */
  insertFitExtra: number;
}

/** What the 4th axis module has at the bar's far end: its tailstock, a second chuck like the first, or nothing. */
export type FarEnd = "tailstock" | "chuck" | "none";

/**
 * A jaw of the chucks, alike on both, as a staircase (`machine.axis.jaws`, version 28): its steps from the long end, the one that stands
 * furthest out of the chuck's face. `wide` is along the jaw, towards the axis as it is mounted, `out` how far the step stands out of the
 * chuck's face, less for each step than for the one before, and `thick` how thick the jaw is across. Two to four steps, mm.
 */
export interface ChuckJaws {
  steps: { wide: number; out: number }[];
  thick: number;
}

/** Which face of the jaws grips a bar: `tip`, the long end, the usual way in; or reversed a riser, `inner` the one nearest the short end. */
export type HeldOn = "tip" | "inner" | "outer" | "outermost";

/** A stretch the jaws sweep, mm from their tips back towards the chuck; `to` null for what stands behind them, which has no end. */
export interface JawStretch {
  from: number;
  to: number | null;
  /** From the axis to the jaw's corner. */
  radius: number;
}

/** One of the jaw's steps as it stands on the bar, for a picture: along the bar from the jaws' tips back, and from the axis, mm. One wholly past the axis has both at 0. */
export interface JawStep {
  from: number;
  to: number;
  inner: number;
  outer: number;
}

/** How the machine's jaws stand on the project's bar (`jawsOnBar`). */
export interface JawsOnBar {
  heldOn: HeldOn;
  /** The faces the jaw has, typed or by default. */
  faces: HeldOn[];
  /** The face a bar newly put on the axis starts on: the page and stock_set take it. */
  startsOn: HeldOn;
  /** What a caliper should read across the jaws at each stretch from the tips back, mm; null for a face the jaw does not have, and with no drawing. */
  readings: number[] | null;
  /** How far from the axis the face that holds the bar stands, mm; null as `readings` is. */
  gripsAt: number | null;
  /** Half of how far across the bar is where the jaws grip it, mm; null as `readings` is. */
  gripped: number | null;
  /** A jaw's steps from its long end, as they stand on the bar; null as `readings` is. */
  steps: JawStep[] | null;
  /** The most of the bar the jaws let in from their tips, mm, reversed; null the usual way in. */
  mostIn: number | null;
  /** The line where the bar is outside what the face can hold; null where it is not. It refuses nothing. */
  rangeWarning: string | null;
  chuck: JawStretch[] | null;
  /** Null where the bar is in no second chuck. */
  secondChuck: JawStretch[] | null;
}

/** What is asked of how deep a bit reaches along the bar (`reachOnBar`). Lengths are mm. */
export interface ReachAsk {
  /** The id of one of the project's tools, or a tool itself. */
  tool: string | Tool;
  /** How far it sticks out of the collet; else as far as a file on this bar lets it at the most, which is what its steps are refused by. */
  stickOut?: number;
  /** What the bar is turned to, degrees from how it first lay; else 0. */
  angle?: number;
  /** The step's safe height; else the project's. */
  safeHeight?: number;
  /** How deep the step goes at a time, where it changes the tool's row; else the deepest row for the bar's material. Only for an end mill wider than the collet. */
  pass?: number;
  spots?: ReachSpot[];
  /** The id of a drilling: its holes are answered (`holes`), with this tool. */
  holesOf?: string;
}

/** A cut as a shape of a step has it: from where to where the tool's middle goes along the bar, and how deep. */
export interface ReachSpot {
  from: number;
  /** Else `from`. */
  to?: number;
  /** And across it, from the front of the page the bar is cut on there; else the bar's middle, with the material beside it as high as the bar is anywhere, which asks the most. */
  across?: [number, number];
  depth: number;
  /** The cut goes right through the bar there: a drill is not refused for being deeper than the bar. */
  through?: boolean;
}

/** A stretch along the bar in which a bit reaches as deep all over: X of the tool's middle from the jaws' tips. */
export interface ReachStretch {
  from: number;
  to: number;
  /** How far below the top of the bar as it lies the collet and the housing let the tip go: never past the axis, 0 where the bit reaches none of the bar, null where no tool goes. Not how deep the tool cuts. */
  deepest: number | null;
  /** How deep the tool cuts there: `deepest`, or no more than its cutting edges are long, where that is known. */
  cuts: number | null;
  /** What `cuts` ends at. */
  boundBy: "axis" | "collet" | "housing" | "cuttingLength" | "shank" | null;
  /** How far the bit must stick out to reach the axis here; null where no tool goes. */
  toTheAxis: number | null;
  /** The line where no tool goes. */
  why: string | null;
}

/** What a `ReachSpot` asks. */
export interface AtReachSpot {
  /** How far the bit must stick out; null where no tool goes. */
  stickOut: number | null;
  /** The lines a step that makes the cut is refused in for how deep it goes and what it comes too near, with the bit as long as it is; empty where it is not. */
  refused: string[];
  /** The lines are of the collet, the housing or the shank against the bar itself: so where no step before cut the bar there. */
  uncutBar: boolean;
}

/** A hole of a drilling on the bar, the core's own, with what it asks as a spot does. */
export interface ReachHole extends AtReachSpot {
  shape: number;
  /** Where its middle is along the bar, and across it, from the front of the page the bar is cut on at the step. */
  from: number;
  across: number;
  /** How deep the tool's tip goes, a drill's point in it. */
  depth: number;
  through: boolean;
}

/** How deep a bit reaches along the bar (`reachOnBar`), mm. */
export interface BarReach {
  /** Why no step is cut on the bar at all, and that the bit cannot stick out so far; null where neither is so. */
  refused: string | null;
  /** How deep the axis is below the top of the bar as it lies. */
  axisDepth: number;
  /** How far the bit sticks out here (as near to what was asked as it can), and the least and the most any file on this bar lets it; each null where nothing says it. */
  stickOut: number | null;
  least: number | null;
  most: number | null;
  /** How far it must stick out to reach the axis everywhere a tool may go. */
  toTheAxis: number | null;
  /** How deep the tool's cutting edges let it cut from the top of the bar; null where it is not known. */
  cuttingLength: number | null;
  /** From the first chuck's jaws' tips to what holds the far end, or to the bar's free end; empty where they cannot be told. */
  stretches: ReachStretch[];
  /** For each of the asked `spots`. */
  spots: AtReachSpot[];
  /** With `holesOf`: a hole for each of the step's shapes that has one, and the lines where they cannot be said. */
  holes?: ReachHole[];
  holesRefused?: string[];
}

/** What is asked of a bar's clearances (`clearancesOnBar`), each as in `ReachAsk`. With no tool: the bar alone. */
export interface ClearancesAsk extends Pick<ReachAsk, "stickOut" | "angle" | "safeHeight" | "pass"> {
  tool?: ReachAsk["tool"];
}

/** From where to where along the bar, mm from the first chuck's jaws' tips. */
export interface AlongBar {
  from: number;
  to: number;
}

/** Where a bit never cuts along the bar and where a part fits (`clearancesOnBar`), mm. It only shows: it refuses nothing. */
export interface BarClearances {
  /** Why no step is cut on the bar at all, all the rest then being empty; or that the bit cannot stick out as far as asked, or not at all. */
  refused: string | null;
  /** Null while no step is cut on the bar, as with its length not said. */
  length: number | null;
  /** What holds the far end. At "none" nothing is in the way: `middle` and `part` end there with the bar, and no ring is to be drawn. */
  farEnd: FarEnd;
  /** Where the middle of the bit may be; with no bit, the ring that holds for every one. Null where it has no place. */
  middle: AlongBar | null;
  /** What the bit's edge never reaches: one stretch at each held end, or all of a bar too short for the bit. Empty with no bit. */
  neverCut: AlongBar[];
  /** Where a part whose ends are cut round fits: beside each is free the most a step of the project cuts there with the bit. Null with no bit, and where `noPart` says why. */
  part: AlongBar | null;
  noPart: string | null;
  /** The least the bit cuts anywhere it may go along the bar, from the top of the bar as it lies, and what that ends at. Null with no bit, and where it has no place. */
  depth: { cuts: number; boundBy: NonNullable<ReachStretch["boundBy"]> } | null;
  /** The same for each stretch the bit's edge reaches, one after the other. Empty where `depth` is null. */
  depths: (AlongBar & NonNullable<BarClearances["depth"]>)[];
}

/** The section of a bar on the 4th axis. */
export type BarShape = "rectangular" | "round";

/**
 * The sizes of the machine's 4th-axis module (`machine.axis`, version 25), each left out for the Carvera Air's default: the jaws'
 * face, the tailstock, the jaws and the back as measured on one machine, the rest not measured. Lengths mm.
 */
export interface MachineAxis {
  /** How far the face of the chuck's jaws stands from X0. */
  jawsFace?: number;
  /** The circle the chuck sweeps as it turns with its jaws set on the bar. The default is the chuck's body alone: no step is cut on the axis without this where `jaws` is "none". */
  chuckDiameter?: number;
  /** How wide the tailstock's body is. */
  tailstockDiameter?: number;
  /** What the module has at the bar's far end. Missing: a tailstock. */
  farEnd?: FarEnd;
  /** The circle a second chuck sweeps with its jaws set on the bar. Missing: taken as the first chuck's, and no step is cut in one without this where `jaws` is "none". */
  farChuckDiameter?: number;
  /** The chucks' jaws, step by step, or "none" for chucks that have none, whose sweep is then to be typed (version 29). Missing: the Carvera Air's. */
  jaws?: ChuckJaws | "none";
  /** The nearest and the furthest a jaw's inner end comes to the axis, mm. Missing: not known, and nothing is warned of. */
  jawsFrom?: number;
  jawsTo?: number;
  /** The longest bar the module takes. */
  longestBar?: number;
  /** The widest circle a bar may sweep as it turns with no warning. It refuses nothing. */
  widestBar?: number;
  /** How much is kept between the tool, collet or housing and a chuck or the tailstock. */
  clearance?: number;
  /** The sign of the A that brings the back face up: 1 where that is A90, -1 where it is A-90. */
  aSign?: 1 | -1;
  /** How fast A turns, degrees a minute. */
  turnRate?: number;
  /** The machine's own Y behind the module, -1000 to 0, mm. */
  backY?: number;
}

/** A size of the module as the core reads it: `typed` false for the default. */
export interface ModuleSize<T = number> {
  value: T;
  typed: boolean;
}

/** How the project's material is held (`materialHeld`). All but `held`, `module` and `collet` are there on the axis alone. */
export interface MaterialHeld {
  held: "bed" | "axis";
  bar?: BarShape;
  /** How far across a round bar is, mm; null for a rectangular one, and with no drawing. */
  diameter?: number | null;
  /** How far across the circle is that the bar sweeps as it turns, mm; null with no drawing. */
  sweptDiameter?: number | null;
  /** The material between the jaws (to the tailstock, or out of the jaws), mm from the first jaws' tips; null with no drawing. */
  length?: number | null;
  /** How long it is is still to be said: `length` is then the page's alone, and no step is cut. */
  lengthNotSaid?: boolean;
  /** What the far end was set up on, whatever the machine has there now (`module.farEnd`); null where it is free. */
  farEnd?: "tailstock" | "chuck" | null;
  /** How far the bar goes on in each chuck's jaws, mm, to draw its grey ends: no part of the stock. Null where in no such chuck, or not known. */
  jawsGrip?: { chuck: number | null; secondChuck: number | null } | null;
  /** The line where the bar sweeps more than `module.widestBar`; null where it does not. It refuses nothing. */
  swingWarning?: string | null;
  /**
   * The places no tool goes, cylinders about the axis, mm. A chuck is as wide as its jaws' furthest corner sweeps on this bar, where it
   * has any and that is more than what is typed of the chuck. `reachesTo` is its jaws' tips, X 0. The tailstock's `beginsAt` and the
   * second chuck's are the bar's `length`, null while that is not said.
   */
  noToolGoes?: {
    chuck: { diameter: number; reachesTo: number };
    tailstock: { diameter: number; beginsAt: number | null } | null;
    secondChuck: { diameter: number; beginsAt: number | null } | null;
    clearance: number;
  };
  /** The module's sizes, on the bed too, being the machine's. `jaws.value` is null only where the machine says "none", `typed` then true. */
  module: {
    jawsFace: ModuleSize;
    chuckDiameter: ModuleSize;
    tailstockDiameter: ModuleSize;
    farEnd: ModuleSize<FarEnd>;
    farChuckDiameter: ModuleSize;
    jaws: ModuleSize<ChuckJaws | null>;
    jawsFrom: ModuleSize<number | null>;
    jawsTo: ModuleSize<number | null>;
    longestBar: ModuleSize;
    widestBar: ModuleSize;
    clearance: ModuleSize;
    aSign: ModuleSize<1 | -1>;
    turnRate: ModuleSize;
    backY: ModuleSize;
  };
  /** The collet as a bar on the axis is held against it (`holderDiameter`, `holderHeight`), or its default: on the bed those not typed are not known. */
  collet?: { diameter: ModuleSize; height: ModuleSize };
}

export interface Project {
  id: string;
  name: string;
  design: Design | null;
  steps: Step[];
  /** Copies of the tools the steps use, and of those that keep a number. */
  tools: Tool[];
  /** By tool id: the number the tool goes by in every file of the project. */
  toolNumbers?: Record<string, number>;
  /** By material: copies of the tool library's ramp angles for the materials the project cuts, so it opens the same anywhere. */
  rampAngles?: Record<Material, number>;
  /** Made with the built-in ramp angles in force: `rampAngles` then holds an angle for each material the project cuts that has one. Older projects have not, and a material without an angle of the user's ramps at the setup's. */
  rampDefaults?: boolean;
  /** Copies of the toolpath profiles the steps' row choices name. */
  profiles?: Profile[];
  /** The stock: the board the pockets and other operations are cut into. Its outline is the design's page. */
  base: {
    thickness: number;
    material: Material;
    color?: string;
    origin?: { x?: "left" | "middle" | "right"; y?: "bottom" | "middle" | "top"; z?: "top" | "bed" };
    /** How it is held (version 25): `axis`, a bar on the 4th axis, lying along X, its length the page's width, the material between the jaws, from X 0 at the first jaws' tips. Missing (or `bed`): on the bed. */
    held?: "bed" | "axis";
    /** Of a bar: `round`, its diameter the `thickness` and its page as deep. Missing: rectangular. */
    bar?: BarShape;
    /** Of a bar (version 32): what its far end was set up on, the machine's tailstock or a second chuck. Missing: it is free. */
    farEnd?: "tailstock" | "chuck";
    /** Of a bar: how long it is between the jaws is still to be said, and no step is cut. Missing: said. */
    lengthNotSaid?: true;
    /** Of a bar: the face of the chucks' jaws that holds it (version 28). Missing: `tip`. */
    heldOn?: HeldOn;
  };
  /** A copy of the machine set under Tools and settings. */
  machine: Machine;
  /** For inlays without clearances and tabs of their own. */
  setup: Setup;
  /** How the stock is checked against the parts of the 3D models: missing, or without `smallest`, for the usual (`smallestSaid`). */
  check?: { smallest?: number };
}

export interface ImportReport {
  /** Kinds of thing in the file that were not read, by the file's own names. */
  unsupported: string[];
  /** DXF: the unit the drawing was in, when it was not millimetres. */
  unitNote: string | null;
  openOutlines: number;
  /** SVG: the names of the layers that were hidden in the drawing, and so were not read. */
  hiddenLayers: string[];
  hasText: boolean;
  images: number;
  specks: number;
  /** With open outlines: a larger gap, mm, that ends would be joined across to close more of them. */
  joinable: { gap: number; closes: number } | null;
  /** Ends were joined across gaps up to this, mm, when it was more than the usual 0.01 mm. */
  joinedAt: number | null;
}

export interface SvgImport {
  design: Design;
  report: ImportReport;
}

export interface BuildStats {
  lines: number;
  /** Total length of cutting moves, mm. */
  cuttingLength: number;
  /** Estimated running time without tool changes, minutes. */
  minutes: number;
  /** Tool names in the order they are loaded. */
  tools: string[];
  /** How many times a tool is put in the spindle. */
  toolChanges: number;
  /** What the tool changes add, minutes, by the machine's time for one. 0 when it gives none. */
  toolChangeMinutes: number;
  /** What each tool does, in the order they are loaded. */
  /** `toolId`: the id of the project's tool it is; of two that are the same bit under one number, the first used. */
  /** `shank`: where the tool widens above its flutes, `from` mm above its tip, to a shank wider than it cuts. Missing where it does not, and from an older core. */
  perTool: { number: number; toolId: string; name: string; cuttingLength: number; minutes: number; profile: ToolProfile; shank?: { from: number; diameter: number } }[];
}

/**
 * A tool's shape, turned around its axis: its underside is flat out to
 * `tipRadius`, then rises at `slope` (height per mm of radius) out to `radius`.
 * With `round` above 0 it rises along a quarter circle of that radius instead.
 */
export interface ToolProfile {
  radius: number;
  tipRadius: number;
  slope: number;
  round: number;
  /** The radius of the ball at the tip, where the tool has one (a ball end mill); absent for 0. */
  ball?: number;
}

/** The two halves of an inlay; each has its own board and file. */
export type Part = "pocket" | "plug";

export interface Built {
  part: Part;
  /** How far each bit must stick out of the holder. Present only once the machine's holder diameter is set. */
  stickOut?: StickOut[];
  /** The board the part is cut from, mm. */
  stock: { width: number; height: number; thickness: number; through: number };
  /** Flat inlays: the outline both parts are cut to before the allowance, on the base board. */
  cuttable: [number, number][][];
  /** Flat inlays: how insert and pocket go together. Lengths in mm, areas in mm². */
  flatFit: {
    gapMin: number;
    gapMax: number;
    interferenceArea: number;
    proud: number;
    removedArea: number;
    addedArea: number;
    /** The parts follow the drawing: what is left out and added is too little to say. */
    asDrawn: boolean;
    /** The insert overlaps the base board: it will not go in. */
    interferes: boolean;
  } | null;
  /** A plug cut out of a larger board: the plug on that board, as x0 y0 x1 y1. */
  piece: [number, number, number, number] | null;
  /** Width of the cut that frees that plug. */
  cutWidth: number | null;
  /** The extent of the shapes on the part's board, as x0 y0 x1 y1. */
  shapes: [number, number, number, number] | null;
  /** Stretches of the design, as placed on the base board, too narrow for the plug to seat. */
  narrow: [[number, number], [number, number]][];
  /** Each tab the file leaves, in the drawing's board coordinates, also for inserts cut on their own board. Missing from an older core: none. */
  tabs?: BuiltTab[];
  fileName: string;
  gcode: string;
  /**
   * Why no file's text is given out, one line of the core's: `gcode` is then empty. Of a file on the 4th axis with no A, which finds
   * nothing to cut. Missing otherwise.
   */
  notGivenOut?: string;
  stats: BuildStats;
  /** What to do before the file is run: each one thing to do, said first. */
  before: string[];
  /** What is worth checking before the file is run: where what it cuts may not be what was drawn or meant. */
  warnings: string[];
  /** What the file does as it was asked to, worth knowing but asking for nothing. */
  notes: string[];
  /** Of a lathe profile or a parting off: where more than the part is left on it, in order along the part. Missing where there is none. */
  leftStanding?: LeftStanding[];
  /** Of a parting off: how the part hangs on the bar once it is done; of a joined file, one a part. Missing where there is none. */
  parted?: Parted[];
  /** Of a step that turns the bar in its cuts: how fast the material furthest out goes in its slowest cut, as a share of its row's feed. Null of every other. */
  slowest?: number | null;
  /** Of a lathe profile on picked faces: how far the bar turns over the faces of each place it is cut at, degrees; 0 where it is held still. Missing of every other. */
  barTurns?: number[];
}

/** How a part hangs on the bar after its parting off. `neck` is mm across, 0 where the part is free; `at` mm along the bar from the jaws' tips. */
export interface Parted {
  model: number;
  neck: number;
  at: number;
  /** At which of the part's ends; absent for the one by the chuck. */
  end?: "far";
}

/** A place of a turned part where material is left on it. Lengths mm, `from` and `to` from the part's low end. */
export interface LeftStanding {
  from: number;
  to: number;
  /** The most left there, out from the axis. */
  deep: number;
  /** It lies between two walls: a groove too narrow for the mills. */
  groove: boolean;
  /** The neck of a parting off, or the stem of a profile, covers the part there. Missing where neither does. */
  neck?: boolean;
}

/** How a simulated plug sits in its simulated pocket. Lengths in mm. */
export interface FitReport {
  /** Height of the plug blank's face relative to the base board's surface at rest. */
  restingSeat: number;
  intendedSeat: number;
  /** How much higher than designed the plug rests. */
  proud: number;
  firstContact: [number, number];
  /** Pressed to the designed height: deepest overlap and its area in mm². */
  pressOverlap: number;
  pressOverlapArea: number;
  glueGapMin: number | null;
  glueGapMean: number | null;
  /** Share of the bearing wall the plug touches, 0 to 1. */
  wallContact: number;
  wallGapMax: number;
  /** Visible gaps in the finished face: area in mm² and widest in mm. */
  voidArea: number;
  voidWidth: number;
  trimDepth: number;
}

/** Both parts of a V-carve inlay simulated and fitted, over the base board's grid. */
export interface FitCheck {
  report: FitReport;
  /** What the report's numbers come to, as the core judges them. */
  verdict: {
    seat: "seated" | "pressed" | "no";
    gaps: "none" | "hairlines" | "visible";
    /** The plug rests at its designed depth. */
    atDepth: boolean;
    /** Nothing is in the way of pressing the plug to its designed depth. */
    clear: boolean;
    /** Seated, with hairlines at most. */
    good: boolean;
  };
  cell: number;
  nx: number;
  ny: number;
  /** Simulation problems found in the two files. */
  problems: number;
  /** Space between pocket and plug per cell; NaN where no plug lies over the board. */
  gap: Float32Array;
  /** Underside of the resting plug per cell, in the base board's Z; NaN where none. */
  plugUnder: Float32Array;
  /** Finished face per cell: 0 base board, 1 plug, 2 gap. */
  face: Uint8Array;
  /** The simulated base board per cell. */
  base: Float32Array;
}

/** A built G-code file together with the simulation of that file. */
/** One trip of a chamfer's bit along the outline (`ops::chamfer` in the core). */
export interface EdgePass {
  /** How far the bit's axis is from the edge, mm: beside it, where the material is gone, when positive; over the material when negative. */
  aside: number;
  /** How deep the tip goes, mm. */
  depth: number;
  /** The material it takes, in section, mm². */
  area: number;
}

/** How a chamfer's edge is cut, pass by pass, in the order they run. */
export interface EdgePlan {
  passes: EdgePass[];
  /** 1 when every pass runs on the track beside the edge; more when the bevel is cut in layers. */
  layers: number;
  /** The row's stepdown, and the groove one stepdown deep that no pass takes more than, mm². */
  stepdown: number;
  groove: number;
  /** How far the shaped edge reaches into the material and down the wall, mm. */
  across: number;
  down: number;
  /** The widest bevel the bit cuts from one track, mm; null for a corner-rounding bit. */
  oneTrack: number | null;
  /** The section's surface after each pass: depths of `columns + 1` points spread evenly over `across`, from the edge in. */
  surfaces: number[][];
  columns: number;
}

/** What the simulation found wrong in a file: the line it is at, what it says, and of what kind. */
/** `not-flat`: material stands above the face a turn puts down, said on the turn (line 0). `glued-in`: a cut from one side reaches a piece glued in from another. `turning`: a cut made while the 4th axis turns was given to a flat stock, a fault of the app's own. `to-axis`: a tool goes to the axis or past it, or a step leaves the bar cut through. `thin-neck`: a neck on a bar that turns stands thinner than it was asked for. */
export type ProblemKind = "rapid" | "bottom" | "flutes" | "shank" | "no-tool" | "stick-out" | "not-flat" | "glued-in" | "locator" | "turning" | "to-axis" | "thin-neck";

/** Where a rapid move went through material: its two ends, mm from the board's lower-left corner and below its top face (z up, 0 at the top). */
export interface RapidAt {
  from: [number, number, number];
  to: [number, number, number];
  /** The file's tool number, T. */
  tool: number;
  /** Where the bit went deepest into material: mm from the board's lower-left corner. */
  x: number;
  y: number;
  /** How high the material stood there before the move, and how low the bit came: heights, mm, 0 at the board's top, negative below. */
  stood: number;
  bit: number;
}

/** One problem the simulation found. `at` is there for a rapid move through material only. */
export interface SimProblem {
  line: number;
  message: string;
  kind: ProblemKind;
  at?: RapidAt;
}

export interface PocketPreview {
  built: Built;
  /**
   * The step was shown on the stock as the list has it, a step of the list turning the bar in its cuts: the problems, checks and
   * heights are the list's for this step, not those of the file simulated by itself.
   */
  fromList?: boolean;
  /** With `fromList`: the step's `against`, as the list's step has it. */
  against?: StepAgainst[];
  /** With `fromList`: the bar seen round after the step. Missing for a flat above the first step that turns it. */
  round?: import("../model/roundBar").RoundBar;
  /** Problems found while simulating, each with its G-code line. */
  problems: SimProblem[];
  /** What is worth checking that the simulation found, apart from the file's own warnings: the pieces it cuts free. Missing from a core older than it. */
  checks?: string[];
  /** Height-map cell size, mm. */
  cell: number;
  /** The cell the stock was cut on, mm, as `StockTimeline.simulatedCell`: with `fromList` the heights are thinned and `cell` is larger. Missing from a core older than it. */
  simulatedCell?: number;
  nx: number;
  ny: number;
  /** Where the first cell begins, [x, y] mm: cell i, j lies from x + i · cell, y + j · cell. [0, 0] where missing. */
  start?: [number, number];
  /** Stock height per cell (0 is the uncut top), row by row from Y = 0. */
  heights: Float32Array;
  /** Tool path: x0 y0 z0 x1 y1 z1 rapid tool line, per straight piece, in the order they are cut. */
  path: Float32Array;
  /**
   * How far the bar is turned at the start and at the end of each piece of `path`, degrees: two numbers a piece, in its order. The
   * machine's sign is not in them, and at 90 the back face is up. They wind on past one turn, below 0 too, and go back by whole turns where the file
   * calls them off. Missing for a step that does not turn the bar in its cuts or between them, and from an older core.
   */
  turned?: Float32Array;
}

/** One entry of the list, as it went when the stock was taken through the list. */
export interface TimelineStep {
  stepId: string;
  /** Done by hand: there is no file. */
  byHand: boolean;
  /** The file the step is cut by: an index into the timeline's `files`. */
  file: number | null;
  /** Problems found while cutting the stock as the steps before left it. */
  problems: SimProblem[];
  /** Why the step could not be done. The stock is then left as it was. */
  errors: string[];
  /**
   * Whether the step counts as having cut, by the core's one rule: it has a file, no error and no problem. The stock is cut with a
   * file that has a problem too, and that does not count. Missing from a core older than it, and then not known.
   */
  countsAsCut?: boolean;
  /** Things worth checking about how the step went, among them the pieces it cuts free of the stock. */
  warnings: string[];
  /** A glue-up: where the part rests, how much higher that is than designed, and how far it stands above the surface, mm. */
  seat: { height: number; proud: number; above: number } | null;
  /** A facing that takes the material above the surface from the list: the height its file was given, as measured on the stock, mm. */
  startsAbove: number | null;
  /** Minutes of the step's cutting moves. Missing from a core before the rest-clearing slice. */
  feedMinutes?: number;
  /** Minutes of cutting moves that removed nothing, the material being gone already. Missing from a core before the rest-clearing slice. */
  airMinutes?: number;
  /** Of a pocket that clears only what is left: ids of the steps above it that could not be made. Omitted when there are none. */
  restWithout?: string[];
  /** Left out: it has no file and leaves the stock as it was. */
  suppressed: boolean;
  /** What the step comes to when cut on its own: its time and its tools. Null when it is done by hand or cannot be made. */
  stats: BuildStats | null;
  /** The step's stretch of its file as a tool path, as in a preview, with the file's lines and tool numbers. Empty without a file. */
  path: Float32Array;
  /**
   * How far the bar is turned at the start and at the end of each piece of `path`, degrees: two numbers a piece, in its order. The
   * machine's sign is not in them, and at 90 the back face is up. They wind on past one turn, below 0 too, and go back by whole turns where the file
   * calls them off. Missing for a step that does not turn the bar in its cuts or between them, and from an older core.
   */
  turned?: Float32Array;
  /** The step is tied to the model: what it cuts into a part is a check among its warnings. Missing from an older core. */
  tied?: boolean;
  /** Each part checked, in the order of the drawing's models: what the stock holds over it after this step, and what this step cut into it. Missing from an older core. */
  against?: StepAgainst[];
  /** The side the step is cut from and how the material lies, as `stepSides` says it. Missing from an older core. */
  side?: StepSide | null;
  /** In a list with a turn: this step stops short of another side's cut. Its warnings say so too. */
  shortOf?: ShortOf;
  /** In such a list, of a step with tabs: how many stand whole after the last step. */
  tabsHeld?: TabsHeld;
}

/** A difference between the stock and a part over some of its cells. Lengths mm, area mm², `at` in the drawing's millimetres, origin lower left. */
export interface Found {
  /** How high material stands over the part at most, or how deep a cut goes into it. */
  most: number;
  /** The centre of a cell where it is most: of the cells within a hair of the most, the one nearest their middle. Rounded to a hundredth, `most` to a ten-thousandth. */
  at: [number, number];
  /** The area where it is the smallest difference said or more, counted from 0.00001 mm under it. */
  area: number;
  cells: number;
}

/** What the stock holds over a part: material left over its level faces, over its sloped or curved ones, and the most it is cut into. Null where nothing comes to the smallest difference said. */
export interface Compared {
  left: Found | null;
  leftSloped: Found | null;
  cutInto: Found | null;
}

/** One part checked, after one step. */
export interface StepAgainst {
  /** The part's id among the drawing's models. */
  model: number;
  held: Compared;
  /** What the step took of the part itself: from where the stock stood before it, or the part's lowest, down to where it stands, held at the part's bottom. Null for a step done by hand, and for one that turned the bar in its cuts. */
  cutInto: Found | null;
  /** The same of a step that turned the bar in its cuts. Missing from every other. */
  cutRound?: CutRound;
  /** Of such a step: its cuts were not held against the part, whose lines round the bar were not at hand. Nothing was looked for, so a missing `cutRound` is then no word that it took nothing. */
  notCheckedRound?: true;
}

/** A cut into a part while the bar turned: how deep at most towards the axis (mm), where that is, mm along the bar from its low end and degrees round it, and how much of the part's surface is cut into (mm²). */
export interface CutRound {
  most: number;
  along: number;
  round: number;
  area: number;
}

/** Material left on a part, seen round the bar: how thick at most (mm), where that is, mm along the bar from its low end and degrees round it, over how much of the part's surface (mm²) and how much there is of it (mm³). */
export interface LeftRound {
  most: number;
  along: number;
  round: number;
  area: number;
  volume: number;
}

/** A part of the drawing's models as the whole list leaves it. */
export interface PartChecked {
  model: number;
  name: string;
  /** Why it is not checked, in words. Null for a part that is checked. */
  unchecked: string | null;
  /** And as a kind: its file is not here, its map could not be made (with the core's reason), there was no room, or it is higher than the stock. Missing from an older core. */
  why?: "notHere" | { noMap: string } | "noRoom" | "tooHigh" | null;
  /** How many cells of the stock's grid hold it: 0 for a part with nothing to compare. */
  cells: number;
  /** What the stock holds over it at the end of the list. */
  end: Compared;
  /** The worst any step tied to the model ever took of it, the worst any Facing did (`faced`: a fault as a tied step's is, though a Facing is tied to nothing) and the worst any other drawn step did, each with the step: as it was taken, though filled again since. What is cut into it at the end is `end.cutInto`. `faced` is missing where no Facing cut into it, and from an older core. */
  tied: (Found & { stepId: string }) | null;
  faced?: (Found & { stepId: string }) | null;
  drawn: (Found & { stepId: string }) | null;
  /** The same of the steps that turned the bar in their cuts, which `tied` and `drawn` say nothing of. Missing where none cut into it. */
  tiedRound?: CutRound & { stepId: string };
  drawnRound?: CutRound & { stepId: string };
  /** The ids of such steps whose cuts were not held against the part (`notCheckedRound`): the two above say nothing of them. Missing where all were. */
  notCheckedRoundSteps?: string[];
  /** Once a step turned the bar in its cuts: what stands on the part at the end of the list, seen round. Of the part's own length alone, so no neck, stem or rest of the bar past its ends. `overOutline`: further out than the part reaches anywhere round it there, which turning leaves. `forOtherSteps`: under that, on a flat or in a hole, which no turning takes: no fault. Each missing where nothing comes to the smallest difference said. */
  leftRound?: { overOutline?: LeftRound; forOtherSteps?: LeftRound };
  /** The step that cut it loose, right through all round, the middle of the piece's box and its area, mm²: the last of the list to do so. Null where none did; missing from an older core. */
  cutLoose?: { stepId: string; at: [number, number]; area: number } | null;
  /** Where material is left on its level faces at the end of the list. Missing from an older core. */
  places?: Places;
  /** How far each of its shapes in the drawing is cut at the end of the list, in the order of the drawing's regions: its areas that are not lost; a lost shape is cut by nothing and left out. Missing from an older core. */
  shapes?: ShapeJudged[];
  /** In a list with a turn that counts only: the part as each side of the list cuts it. */
  sides?: SideChecked[];
  /** In such a list: what stands between two sides' cuts at the part, where anything does. */
  leftBetween?: LeftBetween;
  /** In such a list: what still joins the part to the rest of the stock after the last step. */
  stillJoined?: StillJoined;
  /** What is not said of the part where the material stood on an edge, each in one short line. */
  notSaid?: string[];
  /** The sides, by number, whose cuts were not checked against the part: those the material stood on an edge on and a step cut on, where the part as that edge sees it was not at hand, to the end of the list. A fact, not a warning. */
  notCheckedOn?: number[];
  /** Why what is left between the sides, what still joins and the tabs held are not said: the material ends on an edge, or ("hasSlant") the list turns the bar to a slant or cuts while it turns, as its line in `notSaid` says. A fact, not a warning. */
  betweenUnsaid?: "endsOnEdge" | "hasSlant";
}

/** A part as one side of a list that turns the material cuts it. */
export interface SideChecked {
  side: number;
  /** The core's name for it: "side 2". */
  sideName: string;
  /** Null on a side at a slant, which then says its angle. */
  face: Face | null;
  angle?: number;
  /** The worst any step of this side tied to the model took of the part, the worst any Facing of it did (`faced`, a fault; missing where none) and the worst any other drawn step of it did. */
  tied: (Found & { stepId: string }) | null;
  faced?: (Found & { stepId: string }) | null;
  drawn: (Found & { stepId: string }) | null;
  /** On the last side of each face: what the stock holds over the part seen from that face at the end, and where material is left on its level faces. */
  end?: Compared;
  places?: Places;
  /** The material stood on an edge on this side, a step cut on it and the part as that edge sees it was not at hand: what it cut is not checked against the part, so the fields above are empty because nothing was looked for. */
  notChecked?: boolean;
}

/** The later step that cut at a place left between two sides: how far short it stops, and the depth from its own face that would meet. */
export interface LastCut {
  stepId: string;
  side: number;
  shortBy: number;
  /** How far `shortBy` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  meets: number;
}

/** One place left between two sides. */
export interface WebPlace {
  thickest: number;
  /** Where an end of it is a cut from an edge, the least of what is left at it: the one to read there. Left out of a place between two faces, where `thickest` is read. */
  thinnest?: number;
  /** Beside `thinnest`, where `thickest` stands, and how far it is said to. Left out of a place between two faces; `thickestSaidTo` also where it is exact there. */
  thickestAt?: [number, number];
  thickestSaidTo?: number;
  /** How far the one to read is said to, mm: a cell for each end of it read from a cut on an edge. Left out where it is exact. */
  saidTo?: number;
  /** At a cell of it what is left is no more than what that cell is said to: perhaps cut through. Left out where it is not. */
  perhapsCutThrough?: boolean;
  /** The face's cut has broken into the edge's cut beside it: what is left here stands beside an opening, and has no `lastCut`, no step being told of it. Left out where it has not. */
  brokenIntoBeside?: boolean;
  at: [number, number];
  area: number;
  cells: number;
  between: [number, number];
  lastCut?: LastCut | null;
}

/** What stands between two sides' cuts at a part, joining it to the stock. */
export interface LeftBetween {
  places: number;
  /** The thickest over all the places; `thickestSaidTo`, `at`, `between` and `lastCut` are of where it stands. */
  thickest: number;
  /** How far `thickest` is said to, mm, where an end of it is a cut from an edge. Left out where it is exact. */
  thickestSaidTo?: number;
  /** The least of what stands at the places an end of which is a cut from an edge, said beside `thickest`. Left out where every place is between two faces. */
  thinnest?: number;
  /** How far `thinnest` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  /** Any of its places is perhaps cut through. Left out where none is. */
  perhapsCutThrough?: boolean;
  /** Where `thinnest` stands. */
  thinnestAt?: [number, number];
  at: [number, number];
  area: number;
  between: [number, number];
  lastCut?: LastCut | null;
  largest: WebPlace[];
}

/** One place where material runs from a part to the rest of the stock; a tab also says what became of it. */
export interface Joint {
  kind: "tab" | "other";
  at: [number, number];
  length: number;
  thickest: number;
  thinnest: number;
  /** How far `thinnest` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  /** How far `thickest` is said to, mm. Left out where it is exact. */
  thickestSaidTo?: number;
  /** The thickness it holds by (`thickest`) is no more than what that is said to: perhaps cut through. Left out where it is not. */
  perhapsCutThrough?: boolean;
  stepId?: string;
  asCut?: number;
  left?: number;
  /** Of a tab: how far `left` is said to, mm. Left out where it is exact. */
  leftSaidTo?: number;
  cutIntoFrom?: number;
  cutIntoBy?: string;
}

/** What still joins a part after the last step: the places, the first at most 12 (`list`), with how many more there are. */
export interface StillJoined {
  places: number;
  tabs: number;
  others: number;
  thinnest: number | null;
  /** How far `thinnest` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  list: Joint[];
  more: number;
}

/** Of a step that stops short of another side's cut. */
export interface ShortOf {
  fromSide: number;
  places: number;
  shortBy: number;
  /** How far `shortBy` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  meets: number;
  at: [number, number];
}

/** A tab cut into by another step: what it was as cut, and what is left (null where nothing). */
export interface TabCut {
  at: [number, number];
  asCut: number;
  left: number | null;
  /** How far `left` is said to, mm. Left out where it is exact. */
  saidTo?: number;
  /** The thickness is no more than what it is said to: perhaps cut through. Left out where it is not. */
  perhapsCutThrough?: boolean;
  side?: number;
  stepId?: string;
}

/** Of a step with tabs, at the end of a list that turns the material. */
export interface TabsHeld {
  tabs: number;
  whole: number;
  gone: number;
  cutInto: TabCut[];
  more: number;
}

/** Material left on a part's level faces that hangs together, side to side. */
export interface Place {
  /** The most material left in it, mm. */
  most: number;
  /** The centre of its cell nearest its middle, in the drawing's millimetres. */
  at: [number, number];
  /** mm²: short of the ring of cells along a floor's walls, which the nine-cell rule says nothing of. */
  area: number;
  cells: number;
  /** The shape whose own floor its middle lies on, by its id among the drawing's regions; null where none. Missing from an older core. */
  shape?: number | null;
}

/** The places material is left on a part's level faces: the largest, at most 12, the largest first; how many there are in all and the area of all, mm². Material on sloped faces is `end.leftSloped`, not among them. */
export interface Places {
  largest: Place[];
  count: number;
  area: number;
}

/**
 * How far a shape of a part is cut at the end of the list. "cut": but for what a round bit leaves within 2 mm of its outline; of
 * a wall, nothing that reaches across the cut holds it, it is free. "inPart": some of it, or material left on most of it but lower than
 * the whole height there was to cut; of a wall, held in places. "notCut": material stands at 90% of the height there was to cut or
 * more on 75% of it or more, untouched or nearly; of a wall, held all along. "noCells": it has no cell of its own on the stock's
 * grid, and is none of the three.
 */
export type Verdict = "cut" | "inPart" | "notCut" | "noCells";

/** One shape of a part in the drawing, as the stock at the end of the list leaves it. */
export interface ShapeJudged {
  /** The shape's id among the drawing's regions, and its kind. */
  shape: number;
  kind: FeatureKind;
  verdict: Verdict;
  /** The cells it is judged by: an area's own floor, a blind hole's bottom or cone, an edge's or a surface's own cells, or of a wall (the outline, a way through, a hole right through) the second and third cell out from it on its open side; a way through too narrow for those, its own cells. */
  cells: number;
  /** The share of those cells material stands on, 0 to 1: material left over the part, or beside a wall material not down to the part's bottom. */
  share: number;
  /** That share of its cells farther than 2 mm from its outline, where it has any. Null of a wall. */
  shareInside: number | null;
  /** The share of its cells where the material stands at about the whole height there was to cut, 90% of it or more. Null of a wall. Missing from an older core. */
  shareWhole?: number | null;
  /** The most material left on its cells, mm. Null of a wall and of a shape without cells. */
  most: number | null;
  /** The most on those farther than 2 mm from its outline, where it has any: the corners a round bit leaves aside. Null otherwise. Missing from an older core. */
  mostInside?: number | null;
  /** Of a wall judged by the material beside it: where the part is held. Null otherwise. */
  wall: Wall | null;
}

/**
 * A wall judged by the material beside it: in how many places the part is held, by standing material that goes across the cut to farther
 * than 2 mm from the part; the length held and the wall's length, mm, the length being its outline's on the stock. `standing`: how
 * high the material stands where it holds, mm above the part's bottom, 0 where free. `at`: the middle of each place, at most 12. Those
 * two are missing from an older core.
 */
export interface Wall {
  places: number;
  held: number;
  length: number;
  standing?: number;
  at?: [number, number][];
}

/** Where two checked parts both hold cells: the parts by their ids, the area, mm², and the cell nearest the middle of them. */
export interface Overlap {
  models: [number, number];
  area: number;
  at: [number, number];
  cells: number;
}


/** One file for the stock: the entries of the list from one step done by hand to the next. */
export interface StockFile {
  /** The ids of its entries, in the order they are cut. */
  stepIds: string[];
  /** The file. Null when nothing of it could be made. */
  built: Built | null;
  /** Every one of its entries is in the file. One that lacks an entry is not a file to cut with. */
  complete: boolean;
  /** Why the file could not be put together. */
  errors: string[];
  /** Problems found while it cut the stock as the steps before left it. */
  problems: SimProblem[];
}

/** The stock taken through every inlay and operation, in the order of the list. */
export interface StockTimeline {
  /** The grid the snapshots are on. */
  cell: number;
  nx: number;
  ny: number;
  /** The cell size the steps were simulated at, mm. */
  simulatedCell: number;
  thickness: number;
  /** The ids of the inlays glued in, in the order of their glue-ups. */
  glued: string[];
  /** The smallest difference from a part that is said, mm. Missing from an older core. */
  smallest?: number;
  /** Each of the drawing's models as the list leaves it. Missing from an older core. */
  models?: PartChecked[];
  /** Where two checked parts both hold cells. Missing from an older core. */
  overlaps?: Overlap[];
  /** The files for the stock, in the order they are run. */
  files: StockFile[];
  /** The plug or insert file of every inlay, in the order of the list: each is cut from a board of its own. */
  parts: {
    stepId: string;
    built: Built | null;
    errors: string[];
    problems: SimProblem[];
    /** What is worth checking that the simulation on its own board found: the pieces it cuts free. Missing from a core older than it. */
    checks?: string[];
  }[];
  steps: TimelineStep[];
  /** The fresh stock, then the stock after each step: height per cell, and whose material it is in (0 the stock, else a number into `glued`, from 1). Where a cell is in glued-in material, `unders` has the height of that material's underside and `floors` the surface it was put on; NaN elsewhere. */
  snapshots: {
    heights: Float32Array;
    owners: Uint8Array;
    unders: Float32Array;
    floors: Float32Array;
    /**
     * The difference from the parts checked, thinned as `heights`: per cell the worst of its block, positive for material left and
     * negative for a cut into a part, mm, NaN off the parts and where nothing is said; and per cell the bits of `AGAINST_BITS` (model/maps.ts).
     * Empty where no part is checked; missing from an older core.
     */
    against?: Float32Array;
    againstKinds?: Uint8Array;
    /**
     * After a turn: per cell of the same grid, the underside as the side up sees it, mm, `-thickness` where the face underneath is
     * uncut; a cell whose height is at or below it is open. Empty before the first turn and in a list with none; missing from an older core.
     */
    underside?: Float32Array;
    /**
     * Where the grid's first cell begins, [x, y] mm, as the material lies: [0, 0] but after a turn that reverses an axis of a
     * material whose size is not a whole number of cells, where it is under half a cell either way. Missing from an older core.
     */
    start?: [number, number];
    /**
     * This snapshot's own grid and thickness (`gridSize`, `thicknessAsItLies`): the cells along X and Y of its heights, and how thick the
     * material is as it lies there. The timeline's `nx`, `ny` and `thickness` are the first lie's; these differ after a quarter spin
     * or on an edge. Missing from an older core: read them with `snapshotGrid` (model/snapshotGrid.ts).
     */
    nx?: number;
    ny?: number;
    thickness?: number;
    /** A bar on the 4th axis that a step turns in its cuts, as it is here, round (`roundOf`, model/roundBar.ts). Missing where there is none to show. */
    round?: import("../model/roundBar").RoundBar;
  }[];
}

/** A tool list written for Makera CAM or Makera Studio. */
export interface MakeraExport {
  /** The file, byte by byte. */
  bytes: number[];
  warnings: string[];
  tools: number;
  settings: number;
  materials: number;
}

/** A tool list written for Fusion 360: one library with every tool, and the same as one per top-level group. */
export interface FusionExport {
  library: string;
  sections: { name: string; text: string }[];
  warnings: string[];
  tools: number;
  presets: number;
}

/** One difference between an app's export and the tool list, to be taken or left. */
export interface MakeraImportChange {
  id: string;
  /** A size of the tool, a value of a cutting row it has, or a row for a material it has none for. */
  kind: "geometry" | "cutting" | "new";
  key: string | null;
  material: string | null;
  materialLabel: string | null;
  label: string;
  unit: string | null;
  from: number | null;
  to: number | null;
  /** For a new row: its values in words. */
  values: string | null;
  /** Ticked to begin with. */
  selected: boolean;
  note: string | null;
  patch: unknown;
}

/** An export of Makera CAM or Makera Studio held against the tool list. */
export interface MakeraImportPlan {
  format: "cam" | "studio";
  label: string;
  exportTools: number;
  matched: number;
  matchedByName: number;
  tools: { toolId: string; name: string; group: string; byName: boolean; notes: string[]; kept: string[]; changes: MakeraImportChange[] }[];
  unchanged: { name: string; group: string; kept: string[] }[];
  notImported: { record: string; reason: string }[];
  notImportedMore: number;
}
