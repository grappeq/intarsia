// A step's own setup, the tabs, ramp angle and finishing allowance among it: step_settings names them, and step_add and
// step_update set them, within the core's limits.
import { describe, expect, it, vi } from "vitest";
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));
import type { Design, Project, Tool } from "../core/types";
import { DEFAULT_SETUP, SETUP_LIMITS, helixApplies } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const endMill = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, shankDiameter: 3.175, flutes: 1, cutting: [] } as unknown as Tool;
function app() {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = { ...initial, ready: true, tools: [endMill], project: { ...initial.project, design } as Project };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
async function refused(host: Host, name: string, input: Record<string, unknown>): Promise<string | null> {
  try { await runCommand(name, input, host); return null; } catch (e) { return (e as Error).message; }
}
type Answer = { types: { type: string; setupUsed: string; settings: Record<string, string> }[]; setup: { note: string; settings: Record<string, { unit: string; default: number; min: number; max: number; what: string }> } };

describe("step_settings names the setup", () => {
  it("gives each setting its unit, default, limits and what it does", async () => {
    const answer = (await runCommand("step_settings", {}, app())) as Answer;
    for (const key of ["tabWidth", "tabSpacing", "tabThickness", "rampAngle", "finishAllowance"]) {
      const s = answer.setup.settings[key];
      expect(s, key).toBeDefined();
      expect([s.default, s.min, s.max]).toEqual([DEFAULT_SETUP[key as keyof typeof DEFAULT_SETUP], ...SETUP_LIMITS[key as keyof typeof SETUP_LIMITS]]);
      expect(s.unit).not.toBe("");
    }
    expect(answer.setup.settings.rampAngle).toMatchObject({ unit: "degrees from level", default: 5, min: 0, max: 45 });
    expect(answer.setup.settings.finishAllowance).toMatchObject({ default: 0.1, min: 0, max: 1 });
    expect(answer.setup.note).toMatch(/own setup/);
  });

  it("gives as default what a new step really gets: the user's saved defaults", async () => {
    const host = app();
    await host.apply({ type: "setDefaults", defaults: { ...DEFAULT_SETUP, tabWidth: 7, rampAngle: 3 } });
    const answer = (await runCommand("step_settings", {}, host)) as Answer & { setup: { settings: Record<string, { appDefault: number }> } };
    expect(answer.setup.settings.tabWidth).toMatchObject({ default: 7, appDefault: 4 });
    expect(answer.setup.settings.rampAngle).toMatchObject({ default: 3, appDefault: 5 });
    await runCommand("step_add", { type: "contour", shapeIds: [0] }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ tabWidth: 7, rampAngle: 3 });
  });

  it("no longer says every long outline gets at least three tabs", async () => {
    const text = JSON.stringify(await runCommand("step_settings", {}, app()));
    expect(text).not.toMatch(/long enough gets at least three/);
    expect(text).toMatch(/room for only two gets two/);
  });

  it("says in the contour's settings where the tabs, the first lap and the ramps come from", async () => {
    const answer = (await runCommand("step_settings", { type: "contour" }, app())) as Answer;
    const [contour] = answer.types;
    expect(contour.setupUsed).toMatch(/tabWidth, tabSpacing and tabThickness/);
    expect(contour.setupUsed).toMatch(/first laps run this far off the finished wall/);
    expect(contour.setupUsed).toMatch(/on the line has none/);
    expect(contour.setupUsed).toMatch(/tied to a model, only the parts .* right through/);
    expect(contour.setupUsed).toMatch(/rampAngle.*V-bit goes straight down/);
    expect(contour.settings.tabs).toMatch(/tabWidth/);
  });

  it("says a chamfer's tip clearance is its own and that it goes straight down", async () => {
    const [chamfer] = ((await runCommand("step_settings", { type: "chamfer" }, app())) as Answer).types;
    expect(chamfer.settings.tipClearance).toMatch(/Default 0\.2/);
    expect(chamfer.setupUsed).toMatch(/straight down/);
    expect(chamfer.setupUsed).toMatch(/tipClearance/);
  });
});

