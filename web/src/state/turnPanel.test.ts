import { describe, expect, it } from "vitest";
import type { Step, StepSide, TurnStep } from "../core/types";
import { FIRST_LIE, afterArrow, changeOfTask, frontOf, lieAfter, upOf } from "../model/lie";
import { DEFAULT_ORIGIN } from "./origin";
import { arrowFields, asItLayFields, endsLine, fieldsOf, lieAfterStep, lieAtIndex, lieBefore, lieWouldBe, movesWords, newTurn, newTurnName, panelFacts, sizeNow, visitAfter, withFields } from "./turnPanel";

const turn = (id: string, task: Pick<TurnStep, "about" | "angle" | "moves"> = { about: "y", angle: 180 }, extra: Partial<Step> = {}): Step & { task: TurnStep } =>
  ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...task }, ...extra }) as Step & { task: TurnStep };
const pocket = (id: string): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "pocket" } }) as unknown as Step;

describe("the name of a new turn", () => {
  it("is Turn 1, then the first number no step has", () => {
    expect(newTurnName([])).toBe("Turn 1");
    expect(newTurnName([turn("a")])).toBe("Turn 1");
    expect(newTurnName([{ ...turn("a"), name: "Turn 1" }])).toBe("Turn 2");
    expect(newTurnName([{ ...turn("a"), name: "Turn 1" }, { ...turn("b"), name: "Turn 3" }])).toBe("Turn 2");
    // An old project's turns keep their names and are no reason for a number.
    expect(newTurnName([{ ...turn("a"), name: "Turn over" }, { ...turn("b"), name: "Turn over 2" }])).toBe("Turn 1");
  });

  it("makes a turn over about Y, which the panel opens on, with the material given", () => {
    const made = newTurn([], "softwood");
    expect(made).toMatchObject({ name: "Turn 1", material: "softwood", regionIds: [], task: { type: "turn", about: "y", angle: 180 } });
    expect(newTurn([made]).name).toBe("Turn 2");
    expect(newTurn([{ ...made, name: "Turn 1" }]).name).toBe("Turn 2");
  });
});

describe("how the material lies before and after a turn step", () => {
  const list = [pocket("p"), turn("t1", { about: "x", angle: 270 }), pocket("q"), turn("t2", { about: "z", angle: 90 }), turn("t3", { about: "y", angle: 180 })];

  it("is the first lie where no turn is above", () => {
    expect(lieBefore(list, "p")).toEqual(FIRST_LIE);
    expect(lieBefore(list, "t1")).toEqual(FIRST_LIE);
    expect(lieBefore(list, "nobody")).toEqual(FIRST_LIE);
  });

  it("carries every turn above it", () => {
    expect(upOf(lieBefore(list, "q"))).toBe("front");
    expect(lieBefore(list, "t2")).toEqual(lieAfter(FIRST_LIE, { about: "x", angle: 270 }));
    expect(lieAtIndex(list, 4)).toEqual(lieAfter(lieAfter(FIRST_LIE, { about: "x", angle: 270 }), { about: "z", angle: 90 }));
    expect(lieAtIndex(list, 0)).toEqual(FIRST_LIE);
    expect(lieAtIndex(list, 99)).toEqual(lieAtIndex(list, 5));
  });

  it("does not count a turn that is suppressed", () => {
    const off = list.map((s) => (s.id === "t1" ? { ...s, suppressed: true } : s));
    expect(lieBefore(off, "q")).toEqual(FIRST_LIE);
    expect(lieAfterStep(FIRST_LIE, off[1] as Step & { task: TurnStep })).toEqual(FIRST_LIE);
    expect(upOf(lieAfterStep(FIRST_LIE, list[1] as Step & { task: TurnStep }))).toBe("front");
  });

  it("draws a turn that is suppressed where it would take the material, and lists only that it is done by hand", () => {
    const off = { ...list[1], suppressed: true } as Step & { task: TurnStep };
    expect(upOf(lieWouldBe(FIRST_LIE, off))).toBe("front");
    expect(upOf(lieWouldBe(FIRST_LIE, list[1] as Step & { task: TurnStep }))).toBe("front");
    const facts = panelFacts(DEFAULT_ORIGIN, [110, 70, 10], FIRST_LIE, true);
    expect(facts).toEqual([{ label: "Done", text: "by hand, with no file" }]);
  });
});

