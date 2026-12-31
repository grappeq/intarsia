// What the card of a step's file says of the list, on made-up lists: when it is known at all, and in what words.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: {} }));

import { cleanStatus } from "../components/fileStatus";
import type { Project, SimProblem, StockTimeline } from "../core/types";
import { initial, reducer } from "./store";
import { aloneOnly, cardSays, listChecks, listFindings, listSays, saysOfFile, type ListSays } from "./listSays";

const rapid = (line: number): SimProblem => ({ line, message: "A rapid move goes through the stock.", kind: "rapid" });
const shank = (line: number): SimProblem => ({ line, message: "The shank meets material.", kind: "shank" as SimProblem["kind"] });
const freed = "One piece is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm on its board: it is loose once cut and can be thrown by the tool.";

const project = { steps: [{ id: "a", task: { type: "pocket" } }, { id: "b", task: { type: "pocket" } }] } as unknown as Project;
const result = {
  steps: [{ stepId: "b", suppressed: false, problems: [rapid(1)], errors: [], warnings: ["Something of how it went.", freed] }],
  parts: [{ stepId: "b", built: null, problems: [], errors: ["No plug."], checks: [freed] }],
} as unknown as StockTimeline;
const timeline = { project, result };
const known = (more: Partial<Extract<ListSays, { known: true }>>): ListSays => ({ known: true, problems: [], errors: [], checks: [], ...more });

describe("what the list says of a step's file", () => {
  it("is the step's own entry for the pocket, with all its warnings", () => {
    expect(listSays(timeline, project, "b", "pocket")).toEqual(known({ problems: [rapid(1)], checks: ["Something of how it went.", freed] }));
  });

  it("is the plug's entry for the plug", () => {
    expect(listSays(timeline, project, "b", "plug")).toEqual(known({ errors: ["No plug."], checks: [freed] }));
  });

  it("is unknown with no stock worked out, one of another project, or no entry for the step", () => {
    const unknown = { known: false };
    expect(listSays(null, project, "b", "pocket")).toEqual(unknown);
    expect(listSays({ project, result: null }, project, "b", "pocket")).toEqual(unknown);
    expect(listSays(timeline, { ...project }, "b", "pocket")).toEqual(unknown);
    expect(listSays(timeline, project, "a", "pocket")).toEqual(unknown);
    expect(listSays(timeline, project, "a", "plug")).toEqual(unknown);
    const left = { project, result: { ...result, steps: [{ ...result.steps[0], suppressed: true }] } };
    expect(listSays(left, project, "b", "pocket")).toEqual(unknown);
  });
});

describe("the card's alert of the list", () => {
  it("is silent where the list is unknown, clean, or finds no more than the file's own simulation", () => {
    expect(listFindings({ known: false }, [])).toBeNull();
    expect(listFindings(known({}), [])).toBeNull();
    expect(listFindings(known({ problems: [rapid(900), shank(901)] }), [shank(2), rapid(1)])).toBeNull();
  });

  it("counts the rapid moves in one line and says each other message once, with no line numbers", () => {
    expect(listFindings(known({ problems: [rapid(1), rapid(2), shank(3), shank(4)] }), [])).toEqual(["2 rapid moves through material", "The shank meets material."]);
    expect(listFindings(known({ problems: [rapid(1)] }), [])).toEqual(["1 rapid move through material"]);
  });

  it("shows where there is more of a message than the file's own, or an error", () => {
    expect(listFindings(known({ problems: [rapid(1), rapid(2)] }), [rapid(1)])).toEqual(["2 rapid moves through material"]);
    expect(listFindings(known({ errors: ["It cannot be done."] }), [])).toEqual(["It cannot be done."]);
  });

  it("adds the list's checks to the file's", () => {
    expect(listChecks(["a"], known({ checks: ["b"] }))).toEqual(["a", "b"]);
    expect(listChecks(undefined, { known: false })).toEqual([]);
  });

  it("are of a cut right through the list's alone where it says it too, with the parts' names", () => {
    const named = 'The part "a.step" is cut free, about 3 by 2 mm, with its middle at X 1 Y 1 mm: it is loose once cut and can be thrown by the tool.';
    const held = (more: string) => `The bar is cut through: the second chuck alone holds the piece from 50 mm from the jaws' tips on${more}, and nothing drives that piece.`;
    expect(listChecks([freed, "a"], known({ checks: [named] }))).toEqual(["a", named]);
    expect(listChecks([held("")], known({ checks: [held(', with "a.step" in it')] }))).toEqual([held(', with "a.step" in it')]);
    // One is no other, and what the file alone finds stays where the list does not say it.
    expect(listChecks([freed], known({ checks: [held("")] }))).toEqual([freed, held("")]);
    expect(listChecks([held("")], { known: false })).toEqual([held("")]);
  });
});

