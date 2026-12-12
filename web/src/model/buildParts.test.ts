// The parts given to the core for building: a fake wasm that keeps what it is
// given, as the core's does, and parts made up for the test.

import { describe, expect, it } from "vitest";
import type { GivenPart } from "../core/protocol";
import type { PlacedModel, Project } from "../core/types";
import { bothLacking, giveBuildParts, withBuildParts, type PartsWasm } from "./buildParts";
import { NOT_GIVEN, createGiven } from "./given";
import type { GivenMaps } from "./maps";
import { forgetUnreadable } from "./maps";
import { MissingModel } from "./parts";
import type { ReadPart } from "./reader";

const placed = (id: number, fingerprint: string): PlacedModel => ({ id, fingerprint, name: `${fingerprint}.step`, up: "+z", at: [5, 5], size: [10, 10, 4] }) as PlacedModel;

/** A project; `wants` are the ids of the models a pocket down to the part names. */
const project = (models: PlacedModel[], wants: number[]): Project =>
  ({ id: "p", name: "p", design: { sourceName: "", width: 100, height: 80, scale: 1, mirror: false, regions: [], models }, steps: [], tools: [], wants }) as unknown as Project;

/** A wasm that wants the models the project's `wants` names, keeps what it is given, and can be restarted. */
function fakeWasm() {
  let kept = new Set<number>();
  const asked: string[] = [];
  const wasm: PartsWasm = {
    buildPartsLacking: (text) => {
      asked.push("lacking");
      const p = JSON.parse(text) as Project & { wants: number[] };
      return JSON.stringify(p.wants.filter((id) => !kept.has(id)));
    },
    buildPartKeep: (_triangles, text) => {
      const m = JSON.parse(text) as PlacedModel;
      kept.add(m.id);
      return `part-${m.id}`;
    },
  };
  return { wasm, restart: () => (kept = new Set()), kept: () => [...kept], asked };
}

const handed = (triangles: number): GivenPart => ({ triangles: new Float32Array(triangles * 9) });
const asTriangles = (_f: string, _r: [number, number] | null, p: GivenPart) => p.triangles;

function reader(parts: string[]) {
  const reads: string[] = [];
  const read = async (fingerprint: string) => {
    reads.push(fingerprint);
    if (!parts.includes(fingerprint)) throw new MissingModel(fingerprint);
    return { triangles: new Float32Array(36), size: [1, 1, 1] } as ReadPart;
  };
  return { read, reads };
}

describe("the parts the worker gives the core for building", () => {
  it("gives a lacking part once, and does not ask for it again", () => {
    const { wasm, kept } = fakeWasm();
    const p = project([placed(1, "a"), placed(2, "b")], [1]);
    const given: GivenMaps = { parts: [{ model: 1, range: null, part: handed(2) }], missing: [] };
    expect(giveBuildParts(p, wasm, given, asTriangles)).toEqual([1]);
    expect(kept()).toEqual([1]);
    expect(giveBuildParts(p, wasm, undefined, asTriangles)).toEqual([]);
  });

  it("fails with NOT_GIVEN for a lacking part neither handed nor named missing", () => {
    const { wasm } = fakeWasm();
    const p = project([placed(1, "a")], [1]);
    expect(() => giveBuildParts(p, wasm, undefined, asTriangles)).toThrow(NOT_GIVEN);
    expect(() => giveBuildParts(p, wasm, { parts: [], missing: [] }, asTriangles)).toThrow(NOT_GIVEN);
  });

  it("is no error for a part whose file is missing: the others are given", () => {
    const { wasm, kept } = fakeWasm();
    const p = project([placed(1, "gone"), placed(2, "b")], [1, 2]);
    const given: GivenMaps = { parts: [{ model: 2, range: null, part: handed(1) }], missing: [1] };
    expect(giveBuildParts(p, wasm, given, asTriangles)).toEqual([2]);
    expect(kept()).toEqual([2]);
  });

  it("asks nothing of the triangles for a project that wants no part", () => {
    const { wasm, kept } = fakeWasm();
    const p = project([placed(1, "a")], []);
    let read = 0;
    expect(giveBuildParts(p, wasm, undefined, () => (read++, new Float32Array()))).toEqual([]);
    expect([read, kept()]).toEqual([0, []]);
  });

  it("does nothing with a core that has no such call yet", () => {
    expect(giveBuildParts(project([placed(1, "a")], [1]), {}, undefined, asTriangles)).toEqual([]);
  });

  it("hands the triangles the worker holds, by the range named", () => {
    const { wasm } = fakeWasm();
    const held = createGiven<GivenPart>();
    const seen: number[] = [];
    const p = project([placed(1, "a")], [1]);
    giveBuildParts(p, wasm, { parts: [{ model: 1, range: [1, 3], part: handed(5) }], missing: [] }, (f, range, part) => {
      const all = held.of(f, part).triangles;
      const got = range ? all.subarray(range[0] * 9, range[1] * 9) : all;
      seen.push(got.length / 9);
      return got;
    });
    expect(seen).toEqual([2]);
  });
});

