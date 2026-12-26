import { useEffect, useMemo, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import type { PocketPreview, Project } from "../core/types";
import { dimensionMarks, edgeMarks, gridBox, pathReach, surfaceHit, type Mark, type Vec3 } from "./dimensions";
import { DEFAULT_ORIGIN, originPoint, type Origin } from "../state/origin";
import { openSurface } from "./holes";
import { drawnFeet, footAt, openCells, thinBlocks, thinUnderside, underHeights, wallSpan } from "../model/underside";
import "./lookFaces.css";
import "./axis3d.css";
import { axisCaption, axisOriginX, axisView, axisZero, boxDistance, isSlantLie } from "../model/axisView";
import { placeWords } from "../model/axisReadout";
import { barOf } from "../state/axisWords";
import { useJawsOnBar } from "../state/useJawsOnBar";
import { useMaterialHeldOf } from "../state/useMaterialHeld";
import { isAxisTurn } from "../state/axisTurn";
import { addAxisLabels } from "./axisLabels";
import { AXIS_METAL, buildAxis } from "./axisScene";
import { buildRoundStock, layRoundMark } from "./roundStock";
import { roundCellAt, type RoundBar } from "../model/roundBar";
import { MILL_LONG, millStands, type MillStands } from "../model/millStands";
import type { Look, LookButton } from "../model/lookViews";
import { sideOfCamera, straightDownPosition, viewFor, type LookFrom } from "../model/lookFrom";
import type { Shown } from "../model/shown";
import { cameraPlan, fittedCamera, keepAt, type V3 } from "../model/turnCamera";
import { PROBLEM_COLOR, rapidColor, toolColor } from "./pathColours";
import { PIECE, problemPieces, type ProblemPiece } from "../model/pathLine";
import { rapidOf } from "../model/rapid";
import { useApp, useDispatch } from "../state/store";
import type { Walls } from "../state/useWalls";
import { buildFaces } from "./wallFaces";
import "./between3d.css";
import { isRinged, ringVisible, straightDown, type JoinRing, type RingedPlace } from "../model/joinedRings";
import { mapFor } from "../model/againstSeen";
import { PART_COLOUR, PART_COLOUR_COMPARING, partVisible, againstColour, againstColours, againstText, cellUnder, displayStep, legendEntries, legendRamp, legendScale, saidSmallest, thinAgainst, type AgainstMap } from "./against";


/** The farthest a finger may move between landing and lifting, px, for it to be a tap. */
const TAP = 6;

/** Moves above this height are drawn at it: the descent from the tool-change height would dwarf the model. */
const CEILING = 15;

/** The tool path as drawn: one set of lines per tool, one for the rapids, and a marker for the tool. */
interface PathView {
  group: THREE.Group;
  /** Each set of lines with the positions its pieces have in the file's order. */
  sets: { lines: THREE.LineSegments; order: number[]; rapid: boolean }[];
  marker: THREE.Mesh;
  /** The rapid moves through material, red, each whole whatever the slider says, with a point where it went deepest. */
  problems: THREE.Group;
  /** A ring round the place of the move in hand. */
  ring: THREE.Mesh;
}

/** The dimensions as drawn: lines in the scene, and where each label stands. */
interface DimensionView {
  group: THREE.Group;
  labels: { at: THREE.Vector3; text: string; tone?: "x" | "y" | "z" | "quiet" }[];
}

/** Where the camera was left, kept by whoever shows the view so that it stays there when what is shown changes. */
export interface KeptCamera {
  position?: [number, number, number];
  target?: [number, number, number];
  /** The lie (`lieKey`) the camera was placed for, where the view says one. */
  lie?: string;
}

interface Props {
  preview: PocketPreview;
  /** Thickness of the stock, mm, for drawing its sides. */
  thickness: number;
  /** The colour of the stock, as #rrggbb (`stockColor`), or of the plug's blank. */
  color: string;
  /** Whose each cell is: 0 for the stock's own, else an index into `colors` (an inlay glued in). Without it the stock is all its own. */
  owners?: Uint8Array;
  /**
   * With `owners`, for the cells of a glued-in inlay: the height of its underside, and of the surface it was put on. The inlay is then
   * drawn as a body of its own, standing off the stock where it does.
   */
  below?: { unders: Float32Array; floors: Float32Array };
  /**
   * After a turn over of the material: the underside as the side up sees it, per cell of `preview`'s grid (`StockTimeline.snapshots`).
   * With it the stock is drawn with an under surface, open where the top is at or below it, and a switch looks from above or below.
   * Empty or missing: the stock is drawn as it always was, over a bottom at its thickness.
   */
  underside?: Float32Array;
  /** The colours `owners` points into, as #rrggbb. */
  colors?: string[];
  /** Filled in as the camera is moved, and read when the view is set up again. */
  keepCamera?: KeptCamera;
  /** The lie (`lieKey`) of the stock as drawn: the camera kept is put back while it is the same, and fitted anew from its side when it is another. */
  lie?: string;
  /** The cell size the heights were simulated at, when they were thinned before they got here. */
  simulatedCell?: number;
  /**
   * The parts of the 3D models that lie in this stock, to be seen through it: what is to come out of it. The same list for
   * as long as nothing of it changes (`useShownParts`), since the view is made anew when it does.
   */
  parts?: Shown[];
  /**
   * The tick box "Against the model", shown where the stock was held against parts: whether it is ticked, and what it is set to.
   * Without `onAgainst` there is no tick box and the stock is drawn as it is.
   */
  againstOn?: boolean;
  onAgainst?: (on: boolean) => void;
  /** Why the difference is not coloured in this view: the tick is greyed and this said beside it. */
  notCompared?: string;
  /** The difference from the parts at this point of the list, per cell of `preview`'s grid (see `StockTimeline.snapshots`), and the smallest said, mm. */
  difference?: Float32Array;
  differenceKinds?: Uint8Array;
  smallest?: number;
  /**
   * After a turn: the difference of the face underneath from the parts, in the frame of the side up, as `difference` is (`StockTimeline.snapshots`).
   * Coloured on the underside and read under the pointer while the camera is below. Empty or missing: nothing is coloured there.
   */
  differenceBelow?: Float32Array;
  differenceBelowKinds?: Uint8Array;
  /**
   * The places that still join a part, in the frame of the side up (`ringsOf`): ringed, each with its thickness, while the stock is
   * looked at straight down from above and the difference is compared with the part (or a place is `ringed`).
   */
  rings?: JoinRing[];
  /** The place a row of the part's table asks to have ringed: its ring is drawn heavier, and shown whenever the camera is straight down. */
  ringed?: RingedPlace | null;
  /** Where the work origin lies on the board shown: the default is bottom left, on the top face. */
  origin?: Origin;
  /**
   * Beside Above and Below, the faces or angles the stock can be looked at from where the list has cut from them (`lookButtons`): one
   * choice each, the one chosen pressed (null: Above or Below, the camera's). The view shown is then that one, made by the caller.
   */
  lookFaces?: { choices: LookButton[]; chosen: Look | null; onChoose: (look: Look | null) => void };
  /** Which file this is, as the alert that lists its rapid moves names it (`AppState.rapidHand`): without it no move is put in hand from here. */
  scope?: string;
  /** The project the preview was made of, where it is not the open one or the timeline's: its zero and its bar are drawn and said. */
  of?: Project;
  /** Of a rectangular bar on the 4th axis: the views its front and back faces are drawn from (`useWalls`), of this very point. */
  walls?: Walls;
  /** Of a bar on the axis that a step turns in its cuts: how it is at this point, round. Drawn in place of the stock seen from above. */
  round?: RoundBar;
  /** The step shown turns the bar in its cuts: with the bar round, its mill stands by it. */
  turning?: boolean;
}

/** The simulated stock in 3D, with the tool path as an optional overlay. */
export function Viewer3D({ preview, thickness, color, owners, below, underside, colors, keepCamera, lie = "", simulatedCell, parts, againstOn = false, onAgainst, notCompared, difference, differenceKinds, smallest, differenceBelow, differenceBelowKinds, rings, ringed, origin = DEFAULT_ORIGIN, scope, lookFaces, of, walls, round, turning }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const pathView = useRef<PathView | null>(null);
  const stockGroup = useRef<THREE.Group | null>(null);
  const modelGroup = useRef<THREE.Group | null>(null);
  // Whether the part is seen through the stock: as chosen, and by default not while the difference is in colour, which it dulls.
  const [chosenModel, setShowModel] = useState<boolean | null>(null);
  const showModel = partVisible(chosenModel, againstOn && onAgainst !== undefined);
  // Read when the view is set up, which may be after the tick box was changed.
  const modelOn = useRef(true);
  const redraw = useRef<() => void>(() => {});
  // Turns the camera to look at a place of the stock, mm: set by the view as it is made.
  const aim = useRef<(place: Vec3) => void>(() => {});
  const dimensions = useRef<{ group: THREE.Group; labels: HTMLElement } | null>(null);
  // Draws the lines from the edges to the tool path; none for an empty list.
  const edges = useRef<(marks: Mark[]) => void>(() => {});
  const [showDimensions, setShowDimensions] = useState(false);
  // Where the camera is, above the stock's middle plane or below it: kept up with the camera as it moves, however it is moved.
  const [lookFrom, setLookFrom] = useState<LookFrom>("above");
  // Whether this point of the list has an underside to look at.
  const hasUnder = underside !== undefined && underside.length > 0 && underside.length === preview.nx * preview.ny;
  // Sends the camera to a side: set by the view as it is made.
  const look = useRef<(side: LookFrom) => void>(() => {});
  // Turns the camera to look straight down from above: set by the view as it is made.
  const lookDown = useRef<() => void>(() => {});
  // Read by the pointer handler, which outlives a change of the tick box.
  const dimensionsOn = useRef(false);
  const [showPath, setShowPath] = useState(true);
  const [hideStock, setHideStock] = useState(false);
  const [showRapids, setShowRapids] = useState(true);
  // How many moves of the file are drawn; null for all of them.
  const [upTo, setUpTo] = useState<number | null>(null);
  const [showTool, setShowTool] = useState(true);
  const millMesh = useRef<THREE.Mesh | null>(null);

  // Another file's path starts whole.
  useEffect(() => setUpTo(null), [preview.path]);

  // The rapid moves through material among the pieces of the path, and the one in hand if it is of this file.
  const { rapidHand, stage, timeline, project, activeStepId } = useApp();
  const dispatch = useDispatch();
  // A bar on the 4th axis, in the view of the stock step by step: the chuck and what holds the far end about the axis, as the project was when the
  // stock was worked out; the circle swept while a turn on the axis is open in the list.
  const made = stage === "timeline" ? (timeline?.project ?? project) : project;
  const filed = of ?? made;
  const held = useMaterialHeldOf(made);
  const jaws = useJawsOnBar(made)?.now;
  const open = project.steps.find((s) => s.id === activeStepId);
  const turnOpen = open !== undefined && open.task.type === "turn" && isAxisTurn(open.task);
  const designDepth = made.design ? made.design.height * made.design.scale : 0;
  const axisKey =
    stage === "timeline" ? JSON.stringify(axisView(held, { depth: designDepth, thickness: made.base.thickness }, thickness, turnOpen, lie, preview.built.stock.height, jaws)) : "null";
  // The same sizes give the same object, so that the view is not made anew for nothing.
  const axis = useMemo(() => JSON.parse(axisKey) as ReturnType<typeof axisView>, [axisKey]);
  // The bar is drawn round where there is a round one to show and its axis is known.
  const turned = axis ? round : undefined;
  // Its difference from the part is coloured while the box is ticked.
  const turnedColoured = againstOn && onAgainst !== undefined && notCompared === undefined && turned !== undefined && turned.against.length > 0;
  const hot = useMemo(() => problemPieces(preview.path, preview.problems), [preview.path, preview.problems]);
  const rapidTotal = useMemo(() => rapidOf(preview.problems).length, [preview.problems]);
  const hand: ProblemPiece | undefined = scope !== undefined && rapidHand?.scope === scope ? hot.find((h) => h.n === rapidHand.n && h.problem.line === rapidHand.line) : undefined;
  const putInHand = (to: ProblemPiece) => scope !== undefined && dispatch({ type: "setRapidHand", hand: { scope, n: to.n, line: to.problem.line } });
  // To the move before or after the one in hand, round the ends; with none in hand, the first or the last.
  const hop = (way: 1 | -1) => {
    if (hot.length === 0) return;
    const at = hand ? hot.indexOf(hand) : way === 1 ? -1 : 0;
    putInHand(hot[(at + way + hot.length) % hot.length]);
  };

  // The difference as it is drawn, and found again under the pointer; none where this point of the list has none.
  const least = saidSmallest(smallest);
  const against = useMemo(
    () => (againstOn && onAgainst ? thinAgainst(difference, differenceKinds, preview.nx, preview.ny, displayStep(preview.nx, preview.ny)) : null),
    [againstOn, onAgainst, difference, differenceKinds, preview.nx, preview.ny],
  );

  // After a turn, the face underneath's difference, thinned the same way: coloured on the underside, read while the camera is below.
  const againstBelow = useMemo(
    () => (againstOn && onAgainst ? thinAgainst(differenceBelow, differenceBelowKinds, preview.nx, preview.ny, displayStep(preview.nx, preview.ny)) : null),
    [againstOn, onAgainst, differenceBelow, differenceBelowKinds, preview.nx, preview.ny],
  );
  // Read by the view, which outlives a change of either.
  const ringedNow = useRef<RingedPlace | null>(null);
  ringedNow.current = ringed ?? null;
  const ringsOnNow = useRef(false);
  ringsOnNow.current = againstOn && onAgainst !== undefined;

  const count = preview.path.length / PIECE;
  const shownMoves = upTo === null ? count : Math.min(upTo, count);
  // The tools in the order the file loads them, with the colour of their moves.
  const tools = useMemo(() => {
    const numbers: number[] = [];
    for (let i = 0; i < preview.path.length; i += PIECE) {
      const tool = preview.path[i + 7];
      if (!numbers.includes(tool)) numbers.push(tool);
    }
    return numbers.map((number, index) => ({
      number,
      name: preview.built.stats.perTool.find((t) => t.number === number)?.name ?? "",
      color: toolColor(index, color),
    }));
  }, [preview, color]);

  // At the place shown while the path is stepped through, else at the step's last cut.
  const mill = useMemo(
    () => (turning && turned ? millStands(preview.path, preview.built.stats.perTool, showPath && upTo !== null ? shownMoves : null, CEILING) : null),
    [turning, turned, preview, showPath, upTo, shownMoves],
  );
  // Read when the view is set up.
  const millNow = useRef<MillStands | null>(null);
  millNow.current = showTool ? mill : null;

  useEffect(() => {
    const el = host.current;
    if (!el) return;

    const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    el.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a66, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    scene.add(sun);
    // A light from below, on only while the camera is under the stock, so that the under surface and the walls of its cuts read as the top does.
    const lamp = new THREE.DirectionalLight(0xffffff, 0);
    scene.add(lamp);

    // The board the grid covers, where the grid lies: off the corner by under half a cell after some turns.
    const box = gridBox(preview);
    const { width, depth } = box;
    const centre = new THREE.Vector3(box.centre[0], box.centre[1], 0);
    const reach = Math.max(width, depth);
    sun.position.set(centre.x - reach, centre.y - reach * 0.6, reach * 1.2);
    lamp.position.set(centre.x - reach, centre.y - reach * 0.6, -thickness - reach * 1.2);

    const camera = new THREE.PerspectiveCamera(35, 1, reach / 100, reach * 20);
    camera.up.set(0, 0, 1);

    const controls = new OrbitControls(camera, renderer.domElement);
    controls.target.copy(centre);
    // Until the user takes the camera, keep the whole board in view at any pane shape.
    let userMoved = false;
    controls.addEventListener("start", () => (userMoved = true));
    // The camera kept, while the stock lies as when it was placed; another lie is fitted anew, from the side the camera was on.
    // A tool drawn above the bar (a turn is open) takes more room: a camera kept from before it is fitted anew.
    const placed = axis?.tool ? `${lie}+tool` : lie;
    const plan = cameraPlan(keepCamera, placed);
    const refit = plan.kind === "refit" ? plan.direction : null;
    if (plan.kind === "keep") {
      camera.position.set(...plan.position);
      controls.target.set(...plan.target);
      controls.update();
      userMoved = true;
    }
    const keep = () => keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), placed);
    controls.addEventListener("change", () => {
      setLookFrom(sideOfCamera(camera.position.z, thickness));
      if (userMoved) keep();
    });
    // With a bar on the axis, the chuck and the tailstock are to be in view too.
    const fit = axis ? axis.box : { centre: [centre.x, centre.y, -thickness / 2] as V3, size: [width, depth, thickness] as V3 };
    const frame = () => {
      if (refit) {
        const to = fittedCamera(refit, fit.centre, fit.size, camera.fov, camera.aspect);
        controls.target.set(...to.target);
        camera.position.set(...(to.position as V3));
        controls.update();
        keep();
        return;
      }
      const vertical = THREE.MathUtils.degToRad(camera.fov) / 2;
      const horizontal = Math.atan(Math.tan(vertical) * camera.aspect);
      // A bar on the axis is fitted by the corners of the box round it, the chuck, the tailstock and the tool: it stands high and near.
      const distance = axis ? boxDistance([0, -0.77, 0.64], axis.box.size, camera.fov, camera.aspect) : Math.max(fit.size[0] / 2 / Math.tan(horizontal), fit.size[1] / 2 / Math.tan(vertical)) * 1.2;
      const from = new THREE.Vector3(0, -0.77, 0.64).multiplyScalar(distance);
      // The bed's view looks at the board's middle on its top; a bar's at the middle of its chuck, bar and tailstock.
      const aimAt = axis ? new THREE.Vector3(...axis.box.centre) : centre;
      controls.target.copy(aimAt);
      camera.position.copy(aimAt).add(from);
      controls.update();
    };
    // To the mirror of where the camera is, under the stock's middle plane or back above it, the target mirrored with it.
    look.current = (side) => {
      userMoved = true;
      const to = viewFor(side, camera.position.toArray(), controls.target.toArray(), thickness);
      controls.target.set(...to.target);
      camera.position.set(...to.position);
      controls.update();
      keep();
    };
    // To straight above the target, the target and the distance kept, so that the rings show: the view is made anew by this.
    lookDown.current = () => {
      userMoved = true;
      camera.position.set(...straightDownPosition(camera.position.toArray(), controls.target.toArray()));
      controls.update();
      keep();
    };
    // Looks at a place, from the side the camera is on, no farther than the board's reach: the view then stays where it is put.
    aim.current = (place) => {
      userMoved = true;
      const offset = camera.position.clone().sub(controls.target);
      offset.setLength(Math.min(offset.length(), reach * 0.9));
      controls.target.set(...place);
      camera.position.copy(controls.target).add(offset);
      controls.update();
    };

    const stock =
      axis && turned
        ? buildRoundStock(turned, axis, lie, color, turnedColoured ? least : null)
        : buildStock(preview, thickness, color, owners, colors, below, against ?? undefined, least, underside, againstBelow ?? undefined, walls);
    // The grid's cells begin where the core says, off the corner by under half a cell after some turns.
    // The round bar is made where it stands.
    const [startX, startY] = turned ? [0, 0] : (preview.start ?? [0, 0]);
    stock.position.set(startX, startY, 0);
    scene.add(stock);
    stockGroup.current = stock;
    if (axis) {
      const style = getComputedStyle(el);
      const token = (name: string, plain: string) => style.getPropertyValue(name).trim() || plain;
      const colours = { metal: token("--metal", AXIS_METAL.metal), metalDark: token("--metal-dark", AXIS_METAL.metalDark), line: token("--line-strong", AXIS_METAL.line), mark: token("--accent", AXIS_METAL.mark) };
      const { fixed, onStock } = buildAxis(axis, colours);
      if (turned) layRoundMark(onStock, turned, axis, lie);
      scene.add(fixed);
      // The mark over the stretch goes with the stock: a child of it, so that "Hide the stock" hides it, set back by the grid's own start.
      onStock.position.x -= startX;
      onStock.position.y -= startY;
      stock.add(onStock);
    }
    // In the scene and not in the stock: hidden by its own switch alone, and the pointer reads through it to the bar.
    const body = buildMill();
    standMill(body, millNow.current);
    scene.add(body);
    millMesh.current = body;
    // The parts of the 3D models, where they lie in the stock: drawn over the stock whatever is in front of them, as something
    // seen through it, since the stock itself is not. Here z is 0 at the stock's top; a part's place is counted up from the
    // stock's bottom.
    const model = new THREE.Group();
    for (const part of parts ?? []) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(part.triangles, 3));
      geometry.computeVertexNormals();
      const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: againstOn && onAgainst ? PART_COLOUR_COMPARING : PART_COLOUR, transparent: true, opacity: 0.4, depthTest: false, depthWrite: false, flatShading: true, side: THREE.DoubleSide }));
      mesh.position.set(part.at[0], part.at[1], part.at[2] - thickness);
      mesh.renderOrder = 4;
      model.add(mesh);
    }
    model.visible = modelOn.current;
    scene.add(model);
    modelGroup.current = model;
    const path = buildPath(preview, reach, color, hot);
    path.group.visible = false;
    scene.add(path.group);
    pathView.current = path;

    // Dimensions: lines in the scene, with labels laid over the canvas so that they stay upright.
    // On the axis the zero is the axis', X0 by the headstock, and not a corner of the stock.
    const zero = axisZero(filed, preview.built.stock.height, thickness);
    const dims = buildDimensions(preview, reach, getComputedStyle(el).color, origin, thickness, zero && axis && axis.x0 !== null ? [axis.x0, axis.y, axis.z] : zero, barOf(filed) === "round", isSlantLie(lie));
    dims.group.visible = dimensionsOn.current;
    scene.add(dims.group);
    const overlay = document.createElement("div");
    overlay.className = "dim-labels";
    overlay.style.display = dimensionsOn.current ? "" : "none";
    el.appendChild(overlay);
    const tags: { tag: HTMLElement; at: THREE.Vector3; off?: boolean }[] = dims.labels.map((label) => {
      const tag = document.createElement("span");
      tag.className = `dim-label${label.tone ? ` ${label.tone}` : ""}`;
      tag.textContent = label.text;
      overlay.appendChild(tag);
      return { tag, at: label.at };
    });

    // From the edges to the tool path: lines and labels of their own, set as the path shown changes.
    const edgeLines = new THREE.LineSegments(new THREE.BufferGeometry(), new THREE.LineBasicMaterial({ color: getComputedStyle(el).color, depthTest: false, transparent: true }));
    edgeLines.renderOrder = 5;
    edgeLines.visible = false;
    scene.add(edgeLines);
    const edgeTags = [0, 1, 2, 3].map(() => {
      const tag = document.createElement("span");
      tag.className = "dim-label";
      overlay.appendChild(tag);
      const entry = { tag, at: new THREE.Vector3(), off: true };
      tags.push(entry);
      return entry;
    });
    edges.current = (marks) => {
      const points: number[] = [];
      edgeTags.forEach((entry, i) => {
        const mark = marks[i];
        entry.off = !mark;
        if (!mark) return;
        entry.tag.textContent = mark.text;
        entry.at.copy(surfaceLine(points, mark, reach * 0.07, i % 2 ? -1 : 1));
      });
      edgeLines.geometry.dispose();
      edgeLines.geometry = new THREE.BufferGeometry();
      edgeLines.geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
      edgeLines.visible = points.length > 0;
    };
    const seen = new THREE.Vector3();
    const readout = document.createElement("span");
    readout.className = "dim-label readout";
    readout.style.display = "none";
    overlay.appendChild(readout);
    dimensions.current = { group: dims.group, labels: overlay };

    // The places that still join a part, ringed while the stock is looked at straight down (model/joinedRings.ts): laid over the canvas,
    // each put where its place projects. The heavier ring is the one a row of the table asked for.
    const ringLayer = document.createElement("div");
    ringLayer.className = "join-rings";
    el.appendChild(ringLayer);
    const ringTags = (rings ?? []).map((ring) => {
      const tag = document.createElement("span");
      tag.className = "join-ring";
      const circle = document.createElement("i");
      const text = document.createElement("b");
      text.textContent = ring.label;
      tag.append(circle, text);
      ringLayer.appendChild(tag);
      return { ring, tag, at: new THREE.Vector3(ring.at[0], ring.at[1], 0) };
    });
    const placeRings = () => {
      if (ringTags.length === 0) return;
      const { clientWidth: w, clientHeight: h } = el;
      const down = (ringsOnNow.current || ringedNow.current !== null) && straightDown(camera.position.toArray(), controls.target.toArray());
      for (const { ring, tag, at } of ringTags) {
        seen.copy(at).project(camera);
        const inFront = down && ringVisible(ring, ringedNow.current, ringsOnNow.current) && seen.z > -1 && seen.z < 1;
        tag.style.display = inFront ? "block" : "none";
        tag.classList.toggle("ringed", isRinged(ring, ringedNow.current));
        if (inFront) tag.style.transform = `translate(${((seen.x + 1) / 2) * w}px, ${((1 - seen.y) / 2) * h}px)`;
      }
    };

    const names = axis ? addAxisLabels(el, axis.labels) : null;

    const placeLabels = () => {
      if (!dimensionsOn.current) return;
      const { clientWidth: w, clientHeight: h } = el;
      for (const { tag, at, off } of tags) {
        seen.copy(at).project(camera);
        const inFront = !off && seen.z > -1 && seen.z < 1;
        tag.style.display = inFront ? "" : "none";
        if (inFront) tag.style.transform = `translate(${((seen.x + 1) / 2) * w}px, ${((1 - seen.y) / 2) * h}px) translate(-50%, -50%)`;
      }
    };
    const render = () => {
      lamp.intensity = sideOfCamera(camera.position.z, thickness) === "below" ? 1.6 : 0;
      renderer.render(scene, camera);
      placeLabels();
      names?.place(camera);
      placeRings();
    };
    redraw.current = render;
    // The camera as it was set up, which may be under the stock when it was kept there.
    setLookFrom(sideOfCamera(camera.position.z, thickness));
    controls.addEventListener("change", render);

    // The point of the simulated surface under the cursor, while no button is held.
    const raycaster = new THREE.Raycaster();
    const pointer = new THREE.Vector2();
    // What is under the pointer: shown as it moves with no button held, and, for a finger, where a tap lands.
    const show = (e: PointerEvent) => {
      readout.style.display = "none";
      if (!dimensionsOn.current && !against && !againstBelow && !turnedColoured) return;
      const rect = renderer.domElement.getBoundingClientRect();
      pointer.set(((e.clientX - rect.left) / rect.width) * 2 - 1, 1 - ((e.clientY - rect.top) / rect.height) * 2);
      raycaster.setFromCamera(pointer, camera);
      const { origin, direction } = raycaster.ray;
      const hit = turned ? raycaster.intersectObject(stock.children[0], false)[0]?.point : surfaceHit(preview, origin.toArray() as Vec3, direction.toArray() as Vec3);
      if (!hit) return;
      const said: string[] = [];
      if (dimensionsOn.current) said.push(placeWords(filed, hit, preview.built.stock.height, thickness));
      // From above the side up's difference is read, from below the face underneath's.
      const read = mapFor(sideOfCamera(camera.position.z, thickness), against, againstBelow, hasUnder);
      let off = read && !turned ? againstText(cellUnder(read, preview.cell, preview.start, hit.x, hit.y)) : null;
      if (axis && turned && turnedColoured) {
        const cell = roundCellAt(turned, axis, lie, hit);
        off = cell && againstText({ diff: cell.difference, bits: 0 });
      }
      if (off) said.push(off);
      if (said.length === 0) return;
      readout.textContent = said.join("   ");
      // Beside the cursor, flipped to its other side near the right and bottom edges.
      const [x, y] = [e.clientX - rect.left, e.clientY - rect.top];
      // The words are longer on the 4th axis.
      const flipX = x > rect.width - (axisOriginX(filed) === undefined ? 190 : 320) ? "translate(-100%, 0) translate(-14px, 0)" : "translate(14px, 0)";
      const flipY = y > rect.height - 50 ? "translate(0, -100%) translate(0, -10px)" : "translate(0, 16px)";
      readout.style.transform = `translate(${x}px, ${y}px) ${flipX} ${flipY}`;
      readout.style.display = "";
    };
    const onMove = (e: PointerEvent) => {
      if (e.buttons !== 0) return void (readout.style.display = "none");
      show(e);
    };
    // A touch that lands and lifts where it began is a tap: it shows the number there, as pointing does.
    let down: { x: number; y: number } | null = null;
    const onDown = (e: PointerEvent) => {
      readout.style.display = "none";
      down = { x: e.clientX, y: e.clientY };
    };
    const onUp = (e: PointerEvent) => {
      const began = down;
      down = null;
      if (e.pointerType === "mouse" || !began || Math.hypot(e.clientX - began.x, e.clientY - began.y) > TAP) return;
      show(e);
    };
    // A finger lifted is no pointer leaving: what a tap shows stays until the next tap elsewhere.
    const onLeave = (e: PointerEvent) => {
      if (e.pointerType === "mouse") readout.style.display = "none";
    };
    el.addEventListener("pointermove", onMove);
    el.addEventListener("pointerdown", onDown);
    el.addEventListener("pointerup", onUp);
    el.addEventListener("pointerleave", onLeave);

    const resize = () => {
      const { clientWidth: w, clientHeight: h } = el;
      if (w === 0 || h === 0) return;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      if (!userMoved) frame();
      render();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(el);
    resize();

    return () => {
      observer.disconnect();
      el.removeEventListener("pointermove", onMove);
      el.removeEventListener("pointerdown", onDown);
      el.removeEventListener("pointerup", onUp);
      el.removeEventListener("pointerleave", onLeave);
      overlay.remove();
      names?.remove();
      ringLayer.remove();
      dimensions.current = null;
      edges.current = () => {};
      controls.dispose();
      scene.traverse((object) => {
        const item = object as THREE.Mesh | THREE.LineSegments;
        item.geometry?.dispose();
        const material = item.material;
        if (Array.isArray(material)) material.forEach((m) => m.dispose());
        else material?.dispose();
      });
      renderer.dispose();
      renderer.domElement.remove();
      pathView.current = null;
      stockGroup.current = null;
      modelGroup.current = null;
      millMesh.current = null;
    };
  }, [preview, thickness, color, owners, below, underside, colors, keepCamera, lie, parts, against, againstBelow, rings, least, origin.x, origin.y, origin.z, hot, axis, walls, turned, turnedColoured]);

  useEffect(() => {
    modelOn.current = showModel;
    if (modelGroup.current) modelGroup.current.visible = showModel;
    redraw.current();
  }, [showModel, preview, thickness, color, owners, below, colors, keepCamera, parts, axis, walls, turned, turnedColoured]);

  // The rings are drawn as the camera moves; a change of the comparison or of the row asked for draws them again.
  useEffect(() => {
    redraw.current();
  }, [ringed, againstOn, onAgainst]);

  // A place asked to be ringed: the camera turns to look straight down, so that its ring shows at once. Only when the ringed place changes
  // to a new place, not on every new picture of the stock: the view made anew keeps the camera where it was put (`keepCamera`).
  const ringedKey = ringed ? `${ringed.model}:${ringed.place}` : "";
  useEffect(() => {
    if (ringedKey) lookDown.current();
    redraw.current();
  }, [ringedKey]);

  // A move put in hand: the slider goes to it and the camera turns to its place. After the view is made, which sets the camera.
  const handTick = hand ? rapidHand?.tick : undefined;
  useEffect(() => {
    if (!hand) return;
    setUpTo(hand.piece + 1 >= count ? null : hand.piece + 1);
    const at = hand.problem.at;
    if (at) aim.current([at.x, at.y, at.bit]);
    // Once for each move put in hand, and again where the view is made anew.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [handTick, preview, thickness, color, owners, below, underside, colors, keepCamera, parts, against, least, origin.x, origin.y, origin.z, axis, walls, turned, turnedColoured]);

  useEffect(() => {
    const path = pathView.current;
    if (path) {
      const place = hand?.problem.at;
      path.ring.visible = place !== undefined;
      if (place) path.ring.position.set(place.x, place.y, place.bit);
      path.group.visible = showPath;
      for (const set of path.sets) {
        set.lines.visible = !set.rapid || showRapids;
        // The pieces of this set that come before the last move shown.
        let n = 0;
        while (n < set.order.length && set.order[n] < shownMoves) n++;
        set.lines.geometry.setDrawRange(0, n * 2);
      }
      // The tool stands where the last move shown ends.
      // The mill stands there itself where it is drawn.
      path.marker.visible = shownMoves > 0 && shownMoves < count && !(mill && showTool);
      if (path.marker.visible) {
        const i = (shownMoves - 1) * PIECE;
        path.marker.position.set(preview.path[i + 3], preview.path[i + 4], Math.min(preview.path[i + 5], CEILING));
      }
    }
    if (stockGroup.current) stockGroup.current.visible = !(showPath && hideStock);
    // With the path and the dimensions both shown: how close the moves drawn cut to each edge.
    edges.current(showPath && showDimensions ? edgeMarks(preview.built.stock, pathReach(preview.path, preview.built.stats.perTool, shownMoves)) : []);
    redraw.current();
  }, [showPath, showDimensions, hideStock, showRapids, shownMoves, count, preview, thickness, color, owners, below, colors, keepCamera, hand, axis, walls, turned, turnedColoured, mill, showTool]);

  useEffect(() => {
    if (millMesh.current) standMill(millMesh.current, millNow.current);
    redraw.current();
  }, [mill, showTool]);

  useEffect(() => {
    dimensionsOn.current = showDimensions;
    const view = dimensions.current;
    if (view) {
      view.group.visible = showDimensions;
      view.labels.style.display = showDimensions ? "" : "none";
    }
    redraw.current();
  }, [showDimensions, preview, thickness, axis, walls, turned, turnedColoured]);

  const last = shownMoves > 0 ? (shownMoves - 1) * PIECE : -1;
  const lastTool = last >= 0 ? tools.find((t) => t.number === preview.path[last + 7]) : undefined;

  return (
    <div className="viewer">
      <div className="viewer-bar">
        <label className="check">
          <input type="checkbox" checked={showDimensions} onChange={(e) => setShowDimensions(e.target.checked)} />
          Show dimensions
        </label>
        <label className="check">
          <input type="checkbox" checked={showPath} onChange={(e) => setShowPath(e.target.checked)} />
          Show tool path
        </label>
        {parts && parts.length > 0 && (
          <label className="check">
            <input type="checkbox" checked={showModel} onChange={(e) => setShowModel(e.target.checked)} />
            Show the part
          </label>
        )}
        {onAgainst && (
          <label className="check">
            <input type="checkbox" checked={againstOn} disabled={notCompared !== undefined} onChange={(e) => onAgainst(e.target.checked)} />
            Compare with the part
            {notCompared && <span className="muted"> ({notCompared})</span>}
          </label>
        )}
        {mill && (
          <label className="check">
            <input type="checkbox" checked={showTool} onChange={(e) => setShowTool(e.target.checked)} />
            Tool
          </label>
        )}
        {onAgainst && againstOn && (turned ? turnedColoured : against || againstBelow) && (
          <ul className="path-legend against-legend" aria-label="Colours of the difference from the part">
            {legendEntries(color).map((entry) => (
              <li key={entry.kind}>
                <span className="swatch" style={{ background: entry.colour }} />
                {entry.label}
              </li>
            ))}
            <li>
              <span className="swatch ramp" style={{ background: `linear-gradient(90deg, ${legendRamp().from}, ${legendRamp().to})` }} />
              {legendScale(least)}
            </li>
          </ul>
        )}
        {showPath && (
          <>
            <label className="check">
              <input type="checkbox" checked={hideStock} onChange={(e) => setHideStock(e.target.checked)} />
              Hide the stock
            </label>
            <label className="check">
              <input type="checkbox" checked={showRapids} onChange={(e) => setShowRapids(e.target.checked)} />
              Moves in the air
            </label>
            <ul className="path-legend" aria-label="Colours of the tool path">
              {tools.map((t) => (
                <li key={t.number}>
                  <span className="swatch" style={{ background: t.color }} />T{t.number} {t.name}
                </li>
              ))}
              {showRapids && (
                <li>
                  <span className="swatch" style={{ background: rapidColor(color) }} />
                  In the air
                </li>
              )}
              {hot.length > 0 && (
                <li className="rapid-through">
                  <span className="swatch point" style={{ background: PROBLEM_COLOR }} />
                  Rapid through material
                </li>
              )}
            </ul>
          </>
        )}
      </div>
      <div className="viewer-stage">
        <div className="viewer-canvas" ref={host} role="img" aria-label="3D preview of the stock after cutting" />
        {(hasUnder || (lookFaces?.choices.length ?? 0) > 0) && (
          <span className="look-from">
            Look from
            <span className="seg wrap" role="group" aria-label={`Look at the stock from above, from below or from ${typeof lookFaces?.choices[0]?.look === "number" ? "an angle it was cut at" : "a face it was cut from"}`}>
              {(["above", "below"] as const)
                .filter((side) => side === "above" || hasUnder)
                .map((side) => (
                  <button
                    key={side}
                    type="button"
                    aria-pressed={lookFaces?.chosen == null && lookFrom === side}
                    onClick={() => {
                      lookFaces?.onChoose(null);
                      look.current(side);
                    }}
                  >
                    {side === "above" ? "Above" : "Below"}
                  </button>
                ))}
              {lookFaces?.choices.map((choice) => (
                <button
                  key={choice.look}
                  type="button"
                  aria-pressed={lookFaces.chosen === choice.look}
                  title={choice.title}
                  onClick={() => {
                    lookFaces.onChoose(choice.look);
                    look.current("above");
                  }}
                >
                  {choice.label}
                </button>
              ))}
            </span>
          </span>
        )}
      </div>
      {axis && <p className="axis-note">{[axisCaption(turned ? { ...axis, mark: { ...axis.mark, round: true } } : axis, !(showPath && hideStock)), walls?.note && !turned && !(showPath && hideStock) ? walls.note : ""].filter(Boolean).join(" ")}</p>}
      {showPath && count > 0 && (
        <div className="viewer-bar path-progress">
          <label htmlFor="path-up-to">Path shown</label>
          <span className="path-track">
            <input
              id="path-up-to"
              type="range"
              min={0}
              max={count}
              step={1}
              value={shownMoves}
              onChange={(e) => setUpTo(Number(e.target.value) >= count ? null : Number(e.target.value))}
              aria-valuetext={shownMoves >= count ? "the whole file" : `up to line ${last >= 0 ? preview.path[last + 8] : 0}`}
            />
            {hot.map((h) => (
              <span key={h.n} className={`path-tick${h === hand ? " in-hand" : ""}`} style={{ left: `${((h.piece + 1) / count) * 100}%` }} aria-hidden="true" />
            ))}
          </span>
          {scope !== undefined && hot.length > 0 && (
            <span className="rapid-hop">
              <button type="button" aria-label="The move through material before" onClick={() => hop(-1)}>
                ‹
              </button>
              Move {hand ? hand.n : "–"} of {rapidTotal}
              <button type="button" aria-label="The next move through material" onClick={() => hop(1)}>
                ›
              </button>
            </span>
          )}
          <span className="path-where" role="status">
            {shownMoves >= count
              ? "the whole file"
              : last < 0
                ? "nothing yet"
                : `up to line ${preview.path[last + 8]} of ${preview.built.stats.lines}${lastTool ? `, T${lastTool.number} ${lastTool.name}` : ""}`}
          </span>
          <span className="muted">The arrow keys step one move at a time.</span>
        </div>
      )}
      <p className="viewer-hint muted">
        Drag to turn, scroll to zoom, right-drag to move. Simulated at {simulatedCell ?? preview.cell} mm per cell from the G-code file{simulatedCell ? "s" : ""}.
        {showDimensions && " Dimensions are in mm; point at the stock to read a position and its depth."}
      </p>
    </div>
  );
}

/** A flat end mill of radius 1 and length 1, standing on its end, to be sized and put by `standMill`. */
function buildMill(): THREE.Mesh {
  const geometry = new THREE.CylinderGeometry(1, 1, 1, 32);
  geometry.rotateX(Math.PI / 2);
  geometry.translate(0, 0, 0.5);
  return new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: 0xa5acb6, roughness: 0.4, metalness: 0.4 }));
}

