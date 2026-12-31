import { describe, expect, it, vi } from "vitest";

const kept = vi.hoisted(() => ({ text: "" }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.resolve({ id: "p", name: "Old", steps: [], design: null, base: { thickness: 30, material: "hardwood" }, tools: [], setup: {}, machine: {} }) } }));
vi.mock("../storage/home", async (actual) => ({ ...(await actual<typeof import("../storage/home")>()), getProject: () => Promise.resolve({ id: "p", text: kept.text }), settleOpened: () => undefined }));

import type { Project } from "../core/types";
import { openedNote, openedSaid, openedSaidOf, readFrom, savedElsewhereSaid } from "./barRecounted";
import { NECK_GONE, RECOUNTED } from "./barWords";
import { newProject } from "./model";
import { neckGoneFrom } from "./neckGone";
import { initial, loadStoredProject, reducer } from "./store";

// A part 20 long along the bar.
const design = { models: [{ id: 1, at: [10, 0], size: [20, 8, 8] }] };
const held = { farEnd: "tailstock" };
const file = (version: number, base: object = held, steps: object[] = [{ task: { type: "lathe", model: 1, neck: 2 } }]) => JSON.stringify({ formatVersion: version, project: { base: { held: "axis", ...base }, steps, design } });
const lathe = (task: object, step: object = {}) => [{ ...step, task: { type: "lathe", model: 1, ...task } }];

describe("a lathe profile's neck of an older project", () => {
  it("is said gone where it was cut: a profile all round to a held far end", () => {
    for (const base of [{ farEnd: "tailstock" }, { farEnd: "chuck" }, { tailstock: true }, { inFarChuck: 10 }]) expect(neckGoneFrom(file(34, base)), JSON.stringify(base)).toBe(true);
    // The default neck was cut where none was written.
    expect(neckGoneFrom(file(34, held, lathe({})))).toBe(true);
    expect(neckGoneFrom(file(34, held, lathe({ to: 20 })))).toBe(true);
    expect(neckGoneFrom(file(35))).toBe(false);
    expect(neckGoneFrom(file(34, {}))).toBe(false);
    expect(neckGoneFrom(file(34, { tailstock: false }))).toBe(false);
    expect(neckGoneFrom(file(34, held, [{ task: { type: "part_off", neck: 2 } }]))).toBe(false);
    expect(neckGoneFrom("not a file")).toBe(false);
  });

  it("was not cut by a profile that ends before the far end, is on picked faces or is suppressed", () => {
    expect(neckGoneFrom(file(34, held, lathe({ to: 19 })))).toBe(false);
    expect(neckGoneFrom(file(34, held, lathe({ faces: { picked: [] } })))).toBe(false);
    expect(neckGoneFrom(file(34, held, lathe({}, { suppressed: true })))).toBe(false);
    expect(neckGoneFrom(file(34, held, [...lathe({ to: 19 }), ...lathe({ from: 5 })]))).toBe(true);
  });
});

describe("what is said of an older project", () => {
  it("is said once as the store opens it, after the bar's length where that is said too", async () => {
    kept.text = file(31, { inChuck: 10, tailstock: true });
    expect(openedSaidOf(kept.text)).toBe(`${RECOUNTED} ${NECK_GONE}`);
    const project = await loadStoredProject("p");
    expect(openedSaid(project)).toBe(`${RECOUNTED} ${NECK_GONE}`);
    expect(reducer(initial, { type: "openProject", project }).notice).toEqual({ kind: "info", text: `${RECOUNTED} ${NECK_GONE}` });
  });

  it("is told to an agent, and nothing where there is nothing to say", () => {
    expect(openedNote(file(34))).toEqual({ openedNote: NECK_GONE });
    expect(openedNote(file(35))).toEqual({});
  });

  it("stays beside the line of a project saved in another window", () => {
    const marked: Project = readFrom(file(34), newProject("Old"));
    expect(savedElsewhereSaid(marked)).toContain("saved from another window");
    expect(savedElsewhereSaid(marked).endsWith(NECK_GONE)).toBe(true);
    expect(savedElsewhereSaid(newProject("New"))).not.toContain(NECK_GONE);
  });
});
