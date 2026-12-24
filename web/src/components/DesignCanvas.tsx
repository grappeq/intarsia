import { Fragment, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { BuiltTab, Design, DesignRegion, Feature, Ring, Step } from "../core/types";
import { clickRefusal, freeClicked, freeRun, modeOffered, onBoard, placeOnBoard, placesUsed, ringOutline, tabClicked, takesPlaces } from "../state/tabPlaces";
import { addLine, addShape, boxOf, modelBox, partsLayer, stretchOnBoard, type Placed } from "../state/arrange";
import { partCaption, partOfShape, partPickable, partsIn, selectionBox, selectionWords } from "../state/arrangeParts";
import { bandPicks, bandShapes, dragBegins, pressDown, pressUp, pressedOn, type Hold } from "../state/press";
import { boxPath, outlinePath } from "../model/outline";
import { shapeLabel } from "../model/features";
import { isLevelPicked, levelLabel, levelsOf, pointedLevel, pointedWhole, pointingAt, stepPicked, wholePartOf, type Picked, type Target } from "../model/levels";
import { unreadNote } from "../model/outlines";
import { modelsWhere } from "../storage/home";
import { Parts3D } from "./Parts3D";
import { Rings2D } from "./rotate/Rings2D";
import { useShadow } from "./rotate/useShadow";
import { useRotate, useRotateEnds } from "./rotate/useRotate";
import { useBringAsked } from "../state/bringAsk";
import { nothingClicked } from "../model/pickFace";
import { SideView } from "./SideView";
import type { Member } from "../model/depths";
import { levelMarks, markHalf, memberPicked } from "../model/sideView";
import { useSideOpen, useSideSource } from "../state/sideView";
import { resetSlid, setSitting } from "../state/rotateMode";
import { drawnStepOpen, keptPickView, PICK_VIEW_KEY, pickIn3d, solidShown, turnSolidShown } from "../state/solidView";

import type { KeptCamera } from "./Viewer3D";
import { useOutlines } from "../model/useOutlines";
import { activeLayerOf, edgeOn, layerColor, layerOf, layersOf, pickable } from "../state/layers";
import { inkOn } from "../util/colour";
import { tieOf } from "../model/tie";
import { openStep } from "../model/downToPart";
import { alongOf, stretchLength, stretchPoints, stretchTicks } from "../model/stretch";
import { drawOrder, ringArea } from "../model/drawOrder";
import { drawnArea, edgeLineStyle, givesWay, HATCH_PIXELS, hatchSpacing, pickedColour, shapeHidden, pointedColour, shapeLook, slopeClass, taggedShapes, tagHot, tagSpot, tagsOf, tiedClass } from "../model/tiedLook";
import { useNothingToCut } from "./useNothingToCut";
import { cameBack, closedLine, drawnLine, drawnRing, lineAfter, placePoint, snapIndex, type Snap } from "../state/shapes";
import { fmt, isByHand, isInlay, stepColor, regionOwners, stockColor } from "../state/model";
import { markerSizes, originOf, originShort } from "../state/origin";
import { drawnFromNote, sideOf } from "../state/turn";
import { isEdgeFace, isUnderside } from "../model/shapeFaces";
import { pageNote, slantNote } from "../model/edgeView";
import { shownBy } from "../model/pickingFace";
import { saidOfStep } from "../model/slant";
import { sidesNow } from "../model/sidesNow";
import { EdgePage } from "./EdgePage";
import { onOtherFace } from "../model/tiedLook";
import { usePickView } from "../state/pickingNow";
import { turnIsOpen } from "../model/pickingFace";
import { thicknessLying } from "../model/lyingAt";
import { axisDrawingMark, axisOriginX } from "../model/axisView";
import { AXIS_ORIGIN } from "../state/axisList";
import { useSelectionOfFace } from "../state/useSelectionOfFace";
import { useUnreachedMark } from "../state/unreachedMark";
import { PickingFor } from "./PickingFor";
import { ShownAs } from "./ShownAs";
import { useShownAs } from "../state/shownAs";
import { asLiesMatrix, asLiesNote, cutLabel, drawnSide, laidPlace, laidRect, offersAsLies, lyingPlan, originMark, pickedPlace, svgMatrix, unlaid, upright, zoomIn, type KeptZoom } from "../model/asLies";
import { useStepSides } from "../state/useStepSides";
import { useApp, useDispatch } from "../state/store";
import { LayersPanel, ShapeMenu } from "./Layers";

/** The ink of the shapes' lines on the stock: dark on a light stock, light on a dark one, whichever stands out more. */
const INK_DARK = "#3a2c18";
const INK_LIGHT = "#f3e7d0";

/** A ring as a path of the picture; with `open`, a line from its first point to its last that nothing closes. */
function ringPath(ring: Ring, design: Design, open = false): string {
  let d = "";
  for (let i = 0; i < ring.length; i++) {
    const x = (design.mirror ? design.width - ring[i][0] : ring[i][0]) * design.scale;
    // SVG's Y axis points down; the design's points up.
    const y = (design.height - ring[i][1]) * design.scale;
    d += `${i === 0 ? "M" : "L"}${x.toFixed(3)} ${y.toFixed(3)}`;
  }
  return open ? d : d + "Z";
}

/** The two ticks at the ends of a bevel's stretch, square to it, as a path of the picture: each `half` mm to either side of the line. */
function ticksPath(region: DesignRegion, design: Design, half: number): string {
  const along = alongOf(region.feature);
  if (!along) return "";
  const height = design.height * design.scale;
  return stretchTicks(stretchPoints(region.outer, along), half)
    .map(([[ax, ay], [bx, by]]) => `M${ax.toFixed(3)} ${(height - ay).toFixed(3)}L${bx.toFixed(3)} ${(height - by).toFixed(3)}`)
    .join("");
}

function regionPath(region: DesignRegion, design: Design): string {
  if (region.open) return ringPath(region.outer, design, true);
  // A model's shape is in the stock's millimetres, as its part is, whatever an old drawing's scale.
  const on = region.feature ? { ...design, width: design.width * design.scale, height: design.height * design.scale, scale: 1, mirror: false } : design;
  // A bevel along part of its rim is drawn along its stretch only, as a line: never the whole ring.
  const along = alongOf(region.feature);
  if (along) return ringPath(stretchPoints(region.outer, along), on, true);
  return ringPath(region.outer, on) + region.holes.map((h) => ringPath(h, on)).join("");
}

/** No members: one array, so that what hangs on it is not worked out anew at each render. */
const NO_MEMBERS: readonly Member[] = [];

/** Whether shapes are picked in 3D, as this browser keeps it. */
function readPickView(): boolean {
  try {
    return pickIn3d(localStorage.getItem(PICK_VIEW_KEY));
  } catch {
    return true;
  }
}

interface Props {
  design: Design;
  /** Stretches too narrow for a plug to seat, in board coordinates, from the last generated output. */
  narrow: [[number, number], [number, number]][];
  /** The outline a flat inlay will really be cut to, in board coordinates, from the last generated output. */
  cuttable: [number, number][][];
  /** The tabs the open step's last generated files leave, in board coordinates. */
  tabs?: BuiltTab[];
}

/** The part of the picture that is shown, in the picture's own units (board millimetres, Y down). */
interface View {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What the pointer is doing between press and release. */
type Press =
  /** The view dragged; `click` for a left press on nothing while shapes are picked, which clears them unless it `moved`. */
  | { kind: "pan"; x: number; y: number; view: View; click: boolean; moved: boolean }
  /** A shape pressed, or while the drawing is edited a part: what it holds is in `hold`. */
  | { kind: "shape"; x: number; y: number; hold: Hold; moved: boolean }
  /** A handle of the selection's box: `hx`, `hy` say which, as fractions of the box from its left and bottom. */
  | { kind: "handle"; x: number; y: number; hx: number; hy: number; box: Placed; moved: boolean }
  | { kind: "empty"; x: number; y: number; add: boolean; moved: boolean; from: [number, number] }
  /** Pressed with Shift while shapes are picked, on a shape or beside them: a drag draws a box, and a press let go at once is a click. */
  | { kind: "box"; x: number; y: number; moved: boolean; from: [number, number] }
  /** A drawing tool, pressed at `from` in the design's own millimetres. */
  | { kind: "draw"; x: number; y: number; moved: boolean; from: [number, number] }
  /** A press while the open step's tabs are placed or edges kept free: a click acts on them, a drag pans. */
  | { kind: "tabs"; x: number; y: number; moved: boolean; view: View };

type Gesture =
  | { kind: "move"; dx: number; dy: number }
  /** Stretching by `fx`, `fy` about the point `anchor` of the box, counted from its left and bottom. */
  | { kind: "resize"; fx: number; fy: number; anchor: [number, number]; box: Placed }
  | { kind: "band"; x0: number; y0: number; x1: number; y1: number }
  /** The outline being drawn, in the design's own millimetres; null while it is too small to be a shape. */
  | { kind: "draw"; ring: Ring | null };

/** The handles of the selection's box, as fractions of the box from its left and bottom. */
const HANDLES: [number, number][] = [
  [0, 0],
  [0.5, 0],
  [1, 0],
  [1, 0.5],
  [1, 1],
  [0.5, 1],
  [0, 1],
  [0, 0.5],
];
/** How near a point or a line the pointer has to be for a point of a line to snap to it, on the screen, px. */
const SNAP = 8;
/** The keys that change where a point of a line goes. */
type Held = { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean; altKey: boolean };
const NOTHING = snapIndex([]);
/** How near an outline a click is to be on it, placing tabs or keeping edges free, on the screen, px. */
const NEAR_OUTLINE = 10;
/** How near a placed tab's mark a click is to be on it, on the screen, px. */
const ON_TAB_MARK = 8;
/** Side of a handle on the screen, px. */
const HANDLE = 9;
/** The smallest a selection can be dragged to, mm. */
const SMALLEST = 0.5;

function handleCursor(hx: number, hy: number): string {
  if (hx === 0.5) return "ns-resize";
  if (hy === 0.5) return "ew-resize";
  return hx === hy ? "nesw-resize" : "nwse-resize";
}

function handleName(hx: number, hy: number): string {
  const side = [hy === 0 ? "bottom" : hy === 1 ? "top" : "", hx === 0 ? "left" : hx === 1 ? "right" : ""].filter(Boolean).join("-");
  return `Resize from the ${side}${hx !== 0.5 && hy !== 0.5 ? " corner" : " side"}`;
}

const mm = (v: number) => fmt(Math.round(v * 100) / 100);

export function DesignCanvas({ design, narrow, cuttable, tabs = [] }: Props) {
  const { project, selection, selectedLevels, hovered, selectedParts, activeStepId, arranging, drawTool, drawOptions, activeLayer, tabMode, lists, pickedGroup } = useApp();
  const dispatch = useDispatch();
  // The drawing as drawn is as seen from side 1: a step that cuts from another side says so while it is open.
  const sides = useStepSides();
  const sideStep = arranging ? undefined : project.steps.find((j) => j.id === activeStepId);
  const sideNote = sideStep && !isByHand(sideStep.task) ? drawnFromNote(sideOf(sides, sideStep.id)) : null;
  // The face shapes are picked for: the open step's, or the switch's. The shapes of the face first underneath are drawn dashed, where
  // they lie underneath, only while it is up; those of the face first up are then drawn but not picked.
  const pickedView = usePickView(false);
  const { side: pickedSide, lie: pickedLie, angle: pickedAngle } = pickedView;
  // At a slant no face is up: what is shown and picked is of the angle.
  const face = shownBy(pickedView);
  // A turn that is open changes the 3D view only; the drawing and the edge's page stay the switch's side.
  const turnOpen = turnIsOpen(project.steps, activeStepId, arranging);
  // The stock's thickness as the material lies for that side: the height its shapes' tops and floors are measured against.
  const lyingThick = thicknessLying(pickedLie, design, project.base.thickness);
  useSelectionOfFace();
  const rotate = useRotate(design);
  useRotateEnds();
  // A face that no side reaches, asked to be shown from a row of the part's detail, is shown in 3D.
  const unreachedShown = useUnreachedMark(project.id);
  const svg = useRef<SVGSVGElement>(null);
  const clip = useId();
  const press = useRef<Press | null>(null);
  // A box was dragged while shapes are picked: the click that comes of letting go of it, on the shape it began and ended on, is none.
  const boxed = useRef(false);
  const [gesture, setGesture] = useState<Gesture | null>(null);
  const [keptZoom, setZoomed] = useState<KeptZoom<View> | null>(null);
  // How many millimetres of the picture one pixel of the screen shows.
  const [pixel, setPixel] = useState(0);
  // The menu a right click opened: where in the window, and on which shape.
  const [menu, setMenu] = useState<{ x: number; y: number; region: number } | null>(null);
  // A line being drawn point by point, in the design's own millimetres, and where the pointer would put the next one.
  const [sketch, setSketch] = useState<{ points: Ring; next: [number, number] | null; snap: Snap["to"] } | null>(null);
  const sketching = drawTool === "line";
  // The last press that put a point down: when and where on the screen. A press right after it, beside it, is the second of a double click.
  const lastPoint = useRef<{ at: number; x: number; y: number } | null>(null);
  // Where the pointer is on the drawing while a line is drawn, mm.
  const pointer = useRef<[number, number] | null>(null);
  // Another tool, or none, drops a line that is not finished.
  useEffect(() => {
    if (!sketching) setSketch(null);
  }, [sketching]);

  const layers = layersOf(design);
  // With one layer of drawn shapes the lines are drawn in the ink of the stock, as ever; with more, each layer has its colour. A part's
  // layer does not count: placing a part does not change the colours of what is drawn.
  const layered = layers.filter((layer) => !partsLayer(design, layer.id)).length > 1;
  // A part's plain edges are drawn only while a step that cuts them, a chamfer, is open (`shapeHidden`): with the step's type.
  const openType = arranging ? undefined : project.steps.find((j) => j.id === activeStepId)?.task.type;
  const paths = useMemo(() => {
    const list = layersOf(design);
    const place = new Map(list.map((layer, i) => [layer.id, { layer, depth: i }]));
    // A part's slope is drawn over its outline where the two are as large (`drawnArea`).
    const outlines = new Map<number, number>();
    for (const region of design.regions)
      if (region.feature?.kind === "outline" && !region.feature.lost) outlines.set(region.feature.model, Math.max(outlines.get(region.feature.model) ?? 0, ringArea(region.outer)));
    return drawOrder(
      design.regions
        // A line has no area: it is drawn last of its layer, over the shapes it crosses.
        .map((region) => ({ id: region.id, open: region.open === true, stretch: alongOf(region.feature) !== undefined, part: region.feature?.model, feature: region.feature, d: regionPath(region, design), area: region.open ? 0 : drawnArea(ringArea(region.outer), region.feature, outlines), ...(place.get(layerOf(region)) ?? { layer: list[0], depth: 0 }) }))
        .filter((shape) => !shape.layer.hidden && !shapeHidden(shape.feature, openType === undefined ? undefined : { type: openType }, arranging, face))
        // The bottom layer first, within it the largest first, a part's edges over its slopes (`drawOrder`).
    );
  }, [design, openType, arranging, face]);
  const owners = useMemo(() => regionOwners(project.steps), [project.steps]);
  const active = project.steps.find((j) => j.id === activeStepId);
  // The open step as a shape's giving way to the pointer reads it (`givesWay`).
  const openForWay = useMemo(() => openStep(active, design), [active, design]);
  // A plain operation uses shapes without owning them; they are marked while it is open.
  const used = useMemo(() => new Set(active && !isInlay(active.task) ? active.regionIds : []), [active]);
  // A part's levels are drawn to be picked one by one while shapes are picked, with nothing open or a Pocket, the one step that takes them.
  const levelsShown = !arranging && (!active || active.task.type === "pocket");
  const picked: Picked = active ? stepPicked(active) : { ids: selection, levels: selectedLevels };
  // An outline of which only some levels are picked is not marked itself: its levels are.
  const inPart = (id: number) => levelsShown && picked.ids.includes(id) && picked.levels[String(id)] !== undefined;
  const stock = stockColor(project, lists);
  // The side view's cut and the picked row, while the open step has one: its line is dashed, its shapes and levels lit, its levels lettered.
  const sideSource = useSideSource();
  const sideOpen = useSideOpen();
  const side = !arranging && active && sideSource?.stepId === active.id ? sideSource : null;
  const litMembers = side && pickedGroup?.stepId === side.stepId ? pickedGroup.members : NO_MEMBERS;
  // An outline whose levels carry letters has no id tag of its own: the letters stand for it.
  const lettered = useMemo(() => new Set(side ? side.groups.flatMap((g) => g.members).filter((m) => m.key !== undefined).map((m) => m.shape) : []), [side]);
  // A step that takes its depths from the part: its shapes show which are cut and which have nothing to cut, and carry their numbers.
  const tied = active && !arranging && tieOf(active) !== undefined ? active : undefined;
  const nothing = useNothingToCut(tied, tied !== undefined);
  const tiedIds = useMemo(() => new Set(tied?.regionIds ?? []), [tied]);
  /**
   * The class of a shape of a tied step: ` tied`, with ` nothing` for one that has nothing to cut; and ` tied` for one pointed at whole
   * that the step has not yet, as at the button that adds the shapes alike, so that it is lit as the step's are.
   */
  const tiedLook = (id: number, pointed = false) => (tied ? tiedClass({ inStep: tiedIds.has(id), pointed, nothing: nothing.has(id) }) : "");
  /** Of a part's edge in a tied step, or pointed at with one open, its line drawn thick and its shape unfilled; and, while a step is open, a part's shape it cannot cut gives way to the pointer. */
  const tiedStyle = (id: number, feature: Feature | undefined, pointed: boolean): React.CSSProperties => ({
    ...(tied && (tiedIds.has(id) || pointed) ? edgeLineStyle(feature, shapeLook({ picked: tiedIds.has(id), pointed, nothing: nothing.has(id) })) : {}),
    ...(givesWay({ id, feature }, openForWay, arranging, face) ? { pointerEvents: "none" } : {}),
  });
  // The colours of what is pointed at and picked, with a stand-in where the stock is drawn too near them, read from the page's own.
  const [marks, setMarks] = useState<{ pointed: string; picked: string } | null>(null);
  useEffect(() => {
    const read = () => {
      const style = svg.current && getComputedStyle(svg.current);
      const [focus, select] = [style?.getPropertyValue("--focus").trim(), style?.getPropertyValue("--select").trim()];
      if (focus && select) setMarks({ pointed: pointedColour(focus, stock), picked: pickedColour(select, stock) });
    };
    read();
    const scheme = window.matchMedia?.("(prefers-color-scheme: dark)");
    scheme?.addEventListener?.("change", read);
    return () => scheme?.removeEventListener?.("change", read);
  }, [stock]);
  // What depends on the step is its shapes' numbers, not the step: a typed depth does not work the tags out again.
  // The shapes pointed at whole beside them, as at the button that adds the shapes alike, are tagged too while they are pointed at.
  const tagged = tied ? taggedShapes(tied.regionIds, hovered).filter((id) => !lettered.has(id)) : [];
  const tiedKey = tagged.join(",");
  const tags = useMemo(() => tagsOf(tagged, design, lyingThick, tied && { type: tied.task.type }, face), [tiedKey, design.regions, lyingThick, tied?.task.type, face]); // eslint-disable-line react-hooks/exhaustive-deps
  // The letters of the levels, each where no other level lies and no other mark stands.
  const levelLetters = useMemo(
    () => (side && pixel > 0 ? levelMarks(design, side.groups.flatMap((g) => g.members), litMembers, 8.5 * pixel, tags.map((t) => ({ x: t.x, y: t.y }))) : []),
    [side, design, litMembers, pixel, tags],
  );
  // While a step is open, pointing at a shape in the drawing points at its row, as it does in the 3D view.
  const pointAt = (target: Target) => (active && !arranging ? pointingAt((t) => dispatch({ type: "hoverTarget", target: t }), target) : {});
  // Placing the open step's tabs, or keeping its edges free: a click on the drawing does that and picks no shape.
  const placing = tabMode !== null && !arranging && active !== undefined && modeOffered(active.task, tabMode) ? tabMode : null;
  // Each layer's line colour on this stock.
  const edges = useMemo(() => new Map(layersOf(design).map((layer) => [layer.id, edgeOn(layerColor(layer), stock)])), [design, stock]);

  const width = design.width * design.scale;
  const height = design.height * design.scale;
  const outlines = useOutlines(design.models);
  // Whether the stock is looked at in 3D, with the parts in it, in place of the drawing: while editing when asked for; while
  // picking shapes unless the drawing was chosen in this browser.
  const [editSolid, setEditSolid] = useState(false);
  const [pickSolid, setPickSolid] = useState(readPickView);
  useEffect(() => {
    if (unreachedShown) setPickSolid(true);
  }, [unreachedShown]);
  const camera = useRef<KeptCamera>({});
  // A face to sit on is picked in 3D; leaving 3D ends the pick.
  useEffect(() => {
    if (rotate.sitting) setEditSolid(true);
  }, [rotate.sitting]);
  const hasModels = (design.models ?? []).length > 0;
  // A step of drawn shapes open shows the drawing, as long as it is open, unless 3D is asked for then: the choice kept stays.
  const drawnStep = drawnStepOpen(project.steps.find((j) => j.id === activeStepId), design);
  const [stepSolid, setStepSolid] = useState<{ id: string; on: boolean } | null>(null);
  // A side with an edge up is picked on that edge's own flat page, in place of the drawing; its 3D view is asked for, each time the face changes.
  // While a turn is open the view is the 3D one where there are parts, edge up or not, so that the material is seen turning; 3D is the default.
  const [turnSolid, setTurnSolid] = useState<{ id: string; on: boolean } | null>(null);
  const edgePicked = !arranging && hasModels && (pickedAngle !== undefined || isEdgeFace(pickedView.face));
  const [edgeSolid, setEdgeSolid] = useState(false);
  // The 3D view does not show a slant yet: it would show the bar as it first lay, so it is not offered there.
  useEffect(() => setEdgeSolid(false), [face, pickedSide]);
  // A turn that waits for a face to bring up is picked in 3D.
  const bringing = useBringAsked(activeStepId);
  const solid = turnOpen ? bringing || turnSolidShown(hasModels, turnSolid?.id === activeStepId ? turnSolid.on : undefined) : edgePicked ? edgeSolid && pickedAngle === undefined : solidShown({ arranging, hasModels, editSolid, pickSolid, drawnStep, stepSolid: stepSolid?.id === activeStepId ? stepSolid.on : undefined });
  const onEdgePage = edgePicked && !solid;
  const setSolid = (on: boolean) => {
    // The handles lie where they first do in a view looked at anew.
    resetSlid();
    if (!on) setSitting(false);
    if (turnOpen && activeStepId !== null) return setTurnSolid({ id: activeStepId, on });
    if (edgePicked) return setEdgeSolid(on);
    if (arranging) return setEditSolid(on);
    if (drawnStep && activeStepId !== null) return setStepSolid({ id: activeStepId, on });
    setPickSolid(on);
    try {
      localStorage.setItem(PICK_VIEW_KEY, keptPickView(on));
    } catch {
      // Not kept: picking opens in 3D next time.
    }
  };
  // The flat drawing of a side after a turn can be shown as the material lies: one transform of what is drawn, `laid`, null as drawn.
  // Not while the drawing is edited, so that moving, resizing and drawing are of the drawing as drawn.
  const choiceShown = useShownAs();
  // The lie is the open step's own where one is open, so that a list whose turns only spin the material has it too.
  const drawnAt = drawnSide(sides, project.steps, activeStepId, { side: pickedSide, lie: pickedLie });
  const asLiesOffered = !arranging && !(solid && hasModels) && !onEdgePage && offersAsLies(drawnAt.lie);
  const lies = asLiesOffered && choiceShown === "lies" ? drawnAt.lie : null;
  const laid = lies && asLiesMatrix(lies, [width, height]);
  const laidKey = laid ? laid.join(" ") : "";
  // A zoom holds for the frame it was made in: the 3D view and Edit, which show the drawing as drawn, do not throw it away.
  const zoomed = zoomIn(keptZoom, laidKey);
  // The stock, every shape, on it or beside it, and the origin of a bar on the axis, in the picture's own millimetres (Y down).
  const axisX = axisOriginX(project);
  const whole: View = useMemo(() => {
    const s = design.scale;
    const box = boxOf(design.regions);
    const xs = box ? [box[0], box[2]].map((x) => (design.mirror ? design.width - x : x) * s) : [];
    const ys = box ? [box[1], box[3]].map((y) => height - y * s) : [];
    // And every part, which lies in the stock's millimetres as they are.
    for (const model of design.models ?? []) {
      const [x0, y0, x1, y1] = modelBox(model);
      xs.push(x0, x1);
      ys.push(height - y0, height - y1);
    }
    // The origin of a bar on the axis lies by the headstock, mostly off the bar's end.
    if (typeof axisX === "number") xs.push(axisX);
    const [left, top, right, bottom] = laidRect(laid, [Math.min(0, ...xs), Math.min(0, ...ys), Math.max(width, ...xs), Math.max(height, ...ys)]);
    // More room where the work origin's arrows and their labels reach beyond the board.
    const o = originOf(project.base.origin);
    const pad = Math.max(right - left, bottom - top) * (o.x === "right" || o.y === "top" ? 0.1 : 0.04);
    return { x: left - pad, y: top - pad, w: right - left + 2 * pad, h: bottom - top + 2 * pad };
  }, [design, width, height, project.base.origin, laidKey, axisX]); // eslint-disable-line react-hooks/exhaustive-deps
  const view = zoomed ?? whole;
  // A part is taken hold of only while the drawing is edited and nothing is being drawn.
  const gripping = arranging && !drawTool;
  // The parts selected that are in the drawing: only while it is edited.
  const chosenParts = useMemo(() => new Set(arranging ? partsIn(design, selectedParts).map((model) => model.id) : []), [arranging, design, selectedParts]);
  // Without parts there is nothing to look at in 3D, and it is not come back to unasked when one is brought again.
  useEffect(() => {
    if (!hasModels) setEditSolid(false);
  }, [hasModels]);
  const viewNow = useRef(view);
  viewNow.current = view;

  // A board of another size is shown whole again.
  useEffect(() => setZoomed(null), [width, height]);

  // Handles keep their size on the screen at any zoom and window size.
  const measure = () => {
    const a = svg.current?.getScreenCTM()?.a;
    if (a && a > 0) setPixel((old) => (Math.abs(old - 1 / a) > 1e-9 ? 1 / a : old));
  };
  useLayoutEffect(measure);
  useEffect(() => {
    if (!svg.current) return;
    const observer = new ResizeObserver(measure);
    observer.observe(svg.current);
    return () => observer.disconnect();
  }, []);

  const toPicture = (clientX: number, clientY: number): [number, number] | null => {
    const matrix = svg.current?.getScreenCTM();
    if (!matrix) return null;
    const p = new DOMPoint(clientX, clientY).matrixTransform(matrix.inverse());
    return [p.x, p.y];
  };

  /** A point of the screen in the design's own millimetres. */
  const toDesign = (clientX: number, clientY: number): [number, number] | null => {
    const seen = toPicture(clientX, clientY);
    if (!seen) return null;
    const p = unlaid(laid, seen);
    const s = design.scale;
    return [design.mirror ? design.width - p[0] / s : p[0] / s, (height - p[1]) / s];
  };

  const zoomBy = (factor: number, about?: [number, number]) => {
    const now = viewNow.current;
    const w = Math.max(whole.w / 60, now.w * factor);
    if (w >= whole.w) return setZoomed(null);
    const k = w / now.w;
    const [cx, cy] = about ?? [now.x + now.w / 2, now.y + now.h / 2];
    setZoomed({ view: { x: cx - (cx - now.x) * k, y: cy - (cy - now.y) * k, w, h: now.h * k }, frame: laidKey });
  };

  // The wheel zooms about the pointer. Registered by hand: React's own wheel
  // listener cannot stop the page from scrolling.
  useEffect(() => {
    const element = svg.current;
    if (!element) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      zoomBy(Math.exp(e.deltaY * 0.0015), toPicture(e.clientX, e.clientY) ?? undefined);
    };
    element.addEventListener("wheel", onWheel, { passive: false });
    return () => element.removeEventListener("wheel", onWheel);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [whole]);

  // Escape abandons a drag in progress, before anything else hears of it.
  useEffect(() => {
    if (!gesture) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopImmediatePropagation();
      press.current = null;
      setGesture(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [gesture]);

  const box = arranging ? selectionBox(design, selection, [...chosenParts]) : null;
  // A part keeps its size: a selection that holds one has no handles to resize it by. In the Rotate mode the rings stand in their place.
  const resizable = chosenParts.size === 0 && !rotate.on;

  // What a point of a line snaps to: what is shown, looked up anew only when the drawing changes and a line is being drawn.
  const snaps = useMemo(() => {
    if (!sketching) return null;
    const shown = pickable(design, false);
    return snapIndex(design.regions.filter((r) => shown(r.id)));
  }, [sketching, design]);

  /**
   * Where a point of the line goes with the pointer at `to`: snapped to the
   * points and lines that are shown, unless Ctrl or Alt is held; with Shift,
   * in steps of 15° from the last point, and still onto a point within reach.
   */
  const placed = (points: Ring, to: [number, number], e: Held): Snap => {
    const free = e.ctrlKey || e.metaKey || e.altKey || !(pixel > 0) || !snaps;
    return placePoint(snaps ?? NOTHING, points, to, free ? 0 : (SNAP * pixel) / design.scale, e.shiftKey);
  };
  const place = useRef(placed);
  place.current = placed;

  // A key that changes where the point goes moves it at once, without waiting for the pointer to move.
  useEffect(() => {
    if (!sketching) return;
    const onKey = (e: KeyboardEvent) => {
      if (!["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
      const to = pointer.current;
      if (!to) return;
      setSketch((now) => {
        if (!now || !now.next) return now;
        const at = place.current(now.points, to, e);
        return { ...now, next: at.point, snap: at.to };
      });
    };
    window.addEventListener("keydown", onKey);
    window.addEventListener("keyup", onKey);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keyup", onKey);
    };
  }, [sketching]);

  /**
   * Adds the line as it stands to the drawing, selected, with the tool put
   * away; a line that is none yet is dropped. One that ends where it began
   * is a closed shape, with an area, as if it had been drawn as one.
   */
  const finishLine = (points: Ring | undefined = sketch?.points) => {
    const line = points && drawnLine(points);
    setSketch(null);
    if (!line) return;
    const onto = activeLayerOf(design, activeLayer).id;
    const ring = closedLine(line);
    const add = (d: Design) => (ring ? addShape(d, ring, onto) : addLine(d, line, onto));
    const added = add(design);
    dispatch({ type: "setDrawTool", tool: null });
    dispatch({
      type: "editDrawing",
      update: (p) => (p.design ? { ...p, design: add(p.design).design } : p),
      select: [added.id],
    });
  };
  const finish = useRef(finishLine);
  finish.current = finishLine;

  // While a line is drawn: Enter ends it, Backspace takes its last point back, Escape drops it. Before anything else hears of the key.
  const drawing = sketch !== null && sketch.points.length > 0;
  useEffect(() => {
    if (!drawing) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Enter" && e.key !== "Backspace" && e.key !== "Escape") return;
      if (e.target instanceof HTMLElement && e.target.closest("input, textarea, select")) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      if (e.key === "Enter") finish.current();
      else if (e.key === "Escape") setSketch(null);
      else setSketch((now) => (now ? { ...now, points: lineAfter(now.points, { type: "back" }) } : now));
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [drawing]);

  const onPointerDown = (e: React.PointerEvent<SVGSVGElement>) => {
    boxed.current = false;
    const hit = (e.target as Element).closest<SVGElement>("[data-region]");
    const id = hit ? Number(hit.dataset.region) : null;
    // While the drawing is edited a part is taken by its outline, its name or any of its shapes.
    const partHit = (e.target as Element).closest<SVGElement>("[data-part]");
    const handle = (e.target as Element).closest<SVGElement>("[data-handle]");
    if (placing && e.button === 0) {
      press.current = { kind: "tabs", x: e.clientX, y: e.clientY, moved: false, view: viewNow.current };
      e.preventDefault();
    } else if (e.button === 0 && !arranging && e.shiftKey && !(active && isByHand(active.task))) {
      const from = toPicture(e.clientX, e.clientY);
      if (!from) return;
      press.current = { kind: "box", x: e.clientX, y: e.clientY, moved: false, from };
      // The pointer is captured once it is dragged: held from the press on, a click would never reach the shape under it.
      return;
    } else if (e.button === 1 || (e.button === 0 && !arranging && id === null)) {
      press.current = { kind: "pan", x: e.clientX, y: e.clientY, view: viewNow.current, click: e.button === 0 && !arranging && id === null, moved: false };
      e.preventDefault();
    } else if (arranging && e.button === 0 && drawTool) {
      const from = toDesign(e.clientX, e.clientY);
      if (!from) return;
      const onto = activeLayerOf(design, activeLayer);
      if (onto.hidden || onto.locked) {
        dispatch({ type: "notice", notice: { kind: "info", text: `The layer "${onto.name}" is ${onto.hidden ? "hidden" : "locked"}. Choose another layer to draw on, or ${onto.hidden ? "show" : "unlock"} it.` } });
        return;
      }
      if (drawTool === "line") {
        // A line is clicked point by point: nothing is dragged.
        const now = sketch?.points ?? [];
        // The second press of a double click ends the line and is no point of it, wherever snapping would put it.
        const before = lastPoint.current;
        if (now.length > 0 && before && e.timeStamp - before.at < 400 && Math.hypot(e.clientX - before.x, e.clientY - before.y) < 6) return;
        lastPoint.current = { at: e.timeStamp, x: e.clientX, y: e.clientY };
        // Three pixels of the screen, in the design's millimetres: a click on the last point is no new point.
        const points = lineAfter(now, { type: "add", to: placed(now, from, e).point, even: false, within: (3 * pixel) / design.scale });
        // Back on its first point, the line is closed: that ends it, as a shape, or as a line where it crosses itself.
        if (cameBack(points)) return finishLine(points);
        setSketch({ points, next: null, snap: null });
        return;
      }
      press.current = { kind: "draw", x: e.clientX, y: e.clientY, moved: false, from };
    } else if (arranging && e.button === 0 && handle && box && resizable) {
      const [hx, hy] = HANDLES[Number(handle.dataset.handle)];
      press.current = { kind: "handle", x: e.clientX, y: e.clientY, hx, hy, box, moved: false };
    } else if (arranging && e.button === 0) {
      // The second press of a double click that closed a line lands on the shape it made: it is no click on that shape.
      const closing = lastPoint.current;
      if (closing && e.timeStamp - closing.at < 400 && Math.hypot(e.clientX - closing.x, e.clientY - closing.y) < 6) return;
      const add = e.shiftKey || e.ctrlKey || e.metaKey;
      const pressed = pressedOn(design, id, partHit ? Number(partHit.dataset.part) : null);
      if (pressed) {
        // Pressing on a shape or a part that is not selected picks it, so that it can be dragged at once.
        const down = pressDown(pressed, add, selection, [...chosenParts]);
        down.now.forEach(dispatch);
        press.current = { kind: "shape", x: e.clientX, y: e.clientY, hold: down.hold, moved: false };
      } else {
        const from = toPicture(e.clientX, e.clientY);
        if (!from) return;
        press.current = { kind: "empty", x: e.clientX, y: e.clientY, add, moved: false, from };
      }
    } else {
      return;
    }
    e.currentTarget.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    const from = press.current;
    const matrix = svg.current?.getScreenCTM();
    if (!from && sketching) {
      // Before the first point too: where it would snap to is shown.
      const to = toDesign(e.clientX, e.clientY);
      const now = sketch?.points ?? [];
      pointer.current = to;
      if (to) {
        const at = placed(now, to, e);
        setSketch({ points: now, next: at.point, snap: at.to });
      }
      return;
    }
    if (!from || !matrix) return;
    // Let go outside the drawing before the drag began, which is not heard here: the press is over.
    if (from.kind === "box" && (e.buttons & 1) === 0) {
      press.current = null;
      setGesture(null);
      return;
    }
    if (from.kind === "pan" || (from.kind === "tabs" && (from.moved || Math.hypot(e.clientX - from.x, e.clientY - from.y) >= 4))) {
      if (Math.hypot(e.clientX - from.x, e.clientY - from.y) >= 4) from.moved = true;
      setZoomed({ view: { ...from.view, x: from.view.x - (e.clientX - from.x) / matrix.a, y: from.view.y - (e.clientY - from.y) / matrix.d }, frame: laidKey });
      return;
    }
    if (from.kind === "tabs") return;
    if (!from.moved) {
      if (Math.hypot(e.clientX - from.x, e.clientY - from.y) < 4) return;
      from.moved = true;
      if (from.kind === "shape") {
        const begun = dragBegins(from.hold);
        from.hold = begun.hold;
        begun.now.forEach(dispatch);
      }
      if (from.kind === "box") {
        boxed.current = true;
        e.currentTarget.setPointerCapture(e.pointerId);
      }
    }
    if (from.kind === "draw") {
      const to = toDesign(e.clientX, e.clientY);
      if (!to || !drawTool || drawTool === "line") return;
      setGesture({ kind: "draw", ring: drawnRing(drawTool, drawOptions, from.from, to, e.shiftKey, e.ctrlKey || e.metaKey || e.altKey) });
      return;
    }
    if (from.kind === "handle") {
      const { hx, hy, box: start } = from;
      // Ctrl or Alt resizes about the middle; otherwise the opposite corner or side stays put.
      const middle = e.ctrlKey || e.metaKey || e.altKey;
      const anchor: [number, number] = middle ? [0.5, 0.5] : [1 - hx, 1 - hy];
      const dx = (e.clientX - from.x) / matrix.a;
      const dy = -(e.clientY - from.y) / matrix.d;
      const factor = (h: number, a: number, d: number, size: number) => (h === 0.5 || size <= 0 ? 1 : Math.max(SMALLEST / size, 1 + d / ((h - a) * size)));
      let fx = factor(hx, anchor[0], dx, start.width);
      let fy = factor(hy, anchor[1], dy, start.height);
      // A corner keeps the proportions; Shift lets width and height go their own ways.
      if (hx !== 0.5 && hy !== 0.5 && !e.shiftKey) fx = fy = Math.max(fx, fy);
      setGesture({ kind: "resize", fx, fy, anchor, box: start });
      return;
    }
    if (from.kind === "shape") {
      let dx = (e.clientX - from.x) / matrix.a;
      // The picture's Y axis points down; the board's points up.
      let dy = -(e.clientY - from.y) / matrix.d;
      // Shift keeps the move straight across or straight up.
      // Also when Shift was down at the press, which added the shape to the selection: the drag is still a move.
      if (e.shiftKey) {
        if (Math.abs(dx) >= Math.abs(dy)) dy = 0;
        else dx = 0;
      }
      setGesture({ kind: "move", dx, dy });
    } else {
      const to = toPicture(e.clientX, e.clientY);
      if (to) setGesture({ kind: "band", x0: from.from[0], y0: from.from[1], x1: to[0], y1: to[1] });
    }
  };

  const onPointerUp = (e: React.PointerEvent<SVGSVGElement>) => {
    const from = press.current;
    press.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    const done = gesture;
    setGesture(null);
    if (!from) return;
    if (from.kind === "pan") {
      // A click on nothing, and never a drag, clears what is picked, as it does in the 3D view.
      const cleared = from.click && !from.moved ? nothingClicked({ add: e.shiftKey, take: e.ctrlKey || e.metaKey, stepOpen: activeStepId !== null }) : null;
      if (cleared) dispatch(cleared);
      return;
    }
    if (from.kind === "tabs") {
      const seen = toPicture(e.clientX, e.clientY);
      if (from.moved || !seen || !active || !placing) return;
      const at = unlaid(laid, seen);
      // On the board, Y up, in millimetres; how near is a few pixels of the screen, at any zoom.
      const p: [number, number] = [at[0], height - at[1]];
      const px = pixel > 0 ? pixel : 0.2;
      const id = active.id;
      const mode = placing;
      const clicked = (d: Design, step: Step) => (mode === "place" ? tabClicked(d, step, p, NEAR_OUTLINE * px, ON_TAB_MARK * px) : freeClicked(d, step, p, NEAR_OUTLINE * px));
      // A click that changes nothing, as one by an outline the step does not cut: what there is to say of it is said.
      if (clicked(design, active) === active) {
        const refusal = clickRefusal(design, active, p, NEAR_OUTLINE * px, mode);
        if (refusal) dispatch({ type: "notice", notice: { kind: "info", text: refusal } });
        return;
      }
      dispatch({
        type: "editDrawing",
        update: (now) => {
          if (!now.design) return now;
          const step = now.steps.find((j) => j.id === id);
          if (!step) return now;
          const changed = clicked(now.design, step);
          return changed === step ? now : { ...now, steps: now.steps.map((j) => (j.id === id ? changed : j)) };
        },
      });
      return;
    }
    if (from.kind === "draw") {
      const ring = done?.kind === "draw" ? done.ring : null;
      if (!from.moved || !ring) return;
      // The new shape comes in selected, with the tool put away: it can be moved, or its size typed, at once.
      const onto = activeLayerOf(design, activeLayer).id;
      const added = addShape(design, ring, onto);
      dispatch({ type: "setDrawTool", tool: null });
      dispatch({
        type: "editDrawing",
        update: (p) => (p.design ? { ...p, design: addShape(p.design, ring, onto).design } : p),
        select: [added.id],
      });
      return;
    }
    if (from.kind === "handle") {
      if (from.moved && done?.kind === "resize") {
        dispatch({
          type: "editDrawing",
          update: (p) => (p.design ? { ...p, design: stretchOnBoard(p.design, selection, done.fx, done.fy, done.anchor) } : p),
        });
      }
      return;
    }
    if (from.kind === "shape") {
      // Dragged, the drawn shapes and the parts move together, as one step.
      pressUp(from.hold, from.moved && done?.kind === "move" ? done : null, selection, [...chosenParts]).forEach(dispatch);
      return;
    }
    if (from.kind === "box") {
      // The box is dragged over the picture as it is seen; its corners are taken back into the drawing's.
      if (from.moved && done?.kind === "band") dispatch({ type: "boxShapes", ids: bandShapes(design, [...unlaid(laid, [done.x0, done.y0]), ...unlaid(laid, [done.x1, done.y1])]) });
      return;
    }
    if (from.moved && done?.kind === "band") {
      const picks = bandPicks(design, [done.x0, done.y0, done.x1, done.y1], from.add, selection, [...chosenParts]);
      dispatch({ type: "setSelection", ...picks });
    } else if (!from.add) {
      dispatch({ type: "setSelection", ids: [] });
    }
  };

  // A right click on a shape opens its menu. While the drawing is edited the
  // menu is for the selection, so a shape that is not selected is picked first.
  const onContextMenu = (e: React.MouseEvent<SVGSVGElement>) => {
    e.preventDefault();
    const hit = (e.target as Element).closest<SVGElement>("[data-region]");
    if (!hit || drawTool || gesture) return setMenu(null);
    const id = Number(hit.dataset.region);
    // A part's shape stands for its part: the menu is then for the selection that holds the part.
    const part = arranging ? partOfShape(design, id) : null;
    if (part !== null) {
      if (!chosenParts.has(part)) dispatch({ type: "clickPart", id: part });
    } else if (arranging && !selection.includes(id)) dispatch({ type: "clickRegion", id });
    // Outside editing it only selects a layer's shapes, which is not done while an inlay or operation is open.
    if (!arranging && activeStepId !== null) return;
    setMenu({ x: e.clientX, y: e.clientY, region: id });
  };

  const moving = gesture?.kind === "move" ? gesture : null;
  const resizing = gesture?.kind === "resize" ? gesture : null;
  // The selection's box as it is shown right now, part-way through a drag.
  const shown: Placed | null = !box
    ? null
    : moving
      ? { ...box, x: box.x + moving.dx, y: box.y + moving.dy }
      : resizing
        ? {
            x: box.x + resizing.anchor[0] * box.width * (1 - resizing.fx),
            y: box.y + resizing.anchor[1] * box.height * (1 - resizing.fy),
            width: box.width * resizing.fx,
            height: box.height * resizing.fy,
          }
        : box;
  let shift: string | undefined;
  if (moving) shift = `translate(${moving.dx} ${-moving.dy})`;
  else if (resizing && box) {
    // The picture's Y axis points down; the board's points up.
    const ax = box.x + resizing.anchor[0] * box.width;
    const ay = height - (box.y + resizing.anchor[1] * box.height);
    shift = `translate(${ax} ${ay}) scale(${resizing.fx} ${resizing.fy}) translate(${-ax} ${-ay})`;
  }
  const drawn = gesture?.kind === "draw" ? gesture.ring : null;
  const drawnSize = drawn && [0, 1].map((k) => (Math.max(...drawn.map((p) => p[k])) - Math.min(...drawn.map((p) => p[k]))) * design.scale);
  // The line as it would be with the pointer's point added, and how long its last stretch and the whole of it are.
  const sketched: Ring | null = sketch && sketch.points.length > 0 ? (sketch.next ? [...sketch.points, sketch.next] : sketch.points) : null;
  const stretch = (a: [number, number], b: [number, number]) => Math.hypot(b[0] - a[0], b[1] - a[1]) * design.scale;
  const sketchedLength = sketched ? sketched.reduce((sum, p, i) => (i === 0 ? 0 : sum + stretch(sketched[i - 1], p)), 0) : 0;
  // What is turned in the Rotate mode, as the drawing shows it meanwhile.
  const shadow = useShadow(design, rotate, height);
  const chosen = new Set(selection);
  const selectedOn = [...new Set(design.regions.filter((r) => chosen.has(r.id)).map(layerOf))];
  const where = !layered || selectedOn.length === 0 ? "" : selectedOn.length === 1 ? ` on ${layers.find((l) => l.id === selectedOn[0])?.name ?? "a layer"}` : ` on ${selectedOn.length} layers`;
  const words = selectionWords(design, selection, [...chosenParts]);
  /** How a shape or a part's shape goes along with a drag: a shape selected, or one of a part selected. */
  const along = (id: number, part: number | undefined) => shadow.turns(id, part) ?? (chosen.has(id) || (part !== undefined && chosenParts.has(part)) ? shift : undefined);
  // Shown as it lies, the line says where the picked shapes are on the machine.
  const picks = lies ? pickedPlace(design, picked.ids) : null;
  const lyingPicks = lies && picks ? laidPlace(lies, [width, height], picks) : null;
  const readout = lyingPicks
    ? `${selectionWords(design, picked.ids, [])}, ${mm(lyingPicks.width)} × ${mm(lyingPicks.height)} mm, its bottom-left corner ${mm(lyingPicks.x)} mm from the left and ${mm(lyingPicks.y)} mm from the bottom`
    : sketched
    ? sketched.length < 2
      ? "1 point"
      : `${sketched.length} points, ${mm(sketchedLength)} mm${sketched.length > 2 ? `, the last stretch ${mm(stretch(sketched[sketched.length - 2], sketched[sketched.length - 1]))} mm` : ""}`
    : drawnSize
    ? `${mm(drawnSize[0])} × ${mm(drawnSize[1])} mm`
    : shown &&
      `${words}${where}, ${mm(shown.width)} × ${mm(shown.height)} mm, its bottom-left corner ${mm(shown.x)} mm from the left and ${mm(
      shown.y,
    )} mm from the bottom`;

  const onBar = project.base.held === "axis" ? { bar: project.base.bar ?? ("rectangular" as const), angle: sides.find((one) => one.side === pickedSide)?.angle ?? 0 } : undefined;
  const footNote = onEdgePage ? (pickedAngle !== undefined ? slantNote(pickedSide, pickedAngle) : pageNote(pickedSide, pickedView.face, onBar)) : lies ? asLiesNote(drawnAt.side, lies) : sideNote;

  return (
    <div className="canvas-column">
    <div className="canvas-wrap">
      <svg
        ref={svg}
        className={`canvas${arranging ? " arranging" : ""}${placing ? " placing-tabs" : ""}${drawTool ? " sketching" : ""}${moving || resizing ? " dragging" : ""}${gesture?.kind === "band" && !arranging ? " boxing" : ""}${zoomed ? " zoomed" : ""}`}
        viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`}
        role="group"
        aria-label={
          placing === "place"
            ? "Drawing. Click on an outline of the open step's shapes to place a tab, or on a placed tab to take it away."
            : placing === "free"
              ? "Drawing. Click on an outline of the open step's shapes to keep that edge free of tabs, or on a free edge to let it go."
              : drawTool === "line"
            ? "Drawing. Click on the stock to put down the points of a line; Enter or a double click ends it."
            : drawTool
              ? `Drawing. Drag on the stock to draw ${drawTool === "ellipse" ? "an" : "a"} ${drawTool}.`
              : arranging && hasModels
                ? `Drawing, being edited. Click a shape or a part to select it, drag it to move it.${box ? ` Selected: ${words}.` : ""}`
                : arranging
                  ? "Drawing, being edited. Click a shape to select it, drag it to move it."
                  : "Drawing. Click a shape to select it, or drag a box around several with Shift held."
        }
        style={{ "--shape-edge": inkOn(stock, INK_DARK, INK_LIGHT), ...(marks ? { "--pointed": marks.pointed, "--picked": marks.picked } : {}), ...(onEdgePage ? { display: "none" } : {}) } as React.CSSProperties}
        onPointerDown={onPointerDown}
        onClickCapture={(e) => {
          if (!boxed.current) return;
          boxed.current = false;
          e.stopPropagation();
        }}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => {
          press.current = null;
          setGesture(null);
        }}
        onContextMenu={onContextMenu}
        onDoubleClick={(e) => {
          // The second click of the two put no new point down: it ends the line.
          if (sketching) return finish.current();
          // Two clicks on a shape or a part are not two clicks on the empty stock, which show the whole of it.
          if (!(e.target as Element).closest("[data-region], [data-handle], [data-part]")) return setZoomed(null);
          // While shapes are picked, two clicks anywhere on a part take it whole: its outline, with all its levels.
          const hit = (e.target as Element).closest<SVGElement>("[data-region]");
          const whole = !arranging && hit ? wholePartOf(design, Number(hit.dataset.region)) : null;
          if (whole !== null) dispatch({ type: "clickWholePart", shape: whole, sure: true });
        }}
        onPointerLeave={() => {
          pointer.current = null;
          if (sketch && sketch.next) setSketch({ points: sketch.points, next: null, snap: null });
        }}
      >
        <defs>
          <clipPath id={`${clip}-on`}>
            <rect x={0} y={0} width={width} height={height} />
          </clipPath>
          <clipPath id={`${clip}-off`}>
            <path clipRule="evenodd" d={`M-1e6 -1e6H1e6V1e6H-1e6ZM0 0H${width}V${height}H0Z`} />
          </clipPath>
          {/* The hatch over a part's slope: lines at 45°, as far apart on the screen at any zoom. */}
          <pattern id={`${clip}-hatch`} patternUnits="userSpaceOnUse" width={hatchSpacing(pixel)} height={hatchSpacing(pixel)} patternTransform="rotate(45)">
            <line className="slope-hatch-line" x1={0} y1={0} x2={0} y2={hatchSpacing(pixel)} strokeWidth={hatchSpacing(pixel) / HATCH_PIXELS} />
          </pattern>
        </defs>
        <g transform={laid ? svgMatrix(laid) : undefined}>
        <rect className="page" x={0} y={0} width={width} height={height} style={{ fill: stock }} />
        {/* A line is thin: what is clicked is a wider stroke that is not seen, under the shapes, so that a click on a shape beside the line is the shape's. */}
        <g className="line-hits" aria-hidden="true">
          {paths
            .filter((shape) => (shape.open || shape.stretch) && !(arranging && shape.layer.locked && !partsLayer(design, shape.layer.id)))
            .map(({ id, d, part }) => (
              <path
                key={id}
                data-region={id}
                d={d}
                transform={along(id, part)}
                onClick={arranging || placing ? undefined : (e) => dispatch({ type: "clickRegion", id, add: e.shiftKey })}
              />
            ))}
        </g>
        {/* What lies beside the stock is drawn for the background there, not for the stock. */}
        <g className="off-stock" clipPath={`url(#${clip}-off)`} aria-hidden="true">
          {paths.map(({ id, d, layer, open, stretch, part, feature }) => {
            if (shadow.hides(part)) return null;
            const owner = owners.get(id);
            const selected = selection.includes(id) && !inPart(id);
            const inActive = (owner !== undefined && owner.id === activeStepId) || (used.has(id) && !inPart(id));
            return (
              <path
                key={id}
                data-region={id}
                d={d}
                fillRule="evenodd"
                className={`region${open || stretch ? " line" : ""}${selected ? " selected" : ""}${owner ? " owned" : ""}${inActive ? " active" : ""}${used.has(id) ? " used" : ""}${layered ? " layered" : ""}${arranging && layer.locked && !partsLayer(design, layer.id) ? " locked" : ""}${feature?.lost ? " lost" : ""}${slopeClass(feature)}`}
                style={{ ...(owner && !selected ? { fill: stepColor(owner, project.steps) } : {}), ...(layered ? { "--lc": layerColor(layer) } : {}), ...tiedStyle(id, feature, false) } as React.CSSProperties}
                transform={along(id, part)}
                onClick={arranging || placing ? undefined : (e) => dispatch({ type: "clickRegion", id, add: e.shiftKey })}
              />
            );
          })}
        </g>
        <g className="on-stock" clipPath={`url(#${clip}-on)`}>
        {paths.map(({ id, d, layer, open, stretch, part, feature }) => {
          if (shadow.hides(part)) return null;
          const owner = owners.get(id);
          const selected = selection.includes(id) && !inPart(id);
          const inActive = (owner !== undefined && owner.id === activeStepId) || (used.has(id) && !inPart(id));
          const marked = pointedWhole(hovered, id);
          const dimmed = !arranging && activeStepId !== null && owner !== undefined && !inActive;
          // A part's layer is locked, but its shapes are pressed to take the part while the drawing is edited.
          const fixed = arranging && !!layer.locked && !partsLayer(design, layer.id);
          // A model's shape says which part it is of and how deep it lies, in place of its layer, which is the part's.
          const label = shapeLabel({
            id,
            open,
            feature,
            partName: feature && design.models?.find((m) => m.id === feature.model)?.name,
            layerName: layered ? layer.name : undefined,
            locked: fixed,
            inlay: owner?.name,
            usedBy: used.has(id) ? active?.name : undefined,
            selected,
            thickness: lyingThick,
            alongLength: stretch ? stretchLength(design.regions.find((r) => r.id === id)!) : undefined,
          });
          const click = (add: boolean) => dispatch({ type: "clickRegion", id, add });
          const region = levelsShown && feature?.kind === "outline" && !onOtherFace(feature, face) ? design.regions.find((r) => r.id === id) : undefined;
          const levels = levelsOf(region);
          const partName = feature && design.models?.find((m) => m.id === feature.model)?.name;
          return (
            <Fragment key={id}>
            <path
              data-region={id}
              d={d}
              fillRule="evenodd"
              className={`region${open || stretch ? " line" : ""}${selected ? " selected" : ""}${owner ? " owned" : ""}${inActive ? " active" : ""}${used.has(id) && !inPart(id) ? " used" : ""}${dimmed ? " dimmed" : ""}${layered ? " layered" : ""}${fixed ? " locked" : ""}${feature?.lost ? " lost" : ""}${isUnderside(feature) && !(lies && face === "bottom") ? " underside" : face === "bottom" && onOtherFace(feature, face) ? " other-side" : ""}${marked ? " hovered" : ""}${feature?.kind === "outline" ? " whole" : ""}${tiedLook(id, marked)}${memberPicked(litMembers, id) ? " lit" : ""}${slopeClass(feature)}`}
              // The selection colour wins over the inlay's.
              style={{ ...(owner && !selected ? { fill: stepColor(owner, project.steps) } : {}), ...(layered ? { "--lc": layerColor(layer), "--layer-edge": edges.get(layer.id) } : {}), ...tiedStyle(id, feature, marked) } as React.CSSProperties}
              // A part's shapes go with it while it is dragged.
              transform={along(id, part)}
              // While the drawing is edited a part is one stop of the keyboard, by its name, and not one for each of its shapes.
              tabIndex={fixed || (arranging && partsLayer(design, layer.id)) ? -1 : 0}
              role="button"
              aria-label={label}
              aria-pressed={selected || inActive}
              {...pointAt({ shape: id })}
              // While arranging, presses and releases on the drawing do the selecting.
              onClick={arranging || placing ? undefined : (e) => click(e.shiftKey)}
              onKeyDown={(e) => {
                if (e.key === "Enter" || e.key === " ") {
                  e.preventDefault();
                  click(e.shiftKey);
                }
              }}
            >
              <title>{label}</title>
            </path>
            {/* A slope is hatched over its fill, picked or not: clicks go through to it. */}
            {slopeClass(feature) && <path className="slope-hatch" d={d} fillRule="evenodd" fill={`url(#${clip}-hatch)`} transform={along(id, part)} pointerEvents="none" aria-hidden="true" />}
            {/* The ends of a bevel along part of its rim: a tick square to the line at each. */}
            {stretch && pixel > 0 && (
              <path
                className={`stretch-ticks${marked ? " hovered" : ""}${tiedLook(id, marked)}`}
                d={ticksPath(design.regions.find((r) => r.id === id)!, design, 5 * pixel)}
                transform={along(id, part)}
                pointerEvents="none"
                aria-hidden="true"
              />
            )}
            {/* A part's levels, over its outline and under its other shapes: the deepest last, on top, as a level's area holds the deeper ones inside it. */}
            {region &&
              levels.map((area) => {
                const key = area.key!;
                const on = isLevelPicked(picked, { shape: id, key });
                const levelText = levelLabel({ area, shape: id, partName, thickness: lyingThick, picked: on });
                const pick = (e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) => dispatch({ type: "clickLevel", shape: id, key, add: e.shiftKey, take: e.ctrlKey || e.metaKey });
                return (
                  <path
                    key={key}
                    data-region={id}
                    data-level={key}
                    d={regionPath({ ...region, outer: area.outer, holes: area.holes ?? [] }, design)}
                    fillRule="evenodd"
                    className={`region level${on ? (active ? " active used" : " selected") : ""}${pointedLevel(hovered, id, key) ? " hovered" : ""}${memberPicked(litMembers, id, key) ? " lit" : ""}${tiedLook(id)}`}
                    transform={along(id, part)}
                    tabIndex={0}
                    role="button"
                    aria-label={levelText}
                    aria-pressed={on}
                    {...pointAt({ shape: id, key })}
                    onClick={pick}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        pick(e);
                      }
                    }}
                  >
                    <title>{levelText}</title>
                  </path>
                );
              })}
            {/* The outline's own line, over its levels, takes the part whole. */}
            {levels.length > 0 && (
              <path
                className={`level-edge${marked ? " hovered" : ""}`}
                data-region={id}
                d={d}
                transform={along(id, part)}
                onClick={(e) => dispatch({ type: "clickWholePart", shape: id, add: e.shiftKey, take: e.ctrlKey || e.metaKey })}
              >
                <title>{`${label}. Click its line, or double-click the part, for the whole part.`}</title>
              </path>
            )}
            </Fragment>
          );
        })}
        </g>
        {pixel > 0 && tags.length > 0 && (
          // The open step's shapes by their numbers, as the panel's rows have them: clicks go through. At any zoom the same size on the
          // screen; a small shape has its tag beside it.
          <g className="shape-tags" aria-hidden="true" pointerEvents="none">
            {tags.map((tag) => {
              const r = 8.5 * pixel;
              const spot = tagSpot({ x: tag.x, y: height - tag.y, room: tag.room }, r, tag.x < width / 2 ? 1 : -1);
              return (
                <g key={tag.id} className={`shape-tag${tagHot(hovered, tag.id) ? " hot" : ""}${spot.beside ? " beside" : ""}`} transform={upright(laid, [spot.x, spot.y])}>
                  <circle cx={spot.x} cy={spot.y} r={r} />
                  <text x={spot.x} y={spot.y} style={{ fontSize: 10.5 * pixel }}>
                    {tag.label}
                  </text>
                </g>
              );
            })}
          </g>
        )}
        {side && sideOpen && side.line && (
          // Where the side view cuts: dashed across the stock, and what is cut along it lettered where it lies.
          <g className="side-cut-line" aria-hidden="true" pointerEvents="none">
            <line x1={side.line.from[0]} y1={height - side.line.from[1]} x2={side.line.to[0]} y2={height - side.line.to[1]} style={{ strokeWidth: 2 * pixel, strokeDasharray: `${8 * pixel} ${5 * pixel}` }} />
            {pixel > 0 &&
              (() => {
                const label = cutLabel(laid, [side.line.from[0], height - side.line.from[1]], [side.line.to[0], height - side.line.to[1]], pixel);
                const [x, y] = label.at;
                return (
                  <text x={x} y={y} textAnchor={label.anchor} transform={upright(laid, [x, y])} style={{ fontSize: 10.5 * pixel }}>
                    Side view cuts here
                  </text>
                );
              })()}
          </g>
        )}
        {side && pixel > 0 && levelLetters.length > 0 && (
          <g className="shape-tags level-marks" aria-hidden="true" pointerEvents="none">
            {levelLetters.map((mark) => (
              <g key={mark.id} className={`shape-tag level-mark${mark.picked ? " hot" : ""}`} transform={upright(laid, [mark.x, height - mark.y])}>
                <rect x={mark.x - markHalf(mark.text, pixel)} y={height - mark.y - 8.5 * pixel} width={2 * markHalf(mark.text, pixel)} height={17 * pixel} rx={8.5 * pixel} />
                <text x={mark.x} y={height - mark.y} style={{ fontSize: 10.5 * pixel }}>
                  {mark.text}
                </text>
              </g>
            ))}
          </g>
        )}
        {cuttable.length > 0 && (
          <g className="cuttable" aria-label="The outline that will be cut">
            {cuttable.map((ring, i) => (
              <path key={i} d={ring.map(([x, y], k) => `${k === 0 ? "M" : "L"}${x.toFixed(3)} ${(height - y).toFixed(3)}`).join("") + "Z"} />
            ))}
          </g>
        )}
        {narrow.length > 0 && (
          <g className="narrow" aria-label="Parts too narrow for the plug to seat">
            {narrow.map(([a, b], i) => (
              // Board coordinates have Y up; the drawing has Y down.
              <line key={i} x1={a[0]} y1={height - a[1]} x2={b[0]} y2={height - b[1]} />
            ))}
          </g>
        )}
        {active && takesPlaces(active.task) && (
          // The open step's tabs: those its last files leave, as the tool leaves them, and those placed and the edges kept free, as set.
          <g className="tab-marks" aria-hidden="true" pointerEvents="none">
            {tabs.map((tab, i) => (
              <path
                key={`b${i}`}
                className={`built-tab${tab.placed ? " placed" : ""}`}
                d={tab.outline.map(([x, y], k) => `${k === 0 ? "M" : "L"}${x.toFixed(3)} ${(height - y).toFixed(3)}`).join("") + "Z"}
                style={tab.placed ? undefined : { fill: isInlay(active.task) ? stepColor(active, project.steps) : stock }}
              />
            ))}
            {(() => {
              const regions = new Map(design.regions.map((r) => [r.id, r]));
              // Only what the tabs use as they are set: by hand those placed, evenly the edges kept free.
              const { tabsAt, tabsFree } = placesUsed(active.task);
              const picture = (region: DesignRegion, q: [number, number]) => {
                const [x, y] = onBoard(design, region, q);
                return `${x.toFixed(3)} ${(height - y).toFixed(3)}`;
              };
              return (
                <>
                  {tabsFree.map((free, i) => {
                    const region = regions.get(free.shape);
                    const ring = region && ringOutline(region, free.ring);
                    if (!region || !ring) return null;
                    return <path key={`f${i}`} className="free-edge" d={freeRun(ring, free).map((q, k) => `${k === 0 ? "M" : "L"}${picture(region, q)}`).join("")} />;
                  })}
                  {pixel > 0 &&
                    tabsAt.map((tab, i) => {
                      const region = regions.get(tab.shape);
                      const q = region && placeOnBoard(design, region, tab.at, tab.ring);
                      if (!q) return null;
                      const [x, y] = q;
                      return <circle key={`t${i}`} className="tab-mark" cx={x} cy={height - y} r={4 * pixel} />;
                    })}
                </>
              );
            })()}
          </g>
        )}
        {(design.models ?? []).length > 0 && (
          // The parts of the 3D models, as they lie in the stock. Not to be clicked: what is under them is. While the drawing is
          // edited a part is taken by its outline, its name or its shapes, and selected as a whole; drawn shapes over it are still
          // to be clicked. A part selected says its name and size by its box.
          <g className="models" pointerEvents="none">
            {(design.models ?? []).map((model) => {
              const known = outlines.get(model.id);
              const box = modelBox(model);
              const drawn = known && "outlines" in known;
              const note = unreadNote(known, modelsWhere());
              const outline = drawn ? outlinePath(known.outlines, model.at, height) : boxPath(box, height);
              // A part whose layer is hidden is not taken hold of: a press there is on what lies under it.
              const grip = gripping && pixel > 0 && partPickable(design, model.id);
              const picked = chosenParts.has(model.id);
              // The name stands under the part's left end, as the part is seen.
              const [left, , , foot] = laidRect(laid, [box[0], height - box[3], box[2], height - box[1]]);
              const [nameX, nameY] = unlaid(laid, [left, foot + 15 * pixel]);
              // A part turned by all three angles is drawn as its shadow meanwhile.
              if (shadow.path && shadow.hides(model.id)) return <path key={model.id} className="rotate-shadow" d={shadow.path} />;
              return (
                <g key={model.id} className={`${drawn ? "model" : "model unread"}${grip ? " grip" : ""}${picked ? " picked" : ""}${picked && moving ? " held" : ""}`} transform={shadow.turns(-1, model.id) ?? (picked && moving ? shift : undefined)}>
                  <path d={outline} fillRule="evenodd" />
                  {/* What is taken hold of: a wider stroke along the outline that is not seen. */}
                  {grip && <path className="model-grip" data-part={model.id} d={outline} pointerEvents="stroke" />}
                  {pixel > 0 && (
                    <text
                      x={nameX}
                      y={nameY}
                      transform={upright(laid, [nameX, nameY])}
                      fontSize={12 * pixel}
                      pointerEvents={grip ? "auto" : undefined}
                      data-part={grip ? model.id : undefined}
                      tabIndex={grip ? 0 : undefined}
                      role={grip ? "button" : undefined}
                      aria-label={grip ? `Part ${model.name}${picked ? ", selected" : ""}` : undefined}
                      aria-pressed={grip ? picked : undefined}
                      onKeyDown={
                        grip
                          ? (e) => {
                              if (e.key !== "Enter" && e.key !== " ") return;
                              e.preventDefault();
                              dispatch({ type: "clickPart", id: model.id, add: e.shiftKey });
                            }
                          : undefined
                      }
                    >
                      {picked ? partCaption(model) : model.name}
                      {note}
                      {grip && <title>Click to select the part, drag to move it</title>}
                    </text>
                  )}
                </g>
              );
            })}
          </g>
        )}
        </g>
        {pixel > 0 && (
          // Where the files count from: X and Y always run the same way, only the point moves.
          <g className="origin-marker" aria-hidden="true" pointerEvents="none">
            {(() => {
              // On the 4th axis the origin is on the axis, X0 by the headstock, and none is shown while its place is not known.
              const axis = axisDrawingMark(project, lies ? lyingPlan(lies, [width, height])[1] : height);
              if (axis === null) return null;
              const [ox, cy] = axis ?? originMark(originOf(project.base.origin), lies, [width, height]);
              const o = axis ? ({ x: "left", y: "bottom", z: "top" } as const) : originOf(project.base.origin);
              const size = markerSizes(pixel);
              const len = size.arrow;
              // The labels go on the board's side of the point.
              const lx = o.x === "right" ? -1 : 1;
              const head = size.head;
              return (
                <>
                  <title>{`Work origin: ${axis ? AXIS_ORIGIN : originShort(originOf(project.base.origin))}`}</title>
                  <path className="axis axis-x" d={`M${ox} ${cy}H${ox + len}`} />
                  <path className="axis-head-x" d={`M${ox + len + head} ${cy}l${-head * 1.4} ${-head * 0.55}v${head * 1.1}Z`} />
                  <path className="axis axis-y" d={`M${ox} ${cy}V${cy - len}`} />
                  <path className="axis-head-y" d={`M${ox} ${cy - len - head}l${-head * 0.55} ${head * 1.4}h${head * 1.1}Z`} />
                  <text className="label-x" x={o.x === "right" ? ox + len / 2 : ox + len + head * 1.4} y={o.x === "right" ? cy + (o.y === "top" ? 14 : -6) * pixel : cy + 4 * pixel} textAnchor={o.x === "right" ? "middle" : "start"} style={{ fontSize: size.font, strokeWidth: size.halo }}>
                    +X
                  </text>
                  <text className="label-y" x={o.y === "top" ? ox + lx * 8 * pixel : ox} y={o.y === "top" ? cy - len / 2 + 4 * pixel : cy - len - head * 1.4} textAnchor={o.y === "top" ? (lx > 0 ? "start" : "end") : "middle"} style={{ fontSize: size.font, strokeWidth: size.halo }}>
                    +Y
                  </text>
                  <circle className="origin-dot" cx={ox} cy={cy} r={size.dot} />
                </>
              );
            })()}
          </g>
        )}
        {shown && !rotate.on && <rect className="selection-box" x={shown.x} y={height - shown.y - shown.height} width={shown.width} height={shown.height} />}
        {shown &&
          pixel > 0 &&
          !moving &&
          resizable &&
          HANDLES.map(([hx, hy], i) => {
            const side = HANDLE * pixel;
            // Side handles only where the box is long enough to tell them from the corners.
            if ((hx === 0.5 && shown.width < 3 * side) || (hy === 0.5 && shown.height < 3 * side)) return null;
            return (
              <rect
                key={i}
                data-handle={i}
                className="handle"
                x={shown.x + hx * shown.width - side / 2}
                y={height - (shown.y + hy * shown.height) - side / 2}
                width={side}
                height={side}
                style={{ cursor: handleCursor(hx, hy) }}
              >
                <title>{handleName(hx, hy)}</title>
              </rect>
            );
          })}
        {arranging && <Rings2D design={design} rotate={rotate} pixel={pixel} height={height} toPicture={toPicture} />}
        {drawn && <path className="drawn" d={ringPath(drawn, design)} />}
        {sketched && (
          <g className="sketched" aria-hidden="true">
            <path d={ringPath(sketched, design, true)} />
            {pixel > 0 && sketch!.points.map((p, i) => <circle key={i} cx={(design.mirror ? design.width - p[0] : p[0]) * design.scale} cy={(design.height - p[1]) * design.scale} r={3 * pixel} />)}
          </g>
        )}
        {sketch?.next && sketch.snap && pixel > 0 && (
          <circle
            className={`snap ${sketch.snap}`}
            aria-hidden="true"
            cx={(design.mirror ? design.width - sketch.next[0] : sketch.next[0]) * design.scale}
            cy={(design.height - sketch.next[1]) * design.scale}
            r={6 * pixel}
          />
        )}
        {gesture?.kind === "band" && (
          <rect
            className="band"
            x={Math.min(gesture.x0, gesture.x1)}
            y={Math.min(gesture.y0, gesture.y1)}
            width={Math.abs(gesture.x1 - gesture.x0)}
            height={Math.abs(gesture.y1 - gesture.y0)}
          />
        )}
      </svg>
      {onEdgePage && (
        <EdgePage
          design={design}
          face={pickedView.face}
          slant={pickedAngle === undefined ? undefined : { angle: pickedAngle, size: saidOfStep(sidesNow(sides, project.steps).find((one) => one.side === pickedSide && one.face === null)).size }}
        />
      )}
      {solid && hasModels && (
        <Parts3D design={design} stock={[design.width * design.scale, design.height * design.scale, project.base.thickness]} color={stock} keepCamera={camera.current} nothing={nothing} tags={tags} />
      )}
      {/* Layers and the switch of the side picked for share the bar: side by side, the switch wrapping under Layers where it is narrow. */}
      <div className="canvas-bar">
        <LayersPanel design={design} />
        <PickingFor />
        {asLiesOffered && <ShownAs />}
      </div>
      {menu && design.regions.some((r) => r.id === menu.region) && <ShapeMenu design={design} x={menu.x} y={menu.y} region={menu.region} close={() => setMenu(null)} />}
      <div className="canvas-zoom" role="group" aria-label="Zoom">
        {hasModels && (
          <button
            aria-pressed={solid}
            disabled={edgePicked && pickedAngle !== undefined && !turnOpen}
            onClick={() => setSolid(!solid)}
            title={edgePicked && pickedAngle !== undefined && !turnOpen ? "3D does not show a slant yet" : "The stock in 3D, with the parts in it"}
          >
            3D
          </button>
        )}
        <button onClick={() => zoomBy(1 / 1.4)} aria-label="Zoom in" title="Zoom in" disabled={(solid && hasModels) || onEdgePage}>
          +
        </button>
        <button onClick={() => zoomBy(1.4)} aria-label="Zoom out" title="Zoom out" disabled={!zoomed || (solid && hasModels) || onEdgePage}>
          −
        </button>
        <button onClick={() => setZoomed(null)} disabled={!zoomed || (solid && hasModels) || onEdgePage}>
          Whole stock
        </button>
      </div>
      {readout && (
        <p className="canvas-readout" aria-live="off">
          {readout}
        </p>
      )}
      {/* Over the foot of the drawing, so that the drawing does not move when a step on another side is opened. */}
      {footNote && !(solid && hasModels) && (
        <p className="canvas-side-note" role="status">
          {footNote}
        </p>
      )}
    </div>
    {/* Under the drawing, not under the 3D view that stands in its place. */}
    {!(solid && hasModels) && !onEdgePage && <SideView />}
    </div>
  );
}