function standMill(mesh: THREE.Mesh, mill: MillStands | null): void {
  mesh.visible = mill !== null;
  if (!mill) return;
  mesh.position.set(...mill.at);
  mesh.scale.set(mill.radius, mill.radius, MILL_LONG);
}

/**
 * Adds a dimension line on the board's surface to `points`: the line, with a
 * short stroke across each end. Returns where its label stands, on the given
 * side of it (1 or -1).
 */
function surfaceLine(points: number[], mark: Mark, gap: number, side: number): THREE.Vector3 {
  const [a, b] = [new THREE.Vector3(...mark.a), new THREE.Vector3(...mark.b)];
  const along = b.clone().sub(a).normalize();
  const across = new THREE.Vector3(-along.y, along.x, 0).multiplyScalar(gap * 0.18);
  for (const [from, to] of [
    [a, b],
    [a.clone().add(across), a.clone().sub(across)],
    [b.clone().add(across), b.clone().sub(across)],
  ]) {
    points.push(from.x, from.y, from.z, to.x, to.y, to.z);
  }
  return a.clone().add(b).multiplyScalar(0.5).addScaledVector(across, side * 3.2);
}

const AXIS_COLORS ={ x: "#c0392b", y: "#1d8a4c", z: "#2f5fd0" } as const;