describe("a step's setup through the commands", () => {
  it("is the app's defaults on a new step, and shown in the answer", async () => {
    const host = app();
    const added = (await runCommand("step_add", { type: "contour", shapeIds: [0] }, host)) as { step: { setup: typeof DEFAULT_SETUP } };
    expect(added.step.setup).toEqual(DEFAULT_SETUP);
  });

  it("step_add sets some of it, and the rest stays", async () => {
    const host = app();
    await runCommand("step_add", { type: "contour", shapeIds: [0], setup: { tabWidth: 6, rampAngle: 0 } }, host);
    expect(host.now().project.steps[0].setup).toEqual({ ...DEFAULT_SETUP, tabWidth: 6, rampAngle: 0 });
  });

  it("step_update lands in the project, and null puts the defaults back", async () => {
    const host = app();
    const { step } = (await runCommand("step_add", { type: "contour", shapeIds: [0] }, host)) as { step: { id: string } };
    const answer = (await runCommand("step_update", { id: step.id, setup: { tabSpacing: 25, tabThickness: 2, finishAllowance: 0.3 } }, host)) as { step: { setup: typeof DEFAULT_SETUP } };
    expect(host.now().project.steps[0].setup).toEqual({ ...DEFAULT_SETUP, tabSpacing: 25, tabThickness: 2, finishAllowance: 0.3 });
    expect(answer.step.setup.tabSpacing).toBe(25);
    await runCommand("step_update", { id: step.id, setup: { rampAngle: 12 } }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ rampAngle: 12, tabSpacing: 25 });
    await runCommand("step_update", { id: step.id, setup: null }, host);
    expect(host.now().project.steps[0].setup).toEqual(DEFAULT_SETUP);
  });

  it("uses the project's setup for a step that has none of its own", async () => {
    const host = app();
    const { step } = (await runCommand("step_add", { type: "contour", shapeIds: [0] }, host)) as { step: { id: string } };
    await host.apply({ type: "updateStep", id: step.id, update: ({ setup: _own, ...rest }) => rest });
    await runCommand("step_update", { id: step.id, setup: { rampAngle: 9 } }, host);
    expect(host.now().project.steps[0].setup).toEqual({ ...host.now().project.setup, rampAngle: 9 });
  });

  const bad: [string, Record<string, unknown>][] = [
    ["a ramp over 45", { rampAngle: 60 }],
    ["a negative ramp", { rampAngle: -1 }],
    ["a finishing allowance over 1", { finishAllowance: 2 }],
    ["a tab width under 0.5", { tabWidth: 0.1 }],
    ["a tab spacing over 1000", { tabSpacing: 5000 }],
    ["a tab thickness over 20", { tabThickness: 30 }],
    ["text for a number", { rampAngle: "steep" }],
    ["a name that is no setting", { tipClearance: 0.2 }],
    ["a word for the switch by material", { rampByMaterial: "yes" }],
    ["a number for the switch by material", { rampByMaterial: 1 }],
    ["null for the switch by material", { rampByMaterial: null }],
    ["a word for the helix", { helix: "yes" }],
    ["a number for the helix", { helix: 1 }],
    ["null for the helix", { helix: null }],
  ];
  for (const [what, setup] of bad) {
    it(`refuses ${what} and leaves the step as it was`, async () => {
      const host = app();
      const { step } = (await runCommand("step_add", { type: "contour", shapeIds: [0] }, host)) as { step: { id: string } };
      const before = host.now().project.steps[0];
      expect(await refused(host, "step_update", { id: step.id, setup })).not.toBeNull();
      expect(host.now().project.steps[0]).toEqual(before);
      expect(await refused(host, "step_add", { type: "contour", shapeIds: [0], setup })).not.toBeNull();
      expect(host.now().project.steps.length).toBe(1);
    });
  }

  it("refuses a setup for a step done by hand", async () => {
    const host = app();
    await runCommand("step_add", { type: "flat", shapeIds: [0] }, host);
    const inlay = host.now().project.steps[0].id;
    await runCommand("step_add", { type: "glue", forInlay: inlay }, host);
    const glue = host.now().project.steps[1].id;
    expect(await refused(host, "step_update", { id: glue, setup: { rampAngle: 3 } })).toMatch(/no setup settings/);
  });

  it("refuses a plunge height above the travel height, as the panel holds it", async () => {
    const host = app();
    const why = await refused(host, "step_add", { type: "contour", shapeIds: [0], setup: { safeHeight: 3, plungeClearance: 4 } });
    expect(why).toMatch(/plungeClearance.*safeHeight/);
    expect(host.now().project.steps.length).toBe(0);
  });
});

