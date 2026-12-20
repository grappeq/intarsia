import { describe, expect, it } from "vitest";
import type { Project } from "../core/types";
import { allShapesOf, shapesOf, undersideOf } from "./features";
import { bottomShapes, plate, pocket, project, topShapes, turn } from "./testParts";
import { createUndersideKeeper, projectForFaces, topFound, turnCounts, undersideAsked, undersideHeld, UNDERSIDE_FAILED, withUndersideFor, withUndersideFound, withUndersideTrimmed, withUndersideWritten } from "./undersides";
import { withUndersidesKept } from "../state/undersideKept";
import type { AppState } from "../state/store";

const [top, bottom] = [topShapes(), bottomShapes()];
const turned = (shapes = top) => project([pocket("a", []), turn(), pocket("b", [])], shapes);
const states = (before: Project, next: Project) => [{ project: before }, { project: next } as AppState] as const;

describe("a turn that counts", () => {
  it("is one that is not suppressed", () => {
    expect(turnCounts([pocket("a", []), turn()])).toBe(true);
    expect(turnCounts([pocket("a", []), turn("t", { suppressed: true })])).toBe(false);
    expect(turnCounts([pocket("a", [])])).toBe(false);
    expect(turnCounts([])).toBe(false);
  });
});

describe("a part's underside is asked for when its shapes are written anew", () => {
  it("while a turn counts, or a step holds a shape of it with no turn counting; not otherwise", () => {
    const shapes = [...top, ...bottom];
    expect(undersideAsked(project([pocket("a", []), turn()], shapes))).toBe(true);
    const off = (ids: number[]) => project([pocket("a", ids), turn("t", { suppressed: true })], shapes);
    expect(undersideHeld(off([4]))).toBe(true);
    expect(undersideAsked(off([4]))).toBe(true);
    expect(undersideAsked(off([1]))).toBe(false);
    expect(undersideAsked(off([]))).toBe(false);
    expect(undersideAsked({ ...off([4]), design: null })).toBe(false);
  });
});

describe("the project the core is sent to lay a part over", () => {
  it("has the material, the parts as placed and the turns, and none of the shapes or other steps", () => {
    const p = { ...turned(), design: { ...turned().design!, regions: turned([...top, ...bottom]).design!.regions } };
    const sent = projectForFaces(p);
    expect(sent.steps.map((s) => s.id)).toEqual(["t1"]);
    expect(sent.design?.regions).toEqual([]);
    expect(sent.design?.models).toEqual(p.design.models);
    expect(sent.base.thickness).toBe(12);
    expect(projectForFaces({ ...p, design: null }).design).toBeNull();
  });
});

describe("what is found of a part with its underside", () => {
  const found = { shapes: top, notes: ["a note"], unreached: 7 };
  it("is the face first up's alone where no underside is asked", async () => {
    expect(await withUndersideFound(found, null)).toBe(found);
  });
  it("has the underside's shapes after, the notes and what is not reached the face first up's", async () => {
    const got = await withUndersideFound(found, async () => ({ shapes: bottom, notes: ["of the underside"], unreached: 99 }));
    expect(got.shapes).toEqual([...top, ...bottom]);
    expect(got.notes).toEqual(["a note"]);
    expect(got.unreached).toBe(7);
    expect(topFound(got).shapes).toEqual(top);
  });
  it("keeps the face first up's shapes and says so where the underside cannot be found", async () => {
    const got = await withUndersideFound(found, async () => {
      throw new Error("It stands higher than the material is thick.");
    });
    expect(got.shapes).toEqual(top);
    expect(got.notes).toEqual(["a note", `${UNDERSIDE_FAILED}: It stands higher than the material is thick.`]);
  });
});