/**
 * The dimension lines of the part and the axes at the work origin. Drawn over
 * everything else, so that the stock never hides them.
 */
/** `zero`: the work origin where it is not the board's (`axisZero`), null for none shown. `roundBar`: said across, and no Y. `slant`: see `dimensionMarks`. */
function buildDimensions(preview: PocketPreview, reach: number, ink: string, origin: Origin, thickness: number, zero?: Vec3 | null, roundBar = false, slant = false): DimensionView {
  const { marks, outlines } = dimensionMarks(preview.built, roundBar, slant);
  const gap = reach * 0.07;
  const points: number[] = [];
  const labels: DimensionView["labels"] = [];
  const v = (p: Vec3) => new THREE.Vector3(...p);
  const segment = (a: THREE.Vector3, b: THREE.Vector3) => points.push(a.x, a.y, a.z, b.x, b.y, b.z);

  // Neighbouring lines on the surface are often short: their labels go to alternate sides, so they do not sit on each other.
  let side = 1;
  for (const mark of marks) {
    const [a, b, out] = [v(mark.a), v(mark.b), v(mark.out)];
    if (out.lengthSq() > 0) {
      // Clear of the board: the line stands off by the gap, joined to what it measures by two thin lines.
      const [from, to] = [a.clone().addScaledVector(out, gap), b.clone().addScaledVector(out, gap)];
      segment(from, to);
      for (const end of [a, b]) segment(end.clone().addScaledVector(out, gap * 0.2), end.clone().addScaledVector(out, gap * 1.2));
      labels.push({ at: from.clone().add(to).multiplyScalar(0.5).addScaledVector(out, gap * 0.45), text: mark.text });
    } else {
      labels.push({ at: surfaceLine(points, mark, gap, side), text: mark.text });
      side = -side;
    }
  }
  for (const { rect, text, labelInside } of outlines) {
    const [x0, y0, x1, y1] = rect;
    const corners = [v([x0, y0, 0]), v([x1, y0, 0]), v([x1, y1, 0]), v([x0, y1, 0])];
    corners.forEach((corner, i) => segment(corner, corners[(i + 1) % 4]));
    labels.push({ at: v([(x0 + x1) / 2, y1 + (labelInside ? -1 : 1) * gap * 0.55, 0]), text, tone: "quiet" });
  }

  const group = new THREE.Group();
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
  const lines = new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color: ink, depthTest: false, transparent: true }));
  lines.renderOrder = 5;
  group.add(lines);

  // The work origin: a point of the board, on its top face or on the bed under it. The directions of X, Y and Z never turn.
  const { width: stockWidth, height: stockHeight } = preview.built.stock;
  if (zero === null) return { group, labels };
  const [ox, oy, oz] = zero ?? originPoint(origin, stockWidth, stockHeight, thickness);
  const at = new THREE.Vector3(ox, oy, oz);
  const length = reach * 0.16;
  const axes: [keyof typeof AXIS_COLORS, Vec3][] = [
    ["x", [1, 0, 0]],
    ["y", [0, 1, 0]],
    ["z", [0, 0, 1]],
  ];
  for (const [name, direction] of axes) {
    const arrow = new THREE.ArrowHelper(v(direction), at, length, AXIS_COLORS[name], length * 0.22, length * 0.1);
    for (const part of [arrow.line, arrow.cone]) {
      const material = part.material as THREE.Material;
      material.depthTest = false;
      material.transparent = true;
      part.renderOrder = 6;
    }
    group.add(arrow);
    // The arrows point the true way; a label whose arrow leaves the board is set at its middle, on the board's side.
    const back = !zero && (name === "x" ? origin.x === "right" : name === "y" ? origin.y === "top" : false);
    const aside = new THREE.Vector3(name === "y" && back ? (origin.x === "right" ? -1 : 1) : 0, name === "x" && back ? (origin.y === "top" ? -1 : 1) : 0, 0).multiplyScalar(gap * 0.6);
    labels.push({ at: v(direction).multiplyScalar(length * (back ? 0.5 : 1.12)).add(at).add(aside), text: name.toUpperCase(), tone: name });
  }
  const [right, top] = zero ? [false, false] : [origin.x === "right", origin.y === "top"];
  labels.push({ at: new THREE.Vector3(ox + (right ? gap * 0.5 : -gap * 0.5), oy + (top ? gap * 0.5 : -gap * 0.5), oz), text: "X0 Y0 Z0", tone: "quiet" });
  return { group, labels };
}

