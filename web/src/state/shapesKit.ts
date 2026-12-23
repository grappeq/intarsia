// For tests only: a project with a part whose shapes of three faces are each cut by a step, the page's own ways of changing it, and a
// check of the drawing against the core. The part's shapes are found anew by the core for the project as it now is, and both what the
// drawing holds and where every step cuts are compared with what comes of them. The test that uses this loads the core and hands it in.

import { runCommand } from "../agent/commands";
import type { Host } from "../agent/host";
import type { Face, FoundShape, PlacedModel, Project, Ring, Step, Tool } from "../core/types";
import { blockPart, type Pockets } from "../model/edgeMesh";
import { withFeatures } from "../model/features";
import { faceOfShape } from "../model/shapeFaces";
import { createUndersideKeeper, projectForFaces } from "../model/undersides";
import { DEFAULT_MACHINE, DEFAULT_SETUP, newProject } from "./model";
import { initial, reducer, type Action, type AppState } from "./store";

export type Wasm = typeof import("../wasm/inlay_wasm");

/** A plate 40 by 30 and 10 thick: a round blind hole in its top, a rectangular pocket in its underside, and one in its front wall. */
const PART = blockPart(40, 30, 10, { top: [12, 15, 3, 4], bottom: [8, 8, 18, 20, 3], front: [8, 3, 16, 7, 4] });

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 2, stepdown: 5 };
const mill = { id: "m", name: "3 mm", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 40, cutting: [row] } as unknown as Tool;
const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [row] } as unknown as Tool;

/** The steps that cut the part, by what they cut. */
export type StepName = "drill" | "top" | "bottom" | "front";

/** What a step does of the part as it lies now: cut where the core says, or nothing since a shape it holds is marked lost. */
export type Held = "follows" | "waits";

export interface App extends Host {
  /** The steps by name: those `app` makes and those a test adds. */
  ids: Partial<Record<StepName, string>> & Record<string, string>;
  now(): AppState;
  /** Adds a step on the shapes, as an agent does, and names it for the check. */
  add(name: string, type: string, shape: number, task: object): Promise<void>;
  /** Adds a turn by hand, then the keeper. */
  turn(id: string, angle: 90 | 180 | 270, about?: "x" | "y"): Promise<void>;
  send(action: Action): void;
  /** Runs the keeper of the other faces' shapes, as the app does after each change. */
  settle(): Promise<void>;
  /** An agent's command, then the keeper. */
  cmd(name: string, input: object): Promise<unknown>;
  /** A change of the drawing as the screen makes it, then the keeper. */
  edit(update: (design: NonNullable<Project["design"]>) => NonNullable<Project["design"]>): Promise<void>;
}

export const EVERY: Record<StepName, Held> = { drill: "follows", top: "follows", bottom: "follows", front: "follows" };

/** The most a kept point of an outline may be from the core's, mm. */
const WITHIN = 0.02;

const area = (ring: Ring) => Math.abs(ring.reduce((sum, [x, y], i) => sum + x * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * y, 0) / 2);

/** How far a point is from a closed ring. */
function fromRing([px, py]: readonly number[], ring: Ring): number {
  let least = Infinity;
  for (let i = 0; i < ring.length; i++) {
    const [[ax, ay], [bx, by]] = [ring[i], ring[(i + 1) % ring.length]];
    const [dx, dy] = [bx - ax, by - ay];
    const t = Math.max(0, Math.min(1, ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy || 1)));
    least = Math.min(least, Math.hypot(px - ax - t * dx, py - ay - t * dy));
  }
  return least;
}

/**
 * How a ring differs from the one it should be, or null: each point of either lies within 0.02 mm of the other, and they hold as much.
 * A box alone takes a turned or mirrored outline for the right one.
 */
export function ringsApart(held: Ring, found: Ring): string | null {
  const off = Math.max(...held.map((p) => fromRing(p, found)), ...found.map((p) => fromRing(p, held)));
  if (!(off <= WITHIN)) return `an outline is ${off.toFixed(3)} mm off`;
  const [a, b] = [area(held), area(found)];
  const round = found.reduce((sum, p, i) => sum + Math.hypot(found[(i + 1) % found.length][0] - p[0], found[(i + 1) % found.length][1] - p[1]), 0);
  return Math.abs(a - b) <= WITHIN * round ? null : `an outline holds ${a.toFixed(2)} mm2, not ${b.toFixed(2)}`;
}

