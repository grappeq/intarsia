// A six-sided part in a round bar, picked in 3D with the bar at a slant: each face gives what a click at the same place gives on the
// flat page of that angle, with the shapes the core finds there. At a slant a flat's corners differ in height by the last digits of the
// numbers, and a flat must be one face still, and no slope.

import { describe, expect, it, vi } from "vitest";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const built = existsSync(wasmFile);

vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));
const seen = vi.hoisted(() => ({ app: null as object | null, sides: [] as unknown[] }));
vi.mock("../state/useStepSides", () => ({ useStepSides: () => seen.sides, useSidesOf: () => seen.sides }));
vi.mock("../state/store", async (original) => {
  const store = await original<typeof import("../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});
vi.mock("../components/PickingFor", () => ({ PickingFor: () => null }));
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => undefined });

type Wasm = typeof import("../wasm/inlay_wasm");
let wasm: Wasm;
if (built) {
  wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
}

import { renderToStaticMarkup } from "react-dom/server";
import { DesignCanvas } from "../components/DesignCanvas";
import { orderedOnPage, shapeOnPage, shapesOnPage } from "../components/EdgePage";
import { createAngleCalls } from "../core/angleCalls";
import type { Design, DesignRegion, PlacedModel, Project, Ring, Step, StepSide, Tool } from "../core/types";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject, newStepOn } from "../state/model";
import { sidesQuestion } from "../state/sidesAsked";
import { viewChoice } from "../state/solidView";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { createAngleKeeper } from "./angleShapes";
import { openStep } from "./downToPart";
import { builtPart, type BuiltFace } from "./edgeMesh";
import { levelsOf } from "./levels";
import { aimOffered, faceAction, faceTable, partOutline, targetPicked, type Aim } from "./pickFace";
import type { PartFace } from "./reader";
import { ofShown, slantShown } from "./shapeFaces";
import { partName } from "./scaledPart";
import { partsAtAngle } from "./slantLying";
import { givingWay } from "./tiedLook";

/** The six-sided bar: 40 long, 20 across its flats. */
const LONG = 40;
const HALF = 10;
const SIDE = (2 * HALF) / Math.sqrt(3);
const FLATS = [0, 60, 120, 180, 240, 300];
const sin = (deg: number) => Math.sin((deg * Math.PI) / 180);
const cos = (deg: number) => Math.cos((deg * Math.PI) / 180);

/**
 * The part, its flat `k` the one a turn to `FLATS[k]` brings up, with a pocket 3 deep in the flat of 0 and a round hole 4 deep in the
 * flat of 60; the box round it starts at the origin.
 */
function hexPart() {
  const flats: BuiltFace[] = FLATS.map((angle) => [
    angle === 0 ? [8, 3, 24, 8, 3] : angle === 60 ? [30, SIDE / 2, 2.5, 4] : undefined,
    LONG,
    SIDE,
    (u, v, n) => [u, (v - SIDE / 2) * cos(angle) + (HALF + n) * sin(angle) + SIDE, -(v - SIDE / 2) * sin(angle) + (HALF + n) * cos(angle) + HALF],
  ]);
  const { mesh, faces } = builtPart(flats);
  // The two ends, six-sided: the flats' corners at each end, joined as a fan.
  const corner = (angle: number, x: number): number[] => [x, (-SIDE / 2) * cos(angle) + HALF * sin(angle) + SIDE, (SIDE / 2) * sin(angle) + HALF * cos(angle) + HALF];
  const triangles = [...mesh];
  const said = [...faces] as unknown[];
  for (const x of [0, LONG]) {
    const ring = FLATS.map((angle) => corner(angle, x));
    const first = triangles.length / 9;
    for (let i = 1; i < 5; i++) triangles.push(...ring[0], ...(x === 0 ? [...ring[i], ...ring[i + 1]] : [...ring[i + 1], ...ring[i]]));
    said.push({ first, count: 4, kind: "plane", normal: [x === 0 ? -1 : 1, 0, 0] });
  }
  return { triangles: Float32Array.from(triangles), faces: said.map((face) => ({ reversed: false, ...(face as object) })) as unknown as PartFace[] };
}
const HEX = hexPart();
/** The triangles of the flat with the hole: its face, the hole's wall and its floor. */
const HOLED = (() => {
  const wall = HEX.faces.findIndex((face) => face.kind === "cylinder");
  return { first: HEX.faces[wall - 1].first, wall: HEX.faces[wall], floor: HEX.faces[wall + 1], end: HEX.faces[wall + 1].first + HEX.faces[wall + 1].count };
})();

