// The maps of the parts given to the core before the stock is asked for, with
// a core and parts made up for the test.

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project } from "../core/types";
import { NOT_GIVEN, createGiven } from "./given";
import { forgetUnreadable, giveMaps, partsForMaps, snapshotsOf, withMaps, type GivenMaps, type MapCore } from "./maps";
import { MissingModel } from "./parts";
import type { ReadPart } from "./reader";
import { smallestSaid } from "../state/model";
import type { GivenPart } from "../core/protocol";
import type { PartOf } from "./scaledPart";

const placed = (id: number, fingerprint: string, body?: number): PlacedModel => ({ id, fingerprint, name: `${fingerprint}.step`, up: "+z", at: [5, 5], size: [10, 10, 4], ...(body === undefined ? {} : { body }) });

const project = (models: PlacedModel[]): Project => ({ id: "p", name: "p", design: { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models }, steps: [], tools: [] }) as unknown as Project;

/** A core that keeps the maps it is given by the model's id, remembers those that cannot be made, and says which it lacks. */
function fakeCore(kept: number[] = [], bad: string[] = []) {
  const made: { model: number; triangles: number }[] = [];
  const keys = new Set(kept);
  const refused = new Set<number>();
  const core: MapCore = {
    lacking: (p) => (p.design?.models ?? []).map((m) => m.id).filter((id) => !keys.has(id) && !refused.has(id)),
    make: (triangles, m) => {
      if (bad.includes(m.fingerprint)) {
        refused.add(m.id);
        throw new Error("a corner of its triangles is not a number");
      }
      made.push({ model: m.id, triangles: triangles.length / 9 });
      keys.add(m.id);
    },
  };
  return { core, made };
}

const part = (triangles: number): GivenPart => ({ triangles: new Float32Array(triangles * 9) });
const handed = (triangles: (f: string, r: [number, number] | null, p: GivenPart) => Float32Array = (_f, _r, p) => p.triangles) => triangles;

describe("the maps the worker gives the core before the stock", () => {
  it("gives the map of each part it lacks, and none it has", () => {
    const { core, made } = fakeCore([1]);
    const held = createGiven<GivenPart>();
    const given: GivenMaps = { parts: [{ model: 2, range: [1, 3], part: part(5) }], missing: [] };
    const models = project([placed(1, "a"), placed(2, "b")]);
    const gave = giveMaps(models, core, given, (fingerprint, range, p) => {
      const all = held.of(fingerprint, p).triangles;
      return range ? all.subarray(range[0] * 9, range[1] * 9) : all;
    });
    expect(gave).toEqual([2]);
    // Only the body's triangles.
    expect(made).toEqual([{ model: 2, triangles: 2 }]);
    // Asked again, nothing is lacking and nothing is given.
    expect(giveMaps(models, core, undefined, handed())).toEqual([]);
  });

  it("asks the page for a part it lacks that was not handed", () => {
    const { core, made } = fakeCore();
    expect(() => giveMaps(project([placed(1, "a")]), core, undefined, handed())).toThrow(NOT_GIVEN);
    expect(() => giveMaps(project([placed(1, "a")]), core, { parts: [], missing: [] }, handed())).toThrow(NOT_GIVEN);
    expect(made).toEqual([]);
    expect(giveMaps(project([]), core, undefined, handed())).toEqual([]);
  });

  it("leaves out a part whose file is missing and one that has no map, and gives the rest", () => {
    const { core } = fakeCore([], ["bad"]);
    const models = project([placed(1, "missing"), placed(2, "bad"), placed(4, "good")]);
    const given: GivenMaps = { parts: [2, 4].map((model) => ({ model, range: null, part: part(1) })), missing: [1] };
    expect(giveMaps(models, core, given, handed())).toEqual([4]);
    // The one with no map is not asked for again; the missing one is, the page knowing it is missing.
    expect(core.lacking(models)).toEqual([1]);
  });
});

/** A page's reader of these parts, counting what it reads; a fingerprint without one is a file that is not here. */
function reader(parts: Record<string, Partial<ReadPart>>) {
  const reads: string[] = [];
  const read = async ({ fingerprint }: PartOf) => {
    reads.push(fingerprint);
    const found = parts[fingerprint];
    if (!found) throw new MissingModel(fingerprint);
    return { triangles: new Float32Array(9 * 4), size: [1, 1, 1], ...found } as ReadPart;
  };
  return { read, reads };
}

