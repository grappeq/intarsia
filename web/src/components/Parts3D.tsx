import { useCallback, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { Line2 } from "three/examples/jsm/lines/Line2.js";
import { LineGeometry } from "three/examples/jsm/lines/LineGeometry.js";
import { LineMaterial } from "three/examples/jsm/lines/LineMaterial.js";
import type { Design, DesignRegion, PlacedModel } from "../core/types";
import { pointedWhole, stepPicked, type Picked, type Target } from "../model/levels";
import { clearedWhole, openStep } from "../model/downToPart";
import { rimReachAt, aimOffered, aimPassed, aimPointed, aimWords, faceTable, facesOfMesh, partOutline, sameTarget, tableCache, targetCut, targetPicked, wholeAction, type Aim, type FaceTable, type PickTable } from "../model/pickFace";
import type { PartFace } from "../model/reader";
import { capLooks, givingWay, partColour, rimLooks, pickedColour, pointedColour, PART_GREY, shapeLook, shapeTop, tagHot, tagSpot, type Look, type ShapeTag } from "../model/tiedLook";
import { partsBox, shownNote, viewDistance } from "../model/shown";
import { AXES, boxOfPart, handleSpots, partAfterTurn, partBox3, pickAction, pressTracker, ringOff, ringRadius, swingPose, TURN_MS, turnLabel, type Axis, type V3 } from "../model/turnRings";
import { useParts, useShownParts } from "../model/useOutlines";
import { partPickable } from "../state/arrangeParts";
import { useApp, useDispatch, type Action } from "../state/store";
import { lieKey, pointLying, regionsLying, shownLying, tagLying } from "../model/lying";
import { FIRST_LIE, sizeLying } from "../model/lie";
import { slantDrawn } from "../model/axisView";
import { usePickView } from "../state/pickingNow";
import { liveSwing, NO_SWING_POSE, poseIsReset, poseWhenSwingEnds, subscribeSwing, liveSwingPose, type LiveSwing, type SwingPose } from "../state/turnSwingLive";
import { cameraPlan, copyCamera, directionOf, keepAt, shiftedCamera, stockCentre, swingCentreOffset, turnFitDistance, type CameraKept } from "../model/turnCamera";
import { useUnreachedMark } from "../state/unreachedMark";
import { firstDirection, type Vec3 } from "../state/bringUp";
import { FaceMenu, type FaceMenuAt } from "./FaceMenu";
import { bringsUp } from "../state/bringUp";
import { bringAsk } from "../state/bringAsk";
import { usePartTurns } from "./partTurns";
import type { KeptCamera } from "./Viewer3D";

/** The plain colour of a part where the page sets none: a neutral grey, far from the blue of what is picked. It stands in for another on a stock too near it. */
const PART = PART_GREY.light;

/** The colours of the rings, as the drawing's origin marker has them: X red, Y green, Z blue. The page's own where it sets them. */
const AXIS_COLOURS: Record<Axis, [string, string]> = { x: ["--axis-x", "#c0392b"], y: ["--axis-y", "#1d8a4c"], z: ["--axis-z", "#2f5fd0"] };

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
  /** The part whose rings are drawn: one part alone selected while the drawing is edited. */
  ringsFor: number | null;
  /** The parts shown as selected. */
  chosen: ReadonlySet<number>;
  /** Why the X and Y rings are greyed, or null. */
  greyXY: string | null;
  dispatch: (action: Action) => void;
  turnAbout: (axis: "x" | "y", sign: 1 | -1) => void;
  turnZ: (degrees: number) => void;
  /** The part as it is placed now, or undefined. */
  model: (id: number) => PlacedModel | undefined;
  /** The part as the real turn would leave it: the toolbar's functions, with the point it keeps in place. */
  after: (id: number, axis: Axis, sign: 1 | -1) => PlacedModel | undefined;
  /** Whether the part's shapes are being written. */
  writing: (model: PlacedModel) => boolean;
  /** A face of a part that no side reaches, asked to be shown: its triangles are lit as pointed at. */
  marked: { model: number; face?: number } | null;
  /** Opens "Bring this face up" at a place in the window, for a face looking out as `normal` in the view. */
  askFace: (x: number, y: number, normal: Vec3) => void;
  /** Whether the open turn on the 4th axis waits for a face, and the face clicked, looking out as `normal` in the view. */
  bringing: () => boolean;
  bringFace: (normal: Vec3) => void;
}

