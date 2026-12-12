// The ramp angle copies a project keeps, as the reducer holds them.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project, Step, ToolLists } from "../core/types";
import { DEFAULT_SETUP, SETUP_LIMITS, newProject, newStep, readSetup, mergeSetup, sameSetup, withSetupChange } from "./model";
import { initial, reducer, type AppState } from "./store";

const brassInlay: Step = { ...newStep("flat", [1], [], DEFAULT_SETUP), material: "brass" };
const base = newProject("T");
const proj = (rampAngles?: Record<string, number>, rampDefaults = false): Project => ({ ...base, base: { ...base.base, material: "oak" }, steps: [brassInlay], rampAngles, rampDefaults });
const lists = (...m: { key: string; rampAngle?: number }[]): ToolLists => ({ materials: m });
const open = (project: Project, l: ToolLists = {}): AppState => ({ ...initial, project, lists: l });
const edit = (state: AppState, l: ToolLists) => reducer(state, { type: "setTools", tools: state.tools, lists: l });

describe("a project's ramp angle copies", () => {
  it("follow the library when its angle is edited", () => {
    const after = edit(open(proj()), lists({ key: "oak", rampAngle: 8 }, { key: "brass", rampAngle: 2 }));
    expect(after.project.rampAngles).toEqual({ oak: 8, brass: 2 });
  });

  it("go when the angle is cleared in the library, and stay when the library never had one", () => {
    const had = open(proj({ oak: 8, brass: 2 }), lists({ key: "oak", rampAngle: 8 }, { key: "brass", rampAngle: 2 }));
    expect(edit(had, lists({ key: "oak", rampAngle: 8 }, { key: "brass" })).project.rampAngles).toEqual({ oak: 8 });
    const never = open(proj({ oak: 8, brass: 2 }), lists());
    expect(edit(never, lists({ key: "zinc", rampAngle: 1 })).project.rampAngles).toEqual({ oak: 8, brass: 2 });
  });

  it("are the same object and add no undo entry when nothing changes", () => {
    const state = open(proj({ oak: 8 }), lists({ key: "oak", rampAngle: 8 }));
    const after = edit(state, lists({ key: "oak", rampAngle: 8 }, { key: "zinc" }));
    expect(after.project.rampAngles).toBe(state.project.rampAngles);
    expect(after.undo).toBe(state.undo);
    expect(after.redo).toBe(state.redo);
  });

  it("stay as the file has them when it is opened, whatever the local library says", () => {
    const file = proj({ oak: 8, brass: 2 });
    const local = lists({ key: "oak", rampAngle: 6 });
    const loaded = reducer(initial, { type: "loaded", tools: [], lists: local, home: initial.home, machine: initial.machine, defaults: DEFAULT_SETUP, project: file, projects: [], folders: [] });
    expect(loaded.project.rampAngles).toEqual({ oak: 6, brass: 2 });
    const opened = reducer({ ...initial, lists: lists() }, { type: "openProject", project: file });
    expect(opened.project.rampAngles).toBe(file.rampAngles);
    expect(opened.undo).toEqual([]);
  });
});

describe("a new project and the built-in ramp angles", () => {
  it("a new project is made with them, and opened it holds the angle of each material it cuts", () => {
    expect(newProject().rampDefaults).toBe(true);
    const made = { ...newProject(), base: { thickness: 18, material: "hardwood" }, steps: [brassInlay] };
    const opened = reducer({ ...initial, lists: {} }, { type: "openProject", project: made });
    expect(opened.project.rampAngles).toEqual({ hardwood: 5, brass: 2 });
  });

  it("a project from before them opens and is cut as it was: no angle is added", () => {
    const old = proj({ oak: 8 });
    const opened = reducer({ ...initial, lists: {} }, { type: "openProject", project: old });
    expect(opened.project.rampAngles).toBe(old.rampAngles);
    expect(opened.project.rampDefaults).toBeFalsy();
    const loaded = reducer(initial, { type: "loaded", tools: [], lists: {}, home: initial.home, machine: initial.machine, defaults: DEFAULT_SETUP, project: proj(), projects: [], folders: [] });
    expect(loaded.project.rampAngles).toBeUndefined();
  });

  it("clearing the user's angle puts the built-in one back in a new project, and drops the copy in an old one", () => {
    const set = lists({ key: "oak", rampAngle: 8 }, { key: "brass", rampAngle: 3 });
    const made = edit(open(proj({ oak: 8, brass: 3 }, true), set), lists({ key: "oak" }, { key: "brass" }));
    expect(made.project.rampAngles).toEqual({ brass: 2 });
    const old = edit(open(proj({ oak: 8, brass: 3 }), set), lists({ key: "oak" }, { key: "brass" }));
    expect(old.project.rampAngles).toBeUndefined();
  });
});

describe("the stored defaults", () => {
  it("read the flag when it is a boolean, ignore junk, and default to on for an old store", () => {
    expect(readSetup(JSON.stringify({ rampByMaterial: false })).rampByMaterial).toBe(false);
    expect(readSetup(JSON.stringify({ rampByMaterial: true })).rampByMaterial).toBe(true);
    expect(readSetup(JSON.stringify({ rampByMaterial: "no" })).rampByMaterial).toBe(true);
    expect(readSetup(JSON.stringify({ rampAngle: 3 })).rampByMaterial).toBe(true);
    expect(readSetup(undefined).rampByMaterial).toBe(true);
    expect(readSetup("not json").rampByMaterial).toBe(true);
  });

  it("keep the flag out of the numeric limits", () => {
    expect(Object.keys(SETUP_LIMITS)).not.toContain("rampByMaterial");
    expect(Object.keys(SETUP_LIMITS)).toContain("rampAngle");
  });
});

describe("the helix in a setup", () => {
  it("reads as off from a setup saved before, and from anything that is not true", () => {
    expect(readSetup(JSON.stringify({ rampAngle: 3 })).helix).toBeUndefined();
    expect("helix" in readSetup(JSON.stringify({ helix: false }))).toBe(false);
    expect("helix" in readSetup(JSON.stringify({ helix: "yes" }))).toBe(false);
    expect(readSetup(JSON.stringify({ helix: true })).helix).toBe(true);
    expect(JSON.stringify(readSetup(JSON.stringify(DEFAULT_SETUP)))).toBe(JSON.stringify(DEFAULT_SETUP));
  });

  it("is kept out of what is written when off, and sameSetup counts missing as off", () => {
    const on = mergeSetup(DEFAULT_SETUP, { helix: true });
    expect(on.helix).toBe(true);
    expect(sameSetup(on, DEFAULT_SETUP)).toBe(false);
    const off = mergeSetup(on, { helix: false });
    expect("helix" in off).toBe(false);
    expect(JSON.stringify(off)).toBe(JSON.stringify(DEFAULT_SETUP));
    expect(sameSetup({ ...DEFAULT_SETUP, helix: false }, DEFAULT_SETUP)).toBe(true);
    expect(JSON.parse(JSON.stringify(readSetup(JSON.stringify(on))))).toEqual(on);
  });

  it("is not a numeric setting", () => {
    expect(Object.keys(SETUP_LIMITS)).not.toContain("helix");
    expect(() => withSetupChange(DEFAULT_SETUP, { helix: 1 })).toThrow(/true or false/);
    expect(withSetupChange(DEFAULT_SETUP, { helix: true }).helix).toBe(true);
    expect("helix" in withSetupChange({ ...DEFAULT_SETUP, helix: true }, { helix: false })).toBe(false);
  });
});