const mill = { id: "m", name: "Ø3", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 25, cutting: [{ material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1.5, stepdown: 1 }] } as unknown as Tool;
const turn = (to: number): Step => ({ id: "t", name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to } });

/** The part in a round bar 40 across, on the bar's axis, tilted so. */
function placedIn(tilt?: [number, number]) {
  const bare: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "hex.step", up: "+z", at: [0, 0], size: [LONG, 2 * SIDE, 2 * HALF], ...(tilt ? { tilt } : {}) };
  const stood = wasm.modelMesh(HEX.triangles, JSON.stringify(bare));
  const size = [0, 1, 2].map((k) => {
    const along = [...stood].filter((_, i) => i % 3 === k);
    return Math.max(...along) - Math.min(...along);
  }) as [number, number, number];
  const at: [number, number] = [20, 20 - size[1] / 2];
  const lift = 20 - size[2] / 2;
  const model: PlacedModel = { ...bare, size, at, lift };
  const design: Design = { sourceName: "", width: 90, height: 40, scale: 1, mirror: false, layers: [{ id: 0, name: "Layer 1" }], regions: [], models: [model] };
  return { model, design, mesh: stood };
}

async function at(angle: number, tilt?: [number, number]) {
  const { model, design, mesh } = placedIn(tilt);
  const made = newProject("Bar");
  let project: Project = {
    ...made,
    base: { thickness: 40, material: "hardwood", held: "axis", bar: "round" } as Project["base"],
    machine: { ...DEFAULT_MACHINE, holderDiameter: 20, holderHeight: 20, spindleDiameter: 50, axis: { backY: -20, jaws: "none", chuckDiameter: 50, tailstockDiameter: 70, jawsFace: 44 } } as Project["machine"],
    tools: [mill],
    steps: [turn(angle)],
    design,
  };
  const calls = createAngleCalls(wasm, () => null, () => ({ part: HEX, setAside: false }));
  const look = createAngleKeeper(async (one, now, to) => calls.modelFeaturesOfAngle(partName(one), one, null, now, to).shapes);
  await Promise.all(look(project, (update) => void (project = update(project))));
  const sides: StepSide[] = JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(project))));
  const size = sides[0].size ?? (JSON.parse(wasm.anglePage(JSON.stringify(project), angle)) as { width: number; depth: number; thickness: number });
  const seenSize = (Array.isArray(size) ? size : [size.width, size.depth, size.thickness]) as [number, number, number];
  const regions = project.design!.regions.filter((region) => ofShown(region.feature, slantShown(angle)));
  // The parts as the view shows them at the angle.
  const [there] = partsAtAngle([{ id: model.id, triangles: mesh, at: [model.at[0], model.at[1], model.lift!] }], angle, [design.width, design.height, project.base.thickness], seenSize);
  return { project, regions, there, thickness: seenSize[2], size: seenSize };
}
type At = Awaited<ReturnType<typeof at>>;
const angleOf = (of: At) => (of.project.steps[0].task as { to: number }).to;

const inside = (ring: Ring, x: number, y: number) =>
  ring.reduce((within, [xi, yi], i) => {
    const [xj, yj] = ring[(i + ring.length - 1) % ring.length];
    return yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi ? !within : within;
  }, false);
const nearRing = (ring: Ring, x: number, y: number) =>
  Math.min(
    ...ring.map(([ax, ay], i) => {
      const [bx, by] = ring[(i + 1) % ring.length];
      const [dx, dy] = [bx - ax, by - ay];
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy || 1)));
      return Math.hypot(x - ax - t * dx, y - ay - t * dy);
    }),
  );
const within = (shape: { outer: Ring; holes?: Ring[] }, x: number, y: number) => inside(shape.outer, x, y) && !(shape.holes ?? []).some((hole) => inside(hole, x, y));

