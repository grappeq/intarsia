import { describe, expect, it, vi } from "vitest";

// The store is loaded for new steps alone: its client of the core starts no worker here.
vi.mock("../core/client", () => ({ core: { call: async () => [] } }));
import type { GrooveList, PlacedModel, Project, Step, Tool } from "../core/types";
import { grooveChoice, pickFree, shapesSelected } from "../state/grooveChoice";
import { newProject, newStep } from "../state/model";
import { addedGrooves, ANOTHER_KIND, choiceFor, clickGroove, createGrooveLists, grooveLines, grooveOfPick, grooveRow, whereAsked, withAllGrooves, withoutGone, type P3 } from "./grooves";

const groove = (i: number, alike = 0): GrooveList["grooves"][number] => ({ at: [10, i, 0], from: 4 + i, to: 70 - i, length: 66, width: 1, depth: 0.4, alike });
const LIST: GrooveList = { grooves: [groove(0), groove(1), groove(2), groove(3, 1)], of: [0, 1, 2, 3, 4], cannot: [], threads: [] };
const at = (i: number): P3 => LIST.grooves[i].at;

describe("a picked groove", () => {
  it("is found within half its width of where the list has it, and is gone further off", () => {
    expect(grooveOfPick(LIST, [10.3, 1, 0])).toBe(1);
    expect(grooveOfPick(LIST, [10.6, 1, 0])).toBe(-1);
    expect(grooveOfPick({ grooves: [], of: [], cannot: [], threads: [] }, at(0))).toBe(-1);
  });

  it("is of the nearest where two are near", () => {
    const wide = { ...LIST, grooves: [{ ...groove(0), width: 2 }, { ...groove(1), at: [10, 0.6, 0] as P3, width: 2 }] };
    expect(grooveOfPick(wide, [10, 0.4, 0])).toBe(1);
    expect(grooveOfPick(wide, [10, 0.2, 0])).toBe(0);
  });

  it("is added by a click and taken out by another", () => {
    expect(clickGroove(LIST, [], 1)).toEqual({ picked: [at(1)] });
    expect(clickGroove(LIST, [at(1), at(2)], 1)).toEqual({ picked: [at(2)] });
  });

  it("of another kind is refused while one is picked, and taken once none that is there is", () => {
    expect(clickGroove(LIST, [at(0)], 3)).toEqual({ refused: ANOTHER_KIND });
    expect(clickGroove(LIST, [[50, 0, 0]], 3)).toEqual({ picked: [at(3)] });
  });

  it("brings the rest of its kind", () => {
    expect(withAllGrooves(LIST, [at(1)])).toEqual([at(1), at(0), at(2)]);
    expect(withAllGrooves(LIST, [at(3)])).toEqual([at(3)]);
  });

  it("is said in the row: the least start and the greatest end, and what is gone", () => {
    expect(grooveRow(LIST, [at(2), at(1), [50, 0, 0]])).toEqual({ count: 2, gone: 1, from: 5, to: 69, deep: 0.4, wide: 1, more: 1 });
    expect(grooveRow(LIST, [])).toEqual({ count: 0, gone: 0, more: 0 });
    expect(withoutGone(LIST, [at(2), [50, 0, 0]])).toEqual([at(2)]);
  });
});

const part = { id: 1, name: "peg.stl" } as PlacedModel;
const bar = (steps: Step[] = []): Project => ({ ...newProject("Peg"), base: { thickness: 12, material: "hardwood", held: "axis" }, design: { sourceName: "", width: 60, height: 12, scale: 1, mirror: false, regions: [], models: [part] }, steps });
const mill = (id: string, kind: Tool["kind"]) => ({ id, kind }) as Tool;
const grooves = (picked: P3[], suppressed = false): Step => {
  const step = newStep("grooves", [], [], newProject("x").setup);
  return { ...step, suppressed, task: { type: "grooves", model: 1, picked, clearingToolIds: [], ridge: 0.02 } };
};

describe("the lines of a part's card", () => {
  const choice = { project: bar().id, model: 1, picked: [at(0)] };

  it("say nothing of a part with no grooves step and nothing picked", () => {
    expect(grooveLines(bar(), 1, LIST, null)).toEqual([]);
  });

  it("say what no step cuts, a line a kind, counted over the steps not suppressed", () => {
    expect(grooveLines(bar([grooves([at(0)])]), 1, LIST, null).map((l) => l.text)).toEqual(["2 grooves, 5 to 69 mm: no step cuts them", "1 groove, 7 to 67 mm: no step cuts it"]);
    expect(grooveLines(bar([grooves([at(0), at(1), at(2)], true)]), 1, LIST, null)[0].text).toBe("3 grooves, 4 to 70 mm: no step cuts them");
  });

  it("say it too while a groove is picked with no step open", () => {
    const project = bar();
    expect(grooveLines(project, 1, LIST, { ...choice, project: project.id })).toHaveLength(2);
    expect(choiceFor({ ...choice, project: "other" }, project)).toBeNull();
  });
});