describe("what an arrow writes", () => {
  it("is the fewest moves to the lie the arrow makes, from the lie the step has", () => {
    // From the first lie, tip away is one move about X.
    expect(arrowFields(FIRST_LIE, FIRST_LIE, "tipAway")).toEqual({ about: "x", angle: 270 });
    // A turn over about Y, then spin left: two moves, the face brought up first.
    const over = lieAfter(FIRST_LIE, { about: "y", angle: 180 });
    expect(arrowFields(FIRST_LIE, over, "spinLeft")).toEqual({ moves: [{ about: "y", angle: 180 }, { about: "z", angle: 90 }] });
  });

  it("comes to the lie that is shown after the click, whatever the lie before the step", () => {
    const before = lieAfter(FIRST_LIE, { about: "x", angle: 270 });
    let now = before;
    let fields = fieldsOf({ type: "turn", about: "z", angle: 90 } as TurnStep);
    for (const arrow of ["tipAway", "spinRight", "rollLeft", "tipToward", "spinLeft", "rollRight"] as const) {
      const wanted = afterArrow(now, arrow);
      fields = arrowFields(before, now, arrow);
      now = lieAfter(before, fields);
      expect(now).toEqual(wanted);
    }
    expect(upOf(now)).toBeDefined();
    expect(frontOf(now)).toBeDefined();
  });

  it("writes a turn of no change as the quarter spin left and right again, and keeps what a visit changes", () => {
    expect(asItLayFields()).toEqual({ moves: [{ about: "z", angle: 90 }, { about: "z", angle: 270 }] });
    expect(changeOfTask({ ...asItLayFields() })).toEqual(FIRST_LIE);
    const step = turn("t");
    expect(withFields(step, { about: "x", angle: 90 }).task).toEqual({ type: "turn", about: "x", angle: 90 });
    expect(withFields(pocket("p"), { about: "x", angle: 90 })).toEqual(pocket("p"));
    const fields = fieldsOf(step.task);
    expect(fields).toEqual({ about: "y", angle: 180 });
    expect(visitAfter([], fields)).toEqual([{ about: "y", angle: 180 }]);
    expect(visitAfter(visitAfter([], fields), { moves: [{ about: "z", angle: 90 }] })).toHaveLength(2);
    expect(fieldsOf({ type: "turn", moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] } as TurnStep)).toEqual({ moves: [{ about: "x", angle: 270 }, { about: "z", angle: 90 }] });
  });
});

describe("what the panel says", () => {
  const side = (extra: Partial<StepSide>): StepSide => ({ stepId: "t", side: 2, sideName: "side 2", face: "front", stretch: 1, lie: null, rotation: [], ...extra });

  it("says the core's words and nothing before it has answered", () => {
    expect(endsLine(undefined)).toBeNull();
    expect(endsLine(side({}))).toBeNull();
    expect(endsLine(side({ ends: "Up: the front edge. At the front: the face first underneath." }))).toBe("Up: the front edge. At the front: the face first underneath.");
    expect(movesWords(undefined)).toEqual([]);
    expect(movesWords(side({ moves: [{ about: "x", angle: 270, words: "Tip it away: the front edge comes up." }] }))).toEqual(["Tip it away: the front edge comes up."]);
  });

  it("takes the size from the core, else works it out from the first lie's", () => {
    const stood = lieAfter(FIRST_LIE, { about: "x", angle: 270 });
    expect(sizeNow(side({ size: [110, 10, 70] }), stood, [110, 70, 10])).toEqual([110, 10, 70]);
    expect(sizeNow(undefined, stood, [110, 70, 10])).toEqual([110, 10, 70]);
  });

  it("lists the facts: tall with an edge up, thick otherwise, the depths only with Z0 on the top face", () => {
    const stood = lieAfter(FIRST_LIE, { about: "x", angle: 270 });
    const facts = panelFacts(DEFAULT_ORIGIN, [110, 10, 70], stood);
    expect(facts.map((f) => f.label)).toEqual(["Done", "As it lies", "Origin after it", "Depths after it"]);
    expect(facts[0].text).toBe("by hand, with no file");
    expect(facts[1].text).toBe("110 wide, 10 deep, 70 mm tall");
    expect(facts[2].text).toBe("bottom left, top face, on the material as it then lies");
    expect(facts[3].text).toBe("count on the material being 70 mm tall");
    const flat = panelFacts(DEFAULT_ORIGIN, [110, 70, 10], FIRST_LIE);
    expect(flat[1].text).toBe("110 wide, 70 deep, 10 mm thick");
    expect(flat[3].text).toBe("count on the material being 10 mm thick");
    const bed = panelFacts({ ...DEFAULT_ORIGIN, z: "bed" }, [110, 10, 70], stood);
    expect(bed.map((f) => f.label)).toEqual(["Done", "As it lies", "Origin after it"]);
  });
});
