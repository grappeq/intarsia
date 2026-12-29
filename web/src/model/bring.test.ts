import { describe, expect, it } from "vitest";
import { Cancelled } from "../core/calls";
import type { Design, FoundShape, ModelCheck, PlacedModel, Project } from "../core/types";
import { bringModel, bytesFault, inOrder, isDrawingName, isModelName, MOST_MODEL_BYTES, sizeFault, type Bringing } from "./bring";
import type { ReadPart } from "./reader";

const fp = (digit: string) => digit.repeat(64);
const bytesOf = (text: string) => new TextEncoder().encode(text);
/** A part of so many bodies, each one triangle. */
const partOf = (size: [number, number, number], bodies = 1): ReadPart => ({ triangles: new Float32Array(9 * bodies), size, bodies, kinds: {}, ...(bodies > 1 ? { starts: Array.from({ length: bodies }, (_, i) => i) } : {}) });
const design = (extra: Partial<Design> = {}): Design => ({ sourceName: "", width: 200, height: 100, scale: 1, mirror: false, regions: [], ...extra });
const project = (id: string, d: Design | null = null) => ({ id, name: id, design: d, steps: [] }) as unknown as Project;

/** An app for the test: one open project, a store, a reader and a core that are made up, and a record of what was done in which order. */
function app(open: Project, options: { part?: ReadPart; kept?: string[]; checks?: ModelCheck[] | Error; readFails?: string; duringRead?: () => void; duringKeep?: () => void; features?: (placed: PlacedModel) => FoundShape[]; duringFeatures?: () => void } = {}) {
  const state = { open, kept: new Set(options.kept ?? []), did: [] as string[], changes: 0 };
  const to: Bringing = {
    // A fingerprint for the test: the first letter of the bytes, 64 times.
    fingerprintOf: async (bytes) => fp(String.fromCharCode(bytes[0])),
    read: async () => {
      state.did.push("read");
      options.duringRead?.();
      if (options.readFails) throw new Error(options.readFails);
      return options.part ?? partOf([80, 60, 12]);
    },
    has: async (fingerprint) => state.kept.has(fingerprint),
    keep: async (model) => {
      state.did.push("keep");
      state.kept.add(model.fingerprint);
      options.duringKeep?.();
    },
    project: () => state.open,
    change: async (update) => {
      state.did.push("place");
      const next = update(state.open);
      if (next !== state.open) state.changes++;
      state.open = next;
      return state.open;
    },
    checks: async () => {
      if (options.checks instanceof Error) throw options.checks;
      return options.checks ?? [];
    },
    features: async (_part, placed) => {
      options.duringFeatures?.();
      return options.features?.(placed) ?? [];
    },
  };
  return { to, state };
}

const file = (name = "bracket.step", text = "a part") => ({ name, bytes: bytesOf(text) });