describe("a clean file of a step simulated alone", () => {
  it("is said to be so only for a pocket with a step standing before it and no list", () => {
    const unknown: ListSays = { known: false };
    expect(aloneOnly(unknown, project, "b", "pocket")).toBe(true);
    expect(aloneOnly(unknown, project, "a", "pocket")).toBe(false);
    expect(aloneOnly(unknown, project, "b", "plug")).toBe(false);
    expect(aloneOnly(known({}), project, "b", "pocket")).toBe(false);
    const suppressed = { steps: [{ ...project.steps[0], suppressed: true }, project.steps[1]] } as unknown as Project;
    expect(aloneOnly(unknown, suppressed, "b", "pocket")).toBe(false);
  });

  it("says so in the clean line and in the line of checks", () => {
    expect(cleanStatus(0, true)).toEqual({ className: "ok", text: "Simulated without problems, this step alone." });
    expect(cleanStatus(2, true).text).toBe("▲ 2 things to check. The simulation of this step alone found no problems.");
    expect(cleanStatus(0).text).toBe("Simulated without problems.");
  });
});

describe("what a card says in all", () => {
  const own = { problems: [] as SimProblem[], checks: [], built: { warnings: [] } };

  it("has no clean line where the list finds problems, or the file's own simulation does", () => {
    const found = cardSays(known({ problems: [rapid(1)] }), own, project, "b", "pocket");
    expect(found.found).toEqual(["1 rapid move through material"]);
    expect(found.clean).toBeNull();
    expect(cardSays({ known: false }, { ...own, problems: [rapid(1)] }, project, "b", "pocket").clean).toBeNull();
  });

  it("counts the list's warnings in the clean line", () => {
    const said = cardSays(known({ checks: ["Deep at once."] }), own, project, "b", "pocket");
    expect(said.checks).toEqual(["Deep at once."]);
    expect(said.clean?.text).toBe("▲ 1 thing to check. The simulation found no problems.");
  });

  it("is still known after what was cut is recorded, which makes the project anew for the files and the list alike", () => {
    // A step tied to a part, which is what a record changes.
    const tied = { ...initial.project, steps: [{ id: "b", regionIds: [], task: { type: "pocket", fromModel: {} } }] } as unknown as Project;
    let state = reducer({ ...initial, project: tied }, { type: "setTimeline", timeline: { project: tied, result, errors: [] } });
    state = reducer(state, { type: "setOutput", output: { stepId: "b", project: tied, parts: {}, errors: [], fit: null, fitErrors: [] } });
    state = reducer(state, { type: "recordBuilt", projectId: tied.id, built: { b: {} }, stock: 18, begun: 1 });
    expect(state.project).not.toBe(tied);
    expect(listSays(state.timeline, state.output!.project, "b", "pocket").known).toBe(true);
  });
});

describe("a file shown on the stock as the list has it", () => {
  const own = { fromList: true, problems: [] as SimProblem[], checks: ["Cuts into the part."], built: { warnings: [] } };

  it("is not said to be simulated alone where the stock is not worked out", () => {
    expect(cardSays({ known: false }, { ...own, checks: [] }, project, "b", "pocket").clean?.text).toBe("Simulated without problems.");
    expect(cardSays({ known: false }, { ...own, checks: [], fromList: undefined }, project, "b", "pocket").clean?.text).toBe("Simulated without problems, this step alone.");
  });

  it("says the list's findings are its own, each once and with no second alert", () => {
    const said = cardSays({ known: false }, { ...own, problems: [rapid(3)] }, project, "b", "pocket");
    expect(said.found).toBeNull();
    expect(said.clean).toBeNull();
    expect(said.checks).toEqual(["Cuts into the part."]);
    expect(saysOfFile({ known: false }, { ...own, problems: [rapid(3)] })).toEqual({ known: true, problems: [rapid(3)], errors: [], checks: [] });
  });

  it("keeps what the stock, step by step, says where it is worked out", () => {
    const says = known({ errors: ["No."] });
    expect(saysOfFile(says, own)).toBe(says);
  });
});
