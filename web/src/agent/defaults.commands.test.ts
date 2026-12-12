// The setups behind the steps' own: defaults_get reads the user's toolpath defaults and the project's setup, defaults_set changes
// the defaults once the user allows it, and project_setup_set the project's setup, which steps of old files are cut with.
import { afterEach, describe, expect, it, vi } from "vitest";
const asked = vi.hoisted(() => ({ meanwhile: null as null | (() => void) }));
vi.mock("../core/client", () => ({ core: { call: () => { asked.meanwhile?.(); return Promise.reject(new Error("no core in a test")); } } }));
import type { Design, Project, Setup, Tool } from "../core/types";
import { DEFAULT_SETUP, SETUP_LIMITS } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { listCommands, runCommand } from "./commands";
import { differencesSaid, setupDifferences } from "./defaults";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
function app() {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
const allow = (answer: boolean | (() => boolean)) => {
  const ask = vi.fn<(text: string) => boolean>(typeof answer === "function" ? answer : () => answer);
  vi.stubGlobal("confirm", ask);
  return ask;
};
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try { await runCommand(name, input, host); return null; } catch (e) { return (e as Error).message; }
}
/** A step as a file written before each step had a setup holds it: with none of its own. */
async function oldStep(host: ReturnType<typeof app>): Promise<string> {
  const { step } = (await runCommand("step_add", { type: "contour", shapeIds: [0] }, host)) as { step: { id: string } };
  await host.apply({ type: "updateStep", id: step.id, update: ({ setup: _own, ...rest }) => rest });
  return step.id;
}
afterEach(() => { vi.unstubAllGlobals(); asked.meanwhile = null; });

const bad: [string, Record<string, unknown>][] = [
  ["a ramp over 45", { rampAngle: 60 }],
  ["a negative ramp", { rampAngle: -1 }],
  ["a finishing allowance over 1", { finishAllowance: 2 }],
  ["a tab width under 0.5", { tabWidth: 0.1 }],
  ["text for a number", { rampAngle: "steep" }],
  ["null for a number", { tabWidth: null }],
  ["a name that is no setting", { tipClearance: 0.2 }],
  ["a number for the switch by material", { rampByMaterial: 1 }],
  ["a plunge height above the travel height", { plungeClearance: DEFAULT_SETUP.safeHeight + 1 }],
  ["a travel height under the plunge height given with it", { safeHeight: SETUP_LIMITS.safeHeight[0], plungeClearance: SETUP_LIMITS.safeHeight[0] + 1 }],
];

describe("defaults_get", () => {
  it("gives the user's defaults, the app's own, and which ones are the user's", async () => {
    const host = app();
    await host.apply({ type: "setDefaults", defaults: { ...DEFAULT_SETUP, tabWidth: 7, rampByMaterial: !DEFAULT_SETUP.rampByMaterial } });
    const answer = (await runCommand("defaults_get", {}, host)) as { defaults: Setup; appDefaults: Setup; own: string[] };
    expect(answer.defaults).toEqual({ ...DEFAULT_SETUP, tabWidth: 7, rampByMaterial: !DEFAULT_SETUP.rampByMaterial });
    expect(answer.appDefaults).toEqual(DEFAULT_SETUP);
    expect(answer.own.sort()).toEqual(["rampByMaterial", "tabWidth"]);
  });

  it("gives the project's setup and the steps that are cut with it", async () => {
    const host = app();
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    const fresh = (await runCommand("defaults_get", {}, host)) as { projectSetup: Setup; projectSetupUsedBy: { id: string }[] };
    expect(fresh.projectSetup).toEqual(host.now().project.setup);
    expect(fresh.projectSetupUsedBy).toEqual([]);
    const id = await oldStep(host);
    const old = (await runCommand("defaults_get", {}, host)) as { projectSetupUsedBy: { id: string; name: string }[] };
    expect(old.projectSetupUsedBy).toEqual([{ id, name: host.now().project.steps[1].name }]);
  });

  it("asks nothing and changes nothing", async () => {
    const host = app();
    const ask = allow(true);
    const before = host.now();
    await runCommand("defaults_get", {}, host);
    expect(ask).not.toHaveBeenCalled();
    expect(host.now()).toBe(before);
    expect(listCommands().find((c) => c.name === "defaults_get")?.readOnly).toBe(true);
  });
});