describe("the page handing the parts a build lacks", () => {
  /** The page and the worker together, as `previewPart` and the like are called. */
  function run(p: Project, w: ReturnType<typeof fakeWasm>, r: ReturnType<typeof reader>) {
    const calls: GivenMaps[] = [];
    const result = withBuildParts(
      p,
      async (pr) => JSON.parse(w.wasm.buildPartsLacking!(JSON.stringify(pr))),
      async (given) => {
        calls.push(given);
        giveBuildParts(p, w.wasm, given, asTriangles);
        return "file";
      },
      async () => r.read,
    );
    return { result, calls };
  }

  it("reads and sends nothing for a project with no pocket down to the part", async () => {
    const w = fakeWasm();
    const r = reader(["a"]);
    const { result, calls } = run(project([placed(1, "a")], []), w, r);
    expect(await result).toBe("file");
    expect(calls).toEqual([{ parts: [], missing: [] }]);
    expect(r.reads).toEqual([]);
  });

  it("hands the lacking part the first time and nothing the second", async () => {
    const w = fakeWasm();
    const r = reader(["a"]);
    const p = project([placed(1, "a")], [1]);
    const first = run(p, w, r);
    await first.result;
    expect(first.calls[0].parts.map((x) => x.model)).toEqual([1]);
    const second = run(p, w, r);
    await second.result;
    expect(second.calls[0]).toEqual({ parts: [], missing: [] });
    expect(r.reads).toEqual(["a"]);
  });

  it("builds on with a part whose file is missing, and does not read it again", async () => {
    const w = fakeWasm();
    const r = reader(["b"]);
    const p = project([placed(1, "gone-for-builds"), placed(2, "b")], [1, 2]);
    const first = run(p, w, r);
    expect(await first.result).toBe("file");
    expect(first.calls[0].missing).toEqual([1]);
    expect(w.kept()).toEqual([2]);
    await run(p, w, r).result;
    expect(r.reads.filter((f) => f === "gone-for-builds")).toHaveLength(1);
    forgetUnreadable("gone-for-builds");
  });

  it("is given the parts again after the worker was started anew", async () => {
    const w = fakeWasm();
    const r = reader(["a"]);
    const p = project([placed(1, "a")], [1]);
    await run(p, w, r).result;
    w.restart();
    const again = run(p, w, r);
    await again.result;
    expect(again.calls[0].parts.map((x) => x.model)).toEqual([1]);
    expect(w.kept()).toEqual([1]);
  });

  it("asks once more with the parts when the core lacks one it was not handed", async () => {
    const w = fakeWasm();
    const r = reader(["a"]);
    const p = project([placed(1, "a")], [1]);
    let lacking = true;
    const calls: GivenMaps[] = [];
    // The page's idea of what is lacking is stale: it said none, as the worker was restarted in between.
    const result = await withBuildParts(
      p,
      async () => {
        const was = lacking;
        lacking = false;
        return was ? [] : [1];
      },
      async (given) => {
        calls.push(given);
        giveBuildParts(p, w.wasm, given, asTriangles);
        return "file";
      },
      async () => r.read,
    );
    expect(result).toBe("file");
    expect(calls.map((c) => c.parts.length)).toEqual([0, 1]);
  });
});

describe("what is lacking for both the maps and the parts", () => {
  it("is each model once", () => {
    expect(bothLacking([1, 2], [2, 3])).toEqual([1, 2, 3]);
    expect(bothLacking([], [])).toEqual([]);
  });
});