/** The click the flat page sends for a press at (x, y): on the topmost of what it draws there. */
function pageClick(regions: DesignRegion[], project: Project, open: Step | undefined, x: number, y: number): Action | null {
  const shapes = shapesOnPage(project.design!, slantShown((project.steps[0].task as { to: number }).to), open && { type: open.task.type });
  expect(shapes.length).toBe(regions.filter((r) => shapes.includes(r)).length);
  const levelsShown = !open || open.task.type === "pocket";
  let click: Action | null = null;
  for (const { region } of orderedOnPage(shapes)) {
    // A line takes a click on itself alone, and every place tried here is away from it.
    if (shapeOnPage(region, 0).line) continue;
    if (within(region, x, y)) click = { type: "clickRegion", id: region.id };
    for (const area of levelsShown ? levelsOf(region) : []) if (within(area, x, y)) click = { type: "clickLevel", shape: region.id, key: area.key! };
  }
  return click;
}

type P3 = [number, number, number];
const cornerOf = (t: Float32Array, i: number, k: number): P3 => [t[i * 9 + k * 3], t[i * 9 + k * 3 + 1], t[i * 9 + k * 3 + 2]];
function facts(t: Float32Array, i: number) {
  const [a, b, c] = [0, 1, 2].map((k) => cornerOf(t, i, k));
  const [u, v] = [b.map((x, j) => x - a[j]), c.map((x, j) => x - a[j])];
  const n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  return { nz: n[2] / Math.hypot(...n), middle: [0, 1, 2].map((j) => (a[j] + b[j] + c[j]) / 3) as P3 };
}

/** Whether nothing of the part lies over the point, seen straight down: what is hidden under the part is not clicked from above. */
function seenFromAbove(t: Float32Array, [x, y, z]: P3): boolean {
  for (let i = 0; i < t.length / 9; i++) {
    const [a, b, c] = [0, 1, 2].map((k) => cornerOf(t, i, k));
    const det = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
    if (Math.abs(det) < 1e-9) continue;
    const u = ((b[1] - c[1]) * (x - c[0]) + (c[0] - b[0]) * (y - c[1])) / det;
    const v = ((c[1] - a[1]) * (x - c[0]) + (a[0] - c[0]) * (y - c[1])) / det;
    if (u >= 0 && v >= 0 && u + v <= 1 && u * a[2] + v * b[2] + (1 - u - v) * c[2] > z + 0.01) return false;
  }
  return true;
}

/** The app with the step of `type` open, or none, its project the given one. */
function appWith(of: At, type: "pocket" | "drill" | null): { state: AppState; step: Step | undefined } {
  let step: Step | undefined;
  if (type) {
    const made = newStepOn(type, [], of.project.design!, of.project.steps, DEFAULT_SETUP, of.thickness);
    if (!("step" in made)) throw new Error(made.refused);
    step = made.step;
  }
  const project = step ? { ...of.project, steps: [...of.project.steps, step] } : of.project;
  return { state: { ...initial, ready: true, project, machine: project.machine!, tools: [mill], activeStepId: step?.id ?? null }, step };
}
/** What a click is on, of 3D or of the page: the shape, and the level of it. */
const clickedOn = (act: Action | null) => {
  const on = act as { type: string; id?: number; shape?: number; key?: string } | null;
  return on && `${on.id ?? on.shape}${on.key ? ` ${on.key}` : ""}`;
};

/**
 * Each triangle seen from above, clicked in 3D and at the same place on the flat page: the same is picked. But for a leaning flat the
 * core reads as a bevel: 3D picks the bevel by any of it, as at a quarter turn, where the page has it as a line at its foot, and the
 * page's click in the middle of the flat is then on what lies under the bevel. And where an open step cannot cut what the page shows,
 * 3D says so and picks nothing, as over the drawing. A hole that is not seen straight down is not round on the page but slivers of
 * slope, so the face it is in is compared only where it is up and not tilted (`holeToo`).
 */