/** The cut surface plus the four sides of the stock. With `against`, the stock is coloured by the difference from the parts (`againstColour`), in the colours for `color`. */
function buildStock(
  preview: PocketPreview,
  thickness: number,
  color: string,
  owners?: Uint8Array,
  palette?: string[],
  below?: { unders: Float32Array; floors: Float32Array },
  against?: AgainstMap,
  smallest?: number,
  underside?: Float32Array,
  againstBelow?: AgainstMap,
  walls?: Walls,
): THREE.Group {
  // Cut surfaces are drawn darker the deeper they lie; the sides a shade darker than the top.
  const top = new THREE.Color(color);
  const side = top.clone().multiplyScalar(0.82);
  // The stock's colour and each inlay's, and the same deep in a cut.
  const tones = (palette && palette.length > 0 ? palette : [color]).map((c, i) => (i === 0 ? top : new THREE.Color(c)));
  const deeps = tones.map((w) => w.clone().multiplyScalar(0.45));
  const { nx, ny, cell, heights } = preview;
  const step = displayStep(nx, ny);
  const dx = Math.ceil(nx / step);
  const dy = Math.ceil(ny / step);

  // When thinning, keep the deepest cell of each block so narrow cuts stay visible.
  const z = new Float32Array(dx * dy);
  const whose = new Uint8Array(dx * dy);
  // Under a glued-in inlay: its underside, and the surface it was put on.
  const under = new Float32Array(dx * dy).fill(NaN);
  const floor = new Float32Array(dx * dy).fill(NaN);
  let lowest = 0;
  for (let j = 0; j < dy; j++) {
    for (let i = 0; i < dx; i++) {
      let min = Infinity;
      for (let jj = j * step; jj < Math.min(ny, (j + 1) * step); jj++) {
        for (let ii = i * step; ii < Math.min(nx, (i + 1) * step); ii++) {
          const h = heights[jj * nx + ii];
          if (h < min) {
            min = h;
            if (owners) whose[j * dx + i] = owners[jj * nx + ii] < tones.length ? owners[jj * nx + ii] : 0;
            if (below) {
              under[j * dx + i] = below.unders[jj * nx + ii];
              floor[j * dx + i] = below.floors[jj * nx + ii];
            }
          }
        }
      }
      z[j * dx + i] = min;
    }
  }
  // After a turn: the underside as the side up sees it, thinned to this grid keeping the highest of each block.
  const highest = thinUnderside(underside, nx, ny, step);
  const blocks = thinBlocks(heights, underside, nx, ny, step, thickness);
  const bodies = below !== undefined && whose.some((w) => w > 0);
  // With glued-in inlays drawn as bodies of their own, the stock is what lies under them.
  const lifted = (k: number) => bodies && whose[k] > 0 && !Number.isNaN(floor[k]);
  const board = (k: number) => (lifted(k) ? floor[k] : z[k]);
  // Where the board is cut right through, nothing of it is drawn.
  // Without an underside that is where the cut reaches the bottom of the board;
  // With one, where a cell of the block is open: a block with none is a web, drawn with the least thickness its cells have.
  const tops = Float32Array.from({ length: dx * dy }, (_, k) => board(k));
  const hole = blocks ? blocks.open : openCells(tops, null, thickness);
  const foots = highest && blocks ? drawnFeet(tops, highest, blocks) : null;
  for (let k = 0; k < dx * dy; k++) {
    // The deepest floor that is drawn is the darkest.
    if (!hole[k] && board(k) < lowest) lowest = board(k);
  }
  const xAt = (i: number) => Math.min(nx * cell, (i + 0.5) * step * cell);
  const yAt = (j: number) => Math.min(ny * cell, (j + 0.5) * step * cell);

  const positions = new Float32Array(dx * dy * 3);
  const colors = new Float32Array(dx * dy * 3);
  const colour = new THREE.Color();
  const blend = new THREE.Color();
  // The colours of the differences on this stock, taken once and not for each vertex.
  const differenceColours = againstColours(color);
  for (let j = 0; j < dy; j++) {
    for (let i = 0; i < dx; i++) {
      const k = j * dx + i;
      const height = board(k);
      const of = lifted(k) ? 0 : whose[k];
      positions.set([xAt(i), yAt(j), height], k * 3);
      colour.copy(tones[of]).lerp(deeps[of], lowest < 0 && height < 0 ? Math.min(1, height / lowest) * 0.85 : 0);
      // Where the stock differs from a part, the colour of the difference is laid over it; elsewhere it is as it was.
      // Not under a glued-in inlay drawn as a body: the difference is of its top, which is coloured there.
      const said = against && against.dx === dx && against.dy === dy && !lifted(k) ? againstColour(against.diff[k], against.bits[k], smallest, differenceColours) : null;
      if (said) colour.lerp(blend.set(said.colour), said.mix);
      colors.set([colour.r, colour.g, colour.b], k * 3);
    }
  }
  const { index, rims } = openSurface(dx, dy, hole);
  const surface = new THREE.BufferGeometry();
  surface.setAttribute("position", new THREE.BufferAttribute(positions, 3));
  surface.setAttribute("color", new THREE.BufferAttribute(colors, 3));
  surface.setIndex(new THREE.BufferAttribute(index, 1));
  surface.computeVertexNormals();

  // Sides: a strip from the surface's edge down to the bottom of the board.
  const edge: number[] = [];
  for (let i = 0; i < dx; i++) edge.push(i);
  for (let j = 1; j < dy; j++) edge.push(j * dx + dx - 1);
  for (let i = dx - 2; i >= 0; i--) edge.push((dy - 1) * dx + i);
  for (let j = dy - 2; j >= 1; j--) edge.push(j * dx);
  // The front and back faces drawn from their own views stand in for the plain strips along those two edges.
  const walled = (["front", "back"] as const).filter((face) => walls?.views[face]);
  const walledRow = (k: number, next: number) => walled.some((face) => Math.floor(k / dx) === (face === "front" ? 0 : dy - 1) && Math.floor(next / dx) === Math.floor(k / dx));
  const sidePositions = new Float32Array(edge.length * 6);
  const sideIndex: number[] = [];
  edge.forEach((k, e) => {
    const [x, y, top] = [positions[k * 3], positions[k * 3 + 1], positions[k * 3 + 2]];
    // Where a hole reaches the edge, the side is cut away there too.
    const [from, to] = wallSpan(top, footAt(foots, k, thickness));
    sidePositions.set([x, y, from, x, y, to], e * 6);
    const next = (e + 1) % edge.length;
    if (!walledRow(k, edge[next])) sideIndex.push(e * 2, e * 2 + 1, next * 2, next * 2, e * 2 + 1, next * 2 + 1);
  });
  const sides = new THREE.BufferGeometry();
  sides.setAttribute("position", new THREE.BufferAttribute(sidePositions, 3));
  sides.setIndex(sideIndex);
  sides.computeVertexNormals();

  // The walls of the holes: from the surface's edge round each down to the bottom of the board.
  const wallPositions = new Float32Array(rims.length * 9);
  for (let r = 0; r < rims.length; r += 2) {
    const [p, q] = [rims[r] * 3, rims[r + 1] * 3];
    const [px, py, pz, qx, qy, qz] = [positions[p], positions[p + 1], positions[p + 2], positions[q], positions[q + 1], positions[q + 2]];
    const [pf, qf] = [footAt(foots, rims[r], thickness), footAt(foots, rims[r + 1], thickness)];
    wallPositions.set([px, py, pz, px, py, pf, qx, qy, qz, qx, qy, qz, px, py, pf, qx, qy, qf], r * 9);
  }
  const rimWalls = new THREE.BufferGeometry();
  rimWalls.setAttribute("position", new THREE.BufferAttribute(wallPositions, 3));
  rimWalls.computeVertexNormals();

  // Pushed back a little in depth, so that the tool path lying on the cut surface shows through cleanly.
  const behind = { polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 };
  const group = new THREE.Group();
  group.add(new THREE.Mesh(surface, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85, metalness: 0, ...behind })));
  const sideMaterial = new THREE.MeshStandardMaterial({ color: side, roughness: 0.9, metalness: 0, side: THREE.DoubleSide, ...behind });
  group.add(new THREE.Mesh(sides, sideMaterial));
  if (rims.length > 0) group.add(new THREE.Mesh(rimWalls, sideMaterial));
  if (walls && walled.length > 0) group.add(...buildFaces(walls, walled, { dx, dy, positions, foots, thickness, step: step * cell, start: preview.start ?? [0, 0], side, deep: top.clone().multiplyScalar(0.45), behind }));
  if (foots) {
    // The under surface, seen from below and through the open places: the colour of the top, a shade darker for each cut, the further
    // from the under face the darker, as the top is by depth.
    const heightsUnder = underHeights(foots, thickness);
    const belly = new Float32Array(dx * dy * 3);
    let furthest = 0;
    for (let k = 0; k < dx * dy; k++) furthest = Math.max(furthest, heightsUnder[k] + thickness);
    const shade = new THREE.Color();
    const underPositions = new Float32Array(dx * dy * 3);
    for (let k = 0; k < dx * dy; k++) {
      underPositions.set([positions[k * 3], positions[k * 3 + 1], heightsUnder[k]], k * 3);
      shade.copy(top).multiplyScalar(0.9 - (furthest > 0 ? Math.min(1, (heightsUnder[k] + thickness) / furthest) * 0.4 : 0));
      // The face underneath differs from a part: the colour of the difference over it, as the top has it (what is left between the sides is
      // material left here too).
      const said = againstBelow && againstBelow.dx === dx && againstBelow.dy === dy ? againstColour(againstBelow.diff[k], againstBelow.bits[k], smallest, differenceColours) : null;
      if (said) shade.lerp(blend.set(said.colour), said.mix);
      belly.set([shade.r, shade.g, shade.b], k * 3);
    }
    const underGeometry = new THREE.BufferGeometry();
    underGeometry.setAttribute("position", new THREE.BufferAttribute(underPositions, 3));
    underGeometry.setAttribute("color", new THREE.BufferAttribute(belly, 3));
    underGeometry.setIndex(new THREE.BufferAttribute(index, 1));
    underGeometry.computeVertexNormals();
    group.add(new THREE.Mesh(underGeometry, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.9, metalness: 0, side: THREE.DoubleSide, ...behind })));
  }
  if (bodies) group.add(buildBodies({ dx, dy, z, whose, under, lowest, xAt, yAt, tones, deeps, behind, against: against && against.dx === dx && against.dy === dy ? against : undefined, smallest, stock: color }));
  return group;
}

