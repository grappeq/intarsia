import { describe, expect, it } from "vitest";
import type { LatheStep, PickedFace, Project, Step, Task } from "../core/types";
import { defaultInlay, stepSummary } from "../state/model";
import { alike, alikeFaces, alikeFacesWords, alikeToAddCount, lastPicked, withAllAlike } from "./alikeFaces";
import { barFaces, cutChanged, faceHit, faceLooks, faceOfPick, facesWords, holdingInFront, LOOKS_ALONG, measured, toggledFace, turnWords, type BarFace, type FacePicking } from "./latheFaces";
import type { PartFace } from "./reader";
import { shapesToSay } from "./turnedParts";
import { stretchForPart } from "./turningNew";
import { unreachedKey } from "./unreached";

/** A flat strip 10 long along X, 2 across, at height `z` and `y` to the side, as two triangles. */
const strip = (y: number, z: number): number[] => [0, y, z, 10, y, z, 10, y + 2, z, 0, y, z, 10, y + 2, z, 0, y + 2, z];
/** An end face: across the bar, so it looks along it. */
const end = [0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 1, 0, 0, 1, 1, 0, 0, 1];
const file = new Float32Array([...strip(-1, 5), ...strip(-1, -5), ...end]);
const face = (first: number, more: Partial<PartFace> = {}): PartFace => ({ kind: "plane", first, count: 2, reversed: false, area: 20, meets: [], ...more });
const list = [face(0), face(2), face(4, { area: 1 })];
const faces = barFaces({ faces: list, file, mesh: file, at: [3, 0, 0], axis: [0, 0] });
const [top, bottom] = faces;

describe("the faces of a part, to be picked", () => {
  it("are measured as the core measures them: the area of the run and its middle by area, in the file's axes", () => {
    expect(measured(file, 0, 2)).toEqual({ area: 20, middle: [5, 0, 5] });
    expect(top.pick).toEqual({ first: 0, count: 2, area: 20, middle: [5, 0, 5] });
    // Set elsewhere in the stock, the entry is the same: the distance from the axis is not.
    const off = barFaces({ faces: list, file, mesh: file, at: [3, 0, 2], axis: [0, 0] });
    expect(off[0].pick).toEqual(top.pick);
    expect([off[0].off, off[1].off]).toEqual([7, 3]);
  });

  it("say which look along the bar, and none where the mesh is another", () => {
    expect(faces.map((one) => one.along)).toEqual([false, false, true]);
    expect(barFaces({ faces: list, file, mesh: file.slice(9), at: [0, 0, 0], axis: [0, 0] })).toEqual([]);
  });

  it("are found by an entry only as the core would take it", () => {
    expect(faceOfPick(faces, bottom.pick)).toBe(1);
    expect(faceOfPick(faces, { ...bottom.pick, area: 20.02 })).toBe(1);
    expect(faceOfPick(faces, { ...bottom.pick, area: 21 })).toBe(-1);
    expect(faceOfPick(faces, { ...bottom.pick, middle: [5, 0, -4.9] })).toBe(-1);
    expect(faceOfPick(faces, { ...bottom.pick, count: 3 })).toBe(-1);
  });

  it("are added by a click and taken away by another", () => {
    const one = toggledFace(faces, [], top.pick);
    const two = toggledFace(faces, one, bottom.pick);
    expect(two).toEqual([top.pick, bottom.pick]);
    expect(toggledFace(faces, two, top.pick)).toEqual([bottom.pick]);
  });

  it("of the part's file as it was before go with the next click, which picks a face anew", () => {
    const before = [top.pick, bottom.pick].map((pick) => ({ ...pick, area: pick.area * 2 }));
    expect(toggledFace(faces, before, top.pick)).toEqual([top.pick]);
    expect(toggledFace(faces, [before[0], bottom.pick], top.pick)).toEqual([bottom.pick, top.pick]);
    expect(toggledFace(faces, [before[0], bottom.pick], bottom.pick)).toEqual([]);
  });

  it("are counted by what they are", () => {
    const curved = { ...bottom, kind: "cylinder" as const };
    expect(facesWords(faces, [])).toBe("Click faces on the part");
    expect(facesWords(faces, [top.pick])).toBe("1 flat face");
    expect(facesWords([top, curved], [top.pick, curved.pick])).toBe("1 flat face, 1 curved face");
    expect(facesWords(faces, [{ ...top.pick, area: 40 }])).toBe("1 face");
    expect(facesWords(null, [top.pick, bottom.pick])).toBe("2 faces");
  });

  it("under the pointer are one to pick, or say why not, and light as picked and pointed at", () => {
    const picking: FacePicking = { model: 1, faces, why: null, picked: [top.pick] };
    expect(faceHit(picking, 1, 3)).toEqual({ face: 1 });
    expect(faceHit(picking, 1, 4)).toEqual({ reason: LOOKS_ALONG });
    expect(faceHit(picking, 2, 3)).toBeNull();
    expect(faceHit({ ...picking, faces: null, why: "none" }, 1, 3)).toEqual({ reason: "none" });
    expect([...faceLooks(picking, 1, 6, 1)]).toEqual([1, 1, 2, 2, 0, 0]);
    expect([...faceLooks(picking, 2, 6, 1)]).toEqual([0, 0, 0, 0, 0, 0]);
  });
});

