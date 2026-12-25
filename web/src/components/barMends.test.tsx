// The mends of the 4th axis's panels, rendered to text: no window and no core are needed for that. Made-up jaw.
import { describe, expect, it, vi } from "vitest";

const seen = vi.hoisted(() => ({ project: undefined as unknown, jaws: null as unknown }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));
vi.mock("../state/store", () => ({ useApp: () => ({ project: seen.project, machine: (seen.project as { machine: unknown }).machine }), useDispatch: () => () => undefined }));
vi.mock("../state/useJawsOnBar", () => ({ useJawsOnBar: () => (seen.jaws ? { now: seen.jaws, byFace: {} } : null) }));
vi.mock("../state/useMaterialHeld", () => ({ useMaterialHeld: () => undefined, useAxisEdit: () => () => null }));

import { renderToStaticMarkup } from "react-dom/server";
import type { MachineAxis, Project } from "../core/types";
import { newProject } from "../state/model";
import { AxisSettings } from "./AxisSettings";
import { BarBelow } from "./BarFields";

const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };
const said = {
  heldOn: "tip",
  faces: ["tip", "inner"],
  startsOn: "tip",
  readings: [32, 46, 64],
  checked: false,
  tickedFor: { jaws, heldOn: "tip", bar: { diameter: 20 }, at: 10 },
  mostIn: null,
  rangeWarning: null,
  chuck: [{ from: 0, to: 8, radius: 16.8 }, { from: 8, to: 15, radius: 23.5 }, { from: 15, to: 20, radius: 32.4 }, { from: 20, to: null, radius: 40 }],
  secondChuck: null,
};

function project(axis: MachineAxis, base: Partial<Project["base"]> = {}): Project {
  const made = newProject();
  return {
    ...made,
    machine: { ...made.machine, axis },
    base: { ...made.base, held: "axis", bar: "round", thickness: 20, inChuck: 20, inFarChuck: 20, tailstock: true, ...base },
    design: { sourceName: "", width: 120, height: 20, scale: 1, mirror: false, regions: [], layers: [] },
  };
}

const panel = (made: Project, jawsSaid: unknown = null): string => {
  seen.project = made;
  seen.jaws = jawsSaid;
  return renderToStaticMarkup(<BarBelow />);
};

describe("the bar's panel", () => {
  it("says what no longer fits the machine after the far end changed, with the button that puts it right", () => {
    const html = panel(project({ jaws, farEnd: "tailstock" }), said);
    expect(html).toContain("20 mm are in a second chuck");
    expect(html).toContain("Clear it: the bar stays 120 mm long");
    expect(panel(project({ jaws: "none", farEnd: "tailstock" }))).toContain("Clear it: the bar stays 120 mm long");
    expect(panel(project({ jaws, farEnd: "chuck" }), said)).not.toContain("second chuck, and the machine");
  });

  it("has a field for what the second chuck holds with the chucks said to have no jaws, and says what is free", () => {
    const html = panel(project({ jaws: "none", farEnd: "chuck" }));
    expect(html).toMatch(/In the second chuck&#x27;s jaws.*value="20"/);
    expect(html).toContain("80 mm free between the chucks");
    expect(panel(project({ jaws: "none", farEnd: "tailstock" }, { inFarChuck: undefined }))).not.toContain("In the second chuck&#x27;s jaws");
  });

  it("writes no size beside the picture that nobody typed", () => {
    const html = panel(project({ jaws, farEnd: "chuck" }, { inChuck: undefined, inFarChuck: undefined }), said);
    expect(html).not.toContain("between the tips");
    expect(panel(project({ jaws, farEnd: "chuck" }), said)).toContain("80 between the tips");
  });

  it("makes nothing of an answer for another face: no button, the number and the tick off", () => {
    const made = project({ jaws, farEnd: "chuck" }, { inChuck: 12, inFarChuck: 12, heldOn: "inner" });
    const html = panel(made, said);
    expect(html).not.toContain("Put it so");
    expect(html).toMatch(/inputMode="decimal"[^>]*disabled=""/);
    expect(html).toMatch(/type="checkbox"[^>]*disabled=""/);
    expect(panel({ ...made, base: { ...made.base, heldOn: undefined } }, said)).toContain("Put it so: the bar becomes 136 mm long");
  });

  it("says the number between the chucks is missing where only the second chuck's stretch is not said", () => {
    expect(panel(project({ jaws, farEnd: "chuck" }, { inFarChuck: undefined }), said)).toContain("The material between the chucks is not said");
  });

  it("says why where readings ticked before no longer count", () => {
    const ticked = { jawsChecked: { readings: [32, 46, 64], of: { jaws, heldOn: "tip" as const, at: 10, bar: { diameter: 20 } } } };
    expect(panel(project({ jaws, farEnd: "chuck" }, ticked), { ...said, tickedFor: { ...said.tickedFor, at: 9 } })).toContain("The tick was for another jaw, face or bar");
    // An agent's readings of this very jaw, face and bar that the core does not count: the line says which way they are off.
    const small = { jawsChecked: { ...ticked.jawsChecked, readings: [27, 46, 64] } };
    const html = panel(project({ jaws, farEnd: "chuck" }, small), said);
    expect(html).toContain("The ticked readings are too small for this face");
    expect(html).not.toContain("another jaw");
    expect(panel(project({ jaws, farEnd: "chuck" }), said)).toContain("Not ticked: no file for this bar.");
  });

  it("draws the line of what is swept from the core's radii, the chuck's body with them", () => {
    const html = panel(project({ jaws, farEnd: "tailstock" }, { inFarChuck: undefined }), said);
    expect(html).toContain("L-34 -40");
  });
});

describe("the settings' fields", () => {
  const settings = (axis: MachineAxis): string => {
    seen.project = project(axis);
    return renderToStaticMarkup(<AxisSettings />);
  };

  it("say their units, on the jaw's steps and the housing's sides too", () => {
    const html = settings({ jaws });
    for (const unit of ["mm wide", "mm out", "mm left", "mm right"]) expect(html).toContain(`<span class="unit">${unit}</span>`);
  });

  it("have hints of one short sentence", () => {
    const html = settings({ jaws });
    const hints = [...html.matchAll(/<td class="set-what">(.*?)<\/td>/g)].map((m) => m[1].replace(/<button.*?<\/button>|<span class="axis-[^"]*"[^>]*>.*?<\/span>|<[^>]+>/g, "").trim());
    for (const hint of hints) expect(hint).not.toMatch(/\. .*\./);
    for (const hint of hints) expect(hint.length).toBeLessThanOrEqual(80);
  });
});