function same(of: At, type: "pocket" | "drill" | null, faces: PartFace[] | undefined, holeToo: boolean) {
  const { state, step } = appWith(of, type);
  const { there, regions } = of;
  const table = faceTable({ mesh: there.triangles, at: there.at, ...(faces ? { faces, file: HEX.triangles } : {}), regions, thickness: of.thickness });
  const yields = givingWay(regions, openStep(step, state.project.design!), false, slantShown(angleOf(of)));
  const outline = partOutline(regions)!.id;
  let clicked = 0;
  for (let i = 0; i < there.triangles.length / 9; i++) {
    const { nz, middle } = facts(there.triangles, i);
    const [x, y] = middle;
    // Seen from above, and away from every line of the page, where a click is on one shape without doubt.
    if (nz < 0.05 || !seenFromAbove(there.triangles, middle)) continue;
    if (!holeToo && i >= HOLED.first && i < HOLED.end) continue;
    const lines = regions.flatMap((r) => [r.outer, ...r.holes, ...(r.feature?.areas ?? []).flatMap((a) => [a.outer, ...(a.holes ?? [])])]);
    if (lines.some((ring) => nearRing(ring, x, y) < 0.15)) continue;
    const aim = aimOffered(table, i, !step || step.task.type === "pocket", yields, middle) as Aim;
    let aim3d = aim;
    const bevel = "target" in aim && regions.find((r) => r.id === aim.target.shape)!.feature!.kind === "edge" && shapesOnPage(of.project.design!, slantShown(angleOf(of)), step && { type: step.task.type }).some((r) => r.id === aim.target.shape && shapeOnPage(r, 0).line);
    if (bevel) aim3d = table.aims[table.under![i]];
    const act = faceAction({ aim: aim3d, onPart: true, add: false, take: false, picked: "target" in aim3d && targetPicked(aim3d.target, { ids: [], levels: {} }, outline), stepOpen: !!step, outline });
    const page = pageClick(regions, of.project, step, x, y);
    expect(page, `triangle ${i} is on the page`).not.toBeNull();
    // The step cannot cut what the page shows there: 3D picks nothing.
    if (step && "reason" in aim3d && page!.type === "clickRegion" && yields((page as { id: number }).id)) {
      clicked++;
      continue;
    }
    expect(clickedOn(act as Action | null), `triangle ${i} at ${x.toFixed(1)}, ${y.toFixed(1)}: ${JSON.stringify(aim)} against ${JSON.stringify(page)}`).toBe(clickedOn(page));
    clicked++;
  }
  return clicked;
}

/** By face of the part, what its triangles are picked as with no step open. */
function byFace(of: At) {
  const table = faceTable({ mesh: of.there.triangles, at: of.there.at, faces: HEX.faces, file: HEX.triangles, regions: of.regions, thickness: of.thickness });
  return HEX.faces.map((face) => new Set(Array.from({ length: face.count }, (_, k) => JSON.stringify(table.aims[table.of[face.first + k]]))));
}