export function makeKit(wasm: Wasm) {
  const facesJson = JSON.stringify(PART.faces);
  /** The other parts and new versions a test brings, by fingerprint and body; any other model is of the block above. */
  const versions = new Map<string, { mesh: Float32Array; faces: string }>();
  const meshOf = (model: PlacedModel) => versions.get(`${model.fingerprint}|${model.body ?? ""}`) ?? { mesh: PART.mesh, faces: facesJson };
  /** A block of the same size with its pockets elsewhere, known from now by `fingerprint` and, where given, `body`. */
  const version = (fingerprint: string, pockets: Pockets, body?: number) => {
    const made = blockPart(40, 30, 10, pockets);
    versions.set(`${fingerprint}|${body ?? ""}`, { mesh: made.mesh, faces: JSON.stringify(made.faces) });
    return made;
  };
  const found = (model: PlacedModel, project: Project, face: Face): FoundShape[] => JSON.parse(wasm.modelFeaturesOfFace(meshOf(model).mesh, JSON.stringify(model), meshOf(model).faces, JSON.stringify(projectForFaces(project)), face)).shapes;

  let count = 0;

  /**
   * A stock 80 by 60 and 14 thick with the part at (10, 10), a drilling of its top hole and a pocket on its top outline; with `turns`,
   * a turn over and a pocket on the underside, then a turn that stands the material on the front edge and a pocket on that one.
   * With `two`, a stock 120 wide with a second part of the same file at (65, 14) and the same steps for it, named with a 2.
   */
  async function app({ turns = true, two = false }: { turns?: boolean; two?: boolean } = {}): Promise<App> {
    const model: PlacedModel = { id: 1, fingerprint: "e".repeat(64), name: "block.step", up: "+z", at: [10, 10], size: [40, 30, 10] };
    let project: Project = { ...newProject("Shapes " + count++), base: { thickness: 14, material: "hardwood" }, design: { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [], models: [model] } };
    project = { ...project, design: withFeatures(project.design!, 1, found(model, project, "top"), []) };
    if (two) {
      const other: PlacedModel = { ...model, id: 2, name: "other.step", at: [65, 14] };
      const design = { ...project.design!, width: 120, models: [model, other] };
      project = { ...project, design: withFeatures(design, 2, found(other, { ...project, design }, "top"), []) };
    }
    let state: AppState = { ...initial, ready: true, tools: [mill, drill], machine: DEFAULT_MACHINE, defaults: DEFAULT_SETUP, project };
    const send = (action: Action) => void (state = reducer(state, action));
    // A face the core finds no shapes of is a note on the part's card in the app, and nothing is written.
    const keep = createUndersideKeeper(async (m, p, f) => found(m, p, f), () => undefined);
    const settle = async () => {
      await Promise.all(keep(state.project, (update) => send({ type: "updateProject", update })));
    };
    const a: App = {
      ids: {},
      state: () => state,
      now: () => state,
      add: async (name, type, shape, task) => {
        const had = new Set(state.project.steps.map((s) => s.id));
        await runCommand("step_add", { type, shapeIds: [shape], task }, a);
        a.ids[name] = state.project.steps.find((s) => !had.has(s.id))!.id;
      },
      turn: async (id, angle, about = "x") => {
        send({ type: "updateProject", update: (p) => ({ ...p, steps: [...p.steps, { id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about, angle } } as Step] }) });
        await settle();
      },
      preview: (action) => reducer(state, action),
      apply: async (action) => (send(action), state),
      send,
      settle,
      cmd: async (name, input) => {
        const answer = await runCommand(name, input as Record<string, unknown>, a);
        await settle();
        return answer;
      },
      edit: async (update) => {
        send({ type: "editDrawing", update: (p) => ({ ...p, design: update(p.design!) }) });
        await settle();
      },
    };
    const parts = two ? ([[1, ""], [2, "2"]] as const) : ([[1, ""]] as const);
    for (const [id, n] of parts) {
      await a.add("drill" + n, "drill", shapeOf(a, "top", true, id), { toolId: "d" });
      await a.add("top" + n, "pocket", shapeOf(a, "top", false, id), { clearingToolIds: ["m"] });
    }
    if (!turns) return a;
    await a.turn("over", 180);
    for (const [id, n] of parts) await a.add("bottom" + n, "pocket", shapeOf(a, "bottom", false, id), { clearingToolIds: ["m"] });
    await a.turn("edge", 90);
    for (const [id, n] of parts) await a.add("front" + n, "pocket", shapeOf(a, "front", false, id), { clearingToolIds: ["m"] });
    return a;
  }

  /** The id of a shape of the face: a part's outline, or its round hole. Not one marked lost. */
  function shapeOf(a: App, face: Face, hole = false, part = 1): number {
    const region = a.now().project.design!.regions.find((r) => r.feature && r.feature.model === part && !r.feature.lost && faceOfShape(r.feature) === face && (hole ? !!r.feature.hole : r.feature.kind === "outline"));
    if (!region) throw new Error(`no shape of the ${face}`);
    return region.id;
  }

  /** The least and the most of X and Y and the lowest Z of the moves that cut, or why there is no file. */
  function cutOf(project: Project, stepId: string): { box: number[] } | { none: string } {
    let code: string | undefined;
    try {
      const preview = wasm.previewPart(JSON.stringify(project), stepId, "pocket");
      const info = JSON.parse(preview.info);
      code = info.built?.gcode;
      // No file of a bar on the axis is given out: the tool's path, as the core reads it back, says where it would cut.
      if (!code && info.built && !info.problems?.length && preview.path.length > 0) return { box: boxOfPath(preview.path) };
      if (!code) return { none: JSON.stringify(info.problems ?? []) };
    } catch (error) {
      return { none: (error as Error).message };
    }
    const box = [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity];
    let at = [0, 0, 1e9];
    let mode = 0;
    for (const line of code.split("\n")) {
      const words = line.replace(/\(.*?\)|;.*/g, "");
      const g = words.match(/\bG0?([0-3])\b/);
      if (g) mode = Number(g[1]);
      const next = [...at];
      let moved = false;
      ["X", "Y", "Z"].forEach((c, k) => {
        const m = words.match(new RegExp(c + "(-?[\\d.]+)"));
        if (m) {
          next[k] = Number(m[1]);
          moved = true;
        }
      });
      at = next;
      // Only the moves that are fed: the rapids between them say nothing of the part.
      if (moved && mode !== 0)
        for (let k = 0; k < 3; k++) {
          box[2 * k] = Math.min(box[2 * k], at[k]);
          box[2 * k + 1] = Math.max(box[2 * k + 1], at[k]);
        }
    }
    // The highest fed Z is where a ramp happened to start, and says nothing of the part.
    return { box: box.slice(0, 5) };
  }

  /** `cutOf`'s box from a path: nine numbers a piece, `x0 y0 z0 x1 y1 z1 rapid tool line`. */
  function boxOfPath(path: Float32Array): number[] {
    const box = [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity];
    for (let i = 0; i < path.length; i += 9)
      if (path[i + 6] === 0)
        for (const end of [i, i + 3])
          for (let k = 0; k < 3; k++) {
            box[2 * k] = Math.min(box[2 * k], path[end + k]);
            box[2 * k + 1] = Math.max(box[2 * k + 1], path[end + k]);
          }
    return box.slice(0, 5);
  }

  const boxOf = (ring: Ring) => [0, 1].flatMap((k) => [Math.min(...ring.map((p) => p[k])), Math.max(...ring.map((p) => p[k]))]);
  const near = (a: number[], b: number[], within: number) => a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) <= within);
  /** A shape's place and heights as numbers: its box, its holes', floor, top, and each level's box and heights by key. */
  const places = (shape: Pick<FoundShape, "outer" | "holes" | "feature">) => [
    ...boxOf(shape.outer),
    ...shape.holes.flatMap(boxOf),
    shape.feature.floor,
    shape.feature.top ?? 0,
    shape.feature.hole?.tip ?? 0,
    ...[...(shape.feature.areas ?? [])].sort((x, y) => String(x.key).localeCompare(String(y.key))).flatMap((area) => [...boxOf(area.outer), area.floor, area.top ?? 0]),
  ];

  /** The project with every shape that is not marked lost found anew by the core, and what of the drawing differs from that. */
  function anew(project: Project): { fresh: Project; stale: string[] } {
    const stale: string[] = [];
    const design = project.design!;
    const regions = design.regions.map((region) => {
      const feature = region.feature;
      if (!feature || feature.lost) return region;
      const model = design.models!.find((m) => m.id === feature.model)!;
      let shape: FoundShape | undefined;
      try {
        shape = found(model, project, faceOfShape(feature) as Face).find((s) => s.feature.key === feature.key);
      } catch (error) {
        stale.push(`${feature.key} of part ${model.id}: ${(error as Error).message}`);
        return region;
      }
      if (!shape) {
        stale.push(`${feature.key} of part ${model.id}: not found now`);
        return region;
      }
      const [held, is] = [places({ outer: region.outer, holes: region.holes, feature }), places(shape)];
      const round = (v: number[]) => v.map((n) => Math.round(n * 100) / 100).join(" ");
      if (!near(held, is, 0.02)) stale.push(`${feature.key} of part ${model.id}: held ${round(held)}, found ${round(is)}`);
      else {
        // The holes and the levels' outlines too, in the order the core gives them.
        const rings = (s: Pick<FoundShape, "outer" | "holes" | "feature">) => [s.outer, ...s.holes, ...[...(s.feature.areas ?? [])].sort((x, y) => String(x.key).localeCompare(String(y.key))).flatMap((l) => [l.outer, ...(l.holes ?? [])])];
        const [mine, theirs] = [rings({ outer: region.outer, holes: region.holes, feature }), rings(shape)];
        const apart = mine.length !== theirs.length ? `${mine.length} outlines, not ${theirs.length}` : mine.map((ring, i) => ringsApart(ring, theirs[i])).find((said) => said !== null);
        if (apart) stale.push(`${feature.key} of part ${model.id}: ${apart}`);
      }
      return { ...region, outer: shape.outer, holes: shape.holes, feature: { ...shape.feature, model: model.id } };
    });
    return { fresh: { ...project, design: { ...design, regions } }, stale };
  }

  /** What is stale in the drawing, and what each step there is does: "follows", "waits", or what is wrong. */
  function check(a: App): { stale: string[]; steps: Record<string, string> } {
    const project = a.now().project;
    const { fresh, stale } = anew(project);
    const lost = new Set(project.design!.regions.filter((r) => r.feature?.lost).map((r) => r.id));
    const steps: Record<string, string> = {};
    const same = said(fresh) === said(project);
    for (const [name, id] of Object.entries(a.ids)) {
      const step = project.steps.find((s) => s.id === id);
      if (!step) continue;
      const is = cutOf(project, id);
      if (step.regionIds.some((shape) => lost.has(shape))) {
        steps[name] = "none" in is ? "waits" : "cuts on a lost shape";
        continue;
      }
      const right = same ? is : cutOf(fresh, id);
      steps[name] =
        "none" in is || "none" in right
          ? `no file: ${"none" in is ? is.none : "built"}; from the core's shapes: ${"none" in right ? right.none : "built"}`
          : near(is.box, right.box, 0.05)
            ? "follows"
            : `cut at ${is.box}, the part is at ${right.box}`;
    }
    return { stale, steps };
  }

  /** A project as its numbers say it, to a ten thousandth: two that are alike cut alike, and the second need not be built. */
  const said = (project: Project) => JSON.stringify(project, (_key, value) => (typeof value === "number" ? Math.round(value * 1e4) / 1e4 : value));

  /** The core takes the project: it can be written to a file and read back. */
  const accepted = (project: Project): Project => JSON.parse(wasm.projectFromFile(wasm.projectToFile(JSON.stringify(project))));

  return { app, check, shapeOf, cutOf, accepted, found, version };
}
