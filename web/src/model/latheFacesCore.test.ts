// Faces picked as the page picks them, on a part read by the app's own reader, are taken by the core: also where the part is moved,
// turned and flipped in the bar; and they are kept through save, open and undo. Needs the page's copy of the core (`npm run wasm`).

import { OcctKernel } from "occt-wasm";
import { describe, expect, it, vi } from "vitest";

// The store is loaded for undo alone: its client of the core starts no worker here.
vi.mock("../core/client", () => ({ core: { call: async () => [] } }));
import type { LatheFaces, PlacedModel, Project, Step, Tool } from "../core/types";
import { DEFAULT_MACHINE, newProject } from "../state/model";
import { initial, reducer, type AppState } from "../state/store";
import { withAllAlike } from "./alikeFaces";
import { barFaces, type BarFace } from "./latheFaces";
import { ANGLE } from "./reader";
import { readStep } from "./readStep";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

/** A hexagon along X, 32 long and 8.66 across its flats, the six long edges rounded. */
function hexFile(k: OcctKernel): Uint8Array {
  const corner = (i: number) => k.makeVertex(0, 5 * Math.cos((i * Math.PI) / 3), 5 * Math.sin((i * Math.PI) / 3));
  const corners = [0, 1, 2, 3, 4, 5].map(corner);
  const face = k.makeFace(k.makeWire(corners.map((c, i) => k.makeEdge(c, corners[(i + 1) % 6]))));
  const prism = k.getSubShapes(k.extrude(face, 32, 0, 0), "solid")[0];
  const long = k.getSubShapes(prism, "edge").filter((edge) => {
    const [a, b] = k.getSubShapes(edge, "vertex").map((v) => k.vertexPosition(v));
    return Math.abs(a.x - b.x) > 1;
  });
  const part = k.getSubShapes(k.fillet(prism, long, 1.1), "solid")[0];
  const text = k.exportStep(part);
  k.releaseAll();
  return new TextEncoder().encode(text);
}

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 0.8, stepdown: 3 };
const MILL = { id: "m", name: "2 mm", kind: "flat_end", diameter: 2, shankDiameter: 2, flutes: 2, fluteLength: 30, cutting: [row] } as unknown as Tool;
const [BAR, ACROSS] = [60, 15];

describe.skipIf(!existsSync(wasmFile))("faces picked on a part of a STEP file", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const k = await OcctKernel.init();
  const bytes = hexFile(k);
  const part = readStep(k, bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer, { deflection: 0.01, angle: ANGLE });
  k.releaseAll();

  const placed = (extra: Partial<PlacedModel>): PlacedModel => {
    const first = { id: 1, fingerprint: "a".repeat(64), name: "hex.step", up: "+z", at: [14, 2], size: part.size, lift: 3, ...extra } as PlacedModel;
    return JSON.parse(wasm.modelRefitted(JSON.stringify(first), part.triangles, part.triangles));
  };
  // As the page has it (`meshes`): the mesh with the part at the stock's corner, and where it stands beside it.
  const facesOf = (model: PlacedModel): BarFace[] =>
    barFaces({ faces: part.faces!, file: part.triangles, mesh: wasm.modelMesh(part.triangles, JSON.stringify({ ...model, at: [0, 0], lift: 0 })), at: [model.at[0], model.at[1], model.lift ?? 0], axis: [ACROSS / 2, ACROSS / 2] });
  const projectWith = (model: PlacedModel, faces: LatheFaces): Project => ({
    ...newProject("Hex"),
    base: { thickness: ACROSS, material: "hardwood", held: "axis", bar: "round" },
    machine: DEFAULT_MACHINE,
    tools: [MILL],
    design: { sourceName: "", width: BAR, height: ACROSS, scale: 1, mirror: false, regions: [], models: [model] },
    steps: [{ id: "s", name: "s", material: "hardwood", regionIds: [], task: { type: "lathe", model: 1, clearingToolIds: ["m"], allowance: 0.2, ridge: 0.02, neck: 2, faces } } as Step],
  });
  /** The file, or why there is none. */
  const built = (project: Project): string => {
    for (const id of JSON.parse(wasm.buildPartsLacking(JSON.stringify(project))) as number[]) wasm.buildPartKeep(part.triangles, JSON.stringify(project.design!.models!.find((m) => m.id === id)));
    try {
      return JSON.parse(wasm.exportSteps(JSON.stringify(project), JSON.stringify(["s"]))).gcode;
    } catch (error) {
      return `none: ${(error as Error).message ?? error}`;
    }
  };

  it.each([
    ["as it was brought", {}],
    ["moved and lifted off the axis", { at: [20, 2.6] as [number, number], lift: 3.4 }],
    ["turned end for end", { turn: 180 }],
    ["flipped over", { up: "-z" as const }],
  ])("are accepted of a part %s: a flat one, a curved one and all alike", (_, extra) => {
    const model = placed(extra);
    const faces = facesOf(model);
    const flat = faces.find((face) => face.kind === "plane" && !face.along)!;
    const curved = faces.find((face) => face.kind === "cylinder")!;
    const picked = withAllAlike(faces, withAllAlike(faces, [flat.pick]).concat(curved.pick));
    expect(faces.filter((face) => face.along)).toHaveLength(2);
    // Six corners; six flats where they lie as far from the axis as one another, which off the axis they do not.
    expect(picked.length).toBeGreaterThanOrEqual(2);
    const file = built(projectWith(model, { moves: "along", picked }));
    expect(file.slice(0, 200)).not.toMatch(/^none/);
    expect(file).toContain("G1");
  });

  it("are all twelve with the part on the axis", () => {
    const model = placed({ at: [14, ACROSS / 2 - part.size[1] / 2], lift: ACROSS / 2 - part.size[2] / 2 });
    const faces = facesOf(model);
    const flat = faces.find((face) => face.kind === "plane" && !face.along)!;
    expect(withAllAlike(faces, [flat.pick])).toHaveLength(6);
    expect(withAllAlike(faces, [faces.find((face) => face.kind === "cylinder")!.pick])).toHaveLength(6);
  });

  it("are refused where an entry is not of the face's triangles", () => {
    const model = placed({});
    const flat = facesOf(model).find((face) => face.kind === "plane" && !face.along)!;
    const file = built(projectWith(model, { moves: "along", picked: [{ ...flat.pick, area: flat.pick.area * 2 }] }));
    expect(file).toMatch(/not as it was read/);
  });

  it("are kept through save and open, and through an undo of the drawing", () => {
    const model = placed({});
    const faces = facesOf(model);
    const project = projectWith(model, { moves: "round", picked: [faces.find((face) => face.kind === "cylinder")!.pick] });
    const opened: Project = JSON.parse(wasm.projectFromFile(wasm.projectToFile(JSON.stringify(project))));
    const kept = (task: Step["task"]) => (task as { faces: LatheFaces }).faces;
    const [was, now] = [kept(project.steps[0].task), kept(opened.steps[0].task)];
    expect(now.moves).toBe("round");
    expect(now.picked[0]).toMatchObject({ first: was.picked[0].first, count: was.picked[0].count });
    expect(now.picked[0].area).toBeCloseTo(was.picked[0].area, 9);
    let state: AppState = { ...initial, ready: true, project: opened };
    const moved = (p: Project): Project => ({ ...p, design: { ...p.design!, models: [{ ...p.design!.models![0], at: [20, 2] }] } });
    state = reducer(state, { type: "editDrawing", update: moved });
    state = reducer(state, { type: "undoDrawing" });
    expect(state.project.steps[0].task).toEqual(opened.steps[0].task);
  });
});