describe("the step the Grooves button adds", () => {
  const listOf = async () => ({ list: LIST });
  const setup = newProject("x").setup;
  const task = (made: Awaited<ReturnType<typeof addedGrooves>>) => ("step" in made && made.step.task.type === "grooves" ? made.step.task : null);

  it("is empty with nothing picked, with the only mill that can cut a groove chosen", async () => {
    const made = await addedGrooves(bar(), setup, [], [mill("b", "ball_end"), mill("d", "drill")], null, listOf);
    expect(task(made)).toMatchObject({ model: 1, picked: [], clearingToolIds: ["b"], ridge: 0.02 });
    expect(task(await addedGrooves(bar(), setup, [], [mill("b", "ball_end"), mill("v", "v_bit")], null, listOf))!.clearingToolIds).toEqual([]);
  });

  it("holds what was picked in 3D, but for what is gone", async () => {
    const project = bar();
    const made = await addedGrooves(project, setup, [], [], { project: project.id, model: 1, picked: [at(1), [50, 0, 0]] }, listOf);
    expect(task(made)!.picked).toEqual([at(1)]);
  });

  it("takes a choice none of which is there any more as nothing picked", async () => {
    const project = bar();
    const gone = { project: project.id, model: 1, picked: [[50, 0, 0] as P3] };
    expect(task(await addedGrooves(project, setup, [], [], gone, listOf))!.picked).toEqual([]);
    expect(await addedGrooves(project, setup, [], [], gone, async () => ({ list: { grooves: [], of: [], cannot: [], threads: [] } }))).toEqual({ refused: 'No groove was found on "peg.stl".' });
  });

  it("is dropped where another project is open by the time the list has come", async () => {
    let open = "a";
    expect(await whereAsked("a", () => open, Promise.resolve(1))).toBe(1);
    const late = whereAsked("a", () => open, Promise.resolve(1));
    open = "b";
    expect(await late).toBeNull();
  });

  it("is not added for a part with no groove, and is for one the core refuses", async () => {
    const none = await addedGrooves(bar(), setup, [], [], null, async () => ({ list: { grooves: [], of: [], cannot: [], threads: [] } }));
    expect(none).toEqual({ refused: 'No groove was found on "peg.stl".' });
    expect(task(await addedGrooves(bar(), setup, [], [], null, async () => ({ refused: "gaps" })))).not.toBeNull();
  });

  it("is refused with the material on the bed", async () => {
    const onBed = { ...bar(), base: { thickness: 12, material: "hardwood" } } as Project;
    expect(await addedGrooves(onBed, setup, [], [], null, listOf)).toHaveProperty("refused");
  });
});

describe("grooves picked with no step open and selected shapes", () => {
  const choice = { project: "p", model: 1, picked: [at(0)] };

  it("are one selection: picking a groove lets the shapes go", () => {
    const letGo = vi.fn();
    pickFree(choice, 0, letGo);
    expect(letGo).not.toHaveBeenCalled();
    pickFree(choice, 2, letGo);
    expect(letGo).toHaveBeenCalledOnce();
    expect(grooveChoice.get()).toBe(choice);
  });

  it("are one selection: selecting shapes lets the grooves go, and letting shapes go does not", () => {
    grooveChoice.set(choice);
    shapesSelected(0);
    expect(grooveChoice.get()).toBe(choice);
    shapesSelected(1);
    expect(grooveChoice.get()).toBeNull();
  });
});

describe("the lists kept of the parts", () => {
  it("are asked for once for a part as it is placed, and keep a refusal", async () => {
    let asked = 0;
    const lists = createGrooveLists(async (_, model) => {
      asked++;
      if (model.id === 2) throw new Error("gaps");
      return LIST;
    });
    const project = bar();
    await Promise.all([lists.ask(project, part), lists.ask(project, part)]);
    await lists.ask({ ...project, steps: [grooves([])] }, part);
    expect(asked).toBe(1);
    expect(lists.get(project, part)).toEqual({ list: LIST });
    expect(await lists.ask(project, { ...part, id: 2 })).toEqual({ refused: "gaps" });
    lists.lookAgain();
    expect(lists.get(project, { ...part, id: 2 })).toBeUndefined();
  });
});
