// A tilted part against the core's own build, where the page's copy of the core is built (`npm run wasm`): the page stands its
// triangles as the core does, and turns a part to three angles through it.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { FoundShape, PlacedModel, Project, Up } from "../core/types";
import { newProject } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { withFeatures } from "./features";
import { ofBody, ownSize, stoodOn } from "./place";
import { plateMesh } from "./plateMesh";
import { standingPoint } from "./stance";
import { exactAnglesOfTurn, anglesOfTurn, sitTurn, turnedBy, turnOfPlacing, type Angles } from "./turnAngles";
import { rotated, type V3 } from "./turnRings";
import { turnPart, type About, type Turning } from "./turnPart";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("a tilted part against the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  /** The plate, with a pocket in its top and a recess underneath. */
  const plate = plateMesh([10, 8, 30, 22], [4, 4, 14, 26]);
  const partOfMesh = (triangles: Float32Array, starts?: number[]) => {
    const size = [0, 1, 2].map((k) => {
      const along = [...triangles].filter((_, i) => i % 3 === k);
      return Math.max(...along) - Math.min(...along);
    }) as [number, number, number];
    return { triangles, size, ...(starts ? { starts } : {}) };
  };
  const placed = (extra: Partial<PlacedModel> = {}): PlacedModel => ({ id: 1, fingerprint: "0".repeat(64), name: "plate", up: "+z", at: [20, 15], size: [40, 30, 10], ...extra });
  const turned = (triangles: Float32Array, model: PlacedModel, angles: Angles, about: About, stands = true): { placed: PlacedModel; about: About } =>
    JSON.parse(wasm.modelTurned(triangles, JSON.stringify(model), JSON.stringify(angles), JSON.stringify(about), stands));
  const mesh = (triangles: Float32Array, model: PlacedModel) => wasm.modelMesh(triangles, JSON.stringify(model));

  /** The triangles as the page would place them: stood, turned about Z, the box round the turned box at `at`, its bottom at the lift. */
  const pagePlaced = (triangles: Float32Array, model: PlacedModel): number[] => {
    const stand = standingPoint(model);
    const points: V3[] = [];
    for (let i = 0; i < triangles.length; i += 3) points.push(stand([triangles[i], triangles[i + 1], triangles[i + 2]]));
    const low = [0, 1, 2].map((k) => Math.min(...points.map((p) => p[k])));
    const high = [0, 1, 2].map((k) => Math.max(...points.map((p) => p[k])));
    const a = ((model.turn ?? 0) * Math.PI) / 180;
    const spin = (x: number, y: number) => [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)];
    const corners = [spin(low[0], low[1]), spin(high[0], low[1]), spin(high[0], high[1]), spin(low[0], high[1])];
    const min = [Math.min(...corners.map((c) => c[0])), Math.min(...corners.map((c) => c[1]))];
    return points.flatMap((p) => {
      const [x, y] = spin(p[0], p[1]);
      return [x - min[0] + model.at[0], y - min[1] + model.at[1], p[2] - low[2] + (model.lift ?? 0)];
    });
  };

  it.each<Angles>([[30, 0, 0], [0, -25, 0], [30, 20, 10], [200, 40, -100], [90, 45, 0], [12.3456789, 89.5, 7]])("places its triangles as the core does, turned to %s %s %s", (x, y, z) => {
    const got = turned(plate, placed(), [x, y, z], [40, 30, 0]).placed;
    expect(got.tilt).toBeDefined();
    ownSize(partOfMesh(plate), undefined, got).forEach((v, i) => expect(v).toBeCloseTo(got.size[i], 9));
    const core = mesh(plate, got);
    const page = pagePlaced(plate, got);
    expect(core.length).toBe(page.length);
    expect(Math.max(...page.map((v, i) => Math.abs(v - core[i])))).toBeLessThan(1e-4);
  });

  it("stands a tilted part on a side, and takes one body of it, as the core measures them", () => {
    const tilted = turned(plate, placed(), [30, 20, 0], [40, 30, 0]).placed;
    for (const up of ["+z", "+x", "-y"] as Up[]) {
      const side = stoodOn(tilted, up, partOfMesh(plate));
      expect(side.tilt).toBeUndefined();
      expect(side.size).toEqual(ownSize(partOfMesh(plate), undefined, { up }));
    }
    // The plate twice, the second 60 along x and 5 up: two bodies of one file.
    const second = plate.map((v, i) => v + (i % 3 === 0 ? 60 : i % 3 === 2 ? 5 : 0));
    const both = partOfMesh(Float32Array.from([...plate, ...second]), [0, plate.length / 9]);
    const whole = turned(both.triangles, placed({ size: both.size }), [30, 20, 40], [40, 30, 0]).placed;
    const one = ofBody(whole, 1, both);
    one.size.forEach((v, i) => expect(v).toBeCloseTo(ownSize(both, 1, whole)[i], 9));
    const [was, is] = [mesh(both.triangles, whole).subarray(plate.length), mesh(second, one)];
    for (let i = 0; i < is.length; i += 3) {
      expect(is[i]).toBeCloseTo(was[i], 3);
      expect(is[i + 1]).toBeCloseTo(was[i + 1], 3);
    }
  });

  /** A project with one part, changed by the app's own reducer, its shapes the core's. */
  function open(triangles: Float32Array, model: PlacedModel) {
    const project: Project = { ...newProject("Wedge"), design: { sourceName: "", width: 120, height: 90, scale: 1, mirror: false, regions: [], models: [model] } };
    project.base = { ...project.base, thickness: 30 };
    const find = (of: PlacedModel, on: Project = project): FoundShape[] => JSON.parse(wasm.modelFeaturesOfFace(triangles, JSON.stringify(of), null, JSON.stringify({ ...on, design: { ...on.design!, regions: [], models: [of] } }), "top")).shapes;
    let state: AppState = { ...initial, ready: true, project: { ...project, design: withFeatures(project.design!, 1, find(model), []) } };
    const found = vi.fn(async (of: PlacedModel) => find(of, state.project));
    let changes = 0;
    const to: Turning = {
      project: () => state.project,
      find: found,
      change: async (update) => {
        changes++;
        state = reducer(state, { type: "editDrawing", update } as Action);
        return state.project;
      },
      turned: async (of, angles, about, stands) => turned(triangles, of, angles, about, stands),
    };
    return { to, found, changes: () => changes, model: () => state.project.design!.models![0], regions: () => state.project.design!.regions, undo: () => (state = reducer(state, { type: "undoDrawing" })) };
  }

  /** The plate as a file has it slanted about Y, so that it has no side square to the file's axes. */
  const SLANT = 17.3456789;
  const slanted = Float32Array.from(plate);
  for (let i = 0; i < slanted.length; i += 3) {
    const [c, s] = [Math.cos((SLANT * Math.PI) / 180), Math.sin((SLANT * Math.PI) / 180)];
    const [x, z] = [plate[i], plate[i + 2]];
    slanted[i] = c * x + s * z;
    slanted[i + 2] = -s * x + c * z;
  }
  const wedge = (turn?: number) => {
    const size = ownSize(partOfMesh(slanted), undefined, { up: "+z" });
    return placed({ size, ...(turn ? { turn } : {}) });
  };
  /** How far apart the heights of the corners at the top of the part are: the pocket's rim is all of the top face. */
  const topSpread = (model: PlacedModel) => {
    const z = [...mesh(slanted, model)].filter((_, i) => i % 3 === 2);
    const top = z.filter((v) => v > Math.max(...z) - 0.1);
    return Math.max(...top) - Math.min(...top);
  };

  it.each([0, 30])("sits a slanted part, turned %s, on its underside: the face opposite is level and has its shapes", async (turn) => {
    const app = open(slanted, wedge(turn));
    // The underside as it looks out of the part as it lies.
    const underside = rotated(turnOfPlacing(app.model()), [-Math.sin((SLANT * Math.PI) / 180), 0, -Math.cos((SLANT * Math.PI) / 180)]);
    const q = turnedBy(turnOfPlacing(app.model()), sitTurn(underside));
    const got = await turnPart(app.to, 1, exactAnglesOfTurn(q), [40, 30, 0]);
    expect(got.how).toBe("written");
    expect(topSpread(app.model())).toBeLessThan(1e-4);
    expect(app.model().size[2]).toBeCloseTo(10, 4);
    const outline = app.regions().find((region) => region.feature?.kind === "outline")!.feature!;
    expect((outline.areas ?? []).map((area) => Math.round(area.floor * 1e4) / 1e4)).toEqual([10, 6]);
    expect(app.changes()).toBe(1);
    app.undo();
    expect(app.model()).toEqual(wedge(turn));
    // Rounded as a field shows them, the angles leave the face not level: why they are not turned by.
    expect(topSpread(turned(slanted, wedge(turn), anglesOfTurn(q), [40, 30, 0]).placed)).toBeGreaterThan(1e-4);
  });

  it("comes back to the same placing turned there and back", async () => {
    const app = open(plate, placed());
    const there = await turnPart(app.to, 1, [30, 20, 10], [25, 20, 4]);
    expect(there.how).toBe("written");
    expect(app.model().tilt).toEqual([30, 20]);
    const back = await turnPart(app.to, 1, [0, 0, 0], (there as { about: About }).about);
    const model = app.model();
    expect(model.tilt).toBeUndefined();
    expect([model.up, model.turn, model.lift ?? 0]).toEqual(["+z", undefined, 0]);
    [...model.at, ...model.size].forEach((v, i) => expect(v).toBeCloseTo([20, 15, 40, 30, 10][i], 5));
    (back as { about: About }).about.forEach((v, i) => expect(v).toBeCloseTo([25, 20, 4][i], 5));
  });

  it("carries the shapes where the turn differs about Z alone, as one step", async () => {
    const start = turned(plate, placed(), [30, 20, 0], [40, 30, 0]);
    const app = open(plate, start.placed);
    const before = app.regions();
    const got = await turnPart(app.to, 1, [30, 20, 90], start.about);
    expect(got.how).toBe("written");
    expect(app.found).not.toHaveBeenCalled();
    expect(app.changes()).toBe(1);
    expect(app.model().tilt).toBe(start.placed.tilt);
    expect(app.model().turn).toBe(90);
    // Carried where the core would find them.
    const there = mesh(plate, app.model());
    const xs = [...there].filter((_, i) => i % 3 === 0);
    const points = app.regions().flatMap((region) => region.outer.map(([x]) => x));
    expect(Math.min(...points)).toBeCloseTo(Math.min(...xs), 2);
    app.undo();
    expect(app.regions()).toEqual(before);
  });

  it("changes nothing for a part turned to where it is, or changed while the core worked", async () => {
    const app = open(plate, placed());
    expect((await turnPart(app.to, 1, [0, 0, 0], [40, 30, 0])).how).toBe("written");
    app.undo();
    expect(app.model()).toEqual(placed());
    const moved: Turning = {
      ...app.to,
      turned: async (...asked) => {
        const answer = await app.to.turned(...asked);
        await app.to.change((now) => ({ ...now, design: { ...now.design!, models: [{ ...now.design!.models![0], at: [1, 1] }] } }));
        return answer;
      },
    };
    expect((await turnPart(moved, 1, [30, 0, 0], [40, 30, 0])).how).toBe("dropped");
    expect(app.model().tilt).toBeUndefined();
    expect((await turnPart(app.to, 7, [30, 0, 0], [40, 30, 0])).how).toBe("failed");
  });

  it("leaves another project's part alone, though it is just like the one asked and under the same id", async () => {
    const app = open(plate, placed());
    let opened = false;
    const elsewhere: Turning = {
      ...app.to,
      project: () => (opened ? { ...app.to.project(), id: "another" } : app.to.project()),
      turned: async (...asked) => {
        opened = true;
        return app.to.turned(...asked);
      },
    };
    expect((await turnPart(elsewhere, 1, [30, 0, 0], [40, 30, 0])).how).toBe("dropped");
    expect(app.model()).toEqual(placed());
    expect(app.changes()).toBe(0);
  });
});
