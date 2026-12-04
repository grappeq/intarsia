// materials_list and material_ramp_set: the materials' ramp angles, read and set by an agent through the same
// setTools the Ramp column of the Materials view dispatches.
import { afterEach, describe, expect, it, vi } from "vitest";
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Project, Step, ToolLists } from "../core/types";
import { DEFAULT_SETUP, newProject, newStep } from "../state/model";
import { rampAngleChanged, stepRamps } from "../state/ramp";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const brassInlay: Step = { ...newStep("flat", [1], [], DEFAULT_SETUP), material: "brass" };
const base: Project = { ...newProject("T"), rampDefaults: undefined };
const project: Project = { ...base, base: { ...base.base, material: "oak" }, steps: [brassInlay], rampAngles: { oak: 8 } };
const lists: ToolLists = { materials: [{ key: "oak", label: "Oak", rampAngle: 8 }, { key: "brass", label: "Brass" }, { key: "zinc", label: "Zinc" }] };

function app(l: ToolLists = lists, p: Project = project) {
  let state: AppState = { ...initial, ready: true, project: p, lists: l };
  const host: Host & { now(): AppState; set(l: ToolLists): void; fresh: (() => void)[] } = {
    state: () => state,
    now: () => state,
    set: (next) => (state = { ...state, lists: next }),
    fresh: [],
    preview: (a: Action) => reducer(state, a),
    apply: async (a: Action) => (state = reducer(state, a)),
    freshTools: async () => host.fresh.shift()?.(),
  };
  return host;
}
const allow = (yes: boolean) => {
  const ask = vi.fn(() => yes);
  vi.stubGlobal("confirm", ask);
  return ask;
};
const refused = async (host: Host, name: string, input: Record<string, unknown>) => {
  try { await runCommand(name, input, host); return null; } catch (e) { return (e as Error).message; }
};
const angleOf = (host: { now(): AppState }, key: string) => host.now().lists.materials?.find((m) => m.key === key)?.rampAngle;

afterEach(() => vi.unstubAllGlobals());

describe("materials_list", () => {
  it("lists every material with its label, whether it is built in, its angle and whose it is, and whether the project cuts it", async () => {
    const answer = (await runCommand("materials_list", {}, app())) as { materials: Record<string, unknown>[]; projectUsesDefaults: boolean };
    const by = (k: string) => answer.materials.find((m) => m.key === k);
    expect(by("hardwood")).toEqual({ key: "hardwood", label: "Hardwood", builtIn: true, rampAngle: 5, rampAngleIs: "default", cutByProject: false });
    expect(by("oak")).toEqual({ key: "oak", label: "Oak", builtIn: false, rampAngle: 8, rampAngleIs: "own", cutByProject: true });
    expect(by("brass")).toEqual({ key: "brass", label: "Brass", builtIn: false, rampAngle: 2, rampAngleIs: "default", cutByProject: true });
    expect(by("zinc")).toEqual({ key: "zinc", label: "Zinc", builtIn: false, cutByProject: false });
    expect(answer.projectUsesDefaults).toBe(false);
  });

  it("says whether the open project uses the built-in angles", async () => {
    const answer = (await runCommand("materials_list", {}, app(lists, { ...project, rampDefaults: true }))) as { projectUsesDefaults: boolean };
    expect(answer.projectUsesDefaults).toBe(true);
  });

  it("shows the user's own angle over the built-in one", async () => {
    const answer = (await runCommand("materials_list", {}, app({ materials: [{ key: "brass", rampAngle: 1.5 }] }))) as { materials: Record<string, unknown>[] };
    expect(answer.materials.find((m) => m.key === "brass")).toMatchObject({ rampAngle: 1.5, rampAngleIs: "own" });
  });
});

