import { describe, expect, it } from "vitest";
import { airHeavy, airMark, restMark, restPatch, rowMarks } from "./restMarks";

describe("the air rule", () => {
  it("is the core's: at least 5 minutes and at least 60 % of the cutting", () => {
    expect(airHeavy(10, 5)).toBe(false);
    expect(airHeavy(8, 5)).toBe(true);
    expect(airHeavy(8.33, 5)).toBe(true);
    expect(airHeavy(8.4, 5)).toBe(false);
    expect(airHeavy(100, 4.99)).toBe(false);
    expect(airHeavy(10, 9)).toBe(true);
    expect(airHeavy(5, 5)).toBe(true);
  });
  it("holds for no numbers, and for no feed", () => {
    expect(airHeavy(undefined, 9)).toBe(false);
    expect(airHeavy(10, undefined)).toBe(false);
    expect(airHeavy(0, 0)).toBe(false);
    expect(airHeavy(0, 6)).toBe(true);
  });
});

describe("the air mark", () => {
  it("says the minutes, with the core's sentence as its title", () => {
    const warnings = ["9 of its 10 minutes of cutting run where the material is gone already when the list gets here."];
    expect(airMark({ feedMinutes: 10.2, airMinutes: 8.6, warnings })).toEqual({ text: "9 of 10 min in the air", title: warnings[0] });
  });
  it("takes the core's sentence of a bar at a slant, where there was no material", () => {
    const said = ["25.31 of its 28.12 minutes of cutting run where there is no material when the list gets here."];
    expect(airMark({ feedMinutes: 28.12, airMinutes: 25.31, warnings: said })?.title).toBe(said[0]);
  });
  it("is not there under the rule, or without numbers", () => {
    expect(airMark({ feedMinutes: 10, airMinutes: 4, warnings: [] })).toBeNull();
    expect(airMark({ warnings: [] })).toBeNull();
  });
  it("has a title of its own when the sentence is not at hand", () => {
    expect(airMark({ feedMinutes: 10, airMinutes: 9, warnings: [] })?.title).toMatch(/material/);
  });
});

describe("the mark of what a pocket was worked out without", () => {
  const steps = [{ id: "a", name: "Pocket 6 mm" }, { id: "b", name: "B" }, { id: "c", name: "A very long name of a step, indeed" }, { id: "d", name: "D" }];
  it("names the first step, and counts the others", () => {
    expect(restMark({ restWithout: ["c", "a"], warnings: ["x worked out without them."] }, steps)).toEqual({ text: 'worked out without "Pocket 6 mm" +1', title: "x worked out without them." });
    expect(restMark({ restWithout: ["a"], warnings: [] }, steps)?.text).toBe('worked out without "Pocket 6 mm"');
  });
  it("cuts a long name with an ellipsis, and names them all in a title of its own", () => {
    const mark = restMark({ restWithout: ["c"], warnings: [] }, steps);
    expect(mark?.text).toBe('worked out without "A very long name of a s…"');
    expect(mark?.title).toContain("A very long name of a step, indeed");
  });
  it("is not there for none, or for steps no longer in the list", () => {
    expect(restMark({ warnings: [] }, steps)).toBeNull();
    expect(restMark({ restWithout: [], warnings: [] }, steps)).toBeNull();
    expect(restMark({ restWithout: ["gone"], warnings: [] }, steps)).toBeNull();
  });
  it("comes after the air mark in a step's marks", () => {
    const step = { feedMinutes: 10, airMinutes: 9, restWithout: ["a"], warnings: [], errors: [], problems: [] } as never;
    expect(rowMarks(step, steps).map((m) => m.text)).toEqual(["9 of 10 min in the air", 'worked out without "Pocket 6 mm"']);
  });
});

describe("the tick of a pocket", () => {
  it("sets rest true, and takes it away when off", () => {
    expect(restPatch(true)).toEqual({ rest: true });
    expect(restPatch(false)).toEqual({ rest: undefined });
    expect("rest" in restPatch(false)).toBe(true);
  });
});
