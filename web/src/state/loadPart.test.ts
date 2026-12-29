import { describe, expect, it } from "vitest";
import { Cancelled } from "../core/calls";
import type { Project } from "../core/types";
import type { Bringing } from "../model/bring";
import { loadPart } from "./loadPart";
import { createTasks, pieces, type Task } from "./tasks";

const open = { id: "p1", name: "p1", design: { sourceName: "", width: 200, height: 100, scale: 1, mirror: false, regions: [] }, steps: [] } as unknown as Project;
const file = { name: "bracket.step", bytes: new Uint8Array([97]) };

/** An app for the test, whose reading and finding of shapes are the test's to run. */
function world(steps: { checks?: () => void; read?: (task: () => Task, cancel: () => void) => void; features?: (tell: (part: number) => void, task: () => Task, cancel: () => void) => void }) {
  const list = createTasks({ now: () => 0, later: () => () => {} });
  const task = () => list.get()[0];
  const cancel = () => list.cancel(task().id);
  let now = open;
  const to: Bringing = {
    fingerprintOf: async () => "a".repeat(64),
    read: async (_of, _bytes, watch) => {
      watch?.onProgress?.({ done: 1, total: 2 });
      steps.read?.(task, cancel);
      return { triangles: new Float32Array(9), size: [80, 60, 12], bodies: 1, kinds: {} };
    },
    has: async () => false,
    keep: async () => {},
    project: () => now,
    change: async (update) => (now = update(now)),
    checks: async () => {
      steps.checks?.();
      return [];
    },
    features: async (_part, _placed, watch) => {
      steps.features?.((part) => watch?.onProgress?.(part), task, cancel);
      return [];
    },
  };
  return { list, to, project: () => now };
}

describe("a part brought in with its bar", () => {
  it("is a task of two pieces that can be called off: the reading, then the finding of its shapes", async () => {
    const seen: Task[] = [];
    const { list, to } = world({
      read: (task) => seen.push(task()),
      features: (tell, task) => {
        seen.push(task());
        tell(0.6);
        tell(0.4);
        seen.push(task());
      },
    });
    expect((await loadPart(file, to, "agent", list)).how).toBe("placed");
    const [reading, begun, found] = seen;
    expect(reading).toMatchObject({ label: "Loading bracket.step", stage: "Reading the file", done: 0, total: 2, part: 0.5, by: "agent", cancellable: true, place: "notice" });
    expect(begun).toMatchObject({ stage: "Finding its shapes", done: 1, part: null });
    // The bar does not go back.
    expect(found.part).toBe(0.6);
    expect(pieces(found)).toEqual(["done", "now"]);
    expect(list.get()).toEqual([]);
  });

  it("has no bar left to cancel once the part is placed, while it is held against the stock", async () => {
    let left = -1;
    const world_ = world({ checks: () => (left = world_.list.get().length) });
    expect((await loadPart(file, world_.to, "user", world_.list)).how).toBe("placed");
    expect(left).toBe(0);
  });

  it.each(["read", "features"] as const)("that is cancelled during %s adds nothing, and its task ends", async (during) => {
    const stopping: boolean[] = [];
    const call = (task: () => Task, cancel: () => void) => {
      cancel();
      stopping.push(task().stopping);
    };
    const { list, to, project } = world(during === "read" ? { read: call } : { features: (_tell, task, cancel) => call(task, cancel) });
    await expect(loadPart(file, to, "user", list)).rejects.toBeInstanceOf(Cancelled);
    expect(stopping).toEqual([true]);
    expect(project()).toBe(open);
    expect(list.get()).toEqual([]);
  });
});