describe("the parts the page hands for the maps", () => {
  it("hands the parts asked for that can be had, with their bodies' triangles and their faces, and names the rest missing", async () => {
    const faces = [{ kind: "plane", first: 0, count: 4 }] as unknown as ReadPart["faces"];
    const { read } = reader({ a: { faces }, b: { starts: [0, 2] } });
    const given = await partsForMaps(project([placed(1, "a"), placed(2, "gone1"), placed(3, "b", 1), placed(4, "c")]), [1, 2, 3], read);
    expect(given.parts.map((p) => [p.model, p.range])).toEqual([
      [1, null],
      [3, [2, 4]],
    ]);
    expect(given.missing).toEqual([2]);
    expect(given.parts[0].part.faces).toBe(faces);
    expect("faces" in given.parts[1].part).toBe(false);
  });

  it("reads nothing and sends nothing when the core lacks no map", async () => {
    const { read, reads } = reader({ a: {} });
    const asked: GivenMaps[] = [];
    const stock = await withMaps(project([placed(1, "a")]), async () => [], async (given) => (asked.push(given), "stock"), async () => read);
    expect(stock).toBe("stock");
    expect(asked).toEqual([{ parts: [], missing: [] }]);
    expect(reads).toEqual([]);
  });

  it("with one file missing, reads and sends only what is lacking, and the second time nothing", async () => {
    const { core, made } = fakeCore();
    const { read, reads } = reader({ a: {} });
    const models = project([placed(1, "a"), placed(2, "gone2")]);
    const run = () =>
      withMaps(
        models,
        async () => core.lacking(models),
        async (given) => {
          giveMaps(models, core, given, handed());
          return given;
        },
        async () => read,
      );
    const first = await run();
    expect(first.parts.map((p) => p.model)).toEqual([1]);
    expect(first.missing).toEqual([2]);
    expect(made.map((m) => m.model)).toEqual([1]);
    expect(reads).toEqual(["a", "gone2"]);
    // The kept part is not sent again, and the missing file is not read again.
    const second = await run();
    expect(second).toEqual({ parts: [], missing: [2] });
    expect(reads).toEqual(["a", "gone2"]);
    // Its file brought, it is read again.
    forgetUnreadable("gone2");
    await run();
    expect(reads).toEqual(["a", "gone2", "gone2"]);
  });

  it("asks once more where the core lacks a part all the same, and passes any other failure on", async () => {
    const { read } = reader({ a: {} });
    let lacking = [1];
    let asked = 0;
    const stock = await withMaps(
      project([placed(1, "a")]),
      async () => lacking,
      async (given) => {
        asked++;
        if (asked === 1) {
          // The worker was started anew: it lacks the part it was sent.
          lacking = [1];
          throw new Error(NOT_GIVEN);
        }
        return given.parts.length;
      },
      async () => read,
    );
    expect([stock, asked]).toEqual([1, 2]);
    await expect(withMaps(project([]), async () => [], async () => Promise.reject(new Error("cancelled")), async () => read)).rejects.toThrow("cancelled");
  });
});

describe("the snapshots of the core's timeline", () => {
  const plain = {
    heights: () => new Float32Array([0]),
    owners: () => new Uint8Array([0]),
    unders: () => new Float32Array([NaN]),
    floors: () => new Float32Array([NaN]),
  };

  it("carry the difference from the parts where the core gives it", () => {
    const snapshots = snapshotsOf({ ...plain, against: () => new Float32Array([-1]), againstKinds: () => new Uint8Array([9]) }, 1);
    expect(snapshots).toHaveLength(2);
    expect(snapshots[1].against).toEqual(new Float32Array([-1]));
    expect(snapshots[1].againstKinds).toEqual(new Uint8Array([9]));
  });

  it("are read without it from a core that lacks it", () => {
    const snapshots = snapshotsOf(plain, 2);
    expect(snapshots).toHaveLength(3);
    expect("against" in snapshots[0] || "againstKinds" in snapshots[0]).toBe(false);
  });
});

describe("the smallest difference said", () => {
  it("is the project's own where the core would take it, else 0.05", () => {
    expect(smallestSaid({})).toBe(0.05);
    expect(smallestSaid({ check: {} })).toBe(0.05);
    expect(smallestSaid({ check: { smallest: 0.2 } })).toBe(0.2);
    expect(smallestSaid({ check: { smallest: 0.001 } })).toBe(0.05);
    expect(smallestSaid({ check: { smallest: 5 } })).toBe(0.05);
  });
});

describe("the underside of the snapshots", () => {
  const plain = {
    heights: () => new Float32Array([0]),
    owners: () => new Uint8Array([0]),
    unders: () => new Float32Array([NaN]),
    floors: () => new Float32Array([NaN]),
  };

  it("is carried where the core gives it, a point of the list each", () => {
    const snapshots = snapshotsOf({ ...plain, underside: (at: number) => (at === 0 ? new Float32Array(0) : new Float32Array([-2])) }, 1);
    expect(snapshots[0].underside).toEqual(new Float32Array(0));
    expect(snapshots[1].underside).toEqual(new Float32Array([-2]));
  });

  it("is left out for a core that lacks it", () => {
    expect("underside" in snapshotsOf(plain, 1)[0]).toBe(false);
  });
});

describe("where the grid of a snapshot begins", () => {
  const plain = {
    heights: () => new Float32Array([0]),
    owners: () => new Uint8Array([0]),
    unders: () => new Float32Array([NaN]),
    floors: () => new Float32Array([NaN]),
  };

  it("is carried where the core gives one off the corner, and left out at the corner", () => {
    const snapshots = snapshotsOf({ ...plain, gridStart: (at: number) => new Float64Array(at === 2 ? [0.02, -0.015] : [0, 0]) }, 2);
    expect("start" in snapshots[0] || "start" in snapshots[1]).toBe(false);
    expect(snapshots[2].start).toEqual([0.02, -0.015]);
  });

  it("is left out for a core that lacks it, or gives nothing for a point", () => {
    expect("start" in snapshotsOf(plain, 1)[1]).toBe(false);
    expect("start" in snapshotsOf({ ...plain, gridStart: () => [] }, 1)[1]).toBe(false);
  });
});
