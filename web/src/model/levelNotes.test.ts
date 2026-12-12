import { describe, expect, it } from "vitest";
import { levelsNamed, sayingsByMember } from "./cuts";

const one = [{ shape: 13, key: "a", letter: "A" }, { shape: 13, key: "g", letter: "G" }, { shape: 7 }];
const two = [{ shape: 13, key: "g", letter: "G" }, { shape: 14, key: "g2", letter: "G" }];

describe("the sentences that mark the rows of levels", () => {
  it("name a level by its letter", () => {
    expect(levelsNamed("Level G is cut 18 mm deep, was 17.", one)).toEqual(["13/g"]);
    expect(levelsNamed("It clears level G (12 mm deep) first.", one)).toEqual(["13/g"]);
    expect(levelsNamed("Level GG is deeper.", one)).toEqual([]);
  });
  it("name a level of one of several outlines with the outline's id before the letter", () => {
    expect(levelsNamed("14G is cut 3 mm deep.", two)).toEqual(["14/g2"]);
    expect(levelsNamed("Level G is cut 3 mm deep.", two)).toEqual(["13/g", "14/g2"]);
  });
  it("go to the row of the level named, and a shape's as before", () => {
    const marks = sayingsByMember(["Level G is cut 18 mm deep, was 17.", "Shape 7 is cut too deep.", "Shape 13 is the part's outline.", "Shape 13: level A has nothing to cut."], one);
    expect(marks.get("13/g")).toEqual(["Level G is cut 18 mm deep, was 17.", "Shape 13 is the part's outline."]);
    expect(marks.get("13/a")).toEqual(["Shape 13 is the part's outline.", "Shape 13: level A has nothing to cut."]);
    expect(marks.get("7")).toEqual(["Shape 7 is cut too deep."]);
  });
});
