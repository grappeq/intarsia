// An agent bringing a new version of a part's file, with a reader, a store
// and a core that are made up.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

vi.mock("../model/live", () => ({
  lookAgain: () => undefined,
  featureNotes: { get: () => undefined },
  // The file is "b" by its first byte; the core keeps the part where it was and finds its outline and a new hole.
  replacingTo: (app: Host): Replacing => ({
    fingerprintOf: async (bytes) => String.fromCharCode(bytes[0]).repeat(64),
    read: async (_f, bytes) => {
      if (new TextDecoder().decode(bytes).includes("broken")) throw new Error("importStep: failed to read STEP data");
      return { triangles: new Float32Array(9), size: [80, 60, 12], bodies: 1, kinds: {} };
    },
    keep: async () => undefined,
    lookAgain: () => undefined,
    partOf: async () => ({ triangles: new Float32Array(9), size: [80, 60, 12], bodies: 1, kinds: {} }),
    refit: async (placed) => placed,
    features: async (_part, placed) => ({
      shapes: [{ outer: [[20, 30], [100, 30], [100, 90], [20, 90]], holes: [], feature: { model: placed.id, key: "outline@0", kind: "outline", floor: 0 } }, { outer: [[85, 70], [90, 70], [90, 75], [85, 75]], holes: [], feature: { model: placed.id, key: "area@hole", kind: "area", floor: 0, top: 12 } }],
      notes: [],
      unreached: 790.4004,
    }),
    match: async (old, found) => old.map((o) => {
      const j = found.findIndex((f) => f.feature.key === o.feature.key);
      return j < 0 ? null : j;
    }),
    carryLevels: async (picked) => picked,
    project: () => app.state().project,
    change: async (update) => (await app.apply({ type: "editDrawing", update })).project,
  }),
}));

import type { Design, PlacedModel, Project } from "../core/types";
import { withFeatures } from "../model/features";
import type { Replacing } from "../model/replace";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { listCommands, runCommand } from "./commands";
import type { Host } from "./host";

const part: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "bracket.step", up: "+z", at: [20, 30], size: [80, 60, 12] };

function app(): Host & { now(): AppState } {
  const drawn: Design = { sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [part] };
  const design = withFeatures(drawn, 1, [{ outer: [[20, 30], [100, 30], [100, 90], [20, 90]], holes: [], feature: { model: 1, key: "outline@0", kind: "outline", floor: 0 } }, { outer: [[40, 40], [60, 40], [60, 60], [40, 60]], holes: [], feature: { model: 1, key: "area@pocket", kind: "area", floor: 7, top: 12 } }], []);
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, design } as Project };
  return { state: () => state, now: () => state, preview: (action: Action) => reducer(state, action), apply: async (action: Action) => (state = reducer(state, action)) };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent bringing a new version of a part's file", () => {
  it("has the part made of it, and is told what of its shapes changed, came and went", async () => {
    const host = app();
    const replaced = await run(host, "model_replace", { id: 1, file: { name: "bracket-v2.step", text: "b part" } });
    expect(replaced.how).toBe("replaced");
    expect(replaced.model).toMatchObject({ id: 1, name: "bracket-v2.step" });
    expect(replaced.shapes).toEqual({ changed: [], inSteps: [], same: [0], added: [2], lost: [], gone: [1] });
    expect(replaced.said).toBe("bracket-v2.step: 1 new · 1 gone.");
    // The area nothing reaches from above, as the core gave it with the shapes.
    expect(replaced.unreached).toBe(790.4);
    expect(host.now().project.design!.models![0].fingerprint).toBe("b".repeat(64));
    expect(host.now().undo.length).toBe(1);
  });

  it("is told when the file is the part's own, and is refused a part not there, a file that cannot be read and one without bytes", async () => {
    const host = app();
    expect(await run(host, "model_replace", { id: 1, file: { name: "same.step", text: "a part" } })).toEqual({ how: "same", said: "same.step is the file the part is of already: nothing changed." });
    expect((await run(host, "model_replace", { id: 9, file: { name: "x.step", text: "b" } })).refused).toContain("There is no model 9");
    expect((await run(host, "model_replace", { id: 1, file: { name: "x.step", text: "b broken" } })).refused).toBe("x.step could not be read as a STEP file: failed to read STEP data");
    expect((await run(host, "model_replace", { id: 1, file: { name: "x.step" } })).refused).toContain("needs its bytes");
    expect(host.now().undo.length).toBe(0);
  });

  it("is told a bevel by the file's numbers, with the V-bit that cuts it beside them", async () => {
    const host = app();
    const edged = withFeatures(host.now().project.design!, 1, [{ outer: [[20, 30], [100, 30], [100, 90], [20, 90]], holes: [], feature: { model: 1, key: "edge@0", kind: "edge", floor: 10, top: 12, edge: { side: "outside", width: 1.5, angle: 30 } } }], []);
    await host.apply({ type: "editDrawing", update: (p) => ({ ...p, design: edged }) });
    const shape = (await run(host, "project_get", {})).shapes.find((s: { kind?: string }) => s.kind === "edge");
    expect(shape.edge).toEqual({ side: "outside", width: 1.5, angle: 30, vBitAngle: 60 });
  });

  it("takes a file from disk, and its description says what unreached is", () => {
    const command = listCommands().find((c) => c.name === "model_replace")!;
    expect(command.takesFile).toBe(true);
    expect(command.description).toContain("unreached: the area of its faces that nothing reaches from above, mm²");
    expect(command.description).not.toContain("which said says");
    for (const name of ["project_get", "model_import", "model_place"]) expect(listCommands().find((c) => c.name === name)!.description).toContain("unreached:");
  });
});
