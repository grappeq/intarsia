// A part of another size cut in a project, by the app's own reader and the core: the stock is left as far from it as from the same
// part drawn at that size, its files are to the letter those of the same triangles without a scale said, and a part scaled under its
// steps is cut as one drawn so.

import { OcctKernel } from "occt-wasm";
import { describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({ wasm: null as unknown }));

vi.mock("../core/client", () => ({
  core: {
    call: async (method: string, ...args: unknown[]) => {
      const wasm = mocks.wasm as Record<string, (json: string) => string>;
      if (method === "modelChecks") return [];
      if (method === "projectToFile") return wasm.projectToFile(JSON.stringify(args[0]));
      if (["stepSides", "materialHeld"].includes(method)) return JSON.parse(wasm[method](JSON.stringify(args[0])));
      throw new Error(`no ${method} in a test`);
    },
  },
}));

import type { ReadPart } from "./reader";
import { apart, AT, cutSteps, makeWorld, movesApart, partFile, stockOf } from "./scaledKit";
import { scalePart } from "./scalePart";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

describe.skipIf(!existsSync(wasmFile))("a part of another size cut in a project", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  mocks.wasm = wasm;
  const k = await OcctKernel.init();
  const parts: Record<string, ReadPart> = {};
  const world = makeWorld(wasm, k, { 1: partFile(k, 1), a: partFile(k, 0.5), b: partFile(k, 1.2), c: partFile(k, 3) }, parts);

  it.each([[0.5, "a"], [1.2, "b"], [3, "c"]] as const)("leaves the stock at %s as far from the part as of the part drawn so", async (s, digit) => {
    const lines = [];
    for (const [of, scale] of [["1", s], [digit, undefined]] as const) {
      const app = await world.open(of, { scale, at: AT }, stockOf(s));
      await app.add("pocket", "pocket", [app.regions().find((r) => r.feature!.kind === "outline")!.id], { clearingToolIds: [s > 2 ? "l" : "m"] });
      lines.push(await world.timeline(app.now()));
    }
    for (const what of ["heights", "against"] as const)
      // A cell on the very edge of a wall can fall to either side of it.
      expect(apart(lines[0][what][0], lines[1][what][0], 0.02), what).toBeLessThanOrEqual(lines[0][what][0].length * 0.0005);
  });

  it("is to the letter as of the same triangles without a scale said", async () => {
    const [s, digit] = [0.5, "8"];
    const mine = await world.open("1", { scale: s, turn: 23, at: AT }, stockOf(1.4 * s));
    parts[digit] = await world.partOf(mine.model());
    const plain = await world.open(digit, { turn: 23, at: AT }, stockOf(1.4 * s));
    const { scale, ...same } = mine.model();
    expect(scale).toBe(s);
    expect(plain.model()).toEqual({ ...same, fingerprint: digit.repeat(64) });
    expect(plain.regions()).toEqual(mine.regions());
    for (const app of [mine, plain]) await cutSteps(app, s);
    expect(await world.built(mine.now())).toEqual(await world.built(plain.now()));
  });

  it("of a part scaled in a project is as of one drawn so: its steps keep their shapes and what was typed, in one step to undo", async () => {
    const app = await world.open("1", { at: AT }, stockOf(1.2));
    await cutSteps(app, 1);
    const [typed, before] = [structuredClone(app.now().steps), structuredClone(app.now().design)];
    const got = await scalePart(app.to, 1, 1.2, [...AT, 0]);
    if (got.how !== "scaled") throw new Error(JSON.stringify(got));
    expect(got.what.lost).toEqual([]);
    expect(app.written.changes).toBe(1);
    // The levels a step picked go by their keys, which are of the part's size; all else stays.
    const but = (steps: typeof typed) => steps.map((s) => ({ ...s, task: { ...s.task, levels: null } }));
    expect(but(app.now().steps)).toEqual(but(typed));
    expect(got.text).toMatch(/^plate\.step: part now 48 × 36 × 12 mm · /);
    const made = await world.open("b", { at: AT }, stockOf(1.2));
    app.model().at.forEach((v, i) => expect(v).toBeCloseTo(made.model().at[i], 5));
    await cutSteps(made, 1.2);
    const [files, others] = [await world.built(app.now()), await world.built(made.now())];
    for (const [name, file] of Object.entries(files)) {
      expect(typeof file, JSON.stringify(file).slice(0, 300)).toBe("string");
      expect(movesApart(file as string, others[name] as string), name).toBeNull();
    }
    app.undo();
    expect(app.now().design).toEqual(before);
  });
});
