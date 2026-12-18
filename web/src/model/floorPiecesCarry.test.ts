// A floor a pocket picked whole, split by height when the part's shapes are written anew, is picked piece by piece.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, FlatArea, FoundShape, PlacedModel, Project, Ring } from "../core/types";
import { newProject, newStep } from "../state/model";
import { withFeatures } from "./features";
import { withFound } from "./rewrite";
import { tieOf, withTie } from "./tie";

const square = (x0: number, y0: number, x1: number, y1: number): Ring => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
const model: PlacedModel = { id: 1, fingerprint: "a".repeat(64), name: "plate.step", up: "+z", at: [0, 0], size: [80, 60, 12] };
const area = (key: string, x: number): FlatArea => ({ key, outer: square(x, 0, x + 5, 5), floor: 4, top: 12 });
const found = (...areas: FlatArea[]): FoundShape[] => [{ outer: square(0, 0, 80, 60), holes: [], feature: { model: 1, key: "outline", kind: "outline", floor: 0, areas } }];
const design = (...areas: FlatArea[]): Design => withFeatures({ sourceName: "", width: 200, height: 150, scale: 1, mirror: false, regions: [], models: [model] }, 1, found(...areas), []);
const pieces = ["K/p@1,1", "K/p@9,9"];
const split = found(area(pieces[0], 1), area(pieces[1], 9), area("L", 30));

function project(tie = {}): Project {
  const old = design(area("K", 1), area("L", 30));
  const id = old.regions[0].id;
  const step = withTie(newStep("pocket", [id], [], newProject().setup), tie);
  return { ...newProject(), design: old, steps: [step] };
}
const tieAfter = (p: Project) => tieOf(p.steps[0]);

describe("shapes written anew over a floor that was picked whole", () => {
  it("picks every piece, with what was typed and recorded for the floor on each", () => {
    const start = project({ levels: { "0": ["K", "L"] }, levelCuts: { "0": { K: { depth: 5 } } }, builtLevels: { "0": { K: [0, 5] } } });
    const id = String(start.design!.regions[0].id);
    const tie = tieAfter(withFound(start, model, model, split)!);
    expect(tie?.levels).toEqual({ [id]: [...pieces, "L"] });
    expect(tie?.levelCuts).toEqual({ [id]: { [pieces[0]]: { depth: 5 }, [pieces[1]]: { depth: 5 } } });
    expect(tie?.builtLevels).toEqual({ [id]: { [pieces[0]]: [0, 5], [pieces[1]]: [0, 5] } });
  });

  it("leaves a pick of a piece whose floor is whole again as it is, lost", () => {
    const start = project({ levels: { "0": ["K/p@1,1"] } });
    const after = withFound(start, model, model, found(area("K", 1), area("L", 30)))!;
    expect(tieAfter(after)?.levels).toEqual(tieAfter(start)?.levels);
  });

  it("leaves a pick of a key that is still there, and a project with nothing split, as it is", () => {
    const start = project({ levels: { "0": ["K"] } });
    const same = found(area("K", 1), area("L", 30));
    expect(withFound(start, model, model, same)).toBe(start);
    expect(tieAfter(withFound(start, model, model, found(area("K", 1))) ?? start)?.levels).toEqual({ "0": ["K"] });
  });
});