describe("a STEP file brought into a project", () => {
  it("is read, kept, and then placed: stood on its thinnest side in the middle of the page", async () => {
    const { to, state } = app(project("p1", design()));
    const brought = await bringModel(file(), to);
    expect(state.did).toEqual(["read", "keep", "place"]);
    expect(brought.how).toBe("placed");
    expect(state.open.design?.models).toEqual([{ id: 1, fingerprint: fp("a"), name: "bracket.step", up: "+z", at: [60, 20], size: [80, 60, 12] }]);
    expect(brought.text).toBe("bracket.step: a part 80 by 60 by 12 mm, stood on its thinnest side.");
  });

  it("gives a project without a drawing its page", async () => {
    const { to, state } = app(project("p1"));
    await bringModel(file(), to);
    expect([state.open.design?.width, state.open.design?.height]).toEqual([90, 70]);
    expect(state.open.design?.models?.[0].at).toEqual([5, 5]);
  });

  it("says the size as the part stands, that there are several bodies, and what the core says of this part and no other", async () => {
    const checks = [
      { model: 1, kind: "pastEdge" as const, refused: false, text: "About the part that was there." },
      { model: 2, kind: "tooHigh" as const, refused: true, text: "The part does not fit in the stock." },
    ];
    const there = design({ models: [{ id: 1, fingerprint: fp("z"), name: "old.step", up: "+z", at: [0, 0], size: [1, 1, 1] }] });
    const { to } = app(project("p1", there), { part: partOf([3.14159, 40, 20.5], 2), checks });
    const brought = await bringModel(file(), to);
    // The thinnest side, 3.14 mm along the x of the file, is up: the height is said last.
    expect(brought.text).toBe("bracket.step: a part 20.5 by 40 by 3.14 mm, stood on its thinnest side. The file has 2 bodies, taken together: one of them can be chosen under Its file, with the part selected in Edit. The part does not fit in the stock.");
    expect(brought.how === "placed" && [brought.placed.id, brought.placed.up]).toEqual([2, "+x"]);
  });

  it("is placed all the same when the core cannot say how it sits, and that is said", async () => {
    const { to, state } = app(project("p1", design()), { checks: new Error("the core is gone") });
    const brought = await bringModel(file(), to);
    expect(state.open.design?.models?.length).toBe(1);
    expect(brought.text).toContain("How it sits in the stock could not be worked out: the core is gone");
  });

  it("is placed a second time when it is brought again", async () => {
    const { to, state } = app(project("p1", design()));
    await bringModel(file(), to);
    const again = await bringModel(file(), to);
    expect(again.how === "placed" && again.placed.id).toBe(2);
    expect(state.open.design?.models?.map((m) => m.id)).toEqual([1, 2]);
  });

  it("is not kept and not placed when it cannot be read, and the reader's own names are left out of what is said", async () => {
    const { to, state } = app(project("p1", design()), { readFails: "importStep: failed to read STEP data" });
    await expect(bringModel(file("notes.step"), to)).rejects.toThrow("notes.step could not be read as a STEP file: failed to read STEP data");
    expect(state.did).toEqual(["read"]);
    expect(state.open.design?.models).toBeUndefined();
  });

  it("is refused when its part is flat or beyond all measure: a project with such a part could not be written", async () => {
    for (const [size, why] of [
      [[80, 60, 0], "it is flat"],
      [[80, 0.0005, 12], "it is flat"],
      [[80, 60, 200_000], "it is more than 100 m"],
      [[80, NaN, 12], "its size cannot be told"],
    ] as [[number, number, number], string][]) {
      const { to, state } = app(project("p1", design()), { part: partOf(size) });
      await expect(bringModel(file("sheet.step"), to), String(size)).rejects.toThrow(`sheet.step cannot be placed: ${why}`);
      expect(state.did, String(size)).toEqual(["read"]);
    }
    expect(sizeFault([80, 60, 0.001])).toBeNull();
    expect(sizeFault([100_000, 60, 12])).toBeNull();
  });

  it("is refused before it is read or kept when it is larger than a server keeps a model: 64 MB", async () => {
    expect(MOST_MODEL_BYTES).toBe(67_108_864);
    const { to, state } = app(project("p1", design()));
    const large = { name: "engine.step", bytes: new Uint8Array(MOST_MODEL_BYTES + 1).fill(97) };
    await expect(bringModel(large, to)).rejects.toThrow("engine.step cannot be brought in: it is larger than 64 MB, the most a model may be.");
    expect(state.did).toEqual([]);
    expect(state.kept.size).toBe(0);
    expect(bytesFault(MOST_MODEL_BYTES)).toBeNull();
  });

  it("is what a placed part was waiting for when the project uses it and the store had it not: kept, and not placed again", async () => {
    const waiting = design({ models: [{ id: 4, fingerprint: fp("a"), name: "bracket.step", up: "+z", at: [10, 10], size: [80, 60, 12] }] });
    const { to, state } = app(project("p1", waiting));
    const brought = await bringModel(file("copy of bracket.stp"), to);
    expect(brought).toEqual({ how: "awaited", fingerprint: fp("a"), text: "copy of bracket.stp is the STEP file this project's part was waiting for. It is kept now." });
    expect(state.did).toEqual(["read", "keep"]);
    expect(state.kept.has(fp("a"))).toBe(true);
    expect(state.open.design?.models?.length).toBe(1);
  });

  it("is placed beside the part that is there when the store had it already", async () => {
    const there = design({ models: [{ id: 4, fingerprint: fp("a"), name: "bracket.step", up: "+z", at: [10, 10], size: [80, 60, 12] }] });
    const { to, state } = app(project("p1", there), { kept: [fp("a")] });
    expect((await bringModel(file(), to)).how).toBe("placed");
    expect(state.open.design?.models?.map((m) => m.id)).toEqual([4, 5]);
  });

  it("goes by the project as it is when the file has been read, not as it was when the file came", async () => {
    // While the file was read, a drawing came in and made the stock.
    const world = app(project("p1"), { duringRead: () => (world.state.open = project("p1", design({ width: 300, height: 200 }))) });
    await bringModel(file(), world.to);
    expect([world.state.open.design?.width, world.state.open.design?.height]).toEqual([300, 200]);
    expect(world.state.open.design?.models?.[0].at).toEqual([110, 70]);
  });

  it("is kept but placed nowhere when another project was opened while it was read", async () => {
    const other = project("p2", design());
    const world = app(project("p1", design()), { duringRead: () => (world.state.open = other) });
    const brought = await bringModel(file(), world.to);
    expect(brought.how).toBe("kept");
    expect(brought.text).toContain("another project was opened meanwhile");
    expect(world.state.did).toEqual(["read", "keep"]);
    expect(world.state.open).toBe(other);

    // The same when the project changes at the last moment, as the part is being placed.
    const late = app(project("p1", design()), { duringKeep: () => undefined });
    const change = late.to.change;
    late.to.change = (update) => {
      late.state.open = other;
      return change(update);
    };
    expect((await bringModel(file(), late.to)).how).toBe("kept");
    expect(late.state.changes).toBe(0);
    expect(other.design?.models).toBeUndefined();
  });
});

