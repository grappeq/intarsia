// The ramp angle copies a project keeps, as the reducer holds them.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project, Step, ToolLists } from "../core/types";
import { DEFAULT_SETUP, SETUP_LIMITS, newProject, newStep, readSetup } from "./model";
import { initial, reducer, type AppState } from "./store";

const brassInlay: Step = { ...newStep("flat", [1], [], DEFAULT_SETUP), material: "brass" };
const base = newProject("T");
const proj = (rampAngles?: Record<string, number>): Project => ({ ...base, base: { ...base.base, material: "oak" }, steps: [brassInlay], rampAngles });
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
