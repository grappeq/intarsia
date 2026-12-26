// The machine as the browser keeps it: one stored before the measured defaults keeps the sizes it was read by, by the same rule as a
// project file, which the real core is asked for where the page's copy of it is built (`npm run wasm`).

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import type { MachineAxis, Project } from "../core/types";
import { beforeDefaults, DEFAULTS_VERSION } from "./machineAxis";
import { DEFAULT_MACHINE, newProject, readMachine, saveMachine, storedMachine } from "./model";

type Files = { readFileSync(path: URL): Uint8Array; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);

/** As a page before the mark stored it. */
const old = (axis?: object) => JSON.stringify({ ...DEFAULT_MACHINE, ...(axis ? { axis } : {}) });

describe("a machine stored before the measured defaults", () => {
  it("keeps the numbers it cut by, shown as typed: no jaw, the tips at 44 and the tailstock 70", () => {
    expect(readMachine(old({ chuckDiameter: 66 })).axis).toEqual({ chuckDiameter: 66, jaws: "none", jawsFace: 44, tailstockDiameter: 70 });
  });

  it("keeps what it typed of those", () => {
    const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }], thick: 10 };
    expect(readMachine(old({ jaws, jawsFace: 41 })).axis).toEqual({ jaws, jawsFace: 41, tailstockDiameter: 70 });
    expect(readMachine(old({ farChuckDiameter: 66, tailstockDiameter: 55 })).axis).toEqual({ farChuckDiameter: 66, tailstockDiameter: 55, jaws: "none", jawsFace: 44 });
  });

  it("takes the defaults where it cut nothing on the axis", () => {
    expect("axis" in readMachine(old())).toBe(false);
    expect(readMachine(old({ clearance: 3 })).axis).toEqual({ clearance: 3 });
    expect(readMachine(old({ chuckDiameter: null, clearance: 3 })).axis).toEqual({ clearance: 3 });
  });
});

describe("a machine stored with the axis's height, which is asked no more", () => {
  it.each<[object, object | undefined]>([
    [{ axisBelowTop: 80 }, undefined],
    [{ axisBelowTop: 80, backY: -20 }, { backY: -20 }],
  ])("loads, and is stored again without it: %j", (axis, left) => {
    const read = readMachine(old(axis));
    expect(read.axis).toEqual(left);
    expect(storedMachine(read)).not.toContain("axisBelowTop");
  });
});

describe("a machine stored with the travel in Z or the collet over the bed, which are asked no more", () => {
  const without = { ...DEFAULT_MACHINE, holderDiameter: 19 };

  it.each<object>([
    { travelZ: 130 },
    { holderAboveBed: 160 },
    { travelZ: 100, holderAboveBed: 160 },
    { travelZ: -1, holderAboveBed: 1e9 },
    { travelZ: "tall", holderAboveBed: null },
    { travelZ: {}, holderAboveBed: [] },
  ])("is read as the machine without them, and is not stored with them: %j", (gone) => {
    const read = readMachine(JSON.stringify({ ...without, ...gone }));
    expect(read).toEqual(readMachine(JSON.stringify(without)));
    expect(storedMachine(read)).not.toMatch(/travelZ|holderAboveBed/);
  });
});

describe("a machine stored now", () => {
  it("is read as it is, however often it goes round", () => {
    const axis: MachineAxis = { chuckDiameter: 66, clearance: 3 };
    const machine = { ...DEFAULT_MACHINE, axis };
    const stored = storedMachine(machine);
    expect(JSON.parse(stored).axisDefaults).toBe(DEFAULTS_VERSION);
    expect(readMachine(stored)).toEqual(machine);
    // The mark is the store's alone: no project carries it, and it is written again after a change.
    expect("axisDefaults" in readMachine(stored)).toBe(false);
    expect(readMachine(storedMachine(readMachine(stored)))).toEqual(machine);
  });

  it("reloads as it was with a sweep alone typed, through the write the page's store makes", () => {
    const machine = { ...DEFAULT_MACHINE, axis: { chuckDiameter: 66 } };
    const kept: Record<string, string> = {};
    saveMachine((key, value) => (kept[key] = value), machine);
    // A write with no mark of the defaults would come back with the jaws said to be none.
    expect(readMachine(kept.machine)).toEqual(machine);
  });

  it("is written by the store through that write alone", () => {
    const store = new TextDecoder().decode(readFileSync(new URL("./store.tsx", import.meta.url)));
    expect(store).toContain("saveMachine(db.putSetting, state.machine)");
    expect(store).not.toContain('putSetting("machine"');
  });

  it("holds an old machine's numbers once it is written again", () => {
    const read = readMachine(old({ chuckDiameter: 66 }));
    expect(readMachine(storedMachine(read))).toEqual(read);
  });
});

describe.skipIf(!existsSync(wasmFile))("the page's rule beside the core's for a project file", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });

  const migrated = (axis: object) => {
    const project: Project = { ...newProject(), machine: { ...DEFAULT_MACHINE, axis: axis as MachineAxis } };
    const file = JSON.parse(wasm.projectToFile(JSON.stringify(project)));
    // The file has moved on since the version that brought the measured defaults.
    expect(file.formatVersion).toBeGreaterThanOrEqual(DEFAULTS_VERSION);
    file.formatVersion = DEFAULTS_VERSION - 1;
    file.project.machine.axis = axis;
    return (JSON.parse(wasm.projectFromFile(JSON.stringify(file))) as Project).machine.axis;
  };

  it.each<object>([{ travelZ: 100, holderAboveBed: 160 }, { travelZ: "tall", holderAboveBed: -1 }])("opens a file that holds %j without them, and saves none", (gone) => {
    const file = JSON.parse(wasm.projectToFile(JSON.stringify(newProject())));
    Object.assign(file.project.machine, gone);
    const opened = JSON.parse(wasm.projectFromFile(JSON.stringify(file))) as Project;
    expect(JSON.stringify(opened.machine)).not.toMatch(/travelZ|holderAboveBed/);
    expect(wasm.projectToFile(JSON.stringify(opened))).not.toMatch(/travelZ|holderAboveBed/);
  });

  const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }], thick: 10 };
  const was = { jawsFace: 44, tailstockDiameter: 70 };
  it.each<[object, object]>([
    [{ clearance: 3 }, { clearance: 3 }],
    [{ chuckDiameter: 66, clearance: 3 }, { chuckDiameter: 66, clearance: 3, jaws: "none", ...was }],
    [{ farChuckDiameter: 66 }, { farChuckDiameter: 66, jaws: "none", ...was }],
    [{ jaws }, { jaws, ...was }],
    [{ jaws: "none" }, { jaws: "none", ...was }],
    [{ jaws, jawsFace: 41, tailstockDiameter: 55 }, { jaws, jawsFace: 41, tailstockDiameter: 55 }],
    [{ chuckDiameter: 66, jawsFace: 39.4 }, { chuckDiameter: 66, jaws: "none", ...was, jawsFace: 39.4 }],
    [{ jawsFace: 41 }, { jawsFace: 41 }],
    [{ chuckDiameter: null, clearance: 3 }, { chuckDiameter: null, clearance: 3 }],
  ])("is the same for %j", (axis, filled) => {
    expect(readMachine(old(axis)).axis).toEqual(migrated(axis));
    expect(beforeDefaults(axis)).toEqual(filled);
  });
});