/**
 * The inlays that were glued in, as bodies of their own on the stock: their tops,
 * and their edges down to their undersides. Where a body stands off the board,
 * as a backer does over the saw gap, its edge stops there and the gap shows;
 * where it sits in the board, its top runs on into the board's surface. Each
 * has its underside too, for the view from below.
 */
function buildBodies(grid: {
  dx: number;
  dy: number;
  z: Float32Array;
  whose: Uint8Array;
  under: Float32Array;
  lowest: number;
  xAt: (i: number) => number;
  yAt: (j: number) => number;
  tones: THREE.Color[];
  deeps: THREE.Color[];
  behind: object;
  /** The difference from the parts, where it is drawn: the tops of the bodies are coloured by it as the board is. */
  against?: AgainstMap;
  smallest?: number;
  /** The stock's colour, which the difference's colours are chosen for. */
  stock: string;
}): THREE.Mesh {
  const { dx, dy, z, whose, under, lowest, xAt, yAt, tones, deeps, against, smallest, stock } = grid;
  const blend = new THREE.Color();
  // A gap under this is none: the inlay sits on what is beside it.
  const GAP = 0.05;
  const positions: number[] = [];
  const colors: number[] = [];
  const colour = new THREE.Color();
  const corner = new THREE.Color();
  const wall = new THREE.Color();
  // The colours of the differences on this stock, taken once and not for each vertex.
  const differenceColours = againstColours(stock);
  const push = (x: number, y: number, height: number, c: THREE.Color) => {
    positions.push(x, y, height);
    colors.push(c.r, c.g, c.b);
  };

  // What each square of the grid is drawn as: whose it is, how high its top is at each corner, and how low its edge goes.
  type Square = { of: number; tops: number[]; feet: number[]; hovers: boolean; ks: number[] };
  const squares: (Square | null)[] = new Array((dx - 1) * (dy - 1)).fill(null);
  const at = (i: number, j: number) => (i < 0 || j < 0 || i >= dx - 1 || j >= dy - 1 ? null : squares[j * (dx - 1) + i]);
  for (let j = 0; j < dy - 1; j++) {
    for (let i = 0; i < dx - 1; i++) {
      const ks = [j * dx + i, j * dx + i + 1, (j + 1) * dx + i + 1, (j + 1) * dx + i];
      let [of, top, foot, beside] = [0, -Infinity, Infinity, -Infinity];
      for (const k of ks) {
        if (whose[k] > 0) {
          of = Math.max(of, whose[k]);
          top = Math.max(top, z[k]);
          if (!Number.isNaN(under[k])) foot = Math.min(foot, under[k]);
        } else {
          beside = Math.max(beside, z[k]);
        }
      }
      if (of === 0) continue;
      if (foot === Infinity) foot = top;
      // Standing off what is beside it: the top stays level to the edge, and the edge stops at the underside.
      const hovers = foot > beside + GAP;
      const lowest = foot;
      squares[j * (dx - 1) + i] = {
        of,
        hovers,
        ks,
        tops: ks.map((k) => (whose[k] > 0 ? z[k] : hovers ? top : z[k])),
        // The underside at each corner: the inlay's own there, else the lowest of the square.
        feet: ks.map((k) => (whose[k] > 0 && !Number.isNaN(under[k]) ? under[k] : lowest)),
      };
    }
  }

  for (let j = 0; j < dy - 1; j++) {
    for (let i = 0; i < dx - 1; i++) {
      const square = at(i, j);
      if (!square) continue;
      const xs = [xAt(i), xAt(i + 1), xAt(i + 1), xAt(i)];
      const ys = [yAt(j), yAt(j), yAt(j + 1), yAt(j + 1)];
      const shade = (height: number) => colour.copy(tones[square.of]).lerp(deeps[square.of], lowest < 0 && height < 0 ? (height / lowest) * 0.85 : 0);
      for (const c of [0, 1, 3, 1, 2, 3]) {
        const top = shade(square.tops[c]);
        const said = against ? againstColour(against.diff[square.ks[c]], against.bits[square.ks[c]], smallest, differenceColours) : null;
        if (said) top.lerp(blend.set(said.colour), said.mix);
        push(xs[c], ys[c], square.tops[c], top);
      }
      // The underside, seen from below and through a gap: a shade darker, as it lies in shadow.
      const belly = corner.copy(tones[square.of]).multiplyScalar(0.6);
      for (const c of [0, 3, 1, 1, 3, 2]) push(xs[c], ys[c], Math.min(square.feet[c], square.tops[c]), belly);
      if (!square.hovers) continue;
      // An edge towards a square without this inlay: a wall from the top down to the underside.
      const edge = wall.copy(tones[square.of]).multiplyScalar(0.82);
      const sides: [number, number, number, number][] = [
        [0, 1, 0, -1],
        [1, 2, 1, 0],
        [2, 3, 0, 1],
        [3, 0, -1, 0],
      ];
      for (const [a, b, di, dj] of sides) {
        if (at(i + di, j + dj)) continue;
        push(xs[a], ys[a], square.tops[a], edge);
        push(xs[a], ys[a], square.feet[a], edge);
        push(xs[b], ys[b], square.tops[b], edge);
        push(xs[b], ys[b], square.tops[b], edge);
        push(xs[a], ys[a], square.feet[a], edge);
        push(xs[b], ys[b], square.feet[b], edge);
      }
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(positions), 3));
  geometry.setAttribute("color", new THREE.BufferAttribute(new Float32Array(colors), 3));
  geometry.computeVertexNormals();
  return new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85, metalness: 0, side: THREE.DoubleSide, ...grid.behind }));
}

