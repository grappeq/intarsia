// The page's size of an edge against the core's own `facePage`, where the page's copy of the core is built (`npm run wasm`).
import { describe, expect, it } from "vitest";
import type { Face, Project } from "../core/types";
import { pageOf } from "./edgeView";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("an edge's page against the core's", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  for (const face of ["front", "back", "left", "right"] as Face[]) {
    it(`is the core's for the ${face} edge`, () => {
      const project: Project = { ...read, base: { ...read.base, thickness: 12 }, design: { ...read.design!, width: 70, height: 50, scale: 1 } };
      const core = JSON.parse(wasm.facePage(JSON.stringify(project), face));
      const page = pageOf(face, [70, 50, 12]);
      expect([page.width, page.depth, page.thickness]).toEqual([core.width, core.depth, core.thickness]);
    });
  }
});