describe("alike faces", () => {
  const like = (more: Partial<BarFace>, first: number): BarFace => ({ ...top, ...more, pick: { ...top.pick, first } });
  const all = [top, like({ off: 5.005 }, 2), like({ off: 5.02 }, 4), like({ surface: 21 }, 6), like({ kind: "cylinder" }, 8), like({ radius: 1 }, 10), like({ reversed: true }, 12), like({ along: true }, 14)];

  it("are of the same surface, size and distance from the axis, within 0.01 mm", () => {
    expect(all.map((one) => alike(top, one))).toEqual([true, true, false, false, false, false, false, true]);
    expect(alikeFaces(all, 0)).toEqual([0, 1]);
  });

  it("are added after the one picked last, none twice", () => {
    expect(withAllAlike(all, [all[4].pick, top.pick])).toEqual([all[4].pick, top.pick, all[1].pick]);
    expect(lastPicked(all, [top.pick, { ...all[3].pick, area: 99 }])).toBe(0);
    const whole: PickedFace[] = [all[1].pick, top.pick];
    expect(withAllAlike(all, whole)).toBe(whole);
    expect(withAllAlike(all, [])).toEqual([]);
  });

  it("are counted as those not yet picked, and the button says how many", () => {
    expect(alikeToAddCount(all, [all[4].pick, top.pick])).toBe(1);
    expect(alikeToAddCount(all, [all[1].pick, top.pick])).toBe(0);
    expect(alikeToAddCount(all, [])).toBe(0);
    expect(alikeFacesWords(3)).toEqual({ label: "+ 3 alike", title: "Add the 3 other faces like the one picked last" });
    expect(alikeFacesWords(1).title).toBe("Add the 1 other face like the one picked last");
  });
});

