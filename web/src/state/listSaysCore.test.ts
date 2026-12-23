// The real core on two lists where a step's file is clean on its own and the stock, step by step, is not: a flat inlay glued in
// leaves its insert standing proud of the stock, and a pocket after it does not know. Run where the page's copy of the core is built
// (`npm run wasm`).

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import { cleanStatus } from "../components/fileStatus";
import type { PocketPreview, Project, Step, StockTimeline, Tool } from "../core/types";
import { aloneOnly, cardSays, listFindings, listSays } from "./listSays";
import { newStep } from "./model";
import { initial } from "./store";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

const row = { material: "hardwood", rpm: 10000, feed: 1000, plunge: 300, stepover: 1, stepdown: 1 };
const mill = { id: "m", name: "Ø3", kind: "flat_end", diameter: 3, shankDiameter: 3, fluteLength: 20, flutes: 2, cutting: [row] } as unknown as Tool;
const stub = { ...mill, id: "s", name: "short", fluteLength: 5, shankDiameter: 8 } as unknown as Tool;
const rect = (x0: number, y0: number, x1: number, y1: number) => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]] as [number, number][];
const region = (id: number, outer: [number, number][]) => ({ id, layer: 0, outer, holes: [] });
const inlaid = region(1, rect(40, 10, 70, 70));

/** A flat inlay on region 1, its glue-up, then `later`, over `regions`. */
function project(regions: ReturnType<typeof region>[], tools: Tool[], later: (step: Step) => Step): Project {
  const made = newStep("flat", [1], [], initial.project.setup);
  const inlay = { ...made, task: { ...made.task, pocketDepth: 3, insertThickness: 12, clearingToolIds: ["m"] } } as Step;
  const glue = { ...newStep("glue" as never, [], [], initial.project.setup), task: { type: "glue", inlayId: inlay.id } } as unknown as Step;
  return {
    ...initial.project,
    design: { sourceName: "", width: 110, height: 80, scale: 1, mirror: false, regions, layers: [{ id: 0, name: "Layer 1" }] },
    base: { ...initial.project.base, thickness: 18 },
    tools,
    steps: [inlay, glue, later(newStep("pocket", regions.slice(1).map((r) => r.id), [], initial.project.setup))],
  } as unknown as Project;
}

const pocket = (step: Step, tool: string, more: Partial<Step> = {}) => ({ ...step, ...more, task: { ...step.task, depth: 2, clearingToolIds: [tool] } }) as Step;

describe.skipIf(!existsSync(wasmFile))("a step's file beside what the list finds of it", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  function judged(p: Project) {
    const later = p.steps[2];
    const alone: PocketPreview = JSON.parse(wasm.previewPart(JSON.stringify(p), later.id, "pocket").info);
    const result: StockTimeline = JSON.parse(wasm.stockTimeline(JSON.stringify(p)).info);
    const says = listSays({ project: p, result }, p, later.id, "pocket");
    return { later, alone, says };
  }

  it("finds rapid moves through a proud insert that the pocket's own file does not", () => {
    const p = project([inlaid, region(2, rect(8, 30, 18, 40)), region(3, rect(92, 30, 102, 40))], [mill], (s) => pocket(s, "m"));
    const { alone, says, later } = judged(p);
    expect(alone.problems).toEqual([]);
    expect(says).toMatchObject({ known: true, errors: [] });
    expect(listFindings(says, alone.problems)).toEqual(["3 rapid moves through material"]);
    // Without the list the card says what it simulated, and no more.
    const unknown = listSays(null, p, later.id, "pocket");
    expect(cleanStatus(0, aloneOnly(unknown, p, later.id, "pocket")).text).toBe("Simulated without problems, this step alone.");
  });

  it("finds a shank meeting a proud insert that the pocket's own file does not", () => {
    const p = project([inlaid, region(2, rect(70.5, 30, 82, 45))], [mill, stub], (s) => pocket(s, "s", { setup: { ...initial.project.setup, safeHeight: 15 } } as Partial<Step>));
    const { alone, says } = judged(p);
    expect(alone.problems).toEqual([]);
    expect(says.known && says.problems.map((q) => q.kind)).toEqual(["shank"]);
    const found = listFindings(says, alone.problems);
    expect(found).toHaveLength(1);
    expect(found![0].toLowerCase()).toBe(says.known && says.problems[0].message);
  });
  it("warns of a facing that would go deep into a proud insert at once, and is not read as clean", () => {
    const p = project([inlaid, region(2, rect(30, 5, 80, 75))], [mill], (s) => {
      const made = newStep("facing", [2], [], initial.project.setup);
      return { ...made, id: s.id, task: { ...made.task, above: 0, aboveAuto: false, depth: 1, toolId: "m" } } as Step;
    });
    const { alone, says, later } = judged(p);
    const said = cardSays(says, alone, p, later.id, "pocket");
    expect(alone.problems).toEqual([]);
    expect(said.checks.join(" ")).toContain("into the material at once");
    expect(said.clean?.text).toContain("to check");
  });
});