describe("a STEP file brought in, with its part's shapes", () => {
  /** The core's shapes of the part, for the test: its outline and a pocket 10 mm from its corner. */
  const shapes = (placed: PlacedModel): FoundShape[] => {
    const [x, y] = placed.at;
    return [
      { outer: [[x, y], [x + 80, y], [x + 80, y + 60], [x, y + 60]], holes: [], feature: { model: placed.id, key: "outline@0", kind: "outline", floor: 0 } },
      { outer: [[x + 10, y + 10], [x + 20, y + 10], [x + 20, y + 20], [x + 10, y + 20]], holes: [], feature: { model: placed.id, key: "area@7", kind: "area", floor: 7 } },
    ];
  };

  it("is placed with its shapes on a layer of its own, in one step", async () => {
    const { to, state } = app(project("p1", design()), { features: shapes });
    await bringModel(file(), to);
    expect(state.changes).toBe(1);
    const placed = state.open.design!;
    expect(placed.layers).toEqual([
      { id: 0, name: "Layer 1" },
      { id: 1, name: "bracket.step", locked: true, model: 1 },
    ]);
    expect(placed.regions.map((r) => [r.id, r.layer, r.feature?.key, r.outer[0]])).toEqual([
      [0, 1, "outline@0", [60, 20]],
      [1, 1, "area@7", [70, 30]],
    ]);
  });

  it("has its shapes carried to where it goes when the drawing changed while they were worked out", async () => {
    // A drawing came in meanwhile and made the page larger: the part goes to the middle of that.
    const world = app(project("p1", design()), { features: shapes, duringFeatures: () => (world.state.open = project("p1", design({ width: 300, height: 200 }))) });
    await bringModel(file(), world.to);
    const placed = world.state.open.design!;
    expect(placed.models?.[0].at).toEqual([110, 70]);
    expect(placed.regions.find((r) => r.feature?.key === "area@7")?.outer[0]).toEqual([120, 80]);
  });

  it("is placed without shapes when they cannot be worked out, and that is said", async () => {
    const { to, state } = app(project("p1", design()), {
      features: () => {
        throw new Error("How far an open area runs into the waste must be more than 0 and at most 1000 mm.");
      },
    });
    const brought = await bringModel(file(), to);
    expect(state.open.design?.models?.length).toBe(1);
    expect(state.open.design?.regions).toEqual([]);
    // Its layer is made all the same: the part was given its shapes, and had none.
    expect(state.open.design?.layers?.[1]).toMatchObject({ model: 1 });
    expect(brought.text).toBe("bracket.step: a part 80 by 60 by 12 mm, stood on its thinnest side. Its shapes were not written: How far an open area runs into the waste must be more than 0 and at most 1000 mm.");
  });
});

