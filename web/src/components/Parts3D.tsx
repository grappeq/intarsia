import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import type { Design, DesignRegion, PlacedModel } from "../core/types";
import { pointedWhole, stepPicked, type Picked, type Target } from "../model/levels";
import { clearedWhole, openStep } from "../model/downToPart";
import { rimReachAt, aimOffered, aimPassed, aimPointed, aimWords, faceTable, facesFit, facesOfMesh, partOutline, sameTarget, tableCache, targetCut, targetPicked, wholeAction, type Aim, type FaceTable, type PickTable } from "../model/pickFace";
import type { PartFace } from "../model/reader";
import { capLooks, givingWay, partColour, rimLooks, pickedColour, pointedColour, PART_GREY, shapeLook, shapeTop, tagHot, tagSpot, type Look, type ShapeTag } from "../model/tiedLook";
import { partsBox, shownNote, viewDistance } from "../model/shown";
import { pickAction, pressTracker } from "../model/turnRings";
import { useParts, useShownParts } from "../model/useOutlines";
import { useLoading, useShows3d } from "./PartLoading";
import { ProgressLine } from "./Progress";
import { partPickable } from "../state/arrangeParts";
import { useApp, useDispatch, type Action } from "../state/store";
import { lieKey, pointLying, regionsLying, shownLying, tagLying } from "../model/lying";
import { FIRST_LIE, sizeLying } from "../model/lie";
import { axisCaption, boxDistance, boxWith, fitBox } from "../model/axisView";
import { barHolding, plainRoundBar } from "../model/barHolding";
import { useMaterialHeldOf } from "../state/useMaterialHeld";
import { useJawsOnBar } from "../state/useJawsOnBar";
import { addAxisLabels } from "./axisLabels";
import { buildBarScene, followChucks, holdingColours } from "./barScene";
import { followFirstTop } from "./firstTopMark";
import { useFirstTopShown } from "../state/firstTopView";
import { ClearancesBar, useClearances } from "./Clearances";
import { barOutline, stockBlock } from "./barOutline";
import { buildRoundStock } from "./roundStock";
import { usePickView } from "../state/pickingNow";
import { shownBy } from "../model/pickingFace";
import { sidesNow } from "../model/sidesNow";
import { angleKey, partsAtAngle, pointAtAngle, sizeAtAngle, viewTurnedBy } from "../model/slantLying";
import { slantSizeOfSide } from "../model/slantThickness";
import "./parts3dSide.css";
import { slantAt } from "../model/edgeView";
import { angleNews, angleWhy } from "../model/angleShapes";
import { useSidesOf } from "../state/useStepSides";
import { liveSwing, NO_SWING_POSE, poseIsReset, poseWhenSwingEnds, subscribeSwing, liveSwingPose, type LiveSwing, type SwingPose } from "../state/turnSwingLive";
import { cameraPlan, copyCamera, directionOf, fittedToBox, keepAt, shiftedCamera, stockCentre, swingCentreOffset, turnFitDistance, type CameraKept } from "../model/turnCamera";
import { partName } from "../model/scaledPart";
import { useUnreachedMark } from "../state/unreachedMark";
import { chucksView } from "../state/chucksView";
import { faceRunAt, firstDirection, flatDirection, pressedFace, type FacePress, type Vec3 } from "../state/bringUp";
import { FaceMenu, type FaceMenuAt } from "./FaceMenu";
import { bringsUp } from "../state/bringUp";
import { bringAsk } from "../state/bringAsk";
import { holdingInFront } from "../model/latheFaces";
import type { PartPicking, PickHit } from "../model/partPicking";
import { usePartPicking } from "../model/usePartPicking";
import { MODES, useModes } from "./modes";
import type { ModeNow } from "./modes/mode";
import { bodyPointer, meshPoser } from "./modes/scene";
import { tookClick } from "../state/editMode";
import { partsIn } from "../state/arrangeParts";
import type { KeptCamera } from "./Viewer3D";

/** The plain colour of a part where the page sets none: a neutral grey, far from the blue of what is picked. It stands in for another on a stock too near it. */
const PART = PART_GREY.light;

/** What the scene reads of the page while it lives, set anew with each draw of the component. */
interface Live {
  editing: boolean;
  /** While shapes are picked: the levels of a part can be picked, with no step open or a Pocket. */
  levels: boolean;
  /** What is picked: the open step's shapes and levels, or the selection's. */
  picked: Picked;
  /** A step is open. */
  stepOpen: boolean;
  /** The open step's type, for the part's plain edges, which only a chamfer shows (`shapeHidden`). */
  open: { type: string } | undefined;
  /** Whether a shape gives way to the pointer, the open step not cutting it, as in the drawing (`givesWay`): what lies under it is pointed at. */
  yields: (shape: number) => boolean;
  /** Whether a slope the open step does not hold is lit as cut: a pocket down to the part that holds its part's outline whole (`clearedWhole`). */
  cleared: (shape: number) => boolean;
  /** What is pointed at, from here, the card or the drawing. */
  hovered: Target | null;
  /** The shapes of the open step that have nothing to cut: picked, they are not drawn as cut. */
  nothing: ReadonlySet<number>;
  /** The number tags of the open step's shapes. */
  tags: readonly ShapeTag[];
  /** A part's shapes in the drawing. */
  regionsOf: (id: number) => DesignRegion[];
  /** A part's faces as its mesh has them, and its triangles in its file's axes, when its file is read. */
  facesOf: (id: number) => { faces?: PartFace[]; file: Float32Array } | undefined;
  /** The drawing's shapes, all of them: when they are others, a part's table of faces is worked out again. */
  allRegions: readonly DesignRegion[];
  /** A part's file as read, and its body: when they are others, its table is worked out again. */
  fileOf: (id: number) => { part: object; body: number | undefined } | undefined;
  thickness: number;
  pickable: (id: number) => boolean;
  /** The parts shown as selected. */
  chosen: ReadonlySet<number>;
  /** The modes of the drawing's editing as the page has them: each draws its own scene. */
  modes: ModeNow[];
  /** The drawn shapes selected, for a mode's drag of what is selected. */
  selected: number[];
  design: Design;
  stock: [number, number, number];
  dispatch: (action: Action) => void;
  /** The part as it is placed now, or undefined. */
  model: (id: number) => PlacedModel | undefined;
  /** A face of a part that no side reaches, asked to be shown: its triangles are lit as pointed at. */
  marked: { model: number; face?: number } | null;
  /** Opens "Bring this face up" at a place in the window, for a face looking out as `normal` in the view. */
  askFace: (x: number, y: number, normal: Vec3) => boolean;
  /** Whether a turn on the 4th axis is open and asks for faces, and where the face of a triangle, looking out as `normal` in the view, looks in the material as it first lay. */
  bringing: () => boolean;
  faceDirection: (part: number, triangle: number, normal: Vec3) => Vec3;
  /** What is picked on the parts now, but for their shapes: a triangle is asked of it first. */
  picking: PartPicking | null;
}

