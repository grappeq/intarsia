// A made shape added as a task, over a made-up reader and core.

import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import type { Bringing } from "../model/bring";
import { newProject } from "./model";
import { loadMade } from "./loadMade";
import { createTasks } from "./tasks";

describe("loadMade", () => {
  it("places the part in one change, places it again where its file is not kept, and leaves no task", async () => {
    let project: Project = { ...newProject("P"), design: { sourceName: "", width: 200, height: 100, scale: 1, mirror: false, regions: [] } };
    let changes = 0;
    const list = createTasks({ now: () => 0, later: () => () => {} });
    const to: Bringing = {
      fingerprintOf: async () => "f".repeat(64),
      read: async () => ({ triangles: new Float32Array(9), size: [40, 20, 10], bodies: 1, kinds: {} }),
      has: async () => false,
      keep: async () => {},
      project: () => project,
      change: async (update) => (changes++, (project = update(project))),
      checks: async () => [],
      features: async () => [],
    };
    const shape = { kind: "cuboid", width: 40, height: 20, tall: 10 } as const;
    for (const n of [1, 2]) {
      const got = await loadMade(shape, to, "agent", { y: 7 }, list);
      expect(got).toMatchObject({ how: "placed", text: `Cuboid ${n}: 40 × 20 × 10 mm.`, placed: { name: `Cuboid ${n}` } });
    }
    expect(changes).toBe(2);
    expect(project.design!.models!.map((m) => m.at)).toEqual([[80, 7], [5, 7]]);
    expect(list.get()).toEqual([]);
    await expect(loadMade({ ...shape, width: 0 }, to, "agent", undefined, list)).rejects.toThrow("at least");
  });
});