describe("ramps by material through the commands", () => {
  it("step_settings names the switch, on for a new step", async () => {
    const answer = (await runCommand("step_settings", {}, app())) as { setup: { settings: Record<string, { default: unknown; appDefault: unknown; what: string }> } };
    expect(answer.setup.settings.rampByMaterial).toMatchObject({ default: true, appDefault: true });
    expect(answer.setup.settings.rampByMaterial.what).toMatch(/material it cuts/);
    expect(answer.setup.settings.rampAngle.what).toMatch(/no angle of its own/);
  });

  it("step_update turns it off and on, and the rest stays", async () => {
    const host = app();
    const { step } = (await runCommand("step_add", { type: "contour", shapeIds: [0], setup: { rampAngle: 4 } }, host)) as { step: { id: string } };
    await runCommand("step_update", { id: step.id, setup: { rampByMaterial: false } }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ rampByMaterial: false, rampAngle: 4 });
    await runCommand("step_update", { id: step.id, setup: { rampByMaterial: true } }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ rampByMaterial: true, rampAngle: 4 });
  });

  it("project_get says what each file of a step ramps at, and in what", async () => {
    const host = app();
    await runCommand("step_add", { type: "flat", shapeIds: [0], setup: { rampAngle: 4 } }, host);
    const id = host.now().project.steps[0].id;
    await host.apply({ type: "updateStep", id, update: (s) => ({ ...s, material: "brass" }) });
    await host.apply({ type: "updateProject", update: (p: Project) => ({ ...p, rampAngles: { brass: 2, hardwood: 8 } }) });
    type Got = { steps: { id: string; ramps: { file: string; material: string; angle: number }[] }[] };
    const ramps = async () => ((await runCommand("project_get", {}, host)) as Got).steps.find((s) => s.id === id)!.ramps;
    const on = await ramps();
    expect(on.map((r) => [r.material, r.angle])).toEqual([["hardwood", 8], ["brass", 2]]);
    await runCommand("step_update", { id, setup: { rampByMaterial: false } }, host);
    expect((await ramps()).map((r) => r.angle)).toEqual([4, 4]);
  });

  it("step_add takes the switch off", async () => {
    const host = app();
    await runCommand("step_add", { type: "pocket", shapeIds: [0], setup: { rampByMaterial: false } }, host);
    expect(host.now().project.steps[0].setup).toMatchObject({ rampByMaterial: false });
  });

  it("project_get gives a facing over a plug the plug's angle, and a step done by hand no ramps", async () => {
    const host = app();
    await runCommand("step_add", { type: "flat", shapeIds: [0] }, host);
    const inlay = host.now().project.steps[0].id;
    await host.apply({ type: "updateStep", id: inlay, update: (s) => ({ ...s, material: "brass" }) });
    await host.apply({ type: "updateProject", update: (p: Project) => ({ ...p, rampAngles: { brass: 2, hardwood: 8 } }) });
    await runCommand("step_add", { type: "facing", shapeIds: [0], task: { above: 2 } }, host);
    await runCommand("step_add", { type: "glue", forInlay: inlay }, host);
    type Got = { steps: { type: string; ramps?: { material: string; angle: number }[] }[] };
    const steps = ((await runCommand("project_get", {}, host)) as Got).steps;
    expect(steps.find((s) => s.type === "facing")!.ramps).toEqual([expect.objectContaining({ material: "brass", angle: 2 })]);
    expect(steps.find((s) => s.type === "glue")!.ramps).toBeUndefined();
  });
});

describe("the helix in a step's setup", () => {
  it("step_settings names it, off by default", async () => {
    const answer = (await runCommand("step_settings", {}, app())) as Answer;
    expect(answer.setup.settings.helix).toMatchObject({ unit: "true or false", default: false, appDefault: false });
    expect(answer.setup.settings.helix.what).toMatch(/helix/);
    const types = Object.fromEntries(answer.types.map((t) => [t.type, t.setupUsed]));
    for (const type of ["pocket", "vcarve", "flat", "facing"]) expect(types[type], type).toMatch(/helix/);
    expect(types.contour).toMatch(/helix does not touch a contour/);
    expect(types.chamfer).toMatch(/helix/);
  });

  it("a new step has none written, step_add and step_update set it, and off leaves it out again", async () => {
    const host = app();
    const added = (await runCommand("step_add", { type: "pocket", shapeIds: [0] }, host)) as { step: { id: string; setup: Record<string, unknown> } };
    expect("helix" in added.step.setup).toBe(false);
    await runCommand("step_update", { id: added.step.id, setup: { helix: true } }, host);
    expect(host.now().project.steps[0].setup?.helix).toBe(true);
    type Got = { steps: { id: string; setup: { helix?: boolean } }[] };
    expect(((await runCommand("project_get", {}, host)) as Got).steps[0].setup.helix).toBe(true);
    await runCommand("step_update", { id: added.step.id, setup: { helix: false } }, host);
    expect(host.now().project.steps[0].setup).toEqual(DEFAULT_SETUP);
    const on = await runCommand("step_add", { type: "pocket", shapeIds: [0], setup: { helix: true } }, host);
    expect(on).toBeDefined();
    expect(host.now().project.steps[1].setup?.helix).toBe(true);
  });
});

describe("which steps the helix is for", () => {
  it("is for the steps that clear an area, and the answer says plainly where it does nothing", async () => {
    for (const type of ["pocket", "vcarve", "flat", "facing"]) expect(helixApplies(type), type).toBe(true);
    for (const type of ["contour", "chamfer", "drill", "glue", "saw"]) expect(helixApplies(type), type).toBe(false);
    const answer = (await runCommand("step_settings", {}, app())) as Answer;
    const used = Object.fromEntries(answer.types.map((t) => [t.type, t.setupUsed]));
    expect(used.drill).toMatch(/helix do not touch/);
    expect(answer.setup.settings.helix.what).toMatch(/new steps only/);
    expect(answer.setup.settings.helix.what).toMatch(/100 turns/);
    expect(answer.setup.settings.helix.what).toMatch(/does nothing with it/);
  });

  it("is accepted, and does nothing, on a contour, as a ramp angle is on a chamfer", async () => {
    const host = app();
    await runCommand("step_add", { type: "contour", shapeIds: [0], setup: { helix: true } }, host);
    expect(host.now().project.steps[0].setup?.helix).toBe(true);
  });
});