describe("defaults_set", () => {
  it("changes what is named once the user allows it, and a new step starts with it", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("defaults_set", { setup: { tabWidth: 7, rampAngle: 3 } }, host)) as { before: object; after: object; defaults: Setup };
    expect(ask).toHaveBeenCalledTimes(1);
    expect(answer.before).toEqual({ tabWidth: DEFAULT_SETUP.tabWidth, rampAngle: DEFAULT_SETUP.rampAngle });
    expect(answer.after).toEqual({ tabWidth: 7, rampAngle: 3 });
    expect(answer.defaults).toEqual({ ...DEFAULT_SETUP, tabWidth: 7, rampAngle: 3 });
    expect(host.now().defaults).toEqual({ ...DEFAULT_SETUP, tabWidth: 7, rampAngle: 3 });
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ tabWidth: 7, rampAngle: 3 });
  });

  it("names each setting to the user as the page does, from what it is to what it would be", async () => {
    const host = app();
    const ask = allow(true);
    await runCommand("defaults_set", { setup: { tabWidth: 7, rampAngle: 3, rampByMaterial: !DEFAULT_SETUP.rampByMaterial, safeHeight: DEFAULT_SETUP.safeHeight } }, host);
    const text = ask.mock.calls[0][0];
    expect(text).toMatch(/toolpath defaults/);
    expect(text).toMatch(/every later project/);
    expect(text).toContain(`Tab width: ${DEFAULT_SETUP.tabWidth} mm → 7 mm`);
    expect(text).toContain(`Ramp angle: ${DEFAULT_SETUP.rampAngle}° → 3°`);
    expect(text).toContain(`Ramp angle by material: ${DEFAULT_SETUP.rampByMaterial ? "on → off" : "off → on"}`);
    // What is asked for as it is already is not shown.
    expect(text).not.toMatch(/Travel height/);
  });

  it("says the helix, which a setup leaves out while it is off, by its name on the page and as off and on", async () => {
    const host = app();
    const ask = allow(true);
    // Off asked of what is off is no change, and nothing is asked.
    expect(await runCommand("defaults_set", { setup: { helix: false } }, host)).toMatchObject({ unchanged: true });
    expect(ask).not.toHaveBeenCalled();
    await runCommand("defaults_set", { setup: { helix: true } }, host);
    expect(ask.mock.calls[0][0]).toContain("Helix where there is room: off → on");
    expect(host.now().defaults.helix).toBe(true);
    await runCommand("defaults_set", { setup: { helix: false } }, host);
    expect(ask.mock.calls[1][0]).toContain("Helix where there is room: on → off");
    expect("helix" in host.now().defaults).toBe(false);
  });

  it("answers both sides of a change of the helix, and the project's setup takes it without asking", async () => {
    const host = app();
    const ask = allow(true);
    expect(await runCommand("defaults_set", { setup: { helix: true }, dryRun: true }, host)).toMatchObject({ before: { helix: false }, after: { helix: true } });
    expect(await runCommand("defaults_set", { setup: { helix: true } }, host)).toMatchObject({ before: { helix: false }, after: { helix: true } });
    expect(((await runCommand("defaults_get", {}, host)) as { own: string[] }).own).toEqual(["helix"]);
    ask.mockClear();
    // null makes the project's setup the user's defaults, which have the helix on now.
    expect(await runCommand("project_setup_set", { setup: null }, host)).toMatchObject({ before: { helix: false }, after: { helix: true } });
    expect(host.now().project.setup.helix).toBe(true);
    expect(await runCommand("project_setup_set", { setup: { helix: true } }, host)).toMatchObject({ unchanged: true });
    expect(await runCommand("project_setup_set", { setup: { helix: false } }, host)).toMatchObject({ before: { helix: true }, after: { helix: false } });
    expect("helix" in host.now().project.setup).toBe(false);
    expect(ask).not.toHaveBeenCalled();
  });

  it("changes nothing when the user does not allow it", async () => {
    const host = app();
    allow(false);
    expect(await refused(host, "defaults_set", { setup: { tabWidth: 7 } })).toMatch(/did not allow/);
    expect(host.now().defaults).toEqual(DEFAULT_SETUP);
  });

  it("does not touch the steps there or the project", async () => {
    const host = app();
    allow(true);
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    const project = host.now().project;
    await runCommand("defaults_set", { setup: { tabWidth: 7 } }, host);
    expect(host.now().project).toBe(project);
  });

  it("asks nothing where nothing would change", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("defaults_set", { setup: { tabWidth: DEFAULT_SETUP.tabWidth } }, host)) as { unchanged: boolean; defaults: Setup };
    expect(answer).toEqual({ unchanged: true, defaults: DEFAULT_SETUP });
    expect(await runCommand("defaults_set", { setup: null }, host)).toMatchObject({ unchanged: true });
    expect(ask).not.toHaveBeenCalled();
  });

  it("with dryRun says what would change, without asking or changing", async () => {
    const host = app();
    const ask = allow(true);
    const answer = await runCommand("defaults_set", { setup: { tabWidth: 7 }, dryRun: true }, host);
    expect(answer).toEqual({ dryRun: true, before: { tabWidth: DEFAULT_SETUP.tabWidth }, after: { tabWidth: 7 }, defaults: { ...DEFAULT_SETUP, tabWidth: 7 } });
    expect(ask).not.toHaveBeenCalled();
    expect(host.now().defaults).toEqual(DEFAULT_SETUP);
  });

  it("null puts every one back to the app's own, once allowed", async () => {
    const host = app();
    await host.apply({ type: "setDefaults", defaults: { ...DEFAULT_SETUP, tabWidth: 7, finishAllowance: 0.3 } });
    const ask = allow(true);
    const answer = (await runCommand("defaults_set", { setup: null }, host)) as { before: object; after: object };
    expect(ask).toHaveBeenCalledTimes(1);
    expect(answer.before).toEqual({ tabWidth: 7, finishAllowance: 0.3 });
    expect(answer.after).toEqual({ tabWidth: DEFAULT_SETUP.tabWidth, finishAllowance: DEFAULT_SETUP.finishAllowance });
    expect(host.now().defaults).toEqual(DEFAULT_SETUP);
  });

  it("changes nothing when the defaults were changed in the page while the user was asked", async () => {
    const host = app();
    allow(() => {
      void host.apply({ type: "setDefaults", defaults: { ...DEFAULT_SETUP, rampAngle: 9 } });
      return true;
    });
    expect(await refused(host, "defaults_set", { setup: { tabWidth: 7 } })).toMatch(/changed somewhere else/);
    expect(host.now().defaults).toEqual({ ...DEFAULT_SETUP, rampAngle: 9 });
  });

  for (const [what, setup] of bad) {
    it(`refuses ${what} without asking the user`, async () => {
      const host = app();
      const ask = allow(true);
      expect(await refused(host, "defaults_set", { setup })).not.toBeNull();
      expect(await refused(host, "defaults_set", { setup, dryRun: true })).not.toBeNull();
      expect(ask).not.toHaveBeenCalled();
      expect(host.now().defaults).toEqual(DEFAULT_SETUP);
    });
  }

  it("refuses a call without a setup", async () => {
    const host = app();
    const ask = allow(true);
    expect(await refused(host, "defaults_set", {})).not.toBeNull();
    expect(ask).not.toHaveBeenCalled();
  });

  it("keeps a number to the thousandth, and answers and asks with what is kept", async () => {
    const host = app();
    const ask = allow(true);
    const answer = (await runCommand("defaults_set", { setup: { tabWidth: 3.33333 } }, host)) as { after: { tabWidth: number }; defaults: Setup };
    expect(answer.after.tabWidth).toBe(3.333);
    expect(answer.defaults.tabWidth).toBe(3.333);
    expect(host.now().defaults.tabWidth).toBe(3.333);
    expect(ask.mock.calls[0][0]).toContain("→ 3.333 mm");
  });

  it("takes a change under a thousandth as none, and asks nothing", async () => {
    const host = app();
    const ask = allow(true);
    expect(await runCommand("defaults_set", { setup: { tabWidth: DEFAULT_SETUP.tabWidth + 1e-9 } }, host)).toMatchObject({ unchanged: true });
    expect(ask).not.toHaveBeenCalled();
  });

  it("refuses a number just past a limit, though it rounds to the limit", async () => {
    const host = app();
    allow(true);
    expect(await refused(host, "defaults_set", { setup: { rampAngle: SETUP_LIMITS.rampAngle[1] + 1e-9 } })).not.toBeNull();
  });

  it("takes each limit itself", async () => {
    const host = app();
    allow(true);
    const most = Object.fromEntries(Object.entries(SETUP_LIMITS).map(([key, [, high]]) => [key, high]));
    await runCommand("defaults_set", { setup: most }, host);
    expect(host.now().defaults).toMatchObject(most);
  });
});