/** Cutting moves, a set of lines per tool, and the moves in the air; with a marker for the tool. */
function buildPath(preview: PocketPreview, reach: number, stock: string, hot: readonly ProblemPiece[]): PathView {
  const { path } = preview;
  const cuts = new Map<number, { points: number[]; order: number[] }>();
  const rapids = { points: [] as number[], order: [] as number[] };
  // A move through material is drawn by the problem lines below, in their own colour: no plain rapid line under it.
  const through = new Set(hot.map((h) => h.piece));
  for (let i = 0; i < path.length; i += PIECE) {
    if (through.has(i / PIECE)) continue;
    let set = rapids;
    if (path[i + 6] !== 1) {
      if (!cuts.has(path[i + 7])) cuts.set(path[i + 7], { points: [], order: [] });
      set = cuts.get(path[i + 7])!;
    }
    set.points.push(path[i], path[i + 1], Math.min(path[i + 2], CEILING), path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
    set.order.push(i / PIECE);
  }
  const lines = (points: number[], color: string, opacity: number) => {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(points), 3));
    return new THREE.LineSegments(geometry, new THREE.LineBasicMaterial({ color, transparent: opacity < 1, opacity }));
  };
  const group = new THREE.Group();
  const sets: PathView["sets"] = [];
  // Maps keep the order of first use, which is the order the tools are loaded.
  [...cuts.values()].forEach((set, index) => {
    sets.push({ lines: lines(set.points, toolColor(index, stock), 1), order: set.order, rapid: false });
  });
  sets.push({ lines: lines(rapids.points, rapidColor(stock), 0.55), order: rapids.order, rapid: true });
  for (const set of sets) group.add(set.lines);

  // A cone standing on its point, where the tool's tip is.
  const tall = reach * 0.07;
  const cone = new THREE.ConeGeometry(tall * 0.22, tall, 24);
  cone.rotateX(-Math.PI / 2);
  cone.translate(0, 0, tall / 2);
  const marker = new THREE.Mesh(cone, new THREE.MeshStandardMaterial({ color: 0x2b2f33, roughness: 0.5, metalness: 0.3 }));
  marker.visible = false;
  group.add(marker);

  // The moves through material, whole, red, over what is drawn: through the stock too, where they lie in it.
  const problems = new THREE.Group();
  const [lineAt, places]: [number[], number[]] = [[], []];
  for (const { piece, problem } of hot) {
    const i = piece * PIECE;
    lineAt.push(path[i], path[i + 1], Math.min(path[i + 2], CEILING), path[i + 3], path[i + 4], Math.min(path[i + 5], CEILING));
    if (problem.at) places.push(problem.at.x, problem.at.y, problem.at.bit);
  }
  const over = (object: THREE.Line | THREE.Points) => {
    object.renderOrder = 6;
    return object;
  };
  const hotGeometry = new THREE.BufferGeometry();
  hotGeometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(lineAt), 3));
  problems.add(over(new THREE.LineSegments(hotGeometry, new THREE.LineBasicMaterial({ color: PROBLEM_COLOR, transparent: false, opacity: 1, depthTest: false }))));
  const placesGeometry = new THREE.BufferGeometry();
  placesGeometry.setAttribute("position", new THREE.BufferAttribute(new Float32Array(places), 3));
  problems.add(over(new THREE.Points(placesGeometry, new THREE.PointsMaterial({ color: PROBLEM_COLOR, size: 7, sizeAttenuation: false, depthTest: false }))));
  group.add(problems);
  // A ring in the plane of the board round the place of the move in hand.
  const ring = new THREE.Mesh(new THREE.RingGeometry(reach * 0.022, reach * 0.03, 40), new THREE.MeshBasicMaterial({ color: PROBLEM_COLOR, side: THREE.DoubleSide, depthTest: false }));
  ring.renderOrder = 6;
  ring.visible = false;
  group.add(ring);
  return { group, sets, marker, problems, ring };
}
