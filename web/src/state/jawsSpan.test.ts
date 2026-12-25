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
});
