// The words of a part that stands lower than the stock, as the material lies at the step, against the core's own sides, where the page's
// copy of the core is built (`npm run wasm`).

import { describe, expect, it } from "vitest";
import type { PlacedModel, Project, Step, StepSide, TurnStep } from "../core/types";
import { lowPart, lowPartAdvice, lowPartSentence } from "./rapid";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("a part lower than the stock, as the material lies", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));

  // A plate 100 by 60 by 10 at 5, 5 in a stock 110 by 70 by 30.
  const plate: PlacedModel = { id: 1, fingerprint: "0".repeat(64), name: "plate", up: "+z", at: [5, 5], size: [100, 60, 10] };
  const turn = (task: Partial<TurnStep>): Step => ({ id: "t", name: "t", material: "hardwood", regionIds: [], task: { type: "turn", ...task } as TurnStep });
  const cut = (id: string, type: "drill" | "facing", depth?: number): Step =>
    ({ id, name: id, material: "hardwood", regionIds: type === "drill" ? [7] : [], task: { type, ...(depth !== undefined ? { depth } : {}), ...(type === "drill" ? { fromModel: {} } : {}) } }) as unknown as Step;
  const project = (steps: Step[]): Project => ({
    ...read,
    base: { ...read.base, thickness: 30 },
    steps,
    design: { ...read.design!, width: 110, height: 70, scale: 1, mirror: false, layers: undefined, models: [plate], regions: [{ id: 7, outer: [], holes: [], feature: { model: 1, key: "k", kind: "hole", floor: 0 } }] } as Project["design"],
  });
  const sidesOf = (p: Project): StepSide[] => JSON.parse(wasm.stepSides(JSON.stringify({ ...p, design: null })));
  const said = (p: Project, id: string) => {
    const low = lowPart(p, id, sidesOf(p));
    return low ? `${lowPartSentence(low)} ${lowPartAdvice(low)}` : null;
  };

  it("is read from the first lie where nothing is turned: 20 mm below, a thinner stock of 10", () => {
    expect(said(project([cut("d", "drill")]), "d")).toBe("The part's top is 20 mm below the stock's top and nothing cuts that material first. Add a Facing before this operation, or make the stock 10 mm thick.");
  });

  /** The turn about X that stands the material on its front edge, as the core says it. */
  const frontUp = (): Step => {
    const found = ([90, 270] as const).map((angle) => turn({ about: "x", angle })).find((t) => sidesOf(project([t, cut("d", "drill")])).find((s) => s.stepId === "d")!.up === "front");
    expect(found).toBeDefined();
    return found!;
  };

  it("is the gap to the face now up with the front edge up: 5 mm, and no thinner stock", () => {
    expect(said(project([frontUp(), cut("d", "drill")]), "d")).toBe("The part's top is 5 mm below the stock's top and nothing cuts that material first. Add a Facing before this operation.");
  });

  it("is silenced by a facing on the same side that reaches the part, not by one on the side before", () => {
    expect(said(project([frontUp(), cut("f", "facing", 5), cut("d", "drill")]), "d")).toBeNull();
    expect(said(project([cut("f", "facing", 5), frontUp(), cut("d", "drill")]), "d")).not.toBeNull();
  });
});