describe.skipIf(!built)("a six-sided part picked in 3D with the bar at a slant", () => {
  // The four flats that come up at a slant, and two angles with no flat on top.
  for (const angle of [60, 120, 240, 300, 30, 45]) {
    for (const tilt of [undefined, [0, 4], [7, 0]] as const) {
      const name = `at ${angle}°${tilt ? `, the part tilted ${tilt.join(" and ")}` : ""}`;
      it(`picks what the flat page picks ${name}`, async () => {
        const of = await at(angle, tilt && [...tilt]);
        expect(of.regions.length).toBeGreaterThan(0);
        for (const type of [null, "pocket", "drill"] as const) {
          const holeToo = angle === 60 && !tilt;
          expect(same(of, type, HEX.faces, holeToo), `${type} with faces`).toBeGreaterThan(0);
          // With no faces from the reader, each triangle is a face of its own.
          expect(same(of, type, undefined, holeToo), `${type} without faces`).toBeGreaterThan(0);
        }
      });
    }
  }

  it("tells every face of the part as one thing, none split or called otherwise for the last digits of its corners", async () => {
    for (const angle of [60, 120, 240, 300, 30, 45]) {
      for (const tilt of [undefined, [0, 4], [7, 0]] as const) {
        const faces = byFace(await at(angle, tilt && [...tilt]));
        faces.forEach((aims, n) => expect([...aims], `face ${n} at ${angle} ${tilt}`).toHaveLength(1));
      }
    }
  });

  it("has the flat on top as a level of the part, and each flat beside it as a slope or the bevel over one", async () => {
    for (const angle of [60, 120, 240, 300]) {
      const of = await at(angle);
      const faces = byFace(of);
      const k = FLATS.indexOf(angle);
      // The built part names each flat's faces, its own face first in the order of the flats.
      const facing = (n: number) => HEX.faces.findIndex((face) => face.kind === "plane" && Math.hypot((face.normal![1] ?? 0) - sin(FLATS[n % 6]), face.normal![2] - cos(FLATS[n % 6])) < 1e-6);
      const [top, left, right] = [facing(k), facing(k + 1), facing(k + 5)].map((n) => JSON.parse([...faces[n]][0]) as Aim);
      const kind = (aim: Aim) => ("target" in aim ? of.regions.find((r) => r.id === aim.target.shape)!.feature!.kind : aim.reason);
      expect(kind(top), `the flat of ${angle}`).toBe("outline");
      for (const beside of [left, right]) expect(["surface", "slope", "edge"], `beside the flat of ${angle}`).toContain(kind(beside));
    }
  });

  it("picks the hole by its wall and by its floor, and puts it in a drilling", async () => {
    const of = await at(60);
    const { state, step } = appWith(of, "drill");
    const table = faceTable({ mesh: of.there.triangles, at: of.there.at, faces: HEX.faces, file: HEX.triangles, regions: of.regions, thickness: of.thickness });
    const yields = givingWay(of.regions, openStep(step, state.project.design!), false, slantShown(60));
    const hole = of.regions.find((region) => region.feature!.hole)!;
    for (const face of [HOLED.wall, HOLED.floor]) {
      const aim = aimOffered(table, face.first, false, yields)!;
      expect(aim).toEqual({ target: { shape: hole.id } });
      const after = reducer(state, faceAction({ aim, onPart: true, add: false, take: false, picked: false, stepOpen: true, outline: partOutline(of.regions)!.id }) as Action);
      expect(after.project.steps[1].regionIds).toEqual([hole.id]);
    }
  });

  it("is what opens at a slant, says the side and angle, and keeps the pick on the flat page", async () => {
    const of = await at(60);
    seen.sides = JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(of.project))));
    const outline = partOutline(of.regions)!;
    const state: AppState = { ...appWith(of, null).state, selection: [outline.id] };
    const draw = () => renderToStaticMarkup(<DesignCanvas design={state.project.design!} narrow={[]} cuttable={[]} />);
    seen.app = { ...state };
    try {
      const { pickSide } = await import("../state/pickSide");
      pickSide.set(state.project.id, 2);
      viewChoice.set(state.project.id, { pick: true });
      const solid = draw();
      expect(solid).toContain('class="parts-3d"');
      expect(solid).toContain('<span class="parts-3d-side">Side 2: at 60°</span>');
      expect(solid).not.toContain("edge-page");
      expect(solid).toMatch(/<button aria-pressed="true" title="The stock in 3D[^"]*">3D<\/button>/);
      viewChoice.set(state.project.id, { pick: false });
      const flat = draw();
      expect(flat).not.toContain('class="parts-3d"');
      expect(flat).toContain("Side 2: at 60°, from above. Drawing here comes later.");
      expect(flat).toMatch(/<button aria-pressed="false" title="The stock in 3D[^"]*">3D<\/button>/);
      expect(flat).toContain('aria-pressed="true"><title>Shape');
    } finally {
      seen.app = null;
      seen.sides = [];
    }
  });

  it("says in 3D why a part has no shapes of the angle, as its page does", async () => {
    const of = await at(60);
    // Another part, so that what failed here is no other test's.
    const model = { ...of.project.design!.models![0], fingerprint: "1".repeat(64) };
    let project: Project = { ...of.project, design: { ...of.project.design!, regions: [], models: [model] } };
    const look = createAngleKeeper(async () => Promise.reject(new Error("it does not stand inside the bar")));
    await Promise.all(look(project, (update) => void (project = update(project))));
    seen.sides = JSON.parse(wasm.stepSides(JSON.stringify(sidesQuestion(project))));
    seen.app = { ...appWith(of, null).state, project };
    try {
      const { pickSide } = await import("../state/pickSide");
      pickSide.set(project.id, 2);
      viewChoice.set(project.id, { pick: true });
      const out = renderToStaticMarkup(<DesignCanvas design={project.design!} narrow={[]} cuttable={[]} />);
      expect(out).toMatch(/<span class="parts-3d-side warn">[^<]*does not stand inside the bar/);
    } finally {
      seen.app = null;
      seen.sides = [];
    }
  });
});