describe("files brought in together", () => {
  it("are told apart by their names, whatever the case", () => {
    expect(["a.step", "a.STP", "A.Step"].every(isModelName)).toBe(true);
    expect(["a.svg", "a.DXF"].every(isDrawingName)).toBe(true);
    expect(["a.stepx", "step", "a.step.json", "a.svg"].some(isModelName)).toBe(false);
  });

  it("are taken in order: what is neither drawing nor model, then the drawings, then the models", () => {
    const names = (files: { name: string }[]) => files.map((f) => f.name);
    const { others, drawings, models } = inOrder(["part.step", "logo.svg", "job.task.json", "lid.STP", "frame.dxf", "notes.txt"].map((name) => ({ name })));
    expect(names(others)).toEqual(["job.task.json", "notes.txt"]);
    expect(names(drawings)).toEqual(["logo.svg", "frame.dxf"]);
    expect(names(models)).toEqual(["part.step", "lid.STP"]);
    expect(inOrder([])).toEqual({ others: [], drawings: [], models: [] });
  });
});

describe("a part's bringing that is called off", () => {
  const before = () => project("p1", design());

  /** Brings a file in with the work called off at `when`, and says what became of the project. */
  async function calledOff(when: "duringRead" | "duringKeep" | "duringFeatures", throwing = false) {
    const stop = new AbortController();
    const open = before();
    const { to, state } = app(open, {
      [when]: () => {
        stop.abort();
        if (throwing) throw new Cancelled();
      },
    });
    await expect(bringModel(file(), to, { signal: stop.signal })).rejects.toBeInstanceOf(Cancelled);
    expect(state.open).toBe(open);
    expect(state.did).not.toContain("place");
    return state;
  }

  it("while the file is read leaves the project as it was, and keeps nothing", async () => {
    expect((await calledOff("duringRead")).did).toEqual(["read"]);
    expect((await calledOff("duringRead", true)).did).toEqual(["read"]);
  });

  it("between reading and placing places nothing", async () => {
    await calledOff("duringKeep");
  });

  it("while its shapes are found places nothing, and not a part without shapes", async () => {
    await calledOff("duringFeatures");
    await calledOff("duringFeatures", true);
  });

  it("hands the reading and the finding of the shapes what they are watched by", async () => {
    const stop = new AbortController();
    const seen: unknown[] = [];
    const told: (number | null)[] = [];
    const { to } = app(before());
    const read = to.read;
    to.read = (of, bytes, watch) => {
      seen.push(watch?.signal);
      watch?.onProgress?.({ done: 1, total: 2 });
      return read(of, bytes);
    };
    to.features = async (_part, _placed, watch) => {
      seen.push(watch?.signal);
      watch?.onProgress?.(0.5);
      return [];
    };
    const brought = await bringModel(file(), to, { signal: stop.signal, onRead: ({ done }) => told.push(done), onShapes: (part) => told.push(part) });
    expect(brought.how).toBe("placed");
    expect(seen).toEqual([stop.signal, stop.signal]);
    expect(told).toEqual([1, null, 0.5]);
  });
});