describe("a lathe profile on picked faces", () => {
  const task = defaultInlay("lathe") as LatheStep;

  it("starts along the bar with none picked and the finer ridge, and gives both back", () => {
    expect(cutChanged(task, false)).toEqual({});
    const on = { ...task, ...cutChanged(task, true) };
    expect(on.faces).toEqual({ moves: "along", picked: [] });
    expect(on.ridge).toBe(0.005);
    expect(cutChanged(on, true)).toEqual({});
    const off = { ...on, ...cutChanged(on, false) };
    expect(off.faces).toBeUndefined();
    expect(off.ridge).toBe(0.02);
    expect(JSON.parse(JSON.stringify(off))).toEqual(task);
  });

  it("leaves a ridge that was typed", () => {
    expect(cutChanged({ ridge: 0.05 }, true)).not.toHaveProperty("ridge");
    expect(cutChanged({ ridge: 0.05, faces: { moves: "along", picked: [] } }, false)).not.toHaveProperty("ridge");
  });

  it("says in the list how many faces it cuts", () => {
    const said = (inlay: Partial<LatheStep>) => stepSummary({ id: "s", name: "s", material: "hardwood", regionIds: [], task: { ...task, ...inlay } } as Step);
    expect(said({})).toBe("Lathe profile");
    expect(said({ faces: { moves: "along", picked: [] } })).toBe("No faces picked");
    expect(said({ faces: { moves: "along", picked: [top.pick] } })).toBe("1 face");
    expect(said({ faces: { moves: "along", picked: [top.pick, bottom.pick] } })).toBe("2 faces");
  });

  it("has none picked once it is given another part", () => {
    const before: Task = { ...task, model: 1, faces: { moves: "round", picked: [top.pick] } };
    expect(stretchForPart(before, { ...before, model: 2 }, { model: 2 })).toMatchObject({ faces: { moves: "round", picked: [] } });
    expect(stretchForPart(before, { ...before, model: 2 }, { model: 2, faces: {} })).toMatchObject({ faces: { picked: [top.pick] } });
  });

  it("says how far the bar turns, of a made file alone", () => {
    expect(turnWords(undefined)).toBe("–");
    expect(turnWords([0])).toBe("held still");
    expect(turnWords([59.96])).toBe("60°");
    expect(turnWords([0, 60, 30])).toBe("60°, at 3 places");
    expect(turnWords([360])).toBe("all the way round");
  });

  it("is kept apart, for what no side reaches, by which faces it has", () => {
    const model = { id: 1, fingerprint: "a", name: "p", up: "+z" as const, at: [0, 0] as [number, number], size: [10, 2, 10] as [number, number, number] };
    const project = (picked: PickedFace[]) =>
      ({ id: "p", base: { held: "axis", thickness: 12 }, design: { width: 20, height: 12, scale: 1, mirror: false }, steps: [{ id: "s", task: { ...task, model: 1, faces: { moves: "along", picked } } }] }) as unknown as Project;
    expect(unreachedKey(project([top.pick]), model)).not.toBe(unreachedKey(project([bottom.pick]), model));
  });

  it("takes no stretch of its part as turned", () => {
    const region = { id: 7, outer: [[1, 1], [9, 1], [9, 3], [1, 3]], holes: [], feature: { model: 1, kind: "surface" } };
    const part = { model: 1, shapes: [{ shape: 7, kind: "surface", verdict: "inPart" }] } as unknown as Parameters<typeof shapesToSay>[1];
    const said = (faced: boolean) => {
      const step = { id: "s", name: "s", task: { ...task, model: 1, ...(faced ? { faces: { moves: "along", picked: [top.pick] } } : {}) } };
      const project = { base: { held: "axis" }, design: { regions: [region], models: [{ id: 1, at: [0, 0], size: [10, 4, 4] }] }, steps: [step] } as unknown as Project;
      return shapesToSay({ steps: [{ stepId: "s", countsAsCut: true }], files: [] } as unknown as Parameters<typeof shapesToSay>[0], part, project);
    };
    expect(said(false)).toHaveLength(0);
    expect(said(true)).toHaveLength(1);
  });
});

describe("what holds the bar, in front of the part", () => {
  it("takes the pointer only while drawn and only where it is the nearer", () => {
    expect(holdingInFront(true, 5, 10)).toBe(true);
    expect(holdingInFront(false, 5, 10)).toBe(false);
    expect(holdingInFront(true, 15, 10)).toBe(false);
    expect(holdingInFront(true, undefined, 10)).toBe(false);
  });
});
