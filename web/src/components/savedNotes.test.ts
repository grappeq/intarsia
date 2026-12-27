// The notice of a step's file saved from its menu says the file's own warnings too.

import { describe, expect, it } from "vitest";

import { savedNotes } from "./savedNotes";

const ABOVE = '"Lathe profile 1" above is not in this file, and this step was checked as if it had been cut. Run its file first.';

describe("what is said when a step's file is saved from its menu", () => {
  it("has the line of a turning step above that the file does not hold, which only the file says", () => {
    expect(savedNotes("Drilling 1", [], [`Drilling 1: ${ABOVE}`])).toEqual([ABOVE]);
  });

  it("says a warning of the list and of the file once, the list's first", () => {
    const shallow = "The drill's point is 1.2 mm long, so a hole this shallow is not drilled to full width.";
    expect(savedNotes("Drilling 1", [shallow], [`Drilling 1: ${ABOVE}`, `Drilling 1: ${shallow}`])).toEqual([shallow, ABOVE]);
  });

  it("keeps a line of the file that is not said after the step's name", () => {
    expect(savedNotes("Drilling 1", [], [ABOVE])).toEqual([ABOVE]);
  });
});