describe("material_ramp_set", () => {
  it("sets several at once with one question naming each change, and the project's copies follow", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("material_ramp_set", { angles: { oak: 6, brass: 3, hardwood: 7 } }, host)) as { before: unknown[]; after: unknown[] };
    expect(ask).toHaveBeenCalledTimes(1);
    const text = (ask.mock.calls[0] as unknown as [string])[0];
    expect(text).toContain("Oak: 8° → 6°");
    expect(text).toContain("Brass: 2° (default) → 3°");
    expect(text).toContain("Hardwood: 5° (default) → 7°");
    expect([angleOf(host, "oak"), angleOf(host, "brass"), angleOf(host, "hardwood")]).toEqual([6, 3, 7]);
    expect(host.now().project.rampAngles).toEqual({ oak: 6, brass: 3 });
    expect(answer.before).toHaveLength(3);
    expect(answer.before).toContainEqual({ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" });
    expect(answer.after).toContainEqual({ key: "brass", label: "Brass", rampAngle: 3, rampAngleIs: "own" });
  });

  it("takes an angle away with null, from the library and the project's copies; a built-in material is left out again", async () => {
    const host = app({ materials: [...lists.materials!, { key: "hardwood", rampAngle: 7 }] });
    allow(true);
    await runCommand("material_ramp_set", { angles: { oak: null, hardwood: null } }, host);
    expect(angleOf(host, "oak")).toBeUndefined();
    expect(host.now().lists.materials?.some((m) => m.key === "hardwood")).toBe(false);
    expect(host.now().project.rampAngles).toBeUndefined();
    expect(host.now().lists.materials?.find((m) => m.key === "oak")).toEqual({ key: "oak", label: "Oak" });
  });

  it("refuses an unknown key, saying which there are, a number out of range, a text, and nothing", async () => {
    const host = app();
    allow(true);
    expect(await refused(host, "material_ramp_set", { angles: { teak: 3 } })).toMatch(/no material "teak".*hardwood.*oak/);
    for (const bad of [-1, 46, Number.NaN, Infinity, "5"])
      expect(await refused(host, "material_ramp_set", { angles: { oak: bad } }), String(bad)).toMatch(/0 to 45|must be a number/);
    expect(await refused(host, "material_ramp_set", { angles: {} })).toMatch(/nothing/);
    expect(host.now().lists).toBe(lists);
  });

  it("takes the ends of the range", async () => {
    const host = app();
    allow(true);
    await runCommand("material_ramp_set", { angles: { oak: 0, brass: 45 } }, host);
    expect([angleOf(host, "oak"), angleOf(host, "brass")]).toEqual([0, 45]);
  });

  it("answers unchanged, without asking, when nothing differs", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("material_ramp_set", { angles: { oak: 8, zinc: null } }, host)) as { unchanged: boolean };
    expect(answer.unchanged).toBe(true);
    expect(ask).not.toHaveBeenCalled();
    expect(host.now().lists).toBe(lists);
  });

  it("with dryRun answers before and after, and neither asks nor changes", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("material_ramp_set", { angles: { oak: 3, zinc: null }, dryRun: true }, host)) as { dryRun: boolean; before: unknown[]; after: unknown[]; unchanged: string[]; projectUsesDefaults: boolean };
    expect(answer.dryRun).toBe(true);
    expect(answer.before).toEqual([{ key: "oak", label: "Oak", rampAngle: 8, rampAngleIs: "own" }]);
    expect(answer.after).toEqual([{ key: "oak", label: "Oak", rampAngle: 3, rampAngleIs: "own" }]);
    expect(answer.unchanged).toEqual(["zinc"]);
    expect(answer.projectUsesDefaults).toBe(false);
    expect(ask).not.toHaveBeenCalled();
    expect(host.now().lists).toBe(lists);
  });

  it("changes nothing when the user does not allow it", async () => {
    const host = app();
    allow(false);
    const message = await refused(host, "material_ramp_set", { angles: { oak: 3 } });
    expect(message).toMatch(/did not allow/);
    expect(host.now().lists).toBe(lists);
    expect(host.now().project.rampAngles).toEqual({ oak: 8 });
  });

  it("changes nothing when the angles were changed elsewhere while the user was asked", async () => {
    const host = app();
    allow(true);
    host.fresh.push(() => undefined, () => host.set({ materials: [{ key: "oak", label: "Oak", rampAngle: 10 }] }));
    const message = await refused(host, "material_ramp_set", { angles: { oak: 3 } });
    expect(message).toMatch(/changed somewhere else/);
    expect(angleOf(host, "oak")).toBe(10);
  });

  it("leaves the other changes of the library as they were", async () => {
    const host = app();
    allow(true);
    await runCommand("material_ramp_set", { angles: { zinc: 4 } }, host);
    expect(host.now().lists.materials).toEqual([{ key: "oak", label: "Oak", rampAngle: 8 }, { key: "brass", label: "Brass" }, { key: "zinc", label: "Zinc", rampAngle: 4 }]);
  });

  it("names the keys that already have the angle asked for, in the dry run and the answer, and leaves them out of the question", async () => {
    const host = app();
    const dry = (await runCommand("material_ramp_set", { angles: { oak: 8, brass: 3, zinc: null }, dryRun: true }, host)) as { before: { key: string }[]; unchanged: string[] };
    expect(dry.before).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" }]);
    expect(dry.unchanged).toEqual(["oak", "zinc"]);
    const ask = allow(true);
    const answer = (await runCommand("material_ramp_set", { angles: { oak: 8, brass: 3 } }, host)) as { before: unknown[]; after: unknown[]; unchanged: string[] };
    const text = (ask.mock.calls[0] as unknown as [string])[0];
    expect(text).toContain("Brass: 2° (default) → 3°");
    expect(text).not.toContain("Oak");
    expect(answer.unchanged).toEqual(["oak"]);
    expect(answer.before).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" }]);
    expect(answer.after).toEqual([{ key: "brass", label: "Brass", rampAngle: 3, rampAngleIs: "own" }]);
  });

  it("answers unchanged for a dry run with nothing to change", async () => {
    const answer = await runCommand("material_ramp_set", { angles: { oak: 8 }, dryRun: true }, app());
    expect(answer).toEqual({ unchanged: true, materials: [{ key: "oak", label: "Oak", rampAngle: 8, rampAngleIs: "own" }], projectUsesDefaults: false });
  });

  it("says the change was not kept when another library is in place after the apply", async () => {
    const host = app();
    allow(true);
    const apply = host.apply;
    host.apply = async (a) => (await apply(a), host.set({ materials: [{ key: "oak", label: "Oak", rampAngle: 10 }] }), host.now());
    expect(await refused(host, "material_ramp_set", { angles: { oak: 3 } })).toMatch(/not kept/);
  });

  it("refuses keys that are on Object.prototype, and leaves it alone", async () => {
    const host = app();
    const ask = allow(true);
    for (const key of ["__proto__", "constructor", "toString"]) {
      const angles = JSON.parse(`{${JSON.stringify(key)}: 5}`);
      expect(await refused(host, "material_ramp_set", { angles }), key).toMatch(/no material/);
    }
    expect(ask).not.toHaveBeenCalled();
    expect(host.now().lists).toBe(lists);
    expect(Object.keys(Object.prototype)).toEqual([]);
    expect(({} as Record<string, unknown>).rampAngle).toBeUndefined();
  });

  it("refuses angles that is not an object", async () => {
    for (const angles of [[], [["oak", 3]], null, "oak", 5]) expect(await refused(app(), "material_ramp_set", { angles }), JSON.stringify(angles)).not.toBeNull();
  });

  it("fails whole, asking nothing, when one value is bad beside a valid key", async () => {
    const host = app();
    const ask = allow(true);
    expect(await refused(host, "material_ramp_set", { angles: { brass: 2, oak: 99 } })).toMatch(/0 to 45/);
    expect(ask).not.toHaveBeenCalled();
    expect(host.now().lists).toBe(lists);
  });

  it("keeps an angle for a material the project does not cut in the library only, and leaves the project as it is", async () => {
    const host = app();
    allow(true);
    const before = host.now().project;
    await runCommand("material_ramp_set", { angles: { zinc: 4 } }, host);
    expect(angleOf(host, "zinc")).toBe(4);
    expect(host.now().project).toBe(before);
    expect(host.now().project.rampAngles).toEqual({ oak: 8 });
  });

  it("makes a new project, which is what puts its files out of date, only where a material it cuts changed", async () => {
    const host = app();
    allow(true);
    const before = host.now().project;
    await runCommand("material_ramp_set", { angles: { brass: 3 } }, host);
    expect(host.now().project).not.toBe(before);
  });

  it("takes a built-in material's angle away by putting the default back, and says so", async () => {
    const host = app({ materials: [{ key: "brass", label: "Brass", rampAngle: 3 }] });
    const ask = allow(true);
    const answer = (await runCommand("material_ramp_set", { angles: { brass: null } }, host)) as { before: unknown[]; after: unknown[] };
    expect((ask.mock.calls[0] as unknown as [string])[0]).toContain("Brass: 3° → 2° (default)");
    expect(answer.before).toEqual([{ key: "brass", label: "Brass", rampAngle: 3, rampAngleIs: "own" }]);
    expect(answer.after).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" }]);
    expect(angleOf(host, "brass")).toBeUndefined();
  });

  it("changes nothing for a number equal to the user's own angle, or null where there is none, in an old project and a new one", async () => {
    for (const p of [project, { ...project, rampDefaults: true }]) {
      const host = app(lists, p);
      const ask = allow(true);
      for (const angles of [{ oak: 8 }, { brass: null }, { hardwood: null }, { zinc: null }]) {
        const answer = (await runCommand("material_ramp_set", { angles }, host)) as { unchanged: unknown };
        expect(answer.unchanged, JSON.stringify(angles)).toBe(true);
      }
      expect(ask).not.toHaveBeenCalled();
      expect(host.now().lists).toBe(lists);
    }
  });

  it("makes a number equal to the built-in one the user's own, in an old project, and the project's copy and ramps follow", async () => {
    const host = app();
    const ask = allow(true);
    expect(stepRamps(host.now().project.steps[0], host.now().project, host.now().project.setup).map((r) => r.angle)).toEqual([8, 5]);
    const answer = (await runCommand("material_ramp_set", { angles: { brass: 2 } }, host)) as { before: unknown[]; after: unknown[]; projectUsesDefaults: boolean };
    expect((ask.mock.calls[0] as unknown as [string])[0]).toContain("Brass: 2° (default) → 2° (your own)");
    expect(answer.before).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" }]);
    expect(answer.after).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "own" }]);
    expect(answer.projectUsesDefaults).toBe(false);
    expect(angleOf(host, "brass")).toBe(2);
    expect(host.now().project.rampAngles).toEqual({ oak: 8, brass: 2 });
    const p = host.now().project;
    expect(stepRamps(p.steps[0], p, p.setup).map((r) => r.angle)).toEqual([8, 2]);
  });

  it("does the same in a project made with the built-in angles whose copy has drifted", async () => {
    const host = app(lists, { ...project, rampDefaults: true, rampAngles: { oak: 8, brass: 3 } });
    allow(true);
    await runCommand("material_ramp_set", { angles: { brass: 2 } }, host);
    expect(angleOf(host, "brass")).toBe(2);
    expect(host.now().project.rampAngles).toEqual({ oak: 8, brass: 2 });
  });

  it("says in the answer whether the open project uses the built-in angles", async () => {
    const host = app(lists, { ...project, rampDefaults: true });
    const answer = (await runCommand("material_ramp_set", { angles: { brass: 2 }, dryRun: true }, host)) as { projectUsesDefaults: boolean };
    expect(answer.projectUsesDefaults).toBe(true);
  });

  it("keeps a typed angle that is the built-in number as the user's own, until it is taken away", async () => {
    const host = app({ materials: [{ key: "brass", label: "Brass", rampAngle: 3 }] });
    allow(true);
    await runCommand("material_ramp_set", { angles: { brass: 2 } }, host);
    expect(angleOf(host, "brass")).toBe(2);
    const answer = (await runCommand("material_ramp_set", { angles: { brass: null } }, host)) as { before: unknown[]; after: unknown[] };
    expect(answer.before).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "own" }]);
    expect(answer.after).toEqual([{ key: "brass", label: "Brass", rampAngle: 2, rampAngleIs: "default" }]);
    expect(angleOf(host, "brass")).toBeUndefined();
  });

  it("in a project made with the built-in angles, the copies follow: a typed angle replaces the default, taking it away puts the default back", async () => {
    const made: Project = { ...project, rampDefaults: true, rampAngles: { oak: 8, brass: 2 } };
    const host = app(lists, made);
    allow(true);
    await runCommand("material_ramp_set", { angles: { brass: 3 } }, host);
    expect(host.now().project.rampAngles).toEqual({ oak: 8, brass: 3 });
    await runCommand("material_ramp_set", { angles: { brass: null, oak: null } }, host);
    // Brass is the built-in 2 again; oak has none, so its copy goes.
    expect(host.now().project.rampAngles).toEqual({ brass: 2 });
  });

  it("in a project from before the built-in angles, a material without an angle of the user's has no copy", async () => {
    const host = app(lists, { ...project, rampAngles: { oak: 8 } });
    allow(true);
    await runCommand("material_ramp_set", { angles: { brass: 3 } }, host);
    await runCommand("material_ramp_set", { angles: { brass: null } }, host);
    expect(host.now().project.rampAngles).toEqual({ oak: 8 });
  });
});

describe("a project made by project_new", () => {
  it("uses the built-in angles, and holds a copy for each material a step cuts", async () => {
    const host = app({ materials: [{ key: "brass", label: "Brass" }] });
    await runCommand("project_new", {}, host);
    expect(((await runCommand("materials_list", {}, host)) as { projectUsesDefaults: boolean }).projectUsesDefaults).toBe(true);
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, steps: [brassInlay] }) });
    expect(host.now().project.rampAngles).toEqual({ hardwood: 5, brass: 2 });
  });
});

describe("the Ramp column's rule", () => {
  it("changes only where the user's own angle differs, a number equal to the built-in one included", () => {
    expect(rampAngleChanged(undefined, 2)).toBe(true);
    expect(rampAngleChanged(2, 2)).toBe(false);
    expect(rampAngleChanged(3, 2)).toBe(true);
    expect(rampAngleChanged(undefined, null)).toBe(false);
    expect(rampAngleChanged(undefined, undefined)).toBe(false);
    expect(rampAngleChanged(3, null)).toBe(true);
    expect(rampAngleChanged(0, null)).toBe(true);
    expect(rampAngleChanged(0, 0)).toBe(false);
  });
});