describe("writing only the underside", () => {
  it("leaves the shapes of the face first up as they are, and gives the underside ids", () => {
    const p = turned();
    const design = withUndersideWritten(p.design!, 1, bottom, p.steps);
    expect(shapesOf(design, 1).map((r) => [r.id, r.outer, r.feature])).toEqual(shapesOf(p.design!, 1).map((r) => [r.id, r.outer, r.feature]));
    expect(undersideOf(design, 1).map((r) => r.id)).toEqual([3, 4, 5]);
  });
  it("is the same drawing where nothing changes", () => {
    const p = turned([...top, ...bottom]);
    expect(withUndersideWritten(p.design!, 1, bottom, p.steps)).toBe(p.design);
  });
  it("replaces the underside found for another thickness, by key, with the same ids, a step's shapes kept", () => {
    const p = project([pocket("a", [4])], [...top, ...bottom]);
    const higher = bottom.map((s) => ({ ...s, feature: { ...s.feature, floor: s.feature.floor + 3 } }));
    const design = withUndersideWritten(p.design!, 1, higher, p.steps);
    expect(undersideOf(design, 1).map((r) => [r.id, r.feature!.floor])).toEqual(bottom.map((s, i) => [i + 3, s.feature.floor + 3]));
    expect(undersideOf(design, 1).some((r) => r.feature?.lost)).toBe(false);
  });
});

describe("the underside written for a part that moved meanwhile", () => {
  const p = turned();
  it("is carried to where the part lies now", () => {
    const moved: Project = { ...p, design: { ...p.design!, models: [plate({ at: [13, 7] })] } };
    const written = withUndersideFor(moved, p.id, plate(), bottom)!;
    const [first] = undersideOf(written.design!, 1);
    expect(first.outer[0]).toEqual([13, 7]);
  });
  it("is none where the part is gone, stands another way, or the project is another", () => {
    expect(withUndersideFor({ ...p, design: { ...p.design!, models: [] } }, p.id, plate(), bottom)).toBeNull();
    expect(withUndersideFor({ ...p, design: { ...p.design!, models: [plate({ up: "-z" })] } }, p.id, plate(), bottom)).toBeNull();
    expect(withUndersideFor(p, "another", plate(), bottom)).toBeNull();
  });
});

describe("the undersides of a list that has no turn that counts", () => {
  it("go with the turn, but for those a step holds, which stay as they are", () => {
    const withTurn = project([pocket("a", []), turn(), pocket("b", [4])], [...top, ...bottom]);
    const without: Project = { ...withTurn, steps: withTurn.steps.filter((s) => s.id !== "t1") };
    const trimmed = withUndersideTrimmed(without);
    expect(undersideOf(trimmed.design!, 1).map((r) => r.id)).toEqual([4]);
    expect(undersideOf(trimmed.design!, 1)[0].feature?.lost).toBeUndefined();
    expect(shapesOf(trimmed.design!, 1)).toHaveLength(3);
  });
  it("are left where a turn counts, and a project with none to take out is the same project", () => {
    const withTurn = project([turn()], [...top, ...bottom]);
    expect(withUndersideTrimmed(withTurn)).toBe(withTurn);
    const plain = project([pocket("a", [])], top);
    expect(withUndersideTrimmed(plain)).toBe(plain);
    expect(withUndersideTrimmed({ ...plain, design: null })).toEqual({ ...plain, design: null });
  });
  it("go in the same change that takes the turn away, and not on loading, opening or undoing", () => {
    const withTurn = project([pocket("a", []), turn()], [...top, ...bottom]);
    const switchedOff: Project = { ...withTurn, steps: withTurn.steps.map((s) => (s.id === "t1" ? { ...s, suppressed: true } : s)) };
    const [before, next] = states(withTurn, switchedOff);
    const kept = withUndersidesKept(before, next, { type: "updateStep" });
    expect(undersideOf(kept.project.design!, 1)).toEqual([]);
    expect(shapesOf(kept.project.design!, 1)).toHaveLength(3);
    for (const type of ["loaded", "openProject", "undoDrawing", "redoDrawing"]) expect(withUndersidesKept(before, next, { type }).project).toBe(switchedOff);
    // Another change, with the turn still counting, or the same project: nothing.
    const [b2, n2] = states(withTurn, { ...withTurn, name: "other" });
    expect(withUndersidesKept(b2, n2, { type: "updateStep" }).project).toBe(n2.project);
    expect(withUndersidesKept(before, before as AppState, { type: "updateStep" })).toBe(before);
  });
});

