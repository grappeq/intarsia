import { describe, expect, it } from "vitest";
import type { Project, Step, TurnStep } from "../core/types";
import { pickViewNow } from "./pickViewNow";

const cut = { id: "b", name: "b", material: "hardwood", regionIds: [], task: { type: "contour" } } as unknown as Step;
const over = { id: "t", name: "t", material: "hardwood", regionIds: [], task: { type: "turn", about: "y", angle: 180 } as TurnStep } as unknown as Step;

describe("the view the reducer judges shapes against", () => {
  it("is of the face the list's turns bring up before the core has answered", () => {
    const project = { id: "pick-now", name: "p", steps: [over, cut], tools: [], design: null, base: { thickness: 10, material: "hardwood" } } as unknown as Project;
    expect(pickViewNow(project, "b")).toMatchObject({ side: 2, face: "bottom" });
  });
});