/** What the component can ask of the scene it has made. */
interface Scene {
  sync: () => void;
  /** Puts the pose of a swing back to none, where no swing is live. */
  resetPose: () => void;
}

interface Props {
  /** The drawing: its parts can be clicked in the view, and changed there by a mode. */
  design: Design;
  /** The stock's size along X and Y and its thickness, mm. */
  stock: [number, number, number];
  /** The colour of the stock, as #rrggbb (`stockColor`). */
  color: string;
  /** Filled in as the camera is moved, and read when the view is set up again. */
  keepCamera?: KeptCamera;
  /** The shapes of the open step that have nothing to cut. */
  nothing?: ReadonlySet<number>;
  /** The open step's shapes by number, to be tagged. */
  tags?: readonly ShapeTag[];
}

const NO_SHAPES: ReadonlySet<number> = new Set();
const NO_TAGS: readonly ShapeTag[] = [];

/** The stock as a block that can be seen through, with the parts of the 3D models where they lie in it, and a bar on the 4th axis as it is held. Z is up from the stock's bottom. */
export function Parts3D({ design, stock, color, keepCamera, nothing = NO_SHAPES, tags = NO_TAGS }: Props) {
  const models = design.models ?? [];
  const host = useRef<HTMLDivElement>(null);
  const [broken, setBroken] = useState(false);
  const firstTop = useFirstTopShown();
  const { parts: laid, key: laidKey, shown: showable, reading } = useShownParts(models);
  // While the project's parts are first loaded and none can be shown yet, a card stands where they will appear.
  useShows3d();
  const loading = useLoading();
  const unseen = loading !== null && showable === 0 && models.length > 0;

  const { arranging, project, selection, selectedLevels, selectedParts, activeStepId, hovered } = useApp();
  const dispatch = useDispatch();
  // The parts as the reader made them: their faces, to tell what each face of a part in the view is.
  const read = useParts(models);
  const active = project.steps.find((j) => j.id === activeStepId);
  const picked: Picked = active ? stepPicked(active) : { ids: selection, levels: selectedLevels };
  const modes = useModes(design).all.map((one) => one.now);
  const chosenParts = partsIn(design, selectedParts).map((model) => model.id);
  // The side the view shows: the part, its shapes and their tags as the material lies when that side is up. Not while the drawing is edited.
  const pick = usePickView(true);
  // At a slant of a bar on the axis there is no lie: the bar stands at this angle (`slantLying.ts`).
  const angle = arranging ? undefined : pick.angle;
  const lay = arranging ? null : pick.lie;
  const turnOpen = !arranging && pick.turn === true;
  const face = arranging ? "top" : shownBy(pick);
  const lie = angle === undefined ? lieKey(lay) : angleKey(angle);
  // The stock as it lies is the first lie's size turned with the material: a quarter spin swaps its width and depth. `stock` is as it first lay.
  // At a slant the size is the one the core says for the side, and nothing is drawn until it has.
  const [first0, first1, first2] = stock;
  const sides = useSidesOf(project);
  // An open turn may have no side yet, or one of the angle before: its size is worked out here.
  const slantSize = angle === undefined ? null : turnOpen ? sizeAtAngle(angle, stock, project.base.bar === "round") : slantSizeOfSide(sidesNow(sides, project.steps), pick.side);
  const waiting = angle !== undefined && !slantSize;
  const [width, depth, thickness] = slantSize ?? sizeLying(lay ?? FIRST_LIE, stock);
  const marked = useUnreachedMark(project.id);
  useSyncExternalStore(angleNews.subscribe, angleNews.version);
  // A bar on the 4th axis: the chucks and the tailstock, as the view of the stock draws them; the same sizes give the same object.
  const held = useMaterialHeldOf(project);
  const jaws = useJawsOnBar(project)?.now;
  const axisKey = JSON.stringify(waiting ? null : barHolding(held, project, { lie, depth, thickness, turnOpen }, jaws));
  const axis = useMemo(() => JSON.parse(axisKey) as ReturnType<typeof barHolding>, [axisKey]);
  const round = project.base.bar === "round";
  const unsaid = axis !== null && !!project.base.lengthNotSaid;
  const clearances = useClearances(project, axis, lie);
  const parts = useMemo(
    () => (angle === undefined ? shownLying(laid, lay, stock) : waiting ? [] : partsAtAngle(laid, angle, stock, [width, depth, thickness])),
    [laid, lie, first0, first1, first2, width, depth, thickness, waiting], // eslint-disable-line react-hooks/exhaustive-deps
  );
  const key = `${laidKey}|${lie}|${turnOpen}`;
  // The parts as the scene is made of them, read when it is made.
  const shown = useRef(parts);
  shown.current = parts;
  // The shapes of the face that is up, as the material lies; and the open step's tags and the mark placed as it lies.
  const lied = useMemo(() => regionsLying(design.regions, face, lay, stock), [design.regions, face, lie, first0, first1, first2]); // eslint-disable-line react-hooks/exhaustive-deps
  const tagsShown = useMemo(() => {
    const own = tags.map((tag) => tagLying(tag, face, lay, stock));
    if (!marked || arranging) return own;
    const place: Vec3 = [marked.at[0], marked.at[1], marked.height];
    const [x, y, z] = angle !== undefined ? pointAtAngle(angle, stock, [width, depth, thickness], place) : lay ? pointLying(lay, stock, place) : place;
    return [...own, { id: -1, label: "▲", x, y, z, room: 0 }];
  }, [tags, face, lie, marked, arranging, first0, first1, first2, width, depth, thickness]); // eslint-disable-line react-hooks/exhaustive-deps
  const picking = usePartPicking(project, active, models, arranging, laid, [stock[1] / 2, stock[2] / 2]);
  const tip = useRef<HTMLDivElement>(null);
  // Kept over the scenes: a press may have the view made anew before the release (`pressedFace`).
  const facePress = useRef<FacePress | null>(null);
  const view = useRef<Scene | null>(null);
  // The menu a right click or a long press on a face of a part opens: "Bring this face up".
  const [faceMenu, setFaceMenu] = useState<FaceMenuAt | null>(null);
  const closeFaceMenu = useCallback(() => setFaceMenu(null), []);
  // The camera of an open turn: the one kept from before it was opened, and where the camera is now (the user's own zoom and orbit).
  const turnCam = useRef<{ saved: CameraKept | null; now: { position: [number, number, number]; target: [number, number, number] } | null }>({ saved: null, now: null });
  // Whether a swing is going on: a change of it makes this drawn again, so that the pose is put back after React has committed.
  const swingLive = useSyncExternalStore(subscribeSwing, () => liveSwing() !== null, () => false);
  const live = useRef<Live>(null as unknown as Live);
  // How the view has the bar turned from how it first lay: what a face's direction in the view is undone by.
  const turnedBy = viewTurnedBy(angle, lay);
  live.current = {
    editing: arranging,
    levels: !arranging && (!active || active.task.type === "pocket"),
    picked,
    stepOpen: active !== undefined,
    open: active && { type: active.task.type },
    yields: givingWay(lied, openStep(active, design), arranging, face),
    cleared: clearedWhole(active, design),
    hovered,
    nothing,
    tags: tagsShown,
    regionsOf: (id) => lied.filter((region) => region.feature?.model === id),
    facesOf: (id) => {
      const model = models.find((one) => one.id === id);
      const part = model && read.get(partName(model));
      if (!model || !part) return undefined;
      try {
        return facesOfMesh(part, model.body);
      } catch {
        return undefined;
      }
    },
    allRegions: lied,
    fileOf: (id) => {
      const model = models.find((one) => one.id === id);
      const part = model && read.get(partName(model));
      return model && part ? { part, body: model.body } : undefined;
    },
    thickness,
    pickable: (id) => partPickable(design, id),
    chosen: new Set(arranging ? chosenParts : []),
    modes,
    selected: selection,
    design,
    stock: [width, depth, thickness],
    dispatch,
    model: (id) => models.find((one) => one.id === id),
    marked: marked && !arranging ? { model: marked.model, face: marked.face } : null,
    askFace: (x, y, normal) => {
      if (!bringsUp(project)) return false;
      setFaceMenu({ x, y, direction: firstDirection(turnedBy, normal) });
      return true;
    },
    // While a turn is open it asks for faces to bring up: a face clicked goes to it, as a direction of the material as it first lay.
    bringing: () => turnOpen && activeStepId !== null && bringAsk.stepId() === activeStepId,
    faceDirection: (part, triangle, normal) => {
      const near = firstDirection(turnedBy, normal);
      // A flat face says one direction, whichever of its triangles is clicked.
      const face = faceRunAt(live.current.facesOf(part)?.faces, triangle);
      const mesh = laid.find((one) => one.id === part);
      return face?.kind === "plane" && mesh ? flatDirection(mesh.triangles, face, near) : near;
    },
    picking,
  };
  // A change of selection, of what is picked or pointed at, of the part's shapes or faces, or of what a mode works on, is
  // drawn without making the scene anew.
  const looks = `${arranging}|${chosenParts.join(",")}|${modes.map((mode) => mode.looks).join("|")}|${JSON.stringify(picked)}|${hovered?.shape}:${hovered?.key}:${(hovered?.also ?? []).join(",")}|${live.current.levels}|${active?.task.type}|${[...nothing].join(",")}|${tagsShown.map((t) => `${t.id}@${t.x.toFixed(2)},${t.y.toFixed(2)},${t.z}`).join(";")}|${color}|${marked?.model}:${marked?.face}|${picking?.key ?? ""}`;
  useEffect(() => view.current?.sync(), [looks, lied, read]);

  useEffect(() => {
    const el = host.current;
    // At a slant with no size from the core yet there is nothing to draw: never the bar as it first lay.
    if (!el || waiting) return;
    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
    } catch {
      // A browser that draws no 3D: said, and the drawing is still there.
      setBroken(true);
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    el.appendChild(renderer.domElement);

    const scene = new THREE.Scene();
    scene.add(new THREE.HemisphereLight(0xffffff, 0x8a7a66, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.6);
    scene.add(sun);
    // All that is of the stock and its parts is in this group, so that a swing of a turn can carry it without the scene being made anew.
    const world = new THREE.Group();
    world.matrixAutoUpdate = false;
    scene.add(world);

    // The parts, solid. Each is kept by its model's number, to be coloured as selected and to be told by a click. Each triangle has
    // its colour, so that what is picked of a part and what is pointed at are lit without the part being made anew.
    const partMeshes = new Map<number, THREE.Mesh>();
    // Read when it is used, so that a change of theme shows at the next change of look.
    const selectColour = () => pickedColour(getComputedStyle(el).getPropertyValue("--select").trim() || "#2447b8", color);
    const focusColour = () => pointedColour(getComputedStyle(el).getPropertyValue("--focus").trim() || "#e08a00", color);
    // The page's grey for a part, or a stand-in where the stock is too near it to tell them apart.
    const plainColour = () => partColour(getComputedStyle(el).getPropertyValue("--part").trim() || PART, color);
    const select = selectColour();
    // By part: how each triangle is lit now (0 not, 1 picked, 2 pointed at), and the colours it was lit in.
    const lit = new Map<number, { looks: Uint8Array; colours: string }>();
    const meshOf = new Map<number, { triangles: Float32Array; at: [number, number, number] }>();
    for (const part of shown.current) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(part.triangles, 3));
      geometry.setAttribute("color", new THREE.BufferAttribute(new Float32Array(part.triangles.length), 3));
      geometry.computeVertexNormals();
      const mesh = new THREE.Mesh(geometry, new THREE.MeshStandardMaterial({ color: "#ffffff", vertexColors: true, emissive: select, emissiveIntensity: 0, roughness: 0.6, metalness: 0.1, side: THREE.DoubleSide, flatShading: true }));
      mesh.position.set(...part.at);
      world.add(mesh);
      partMeshes.set(part.id, mesh);
      meshOf.set(part.id, { triangles: part.triangles, at: part.at });
      lit.set(part.id, { looks: new Uint8Array(part.triangles.length / 9).fill(255), colours: "" });
    }
    // What each face of a part is picked as, worked out when first wanted and again when the part's shapes or faces change.
    const tables = tableCache((id) => {
      const mesh = meshOf.get(id);
      if (!mesh) return undefined;
      const regions = live.current.regionsOf(id);
      const faces = live.current.facesOf(id);
      // Not before the part's own faces are at hand: they come a moment after its triangles.
      if (!facesFit(faces, mesh.triangles)) return undefined;
      const table = faceTable({ mesh: mesh.triangles, at: mesh.at, faces: faces.faces, file: faces.file, regions, thickness: live.current.thickness });
      return { regions, outline: partOutline(regions)?.id, table };
    });
    /** A part's table, with its shapes and outline: asked for at every move of the pointer, and made only when what it is of changes. */
    const pickOf = (id: number): PickTable | undefined => {
      const mesh = meshOf.get(id);
      if (!mesh) return undefined;
      const now = live.current;
      const file = now.fileOf(id);
      return tables(id, { all: now.allRegions, file: file?.part, body: file?.body, thickness: now.thickness, mesh: mesh.triangles });
    };
    const tableOf = (id: number): FaceTable | undefined => pickOf(id)?.table;
    /**
     * What a triangle of a part is picked as, as it is offered now: a level stands for the part whole where levels are not picked, and
     * a shape the open step cannot cut gives way to what lies under it, or to nothing.
     */
    const aimOf = (id: number, triangle: number, at?: readonly [number, number, number], reach?: number): Aim | null => {
      const table = tableOf(id);
      return table ? aimOffered(table, triangle, live.current.levels, live.current.yields, at, reach) : null;
    };
    // What is under the pointer of what is picked (`picking`), by its part.
    let hot: { part: number; pick: number } | null = null;
    // The face under the pointer while a turn asks for one.
    let hotFace: { part: number; first: number; count: number } | null = null;
    const lightFace = (part: number | null, triangle: number) => {
      const found = part === null ? null : faceRunAt(live.current.facesOf(part)?.faces, triangle);
      const next = found && part !== null ? { part, first: found.first, count: found.count } : null;
      if (next?.part === hotFace?.part && next?.first === hotFace?.first) return;
      const before = hotFace?.part;
      hotFace = next;
      for (const id of new Set([before, next?.part])) {
        const mesh = id === undefined ? undefined : partMeshes.get(id);
        if (mesh) paint(id!, mesh);
      }
      render();
    };
    /** Each triangle of a part lit as it is to be: all of it while it is selected in Edit; while picking, what is picked and pointed at. */
    const paint = (id: number, mesh: THREE.Mesh) => {
      const now = live.current;
      const state = lit.get(id)!;
      const [plain, chosen, pointed] = [new THREE.Color(plainColour()), new THREE.Color(selectColour()), new THREE.Color(focusColour())];
      const colours = `${selectColour()}|${focusColour()}|${plainColour()}`;
      const count = state.looks.length;
      const want = new Uint8Array(count);
      if (now.editing) want.fill(now.chosen.has(id) ? 1 : 0);
      else if (!now.picking || now.picking.through) {
        const table = tableOf(id);
        if (table) {
          const outline = pickOf(id)?.outline;
          // By what a face is picked as and what lies under it, worked out once for each pair.
          const lookOf = (n: number, under: number, flat: number) => {
            const aim = aimPassed(table, n, under, now.levels, now.yields, -1, flat);
            if (!("target" in aim)) return 0;
            const look = shapeLook({
              pointed: aimPointed(aim.target, now.hovered),
              // Picked, with nothing to cut: the part's own colour; pointing at it still marks it.
              picked: targetCut(aim.target, now.picked, outline, now.cleared),
              nothing: now.nothing.has(aim.target.shape),
            });
            return look === "pointed" ? 2 : look === "cut" ? 1 : 0;
          };
          const pairs = new Map<number, number>();
          const across = table.aims.length + 1;
          for (let i = 0; i < count; i++) {
            const under = table.under?.[i] ?? -1;
            const flat = table.flat?.[i] ?? -1;
            const pair = (table.of[i] * across + under + 1) * across + flat + 1;
            let look = pairs.get(pair);
            if (look === undefined) pairs.set(pair, (look = lookOf(table.of[i], under, flat)));
            want[i] = look;
          }
        }
      }
      // What is picked but for shapes: all there is to light, or over the shapes' light where the shapes are picked too.
      if (!now.editing && now.picking) {
        const own = now.picking.looks(id, count, hot?.part === id ? hot.pick : -1);
        if (!now.picking.through) want.set(own);
        else own.forEach((look, i) => look && (want[i] = look));
      }
      // A face that no side reaches, asked to be shown, is lit as pointed at.
      const face = !now.editing && now.marked?.model === id && now.marked.face !== undefined ? now.facesOf(id)?.faces?.[now.marked.face] : undefined;
      if (face) want.fill(2, face.first, face.first + face.count);
      if (hotFace?.part === id) want.fill(2, hotFace.first, hotFace.first + hotFace.count);
      const attribute = mesh.geometry.getAttribute("color") as THREE.BufferAttribute;
      const out = attribute.array as Float32Array;
      const again = state.colours !== colours;
      let changed = false;
      for (let i = 0; i < count; i++) {
        if (!again && want[i] === state.looks[i]) continue;
        const c = want[i] === 2 ? pointed : want[i] === 1 ? chosen : plain;
        for (let k = 0; k < 3; k++) out.set([c.r, c.g, c.b], i * 9 + k * 3);
        state.looks[i] = want[i];
        changed = true;
      }
      state.colours = colours;
      if (changed) attribute.needsUpdate = true;
    };
    // A flat cap at the top of a picked or pointed hole or way through, which from above shows only thin walls. Not among the parts: the
    // pointer goes through it to the part's faces, and picking is as it was.
    const caps = new THREE.Group();
    world.add(caps);
    // The lines of the plain edges drawn, whose width is in pixels of the view: told its size when it changes.
    const rimLines: LineMaterial[] = [];
    const clearCaps = () => {
      for (const child of [...caps.children]) {
        caps.remove(child);
        (child as THREE.Mesh).geometry?.dispose();
        ((child as THREE.Mesh).material as THREE.Material | undefined)?.dispose();
      }
      rimLines.length = 0;
    };
    const lineSize = () => new THREE.Vector2(Math.max(1, renderer.domElement.clientWidth), Math.max(1, renderer.domElement.clientHeight));
    const drawCaps = () => {
      clearCaps();
      const now = live.current;
      if (now.editing) return;
      const [picked, pointed] = [selectColour(), focusColour()];
      for (const part of shown.current) {
        const found = pickOf(part.id);
        if (!found) continue;
        const bottom = partOutline(found.regions)?.feature?.floor ?? part.at[2];
        const looks = capLooks(found.regions, bottom, (id): Look =>
          shapeLook({ picked: now.picked.ids.includes(id), pointed: pointedWhole(now.hovered, id), nothing: now.nothing.has(id) }),
        );
        for (const [id, look] of looks) {
          const region = found.regions.find((r) => r.id === id)!;
          const outline = new THREE.Shape(region.outer.map(([x, y]) => new THREE.Vector2(x, y)));
          for (const hole of region.holes) outline.holes.push(new THREE.Path(hole.map(([x, y]) => new THREE.Vector2(x, y))));
          const cap = new THREE.Mesh(
            new THREE.ShapeGeometry(outline),
            new THREE.MeshBasicMaterial({ color: look === "pointed" ? pointed : picked, transparent: true, opacity: look === "pointed" ? 0.9 : 0.6, depthWrite: false, side: THREE.DoubleSide, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2 }),
          );
          cap.position.z = shapeTop(region.feature!, now.thickness) + 0.02;
          cap.renderOrder = 2;
          cap.raycast = () => undefined;
          caps.add(cap);
        }
        // A plain edge picked and cut, or pointed at, has no faces of its own to light: its ring is drawn, a line at its height.
        const rims = rimLooks(found.regions, now.open, (id): Look =>
          shapeLook({ picked: now.picked.ids.includes(id), pointed: pointedWhole(now.hovered, id), nothing: now.nothing.has(id) }),
        );
        for (const [id, look] of rims) {
          const region = found.regions.find((r) => r.id === id)!;
          const z = region.feature!.floor + 0.02;
          for (const ring of [region.outer, ...region.holes]) {
            if (ring.length < 2) continue;
            const geometry = new LineGeometry();
            geometry.setPositions([...ring, ring[0]].flatMap(([x, y]) => [x, y, z]));
            const material = new LineMaterial({ color: new THREE.Color(look === "pointed" ? pointed : picked).getHex(), linewidth: look === "pointed" ? 5 : 3.5, resolution: lineSize() });
            const line = new Line2(geometry, material);
            line.computeLineDistances();
            line.renderOrder = 2;
            line.raycast = () => undefined;
            rimLines.push(material);
            caps.add(line);
          }
        }
      }
    };
    // The number tags of the open step's shapes, over the view: set where their shapes are on the screen at every draw, the same size at
    // any zoom, with a small shape's beside it. They take no clicks.
    const tagHost = document.createElement("div");
    tagHost.className = "parts-3d-tags";
    tagHost.setAttribute("aria-hidden", "true");
    el.appendChild(tagHost);
    let tagged: { tag: ShapeTag; node: HTMLDivElement }[] = [];
    const makeTags = () => {
      tagHost.replaceChildren();
      const now = live.current;
      tagged = now.editing
        ? []
        : now.tags.map((tag) => {
            const node = document.createElement("div");
            node.className = `parts-3d-tag${tagHot(now.hovered, tag.id) ? " hot" : ""}`;
            node.textContent = tag.label;
            tagHost.appendChild(node);
            return { tag, node };
          });
    };
    const placeTags = () => {
      if (tagged.length === 0) return;
      const [w, h] = [renderer.domElement.clientWidth, renderer.domElement.clientHeight];
      const toScreen = (x: number, y: number, z: number) => {
        const v = new THREE.Vector3(x, y, z).project(camera);
        return { x: (v.x * 0.5 + 0.5) * w, y: (-v.y * 0.5 + 0.5) * h, behind: v.z > 1 };
      };
      for (const { tag, node } of tagged) {
        const at = toScreen(tag.x, tag.y, tag.z);
        const [ex, ey] = [toScreen(tag.x + tag.room, tag.y, tag.z), toScreen(tag.x, tag.y + tag.room, tag.z)];
        const room = Math.max(Math.hypot(ex.x - at.x, ex.y - at.y), Math.hypot(ey.x - at.x, ey.y - at.y));
        const spot = tagSpot({ x: at.x, y: at.y, room }, 9.5, at.x < w / 2 ? 1 : -1);
        node.style.display = at.behind || w === 0 ? "none" : "";
        node.style.transform = `translate(${spot.x.toFixed(1)}px, ${spot.y.toFixed(1)}px)`;
      }
    };
    // The stock, seen through, with its edges drawn. Last, so that the parts show through it. A round bar is drawn round, and one
    // whose length nobody has said is its outline only, dashed: no bar is said to be measured.
    const see = { transparent: true, opacity: 0.3, depthWrite: false };
    const block = stockBlock([width, depth, thickness], angle === undefined || round ? undefined : { angle, first: [first0, first1, first2] });
    if (!unsaid) {
      if (axis && round) {
        const bar = buildRoundStock(plainRoundBar(axis.length, thickness), axis, "", color, null);
        const mesh = bar.children[0] as THREE.Mesh;
        Object.assign(mesh.material as THREE.Material, see);
        mesh.renderOrder = 1;
        bar.position.z = thickness;
        world.add(bar);
      } else {
        const body = new THREE.Mesh(block, new THREE.MeshStandardMaterial({ color, ...see, roughness: 0.9, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 }));
        body.renderOrder = 1;
        world.add(body);
      }
    }
    world.add(barOutline(block, axis && round ? { length: axis.length, diameter: thickness } : null, getComputedStyle(el).color, unsaid));
    // How a bar is held. The chucks and the tailstock stand; the grey ends and the mark turn with the material. The view's own z is
    // from the stock's bottom, the holding's from its top.
    const holding = axis ? buildBarScene(axis, holdingColours(el), { colour: color }) : null;
    if (holding) {
      for (const group of [holding.fixed, holding.onStock]) group.position.z += thickness;
      scene.add(holding.fixed);
      world.add(holding.onStock);
    }
    const hung = holding ? clearances.hang({ into: holding.layer, el, render: () => render() }) : null;
    const names = axis ? addAxisLabels(el, axis.labels.map((label) => ({ ...label, at: [label.at[0], label.at[1], label.at[2] + thickness] }))) : null;

    // All of it in view: the stock, a part that reaches out of it, sideways or above, and what holds a bar while that is shown. The
    // light and the camera's near and far are made with it counted either way, so that nothing is clipped when it is switched on.
    const [low, high] = partsBox([width, depth, thickness], shown.current);
    const viewed = (chucks: boolean) => boxWith(low, high, axis ? fitBox(axis, chucks) : { centre: [width / 2, depth / 2, -thickness / 2], size: [width, depth, thickness] }, thickness);
    const barAlone = () => !!axis && !chucksView.get();
    let fit = viewed(!barAlone());
    const whole = viewed(true);
    const centre = new THREE.Vector3(...whole.centre);
    const spans = whole.size;
    const reach = Math.max(...spans, 1e-3);
    sun.position.set(centre.x - reach, centre.y - reach * 0.6, centre.z + reach * 1.2);
    const camera = new THREE.PerspectiveCamera(35, 1, reach / 100, reach * 40);
    camera.up.set(0, 0, 1);
    const controls = new OrbitControls(camera, renderer.domElement);
    // With a turn open the camera looks at the stock's own centre, whichever way it lies; otherwise at the middle of all that is in view.
    const aim = turnOpen && !axis ? new THREE.Vector3(...stockCentre([width, depth, thickness])) : new THREE.Vector3(...fit.centre);
    controls.target.copy(aim);
    let userMoved = false;
    controls.addEventListener("start", () => (userMoved = true));
    // A turn that is open: opening it fits the view to the stock in any lie, from the side the camera was on; each click after that keeps
    // the user's zoom and orbit and moves the target to the stock's new centre; closing it gives back the camera kept before it was
    // opened. Otherwise the camera is kept as it was while the lie is, and fitted anew from the side it was on when the lie is another.
    const turnNow = turnCam.current;
    let refitDir: THREE.Vector3 | null = null;
    // Set where the camera is fitted anew for another lie: what it is fitted to is then the camera kept.
    let refitKept = false;
    // Set where "Show chucks" was switched since the camera was kept.
    let switched = false;
    if (turnOpen) {
      if (!turnNow.saved) {
        turnNow.saved = copyCamera(keepCamera);
        turnNow.now = null;
      }
      if (turnNow.now) {
        const next = shiftedCamera(turnNow.now, [aim.x, aim.y, aim.z]);
        camera.position.set(...next.position);
        controls.target.set(...next.target);
        controls.update();
        userMoved = true;
      } else {
        const dir = directionOf(turnNow.saved);
        if (dir) refitDir = new THREE.Vector3(...dir);
      }
    } else {
      if (turnNow.saved) {
        // The turn is closed: the camera from before it was opened is the one kept.
        if (keepCamera) {
          delete keepCamera.position;
          delete keepCamera.target;
          delete keepCamera.lie;
          delete keepCamera.bar;
          Object.assign(keepCamera, turnNow.saved);
        }
        turnNow.saved = null;
        turnNow.now = null;
      }
      const plan = cameraPlan(keepCamera, lie, axis ? barAlone() : undefined);
      if (plan.kind === "keep") {
        camera.position.set(...plan.position);
        controls.target.set(...plan.target);
        controls.update();
        userMoved = true;
      } else if (plan.kind === "refit") {
        refitDir = new THREE.Vector3(...plan.direction);
        refitKept = true;
        switched = !!plan.switched;
      }
    }
    const markCamera = () => {
      if (!turnOpen) return;
      turnNow.now = { position: camera.position.toArray() as [number, number, number], target: controls.target.toArray() as [number, number, number] };
    };
    const render = () => {
      renderer.render(scene, camera);
      placeTags();
      names?.place(camera);
      hung?.place(camera);
    };
    controls.addEventListener("change", () => {
      markCamera();
      if (keepCamera && userMoved && !turnOpen) {
        keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), lie, barAlone());
      }
      render();
    });
    // Each mode's handles, which take the pointer before the view does, while it is the one on.
    const poser = meshPoser(partMeshes);
    const spins = live.current.modes.map((mode) =>
      mode.scene({
        el,
        canvas: renderer.domElement,
        camera,
        controls,
        world,
        meshes: partMeshes,
        poser,
        tip: () => tip.current,
        page: () => ({ design: live.current.design, stock: live.current.stock, facesOf: live.current.facesOf }),
        render,
      }),
    );
    // A press on a selected part, for a mode that drags what is selected. After the handles, which come first.
    const bodies = MODES.map((mode, i) =>
      bodyPointer({
        canvas: renderer.domElement,
        controls,
        camera,
        el,
        mode: mode.name,
        drags: () => live.current.modes[i].drag,
        on: (e) => {
          if (!live.current.editing || spins.some((spin) => spin.picking())) return false;
          const { part } = look(e);
          return part !== null && live.current.chosen.has(part);
        },
        selected: () => ({ shapes: [...live.current.selected], parts: [...live.current.chosen] }),
      }),
    );
    const sync = () => {
      const now = live.current;
      for (const [id, mesh] of partMeshes) {
        const material = mesh.material as THREE.MeshStandardMaterial;
        const chosen = now.editing && now.chosen.has(id);
        paint(id, mesh);
        material.emissive.set(selectColour());
        material.emissiveIntensity = chosen ? 0.3 : 0;
      }
      drawCaps();
      makeTags();
      for (const spin of spins) spin.draw();
    };

    // What is under the pointer.
    const raycaster = new THREE.Raycaster();
    const look = (e: { clientX: number; clientY: number }): { part: number | null; triangle: number; at?: [number, number, number]; reach?: number; normal?: Vec3; far?: number } => {
      const rect = renderer.domElement.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return { part: null, triangle: -1 };
      raycaster.setFromCamera(new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -(((e.clientY - rect.top) / rect.height) * 2 - 1)), camera);
      const hit = raycaster.intersectObjects([...partMeshes.values()], false)[0];
      const part = hit ? ([...partMeshes].find(([, mesh]) => mesh === hit.object)?.[0] ?? null) : null;
      // The triangle hit, by its place in the part's mesh, which is the file's order: what tells the face; and where on it, in the
      // stock, as the scene has it, which tells a click at a plain edge's rim.
      // How far from a plain edge's ring a click on a level face still takes it: 8 pixels of the screen there (`rimReachAt`).
      const depth = hit ? hit.point.clone().sub(camera.position).dot(camera.getWorldDirection(new THREE.Vector3())) : 0;
      const reach = hit ? rimReachAt(depth, camera.fov, rect.height, raycaster.ray.direction.z) : undefined;
      // Where the face looks out: the way its triangle faces, turned toward the eye that saw it, since its winding is not trusted.
      const out = hit?.face ? hit.face.normal.clone().multiplyScalar(hit.face.normal.dot(raycaster.ray.direction) > 0 ? -1 : 1) : undefined;
      return { part, triangle: hit?.faceIndex ?? -1, far: hit?.distance, ...(hit ? { at: [hit.point.x, hit.point.y, hit.point.z] as [number, number, number], reach } : {}), ...(out ? { normal: [out.x, out.y, out.z] as Vec3 } : {}) };
    };
    // Whether a chuck, a jaw or the tailstock is drawn in front of where `look` hit: asked right after it, as `under` is.
    const behindHolding = (far: number | undefined): boolean => {
      if (!holding || far === undefined) return false;
      const inFront = raycaster.intersectObject(holding.holding, true).find((one) => (one.object as THREE.Mesh).isMesh);
      return holdingInFront(holding.holding.visible, inFront?.distance, far);
    };
    // What the pointer is on of what is picked: something of it or a reason, "shapes" where the triangle is left to them, or nothing.
    // A chuck, a jaw or the tailstock drawn in front of the part takes the pointer: then it is nothing, as off the part. Asked right
    // after `look`, which leaves `raycaster` where the pointer is.
    const under = (picking: PartPicking, { part, triangle, far }: ReturnType<typeof look>): PickHit | "shapes" | null => {
      const hit = part === null ? null : picking.hit(part, triangle);
      if (behindHolding(far)) return picking.through && !hit ? "shapes" : null;
      return hit ?? (picking.through ? "shapes" : null);
    };
    // What the pointer is on while shapes are picked, and whether this view said so to the page.
    let pointedHere = false;
    const point = (target: Target | null) => {
      if (sameTarget(target, live.current.hovered) && (target !== null || !pointedHere)) return;
      if (target === null && !pointedHere) return;
      pointedHere = target !== null;
      live.current.dispatch({ type: "hoverTarget", target });
    };

    const hover = (e: PointerEvent) => {
      if (spins.some((spin) => spin.hover(e))) return;
      const seen = look(e);
      const { part, triangle, at, reach } = seen;
      const canvas = renderer.domElement;
      const now = live.current;
      if (now.picking && !now.bringing()) {
        const found = under(now.picking, seen);
        if (found !== "shapes") {
          point(null);
          light(found && "pick" in found && part !== null ? { part, pick: found.pick } : null);
          canvas.style.cursor = found ? ("pick" in found ? "pointer" : "not-allowed") : "";
          say(e, found && "reason" in found ? found.reason : null);
          return;
        }
      }
      light(null);
      const facing = now.bringing() && part !== null && !behindHolding(seen.far) ? part : null;
      lightFace(facing, triangle);
      // While shapes are picked: what the face under the pointer is picked as, or why it is none.
      const aim = !now.editing && !now.bringing() && part !== null && now.pickable(part) ? aimOf(part, triangle, at, reach) : null;
      if (!now.editing) point(aim && "target" in aim ? aim.target : null);
      canvas.style.cursor = now.bringing()
        ? facing !== null
          ? "crosshair"
          : ""
        : part !== null && now.editing && now.pickable(part)
          ? "pointer"
          : aim
            ? "target" in aim
              ? "pointer"
              : "not-allowed"
            : "";
      say(e, aim && part !== null ? aimWords(aim, pickOf(part)?.regions ?? [], now.model(part)?.name, now.thickness, "target" in aim && targetPicked(aim.target, now.picked, pickOf(part)?.outline)) : null);
    };
    /** The words beside the pointer, or none. */
    const say = (e: PointerEvent, said: string | null) => {
      const words = tip.current;
      if (!words) return;
      words.hidden = said === null;
      if (said === null) return;
      words.textContent = said;
      const rect = el.getBoundingClientRect();
      words.style.left = `${e.clientX - rect.left + 14}px`;
      words.style.top = `${e.clientY - rect.top + 14}px`;
    };
    const light = (next: typeof hot) => {
      if (next?.part === hot?.part && next?.pick === hot?.pick) return;
      const before = hot?.part;
      hot = next;
      for (const id of new Set([before, next?.part])) {
        const mesh = id === undefined ? undefined : partMeshes.get(id);
        if (mesh) paint(id!, mesh);
      }
      live.current.picking?.point?.(next);
      render();
    };
    let moveFrame = 0;
    const onMove = (e: PointerEvent) => {
      // At most once a frame: a part is a great many triangles to ask about.
      cancelAnimationFrame(moveFrame);
      moveFrame = requestAnimationFrame(() => hover(e));
    };
    const onLeave = () => {
      cancelAnimationFrame(moveFrame);
      point(null);
      light(null);
      lightFace(null, -1);
      renderer.domElement.style.cursor = "";
      if (tip.current) tip.current.hidden = true;
      render();
    };

    view.current = { sync, resetPose: () => undefined };

    const press = pressTracker();
    // "Bring this face up": a right click on a face of a part, or a finger held on it, opens the menu. Not while the drawing is edited.
    const askAt = (e: { clientX: number; clientY: number }): "menu" | "face" | null => {
      if (live.current.editing) return null;
      const { part, normal } = look(e);
      if (part === null || !normal) return null;
      return live.current.askFace(e.clientX, e.clientY, normal) ? "menu" : "face";
    };
    let hold = 0;
    let held = false;
    let holdFrom = { x: 0, y: 0 };
    const letGo = () => window.clearTimeout(hold);
    const onContext = (e: MouseEvent) => {
      if (askAt(e)) e.preventDefault();
    };
    const onHoldMove = (e: PointerEvent) => {
      if (hold && Math.hypot(e.clientX - holdFrom.x, e.clientY - holdFrom.y) > 8) letGo();
    };
    const onDown = (e: PointerEvent) => {
      press.down(e.pointerId, e.clientX, e.clientY, e.button);
      facePress.current = null;
      if (live.current.bringing() && e.button === 0 && e.isPrimary) {
        const seen = look(e);
        if (seen.part !== null && seen.normal && !behindHolding(seen.far)) facePress.current = { id: e.pointerId, x: e.clientX, y: e.clientY, direction: live.current.faceDirection(seen.part, seen.triangle, seen.normal) };
      }
      held = false;
      letGo();
      if (e.pointerType !== "mouse") {
        holdFrom = { x: e.clientX, y: e.clientY };
        hold = window.setTimeout(() => {
          // Where no menu is offered, as on the 4th axis, a finger held is a click like any other.
          held = askAt({ clientX: holdFrom.x, clientY: holdFrom.y }) === "menu";
        }, 550);
      }
    };
    const onCancel = (e: PointerEvent) => {
      letGo();
      press.cancel(e.pointerId);
    };
    const onUp = (e: PointerEvent) => {
      letGo();
      const ended = press.up(e.pointerId, e.clientX, e.clientY);
      const aimed = pressedFace(facePress.current, e.pointerId, e.clientX, e.clientY);
      facePress.current = null;
      // A press that opened the menu is not a click on the face.
      if (held) {
        held = false;
        return;
      }
      // While a turn is open: the face pressed sets its angle, though the view may have been made anew since. A drag sets nothing.
      if (live.current.bringing()) {
        if (aimed) bringAsk.take(aimed);
        return;
      }
      // A click while a mode picks something, such as a face to sit on, is the mode's.
      if (!ended || tookClick(e) || spins.some((spin) => spin.picking())) return;
      const seen = look(e);
      const { part, triangle, at, reach } = seen;
      const now = live.current;
      if (now.picking) {
        const found = under(now.picking, seen);
        if (found !== "shapes") {
          if (ended.moved || !found) return;
          if ("reason" in found) say(e, found.reason);
          else if (part !== null) now.picking.click(part, found.pick);
          return;
        }
      }
      const aim = !now.editing && part !== null && now.pickable(part) ? aimOf(part, triangle, at, reach) : null;
      const outline = part !== null ? pickOf(part)?.outline : undefined;
      const face = { aim, picked: aim !== null && "target" in aim && targetPicked(aim.target, now.picked, outline), stepOpen: now.stepOpen, outline };
      const action = pickAction({ moved: ended.moved, hit: part, add: e.shiftKey, take: e.ctrlKey || e.metaKey, editing: now.editing, pickable: now.pickable, face });
      if (action) now.dispatch(action);
    };
    // Two clicks on a part while shapes are picked take it whole, by its outline, with all its levels.
    const onDouble = (e: MouseEvent) => {
      if (live.current.editing || live.current.bringing()) return;
      const seen = look(e);
      const { part } = seen;
      if (live.current.picking && under(live.current.picking, seen) !== "shapes") return;
      if (part === null || !live.current.pickable(part)) return;
      const action = wholeAction(live.current.regionsOf(part), live.current.yields);
      if (action) live.current.dispatch(action);
    };
    const canvas = renderer.domElement;
    canvas.addEventListener("pointermove", onMove);
    canvas.addEventListener("pointerleave", onLeave);
    canvas.addEventListener("pointerdown", onDown);
    canvas.addEventListener("pointerup", onUp);
    canvas.addEventListener("pointermove", onHoldMove);
    canvas.addEventListener("contextmenu", onContext);
    canvas.addEventListener("pointercancel", onCancel);
    canvas.addEventListener("dblclick", onDouble);
    // A change of the page's colours shows at once.
    const scheme = window.matchMedia?.("(prefers-color-scheme: dark)");
    scheme?.addEventListener?.("change", sync);
    sync();

    // The swing of a turn's panel carries the material the same way at the same time. A swing of another lie is of a scene that is
    // being made anew: it is left alone, and the scene made for that lie takes it up when it is made.
    const stockSize: [number, number, number] = [first0, first1, first2];
    const pose = (p: SwingPose) => {
      const m = p.matrix;
      world.matrix.set(m[0][0], m[0][1], m[0][2], p.offset[0], m[1][0], m[1][1], m[1][2], p.offset[1], m[2][0], m[2][1], m[2][2], p.offset[2], 0, 0, 0, 1);
      world.matrixWorldNeedsUpdate = true;
      world.updateMatrixWorld(true);
      render();
    };
    const sceneLie = lieKey(lay);
    // The swing last followed: where it ends, this scene is left as the scene of the next lie looks, until React makes that one (or, with
    // no turn open, `resetPose` puts it back). It is never put back to none on its own, or the old lie would show for a frame.
    let last: LiveSwing | null = null;
    // With a turn open the camera moves with the material: by the centre's move, as the pose carries it, whatever the user has done
    // with the camera since. `carried` is how much of it the camera has had.
    const carried: [number, number, number] = [0, 0, 0];
    const carry = (swing: LiveSwing) => {
      if (!turnOpen) return;
      const to = swingCentreOffset(swing.from, swing.arrow, swing.t, stockSize);
      const d = [to[0] - carried[0], to[1] - carried[1], to[2] - carried[2]];
      carried[0] = to[0];
      carried[1] = to[1];
      carried[2] = to[2];
      holding?.fixed.position.add(new THREE.Vector3(...d));
      camera.position.x += d[0];
      camera.position.y += d[1];
      camera.position.z += d[2];
      controls.target.x += d[0];
      controls.target.y += d[1];
      controls.target.z += d[2];
      controls.update();
      markCamera();
    };
    const follow = (): boolean => {
      const now = liveSwing();
      if (!now || lieKey(now.from) !== sceneLie) return false;
      last = now;
      carry(now);
      pose(liveSwingPose(now, stockSize));
      return true;
    };
    const onSwing = () => {
      if (follow() || liveSwing()) return;
      const ended = poseWhenSwingEnds(last, sceneLie, stockSize);
      if (ended && last) carry({ ...last, t: 1 });
      if (ended) pose(ended);
    };
    const unsubscribe = subscribeSwing(onSwing);
    world.matrix.identity();
    follow();
    if (view.current) {
      view.current.resetPose = () => {
        if (liveSwing() || !last) return;
        last = null;
        pose(NO_SWING_POSE);
      };
    }

    // "Show chucks" switched: what it now shows, from the side the camera is on. `carried` is a turn's move of it all.
    const place = (from: [number, number, number]) => {
      const to = fittedToBox(from, fit, camera.fov, camera.aspect);
      controls.target.set(...to.target).add(new THREE.Vector3(...carried));
      camera.position.set(...to.position).add(new THREE.Vector3(...carried));
      controls.update();
      markCamera();
    };
    const fitAgain = () => {
      if (!axis) return;
      // The camera then stays as placed, like one the user moved: a resize of the view does not fit it another way.
      userMoved = true;
      fit = viewed(!barAlone());
      aim.set(...fit.centre);
      const from = directionOf({ position: camera.position.toArray(), target: controls.target.toArray() });
      if (from) place(from);
      if (keepCamera && !turnOpen) keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), lie, barAlone());
    };
    const frame = () => {
      // What holds a bar stands high and near: fitted by the corners of the box round it all, as in the view of the stock.
      const distance = axis
        ? boxDistance([0, -0.77, 0.64], fit.size, camera.fov, camera.aspect)
        : turnOpen
          ? turnFitDistance([width, depth, thickness], camera.fov, camera.aspect)
          : viewDistance(spans, camera.fov, camera.aspect);
      camera.position.copy(aim).add((refitDir ?? new THREE.Vector3(0, -0.77, 0.64)).clone().multiplyScalar(distance)).add(new THREE.Vector3(...carried));
      controls.update();
      markCamera();
      if (switched && refitDir) place(refitDir.toArray());
      if (refitKept) keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), lie, barAlone());
    };
    const unfollow =
      holding &&
      followChucks(holding.holding, names, () => {
        fitAgain();
        render();
      });
    const unmark = holding && followFirstTop(holding.onStock, () => render());
    const resize = () => {
      const { clientWidth: w, clientHeight: h } = el;
      if (w === 0 || h === 0) return;
      renderer.setSize(w, h, false);
      camera.aspect = w / h;
      camera.updateProjectionMatrix();
      for (const material of rimLines) material.resolution.copy(lineSize());
      if (!userMoved) frame();
      render();
    };
    const observer = new ResizeObserver(resize);
    observer.observe(el);
    resize();

    return () => {
      view.current = null;
      unsubscribe();
      cancelAnimationFrame(moveFrame);
      for (const spin of spins) spin.dispose();
      for (const body of bodies) body.dispose();
      scheme?.removeEventListener?.("change", sync);
      canvas.removeEventListener("pointercancel", onCancel);
      canvas.removeEventListener("dblclick", onDouble);
      canvas.removeEventListener("pointermove", onMove);
      canvas.removeEventListener("pointerleave", onLeave);
      canvas.removeEventListener("pointerdown", onDown);
      canvas.removeEventListener("pointerup", onUp);
      canvas.removeEventListener("pointermove", onHoldMove);
      canvas.removeEventListener("contextmenu", onContext);
      letGo();
      observer.disconnect();
      controls.dispose();
      scene.traverse((object) => {
        const item = object as THREE.Mesh | THREE.LineSegments;
        item.geometry?.dispose();
        const material = item.material;
        if (Array.isArray(material)) material.forEach((m) => m.dispose());
        else material?.dispose();
      });
      clearCaps();
      tagHost.remove();
      unfollow?.();
      unmark?.();
      names?.remove();
      hung?.remove();
      renderer.dispose();
      // Given back at once: a browser holds only so many of these, and the scene is made anew with every change to a part.
      renderer.forceContextLoss();
      renderer.domElement.remove();
    };
    // `key` stands for the parts: their triangles and where they lie.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, width, depth, thickness, color, keepCamera, turnOpen, axis, round, unsaid, waiting]);

  // The scene's effect is above, so this runs after it: the pose of a swing is put back once no swing is live and no turn is open. With
  // a turn open it waits for the scene of the new lie, which starts with none; shown unturned here, the old lie would flash.
  useEffect(() => {
    if (poseIsReset(swingLive, turnOpen)) view.current?.resetPose();
  });

  // The card of the loading says it with its bar.
  const shownSaid = shownNote(models.length, showable, reading);
  const partsSaid = unseen && shownSaid === "Reading…" ? "" : shownSaid;
  const note = broken ? "This browser cannot show 3D." : waiting ? `The bar's size at ${angle}° is being worked out.` : partsSaid || (axis ? axisCaption(axis, true, firstTop) : null);
  // At a slant no face is up, so the foot says which side is shown and at what angle, on a line of its own.
  const at = angle !== undefined && !waiting ? slantAt(turnOpen && active?.suppressed ? null : pick.side, angle) : null;
  // Why a part has no shapes of the angle, as its page says it: without it a click would only say the face is on nothing.
  // Not while a turn is open, when a click sets the angle and picks no shape.
  const why = at && !turnOpen ? models.map((model) => angleWhy(project, model.id, angle!)).filter((line): line is string => line !== null) : [];
  const words = (at || note) && (
    <p className="parts-3d-note">
      {why.map((line) => (
        <span key={line} className="parts-3d-side warn">{line}</span>
      ))}
      {at && <span className="parts-3d-side">{at}</span>}
      {note}
    </p>
  );
  return (
    <>
      <div className="parts-3d" ref={host} role="img" aria-label={models.length > 0 ? "The stock in 3D, with the parts in it" : "The bar in 3D, as it is held"}>
        {!clearances.offered && words}
        {unseen && !waiting && !broken && <ProgressLine task={loading} className="parts-loading" />}
        <div className="parts-3d-tip" ref={tip} hidden aria-hidden="true" />
        {faceMenu && <FaceMenu at={faceMenu} close={closeFaceMenu} />}
      </div>
      {clearances.offered && (
        // One column, so that the caption is never under the switch.
        <div className="parts-3d-foot">
          <ClearancesBar shown={clearances} className="parts-3d-clear" />
          {words}
        </div>
      )}
    </>
  );
}
