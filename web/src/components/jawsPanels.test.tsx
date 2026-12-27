// The machine's 4th-axis settings and the bar in the stepped jaws, rendered to text: no window and no core are needed for that.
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
import { BarBelow, BarSizes } from "./BarFields";

const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };

function project(axis: MachineAxis): Project {
  const made = newProject();
  return { ...made, machine: { ...made.machine, axis }, base: { ...made.base, held: "axis", bar: "round", thickness: 20, farEnd: "chuck" }, design: { sourceName: "", width: 120, height: 20, scale: 1, mirror: false, regions: [], layers: [] } };
}

const settings = (axis: MachineAxis): string => {
  seen.project = project(axis);
  return renderToStaticMarkup(<AxisSettings />);
};

describe("the settings of the 4th axis", () => {
  it("has the four groups, the limits folded, and with the chucks said to have no jaws the sweeps empty, each to be measured", () => {
    const html = settings({ jaws: "none", farEnd: "chuck" });
    for (const title of ["The module", "The chucks&#x27; jaws", "The spindle", "The back"]) expect(html).toContain(`<h4>${title}</h4>`);
    expect(html).toContain("<summary>Limits and the A axis</summary>");
    expect(html).toContain("First chuck and jaws sweep");
    expect(html).toContain("Second chuck and jaws sweep");
    // The two sweeps.
    expect(html.match(/class="axis-measure"/g)).toHaveLength(2);
    expect(html).toContain("About: The first chuck&#x27;s sweep");
    expect(html).toContain("About: The second chuck&#x27;s sweep");
    expect(html).toMatch(/aria-label="First chuck and jaws sweep"[^>]*value=""/);
    expect(html).toContain("Put back the jaws&#x27; steps");
    expect(html).toContain("The circle the chuck and its jaws sweep");
    expect(html).not.toContain("One jaw from the side");
    expect(html).not.toContain("Tailstock&#x27;s body");
  });

  it("marks only the sweep that is still missing", () => {
    const one = settings({ jaws: "none", farEnd: "chuck", chuckDiameter: 60 });
    expect(one.match(/class="axis-measure"/g)).toHaveLength(1);
    expect(one).toContain("About: The second chuck&#x27;s sweep");
    const all = settings({ jaws: "none", farEnd: "chuck", chuckDiameter: 60, farChuckDiameter: 60 });
    expect(all).not.toContain('class="axis-measure"');
  });

  it("shows every default in its field, marked with where it comes from", () => {
    const html = settings({});
    const field = (label: string, value: string) => expect(html).toMatch(new RegExp(`aria-label="${label}"[^>]*value="${value}"`));
    field("Jaws&#x27; tips from X0", "39.4");
    field("Tailstock&#x27;s body", "47");
    field("Step 1 wide", "9.2");
    field("Step 1 out", "13.4");
    field("Step 3 out", "3.3");
    field("Jaw thick across", "10");
    field("Collet across", "16");
    field("Collet&#x27;s bottom below the housing", "20");
    field("Housing to the left", "35");
    field("Housing to the right", "45");
    field("Where the back is", "-21");
    expect(html).toContain("measured on one Carvera Air");
    expect(html).toContain("Makera&#x27;s");
    expect(html).not.toContain("not measured");
    expect(html).not.toContain("Put back");
    expect(html).not.toContain("chuck and jaws sweep");
    expect(html).not.toContain('class="axis-measure"');
    expect(html).not.toContain("below the collet");
    expect(html).toContain("Defaults are the Carvera Air&#x27;s, most measured on one machine. Confirm the exact sizes on your machine.");
    expect(html).toContain("One jaw from the side");
  });

  it("has a row for each step of a typed jaw, to be put back as one, and the tailstock's body with a tailstock", () => {
    const html = settings({ jaws, jawsFace: 41 });
    expect(html).toContain("Step 1, the long one");
    expect(html).toContain("Step 3");
    expect(html).toContain("Put back the Carvera Air&#x27;s jaw");
    expect(html).toContain("Put back 39.4");
    expect(html).toContain("Remove the jaws");
    expect(html).not.toContain("chuck and jaws sweep");
    expect(html).toContain("Tailstock&#x27;s body");
    expect(html).toContain("How far the jaws travel");
  });

  it("offers to remove the default jaw as a typed one", () => {
    expect(settings({})).toContain("Remove the jaws");
  });
});

describe("the bar in the stepped jaws", () => {
  const said = {
    heldOn: "tip",
    faces: ["tip", "inner", "outer"],
    readings: [32, 46, 64],
    gripsAt: 10,
    gripped: 10,
    steps: [{ from: 0, to: 20, inner: 10, outer: 16 }],
    mostIn: null,
    rangeWarning: null,
    chuck: [{ from: 0, to: 8, radius: 16.8 }, { from: 8, to: 15, radius: 23.5 }, { from: 15, to: 20, radius: 32.4 }, { from: 20, to: null, radius: 32.4 }],
  };
  const panel = (jawsSaid: unknown) => {
    seen.project = project({ jaws, farEnd: "chuck" });
    seen.jaws = jawsSaid;
    return renderToStaticMarkup(<BarBelow />);
  };

  const sizes = () => {
    const made = project({ jaws, farEnd: "chuck" });
    seen.project = made;
    return renderToStaticMarkup(<BarSizes design={made.design!} onDesign={() => undefined} onThickness={() => undefined} />);
  };

  it("asks the material between the jaws, draws the faces, and has the caliper behind a ? with no tick", () => {
    const html = panel(said);
    expect(sizes()).toContain("Between the jaws (X)");
    expect(sizes()).toContain('value="120"');
    expect(sizes()).not.toContain("Sticks out");
    expect(html).toContain("120 between the jaws");
    for (const face of ["Usual", "Reversed, inner", "Reversed, outer"]) expect(html).toContain(face);
    expect(html).toContain("About: Where the caliper is held");
    expect(html).not.toContain('type="checkbox"');
    expect(html).not.toContain("Not ticked");
    expect(panel({ ...said, readings: null })).not.toContain("Where the caliper is held");
  });
});