describe("the keeper of undersides", () => {
  const setup = (found = bottom, fail = false) => {
    const asked: Project[] = [];
    const keeper = createUndersideKeeper(async (_model, p) => {
      asked.push(p);
      if (fail) throw new Error("no");
      return found;
    });
    let current: Project;
    const apply = (update: (p: Project) => Project) => void (current = update(current));
    const look = async (p: Project) => {
      current = p;
      await Promise.all(keeper(p, apply));
      return current;
    };
    return { asked, look, keeper };
  };

  it("finds and writes the underside once a turn comes to count in a list with a part", async () => {
    const { asked, look } = setup();
    const written = await look(turned());
    expect(asked).toHaveLength(1);
    expect(undersideOf(written.design!, 1)).toHaveLength(3);
    // Written: not asked again.
    await look(written);
    expect(asked).toHaveLength(1);
  });

  it("asks nothing for a list with no turn that counts, a turn and no part, or no drawing", async () => {
    const { asked, look } = setup();
    await look(project([pocket("a", [])], top));
    await look({ ...turned(), design: { ...turned().design!, models: [] } });
    await look({ ...turned(), design: null });
    await look(project([turn("t", { suppressed: true })], top));
    expect(asked).toHaveLength(0);
  });

  it("asks nothing of a part that has its underside, whatever the stock's thickness: the store carries the heights", async () => {
    const opened = turned([...top, ...bottom]);
    const { asked, look } = setup();
    await look(opened);
    const written = await look({ ...opened, base: { ...opened.base, thickness: 15 } });
    expect(asked).toHaveLength(0);
    expect(undersideOf(written.design!, 1).map((r) => r.feature!.floor)).toEqual(bottom.map((s) => s.feature.floor));
  });

  it("does not write what was found for another thickness than the stock's now, and asks again for the new one", async () => {
    const p = turned();
    const answers: ((shapes: typeof bottom) => void)[] = [];
    const keeper = createUndersideKeeper(() => new Promise((resolve) => answers.push(resolve)));
    let current: Project = p;
    const apply = (update: (p: Project) => Project) => void (current = update(current));
    const first = keeper(p, apply);
    current = { ...p, base: { ...p.base, thickness: 15 } };
    const second = keeper(current, apply);
    expect(answers).toHaveLength(2);
    answers[0](bottom);
    await Promise.all(first);
    expect(undersideOf(current.design!, 1)).toEqual([]);
    answers[1](bottom.map((s) => ({ ...s, feature: { ...s.feature, floor: s.feature.floor + 3 } })));
    await Promise.all(second);
    expect(undersideOf(current.design!, 1).map((r) => r.feature!.floor)).toEqual(bottom.map((s) => s.feature.floor + 3));
  });

  it("says once, to the part's card, that the underside could not be found", async () => {
    const said: string[] = [];
    const keeper = createUndersideKeeper(async () => Promise.reject(new Error("The core is gone.")), (_model, note) => said.push(note));
    const p = turned();
    await Promise.all(keeper(p, () => undefined));
    await Promise.all(keeper(p, () => undefined));
    expect(said).toEqual([`${UNDERSIDE_FAILED}: The core is gone.`]);
  });

  it("writes what came for a part that was lifted meanwhile as carried to where it lies now", async () => {
    const p = turned();
    let answer!: (shapes: typeof bottom) => void;
    const keeper = createUndersideKeeper(() => new Promise((resolve) => (answer = resolve)));
    let current: Project = p;
    const waiting = keeper(p, (update) => void (current = update(current)));
    current = { ...p, design: { ...p.design!, models: [plate({ lift: 1 })] } };
    answer(bottom);
    await Promise.all(waiting);
    expect(undersideOf(current.design!, 1).map((r) => r.feature!.floor)).toEqual(bottom.map((s) => s.feature.floor - 1));
  });

  it("does not ask again for what failed, until told that a file was brought", async () => {
    const { asked, look, keeper } = setup(bottom, true);
    const p = turned();
    await look(p);
    await look(p);
    expect(asked).toHaveLength(1);
    keeper.again();
    await look(p);
    expect(asked).toHaveLength(2);
  });

  it("does not ask again where the core found nothing", async () => {
    const { asked, look } = setup([]);
    const p = turned();
    await look(p);
    await look(p);
    expect(asked).toHaveLength(1);
  });

  it("leaves the list's shapes of the face first up as they were", async () => {
    const p = turned();
    const { look } = setup();
    const written = await look(p);
    expect(JSON.stringify(allShapesOf(written.design!, 1).slice(0, 3))).toBe(JSON.stringify(allShapesOf(p.design!, 1)));
  });
});
