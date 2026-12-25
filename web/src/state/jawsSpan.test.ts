// The caliper's span the bar's panel says, held against what the real core counts as a tick. Run where the page's copy of the core is
// built (`npm run wasm`).

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { JawsOnBar, Project } from "../core/types";
import { MOST_UNDER, readingSpans } from "./barBetween";
import { newProject } from "./model";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe("the span a caliper is to read", () => {
  it("is from 4 under each reading to the reading", () => {
    expect(readingSpans([48.4, 65.2, 83])).toBe("44.4 to 48.4, 61.2 to 65.2, 79 to 83");
    expect(readingSpans([3])).toBe("0 to 3");
  });

  it("rounds the lower end up and the upper down, to a hundredth", () => {
    expect(readingSpans([48.404, 65.206])).toBe("44.41 to 48.4, 61.21 to 65.2");
    // A hundredth already, however it is stored.
    expect(readingSpans([8.2, 32.3, 64.1])).toBe("4.2 to 8.2, 28.3 to 32.3, 60.1 to 64.1");
  });
});

describe.skipIf(!existsSync(wasmFile))("the span beside the core", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  const made = newProject();
  const project: Project = {
    ...made,
    base: { ...made.base, held: "axis", bar: "round", thickness: 20, inChuck: 10 },
    design: { sourceName: "", width: 120, height: 20, scale: 1, mirror: false, regions: [], layers: [] },
  };
  const said: JawsOnBar = JSON.parse(wasm.jawsOnBar(JSON.stringify(project)));
  const counts = (off: number) => {
    const jawsChecked = { readings: said.readings!.map((r) => r + off), of: said.tickedFor! };
    return (JSON.parse(wasm.jawsOnBar(JSON.stringify({ ...project, base: { ...project.base, jawsChecked } }))) as JawsOnBar).checked;
  };

  it("counts a reading at either end of it and none further under", () => {
    expect(counts(0)).toBe(true);
    expect(counts(-MOST_UNDER)).toBe(true);
    expect(counts(-MOST_UNDER - 0.01)).toBe(false);
  });

  it("shows no end the core refuses, with sizes of a thousandth", () => {
    const axis = { jaws: { steps: [{ wide: 6.202, out: 20 }, { wide: 7.001, out: 12 }, { wide: 9.003, out: 5 }], thick: 10 } };
    const fine = { ...project, machine: { ...project.machine, axis } };
    const asked: JawsOnBar = JSON.parse(wasm.jawsOnBar(JSON.stringify(fine)));
    const ends = readingSpans(asked.readings!).split(", ").map((span) => span.split(" to ").map(Number));
    for (const end of [0, 1]) {
      const jawsChecked = { readings: ends.map((span) => span[end]), of: asked.tickedFor! };
      expect((JSON.parse(wasm.jawsOnBar(JSON.stringify({ ...fine, base: { ...fine.base, jawsChecked } }))) as JawsOnBar).checked, `end ${end}`).toBe(true);
    }
  });
});