describe("project_setup_set", () => {
  it("changes the project's setup without asking, and a step with none of its own is cut with it", async () => {
    const host = app();
    const ask = allow(false);
    const id = await oldStep(host);
    const had = host.now().project.setup;
    const answer = (await runCommand("project_setup_set", { setup: { rampAngle: 9, tabWidth: 6 } }, host)) as { before: object; after: object; projectSetup: Setup; usedBy: { id: string }[] };
    expect(ask).not.toHaveBeenCalled();
    expect(answer.before).toEqual({ rampAngle: had.rampAngle, tabWidth: had.tabWidth });
    expect(answer.after).toEqual({ rampAngle: 9, tabWidth: 6 });
    expect(answer.projectSetup).toEqual({ ...had, rampAngle: 9, tabWidth: 6 });
    expect(answer.usedBy.map((s) => s.id)).toEqual([id]);
    expect(host.now().project.setup).toEqual({ ...had, rampAngle: 9, tabWidth: 6 });
    const described = (await runCommand("project_get", {}, host)) as { steps: { id: string; setup: Setup }[] };
    expect(described.steps.find((s) => s.id === id)?.setup).toMatchObject({ rampAngle: 9, tabWidth: 6 });
  });

  it("leaves a step's own setup and the user's defaults as they were", async () => {
    const host = app();
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    const own = host.now().project.steps[0].setup;
    await runCommand("project_setup_set", { setup: { rampAngle: 9 } }, host);
    expect(host.now().project.steps[0].setup).toEqual(own);
    expect(host.now().defaults).toEqual(DEFAULT_SETUP);
  });

  it("null makes it the user's defaults", async () => {
    const host = app();
    await host.apply({ type: "setDefaults", defaults: { ...DEFAULT_SETUP, tabWidth: 7 } });
    await runCommand("project_setup_set", { setup: null }, host);
    expect(host.now().project.setup).toEqual({ ...DEFAULT_SETUP, tabWidth: 7 });
  });

  it("with nothing to change, or dryRun, leaves the project as it was", async () => {
    const host = app();
    const project = host.now().project;
    expect(await runCommand("project_setup_set", { setup: { rampAngle: project.setup.rampAngle } }, host)).toMatchObject({ unchanged: true, projectSetup: project.setup });
    expect(await runCommand("project_setup_set", { setup: { rampAngle: 9 }, dryRun: true }, host)).toMatchObject({ dryRun: true, before: { rampAngle: project.setup.rampAngle }, after: { rampAngle: 9 } });
    expect(host.now().project).toBe(project);
  });

  it("does not write over a change made to the setup while the core was asked", async () => {
    const host = app();
    const had = host.now().project.setup;
    asked.meanwhile = () => {
      asked.meanwhile = null;
      void host.apply({ type: "updateProject", update: (p) => ({ ...p, setup: { ...p.setup, tabWidth: 9 } }) });
    };
    expect(await refused(host, "project_setup_set", { setup: { rampAngle: 9 } })).toMatch(/changed somewhere else/);
    expect(host.now().project.setup).toEqual({ ...had, tabWidth: 9 });
  });

  it("with nothing named changes nothing, also of an old file's setup with its plunge height above its travel height", async () => {
    const host = app();
    await host.apply({ type: "updateProject", update: (p) => ({ ...p, setup: { ...p.setup, safeHeight: 2, plungeClearance: 3 } }) });
    const project = host.now().project;
    expect(await runCommand("project_setup_set", { setup: {} }, host)).toMatchObject({ unchanged: true });
    expect(host.now().project).toBe(project);
    // Mended by naming both.
    await runCommand("project_setup_set", { setup: { safeHeight: 5, plungeClearance: 3 } }, host);
    expect(host.now().project.setup).toMatchObject({ safeHeight: 5, plungeClearance: 3 });
  });

  for (const [what, setup] of bad) {
    it(`refuses ${what} and leaves the project as it was`, async () => {
      const host = app();
      const project = host.now().project;
      expect(await refused(host, "project_setup_set", { setup })).not.toBeNull();
      expect(host.now().project).toBe(project);
    });
  }
});

describe("what a change to a setup comes to", () => {
  it("takes whatever settings a setup has, also one this build does not name", () => {
    const before = { ...DEFAULT_SETUP, later: "a" } as unknown as Setup;
    const after = { ...DEFAULT_SETUP, later: "b", tabWidth: 9 } as unknown as Setup;
    const differs = setupDifferences(before, after);
    expect(differs).toEqual([{ key: "tabWidth", from: DEFAULT_SETUP.tabWidth, to: 9 }, { key: "later", from: "a", to: "b" }]);
    expect(differencesSaid(differs, (key) => (key === "tabWidth" ? "mm" : ""))).toBe(`Tab width: ${DEFAULT_SETUP.tabWidth} mm → 9 mm\nlater: a → b`);
  });

  it("says a setting that one of the two lacks", () => {
    const after = { ...DEFAULT_SETUP, later: 2 } as unknown as Setup;
    expect(differencesSaid(setupDifferences(DEFAULT_SETUP, after), () => "")).toBe("later: none → 2");
  });
});
