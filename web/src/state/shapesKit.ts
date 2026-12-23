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
const mill = { id: "m", name: "3 mm", kind: "flat_end", diameter: 3, shankDiameter: 3, flutes: 2, fluteLength: 30, cutting: [row] } as unknown as Tool;
const drill = { id: "d", name: "Drill 4", kind: "drill", diameter: 4, shankDiameter: 4, flutes: 2, tipAngle: 118, fluteLength: 40, cutting: [row] } as unknown as Tool;

/** The steps that cut the part, by what they cut. */
export type StepName = "drill" | "top" | "bottom" | "front";

/** What a step does of the part as it lies now: cut where the core says, or nothing since a shape it holds is marked lost. */
export type Held = "follows" | "waits";

export interface App extends Host {
  ids: Partial<Record<StepName, string>>;
  now(): AppState;
  send(action: Action): void;
  /** Runs the keeper of the other faces' shapes, as the app does after each change. */
  settle(): Promise<void>;
  /** An agent's command, then the keeper. */
  cmd(name: string, input: object): Promise<unknown>;
  /** A change of the drawing as the screen makes it, then the keeper. */
  edit(update: (design: NonNullable<Project["design"]>) => NonNullable<Project["design"]>): Promise<void>;
}

export const EVERY: Record<StepName, Held> = { drill: "follows", top: "follows", bottom: "follows", front: "follows" };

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
   */
  async function app({ turns = true }: { turns?: boolean } = {}): Promise<App> {
    const model: PlacedModel = { id: 1, fingerprint: "e".repeat(64), name: "block.step", up: "+z", at: [10, 10], size: [40, 30, 10] };
    let project: Project = { ...newProject("Shapes " + count++), base: { thickness: 14, material: "hardwood" }, design: { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [], models: [model] } };
    project = { ...project, design: withFeatures(project.design!, 1, found(model, project, "top"), []) };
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
    const add = async (name: StepName, type: string, shape: number, task: object) => {
      const had = new Set(state.project.steps.map((s) => s.id));
      await runCommand("step_add", { type, shapeIds: [shape], task }, a);
      a.ids[name] = state.project.steps.find((s) => !had.has(s.id))!.id;
    };
    const turn = async (id: string, angle: 90 | 180) => {
      send({ type: "updateProject", update: (p) => ({ ...p, steps: [...p.steps, { id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", about: "x", angle } } as Step] }) });
      await settle();
    };
    await add("drill", "drill", shapeOf(a, "top", true), { toolId: "d" });
    await add("top", "pocket", shapeOf(a, "top"), { clearingToolIds: ["m"] });
    if (!turns) return a;
    await turn("over", 180);
    await add("bottom", "pocket", shapeOf(a, "bottom"), { clearingToolIds: ["m"] });
    await turn("edge", 90);
    await add("front", "pocket", shapeOf(a, "front"), { clearingToolIds: ["m"] });
    return a;
  }

  /** The id of a shape of the face: the part's outline, or its round hole. */
  function shapeOf(a: App, face: Face, hole = false): number {
    const region = a.now().project.design!.regions.find((r) => r.feature && faceOfShape(r.feature) === face && (hole ? !!r.feature.hole : r.feature.kind === "outline"));
    if (!region) throw new Error(`no shape of the ${face}`);
    return region.id;
  }

  /** The least and the most of X and Y and the lowest Z of the moves that cut, or why there is no file. */
  function cutOf(project: Project, stepId: string): { box: number[] } | { none: string } {
    let code: string | undefined;
    try {
      const info = JSON.parse(wasm.previewPart(JSON.stringify(project), stepId, "pocket").info);
      code = info.built?.gcode;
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