/** What the component can ask of the scene it has made. */
interface Scene {
  sync: () => void;
  /** Called when the part or its writing has changed: puts a swung part back if its turn came to nothing. */
  settle: () => void;
  /** Puts the pose of a swing back to none, where no swing is live. */
  resetPose: () => void;
}

interface Props {
  /** The drawing: its parts can be clicked in the view, and turned by the rings round the selected one. */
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

/** The stock as a block that can be seen through, with the parts of the 3D models where they lie in it. Z is up from the stock's bottom. */
export function Parts3D({ design, stock, color, keepCamera, nothing = NO_SHAPES, tags = NO_TAGS }: Props) {
  const models = design.models ?? [];
  const host = useRef<HTMLDivElement>(null);
  const [broken, setBroken] = useState(false);
  const { parts: laid, key: laidKey, shown: showable, reading } = useShownParts(models);

  const { arranging, project, selection, selectedLevels, activeStepId, hovered } = useApp();
  const dispatch = useDispatch();
  // The parts as the reader made them: their faces, to tell what each face of a part in the view is.
  const read = useParts(models);
  const active = project.steps.find((j) => j.id === activeStepId);
  const picked: Picked = active ? stepPicked(active) : { ids: selection, levels: selectedLevels };
  const turns = usePartTurns(design);
  // The side the view shows: the part, its shapes and their tags as the material lies when that side is up. Not while the drawing is edited.
  const pick = usePickView(true);
  const lay = arranging ? null : pick.lie;
  const turnOpen = !arranging && pick.turn === true;
  const face = arranging ? "top" : pick.face;
  const lie = lieKey(lay);
  // The stock as it lies is the first lie's size turned with the material: a quarter spin swaps its width and depth. `stock` is as it first lay.
  const [first0, first1, first2] = stock;
  const [width, depth, thickness] = sizeLying(lay ?? FIRST_LIE, stock);
  const marked = useUnreachedMark(project.id);
  const parts = useMemo(() => shownLying(laid, lay, stock), [laid, lie, first0, first1, first2]); // eslint-disable-line react-hooks/exhaustive-deps
  const key = `${laidKey}|${lie}|${turnOpen}`;
  // The parts as the scene is made of them, read when it is made.
  const shown = useRef(parts);
  shown.current = parts;
  // The shapes of the face that is up, as the material lies; and the open step's tags and the mark placed as it lies.
  const lied = useMemo(() => regionsLying(design.regions, face, lay, stock), [design.regions, face, lie, first0, first1, first2]); // eslint-disable-line react-hooks/exhaustive-deps
  const tagsShown = useMemo(() => {
    const own = tags.map((tag) => tagLying(tag, face, lay, stock));
    if (!marked || arranging) return own;
    const [x, y, z] = lay ? pointLying(lay, stock, [marked.at[0], marked.at[1], marked.height]) : [marked.at[0], marked.at[1], marked.height];
    return [...own, { id: -1, label: "▲", x, y, z, room: 0 }];
  }, [tags, face, lie, marked, arranging, first0, first1, first2]); // eslint-disable-line react-hooks/exhaustive-deps
  const tip = useRef<HTMLDivElement>(null);
  const view = useRef<Scene | null>(null);
  // The menu a right click or a long press on a face of a part opens: "Bring this face up".
  const [faceMenu, setFaceMenu] = useState<FaceMenuAt | null>(null);
  const closeFaceMenu = useCallback(() => setFaceMenu(null), []);
  const ringsFor = arranging && turns.alone ? turns.alone.id : null;
  // The camera of an open turn: the one kept from before it was opened, and where the camera is now (the user's own zoom and orbit).
  const turnCam = useRef<{ saved: CameraKept | null; now: { position: [number, number, number]; target: [number, number, number] } | null }>({ saved: null, now: null });
  // Whether a swing is going on: a change of it makes this drawn again, so that the pose is put back after React has committed.
  const swingLive = useSyncExternalStore(subscribeSwing, () => liveSwing() !== null, () => false);
  const live = useRef<Live>(null as unknown as Live);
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
      const part = model && read.get(model.fingerprint);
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
      const part = model && read.get(model.fingerprint);
      return model && part ? { part, body: model.body } : undefined;
    },
    thickness,
    pickable: (id) => partPickable(design, id),
    ringsFor,
    chosen: new Set(arranging ? turns.parts : []),
    greyXY: turns.grey.turnXY,
    dispatch,
    turnAbout: turns.turnAbout,
    turnZ: turns.turnZ,
    model: (id) => models.find((one) => one.id === id),
    after: (id, axis, sign) => partAfterTurn(design, id, axis, sign, turns.at, turns.zRef),
    writing: turns.isWriting,
    marked: marked && !arranging ? { model: marked.model, face: marked.face } : null,
    askFace: (x, y, normal) => bringsUp(project) && setFaceMenu({ x, y, direction: firstDirection(lay, normal) }),
    // While the open turn asks for a face to bring up: the face clicked goes to it, as a direction of the material as it first lay.
    bringing: () => turnOpen && activeStepId !== null && bringAsk.stepId() === activeStepId,
    bringFace: (normal) => bringAsk.take(firstDirection(lay, normal)),
  };
  // A change of selection, of what is picked or pointed at, of the part's shapes or faces, or of why X and Y are greyed, is drawn
  // without making the scene anew.
  const looks = `${arranging}|${turns.parts.join(",")}|${ringsFor}|${turns.grey.turnXY}|${JSON.stringify(picked)}|${hovered?.shape}:${hovered?.key}:${(hovered?.also ?? []).join(",")}|${live.current.levels}|${active?.task.type}|${[...nothing].join(",")}|${tagsShown.map((t) => `${t.id}@${t.x.toFixed(2)},${t.y.toFixed(2)},${t.z}`).join(";")}|${color}|${marked?.model}:${marked?.face}`;
  useEffect(() => view.current?.sync(), [looks, lied, read]);
  // A turn that has come to nothing, or is done being written, leaves the swung part to be put back, or to the scene made anew.
  const writingNow = ringsFor !== null && turns.alone ? turns.isWriting(turns.alone) : false;
  useEffect(() => view.current?.settle(), [design.models, writingNow]);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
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
      // Faces of another body than the mesh shows are none of its.
      const fits = faces !== undefined && faces.file.length === mesh.triangles.length;
      const table = faceTable({ mesh: mesh.triangles, at: mesh.at, ...(fits ? { faces: faces.faces, file: faces.file } : {}), regions, thickness: live.current.thickness });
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
    /** Each triangle of a part lit as it is to be: all of it while it is selected in Edit; while picking, what is picked and pointed at. */
    const paint = (id: number, mesh: THREE.Mesh) => {
      const now = live.current;
      const state = lit.get(id)!;
      const [plain, chosen, pointed] = [new THREE.Color(plainColour()), new THREE.Color(selectColour()), new THREE.Color(focusColour())];
      const colours = `${selectColour()}|${focusColour()}|${plainColour()}`;
      const count = state.looks.length;
      const want = new Uint8Array(count);
      if (now.editing) want.fill(now.chosen.has(id) ? 1 : 0);
      else {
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
      // A face that no side reaches, asked to be shown, is lit as pointed at.
      const face = !now.editing && now.marked?.model === id && now.marked.face !== undefined ? now.facesOf(id)?.faces?.[now.marked.face] : undefined;
      if (face) want.fill(2, face.first, face.first + face.count);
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
    // The stock, seen through, with its edges drawn. Last, so that the parts show through it.
    const block = new THREE.BoxGeometry(Math.max(width, 1e-3), Math.max(depth, 1e-3), Math.max(thickness, 1e-3));
    block.translate(width / 2, depth / 2, thickness / 2);
    const body = new THREE.Mesh(block, new THREE.MeshStandardMaterial({ color, transparent: true, opacity: 0.3, depthWrite: false, roughness: 0.9, polygonOffset: true, polygonOffsetFactor: 1, polygonOffsetUnits: 1 }));
    body.renderOrder = 1;
    world.add(body);
    world.add(new THREE.LineSegments(new THREE.EdgesGeometry(block), new THREE.LineBasicMaterial({ color: getComputedStyle(el).color, transparent: true, opacity: 0.6 })));

    // All of it in view: the stock, and a part that reaches out of it, sideways or above.
    const [low, high] = partsBox([width, depth, thickness], shown.current);
    const centre = new THREE.Vector3((low[0] + high[0]) / 2, (low[1] + high[1]) / 2, (low[2] + high[2]) / 2);
    const spans: [number, number, number] = [high[0] - low[0], high[1] - low[1], high[2] - low[2]];
    const reach = Math.max(...spans, 1e-3);
    sun.position.set(centre.x - reach, centre.y - reach * 0.6, centre.z + reach * 1.2);
    const camera = new THREE.PerspectiveCamera(35, 1, reach / 100, reach * 40);
    camera.up.set(0, 0, 1);
    const controls = new OrbitControls(camera, renderer.domElement);
    // With a turn open the camera looks at the stock's own centre, whichever way it lies; otherwise at the middle of all that is in view.
    const aim = turnOpen ? new THREE.Vector3(...stockCentre([width, depth, thickness])) : centre;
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
          Object.assign(keepCamera, turnNow.saved);
        }
        turnNow.saved = null;
        turnNow.now = null;
      }
      const plan = cameraPlan(keepCamera, lie);
      if (plan.kind === "keep") {
        camera.position.set(...plan.position);
        controls.target.set(...plan.target);
        controls.update();
        userMoved = true;
      } else if (plan.kind === "refit") {
        refitDir = new THREE.Vector3(...plan.direction);
        refitKept = true;
      }
    }
    const markCamera = () => {
      if (!turnOpen) return;
      turnNow.now = { position: camera.position.toArray() as [number, number, number], target: controls.target.toArray() as [number, number, number] };
    };
    const render = () => {
      renderer.render(scene, camera);
      placeTags();
    };
    // Set below: the arrows are put where the camera now sees them.
    let onCamera: () => void = () => undefined;
    controls.addEventListener("change", () => {
      onCamera();
      markCamera();
      if (keepCamera && userMoved && !turnOpen) {
        keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), lie);
      }
      render();
    });
    // The rings round the part that is selected alone, to turn it by, and the arrows on them.
    interface Handle {
      mesh: THREE.Mesh;
      axis: Axis;
      sign: 1 | -1;
      off: string | null;
      material: THREE.MeshBasicMaterial;
      base: THREE.Color;
    }
    const gizmo = new THREE.Group();
    world.add(gizmo);
    let handles: Handle[] = [];
    let hovered: Handle | null = null;
    // A swing that is made and waits to land: the part it was of as it was placed, and when it was to be put back if nothing came of it.
    let pending: { id: number; model: PlacedModel | undefined; rest: THREE.Vector3; mesh: THREE.Mesh; check: number } | null = null;
    // A swing that is going on, and the turn it owes once it is over, made at once if the scene is made anew before.
    let owed: (() => void) | null = null;
    const boxes = new Map<number, ReturnType<typeof boxOfPart>>();
    const boxOf = (id: number) => {
      let box = boxes.get(id);
      const part = shown.current.find((one) => one.id === id);
      if (!box && part) boxes.set(id, (box = boxOfPart(part)));
      return box;
    };
    const style = getComputedStyle(el);
    const axisColour = (axis: Axis) => style.getPropertyValue(AXIS_COLOURS[axis][0]).trim() || AXIS_COLOURS[axis][1];
    const clearGizmo = () => {
      for (const child of [...gizmo.children]) {
        gizmo.remove(child);
        child.traverse((object) => {
          const item = object as THREE.Mesh;
          item.geometry?.dispose();
          (item.material as THREE.Material | undefined)?.dispose();
        });
      }
      handles = [];
      hovered = null;
    };
    let turning = false;
    let ringR = 1;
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
      clearGizmo();
      const box = now.ringsFor !== null ? boxOf(now.ringsFor) : undefined;
      if (box) {
        const radius = ringRadius(box.half);
        const tube = radius * 0.018;
        gizmo.position.set(...box.centre);
        ringR = radius;
        for (const axis of AXES) {
          const off = ringOff(axis, now.greyXY);
          const colour = new THREE.Color(axisColour(axis));
          const faded = off !== null;
          const ring = new THREE.Mesh(
            new THREE.TorusGeometry(radius, tube, 10, 96),
            new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: faded ? 0.25 : 0.85, depthTest: false }),
          );
          // The torus lies about Z; the others are laid down to lie about X and Y.
          if (axis === "x") ring.rotation.y = Math.PI / 2;
          if (axis === "y") ring.rotation.x = Math.PI / 2;
          ring.renderOrder = 3;
          gizmo.add(ring);
          for (const sign of [1, -1] as const) {
            const material = new THREE.MeshBasicMaterial({ color: colour, transparent: true, opacity: faded ? 0.25 : 1, depthTest: false });
            const arrow = new THREE.Mesh(new THREE.ConeGeometry(tube * 3.6, tube * 10, 16), material);
            arrow.renderOrder = 4;
            gizmo.add(arrow);
            handles.push({ mesh: arrow, axis, sign, off, material, base: colour });
          }
        }
      }
      gizmo.visible = !turning;
      placeArrows();
      render();
    };
    // Each arrow lies on its ring near the point that faces the camera as it is now, so that it is in reach from any side.
    const placeArrows = () => {
      if (handles.length === 0) return;
      const to = camera.position.clone().sub(gizmo.position).normalize();
      for (const axis of AXES) {
        for (const spot of handleSpots(axis, [to.x, to.y, to.z])) {
          const handle = handles.find((h) => h.axis === axis && h.sign === spot.sign);
          if (!handle) continue;
          handle.mesh.position.set(spot.point[0] * ringR, spot.point[1] * ringR, spot.point[2] * ringR);
          handle.mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), new THREE.Vector3(...spot.tangent));
        }
      }
    };
    onCamera = placeArrows;

    // What is under the pointer: an arrow first, since it is drawn over the part, then a part.
    const raycaster = new THREE.Raycaster();
    const look = (e: { clientX: number; clientY: number }): { handle: Handle | null; part: number | null; triangle: number; at?: [number, number, number]; reach?: number; normal?: Vec3 } => {
      const rect = renderer.domElement.getBoundingClientRect();
      if (rect.width === 0 || rect.height === 0) return { handle: null, part: null, triangle: -1 };
      raycaster.setFromCamera(new THREE.Vector2(((e.clientX - rect.left) / rect.width) * 2 - 1, -(((e.clientY - rect.top) / rect.height) * 2 - 1)), camera);
      if (gizmo.visible) {
        const hit = raycaster.intersectObjects(handles.map((h) => h.mesh), false)[0];
        if (hit) return { handle: handles.find((h) => h.mesh === hit.object) ?? null, part: null, triangle: -1 };
      }
      const hit = raycaster.intersectObjects([...partMeshes.values()], false)[0];
      const part = hit ? ([...partMeshes].find(([, mesh]) => mesh === hit.object)?.[0] ?? null) : null;
      // The triangle hit, by its place in the part's mesh, which is the file's order: what tells the face; and where on it, in the
      // stock, as the scene has it, which tells a click at a plain edge's rim.
      // How far from a plain edge's ring a click on a level face still takes it: 8 pixels of the screen there (`rimReachAt`).
      const depth = hit ? hit.point.clone().sub(camera.position).dot(camera.getWorldDirection(new THREE.Vector3())) : 0;
      const reach = hit ? rimReachAt(depth, camera.fov, rect.height, raycaster.ray.direction.z) : undefined;
      // Where the face looks out: the way its triangle faces, turned toward the eye that saw it, since its winding is not trusted.
      const out = hit?.face ? hit.face.normal.clone().multiplyScalar(hit.face.normal.dot(raycaster.ray.direction) > 0 ? -1 : 1) : undefined;
      return { handle: null, part, triangle: hit?.faceIndex ?? -1, ...(hit ? { at: [hit.point.x, hit.point.y, hit.point.z] as [number, number, number], reach } : {}), ...(out ? { normal: [out.x, out.y, out.z] as Vec3 } : {}) };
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
      const { handle, part, triangle, at, reach } = turning ? { handle: null, part: null, triangle: -1, at: undefined, reach: undefined } : look(e);
      const canvas = renderer.domElement;
      const now = live.current;
      // While shapes are picked: what the face under the pointer is picked as, or why it is none.
      const aim = !now.editing && !now.bringing() && part !== null && now.pickable(part) ? aimOf(part, triangle, at, reach) : null;
      if (!now.editing) point(aim && "target" in aim ? aim.target : null);
      canvas.style.cursor = now.bringing()
        ? part !== null
          ? "crosshair"
          : ""
        : handle
        ? handle.off
          ? "not-allowed"
          : "pointer"
        : part !== null && now.editing && now.pickable(part)
          ? "pointer"
          : aim
            ? "target" in aim
              ? "pointer"
              : "not-allowed"
            : "";
      const words = tip.current;
      const said = handle ? (handle.off ?? turnLabel(handle.axis, handle.sign)) : aim && part !== null ? aimWords(aim, pickOf(part)?.regions ?? [], now.model(part)?.name, now.thickness, "target" in aim && targetPicked(aim.target, now.picked, pickOf(part)?.outline)) : null;
      if (words) {
        words.hidden = said === null;
        if (said !== null) {
          words.textContent = said;
          const rect = el.getBoundingClientRect();
          words.style.left = `${e.clientX - rect.left + 14}px`;
          words.style.top = `${e.clientY - rect.top + 14}px`;
        }
      }
      if (handle !== hovered) {
        // Brightened while the pointer is on it, unless it is greyed.
        if (hovered) hovered.material.color.copy(hovered.base);
        if (handle && !handle.off) handle.material.color.copy(handle.base).lerp(new THREE.Color("#ffffff"), 0.45);
        hovered = handle;
        render();
      }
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
      renderer.domElement.style.cursor = "";
      if (tip.current) tip.current.hidden = true;
      if (hovered) hovered.material.color.copy(hovered.base);
      hovered = null;
      render();
    };

    // A handle turns its part: the part is seen to swing a quarter, and then the turn is made, as the toolbar makes it. The swing ends
    // where the real turn puts the part, so that it does not jump when the part is made anew.
    let swing = 0;
    const putBack = () => {
      if (!pending) return;
      window.clearTimeout(pending.check);
      pending.mesh.quaternion.set(0, 0, 0, 1);
      pending.mesh.position.copy(pending.rest);
      pending = null;
      turning = false;
      sync();
    };
    // Whether a turn that is made has come to nothing: the part is as it was and is not being written. Until then the part stays as it
    // swung; if the part is made anew, so does the scene, and nothing is put back.
    const settle = () => {
      if (!pending) return;
      const now = live.current.model(pending.id);
      if (now !== pending.model && JSON.stringify(now) !== JSON.stringify(pending.model)) return;
      if (now && live.current.writing(now)) return;
      putBack();
    };
    const turn = (handle: Handle) => {
      const id = live.current.ringsFor;
      const mesh = id === null ? undefined : partMeshes.get(id);
      const { axis, sign } = handle;
      const make = () => {
        owed = null;
        if (live.current.ringsFor !== id) return putBack();
        if (axis === "z") live.current.turnZ(sign * 90);
        else live.current.turnAbout(axis, sign);
        // The change is seen to be made, or not, a moment after: the page is drawn again with the part and its writing.
        if (pending) pending.check = window.setTimeout(settle, 50);
      };
      if (id === null || !mesh || window.matchMedia?.("(prefers-reduced-motion: reduce)").matches) return make();
      const from = live.current.model(id);
      const end = live.current.after(id, axis, sign);
      if (!from || !end) return make();
      const [c0, c1] = [partBox3(from).centre, partBox3(end).centre];
      turning = true;
      gizmo.visible = false;
      if (tip.current) tip.current.hidden = true;
      const rest = mesh.position.clone();
      const corner: V3 = [rest.x, rest.y, rest.z];
      pending = { id, model: from, rest, mesh, check: 0 };
      const place = (t: number) => {
        const pose = swingPose(axis, sign, c0, c1, corner, t);
        mesh.quaternion.set(...pose.quaternion);
        mesh.position.set(...pose.position);
        render();
      };
      const began = performance.now();
      owed = make;
      const step = (now: number) => {
        const t = Math.min(1, (now - began) / TURN_MS);
        place(t);
        if (t < 1) swing = requestAnimationFrame(step);
        else make();
      };
      swing = requestAnimationFrame(step);
    };
    view.current = { sync, settle, resetPose: () => undefined };

    const press = pressTracker();
    // "Bring this face up": a right click on a face of a part, or a finger held on it, opens the menu. Not while the drawing is edited.
    const askAt = (e: { clientX: number; clientY: number }): boolean => {
      if (turning || live.current.editing) return false;
      const { handle, part, normal } = look(e);
      if (handle || part === null || !normal) return false;
      live.current.askFace(e.clientX, e.clientY, normal);
      return true;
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
      held = false;
      letGo();
      if (e.pointerType !== "mouse") {
        holdFrom = { x: e.clientX, y: e.clientY };
        hold = window.setTimeout(() => {
          held = askAt({ clientX: holdFrom.x, clientY: holdFrom.y });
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
      // A press that opened the menu is not a click on the face.
      if (held) {
        held = false;
        return;
      }
      if (!ended || turning) return;
      const { handle, part, triangle, at, reach, normal } = look(e);
      if (live.current.bringing()) {
        if (!ended.moved && part !== null && normal) live.current.bringFace(normal);
        return;
      }
      if (handle) {
        if (!ended.moved && !handle.off && live.current.editing) turn(handle);
        return;
      }
      const now = live.current;
      const aim = !now.editing && part !== null && now.pickable(part) ? aimOf(part, triangle, at, reach) : null;
      const outline = part !== null ? pickOf(part)?.outline : undefined;
      const face = { aim, picked: aim !== null && "target" in aim && targetPicked(aim.target, now.picked, outline), stepOpen: now.stepOpen, outline };
      const action = pickAction({ moved: ended.moved, hit: part, add: e.shiftKey, take: e.ctrlKey || e.metaKey, editing: now.editing, pickable: now.pickable, face });
      if (action) now.dispatch(action);
    };
    // Two clicks on a part while shapes are picked take it whole, by its outline, with all its levels.
    const onDouble = (e: MouseEvent) => {
      if (live.current.editing || live.current.bringing() || turning) return;
      const { handle, part } = look(e);
      if (handle || part === null || !live.current.pickable(part)) return;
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

    const frame = () => {
      const distance = turnOpen ? turnFitDistance([width, depth, thickness], camera.fov, camera.aspect) : viewDistance(spans, camera.fov, camera.aspect);
      camera.position.copy(aim).add((refitDir ?? new THREE.Vector3(0, -0.77, 0.64)).clone().multiplyScalar(distance)).add(new THREE.Vector3(...carried));
      controls.update();
      markCamera();
      if (refitKept) keepAt(keepCamera, camera.position.toArray(), controls.target.toArray(), lie);
    };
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
      cancelAnimationFrame(swing);
      // A swing the scene is made anew in the middle of is not dropped: the turn is made at once.
      owed?.();
      if (pending) window.clearTimeout(pending.check);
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
      renderer.dispose();
      // Given back at once: a browser holds only so many of these, and the scene is made anew with every change to a part.
      renderer.forceContextLoss();
      renderer.domElement.remove();
    };
    // `key` stands for the parts: their triangles and where they lie.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, width, depth, thickness, color, keepCamera, turnOpen]);

  // The scene's effect is above, so this runs after it: the pose of a swing is put back once no swing is live and no turn is open. With
  // a turn open it waits for the scene of the new lie, which starts with none; shown unturned here, the old lie would flash.
  useEffect(() => {
    if (poseIsReset(swingLive, turnOpen)) view.current?.resetPose();
  });

  const note = broken ? "This browser cannot show 3D." : shownNote(models.length, showable, reading) || (turnOpen ? slantDrawn(active?.task) : null);
  return (
    <div className="parts-3d" ref={host} role="img" aria-label="The stock in 3D, with the parts in it">
      {note && <p className="parts-3d-note">{note}</p>}
      <div className="parts-3d-tip" ref={tip} hidden aria-hidden="true" />
      {faceMenu && <FaceMenu at={faceMenu} close={closeFaceMenu} />}
    </div>
  );
}
