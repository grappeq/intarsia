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
import { BarBelow, BarSizes } from "./BarFields";

const jaws = { steps: [{ wide: 6, out: 20 }, { wide: 7, out: 12 }, { wide: 9, out: 5 }], thick: 10 };
const said = {
  heldOn: "tip",
  faces: ["tip", "inner"],
  startsOn: "tip",
  readings: [32, 46, 64],
  gripsAt: 10,
  gripped: 10,
  steps: [{ from: 0, to: 20, inner: 10, outer: 16 }],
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
    base: { ...made.base, held: "axis", bar: "round", thickness: 20, ...base },
    design: { sourceName: "", width: 120, height: 20, scale: 1, mirror: false, regions: [], layers: [] },
  };
}

const panel = (made: Project, jawsSaid: unknown = null): string => {
  seen.project = made;
  seen.jaws = jawsSaid;
  return renderToStaticMarkup(<BarBelow />);
};

/** The sizes of the bar, above its picture. */
const sizes = (made: Project): string => {
  seen.project = made;
  seen.jaws = null;
  return renderToStaticMarkup(<BarSizes design={made.design!} onDesign={() => undefined} onThickness={() => undefined} />);
};

/** The length's field as it is rendered: its name and its value. */
const lengthField = (html: string): string[] => {
  const [, label, value] = />([^<>]*\(X\))<\/label>.*?<input[^>]*value="([^"]*)"/.exec(html) ?? [];
  return [label, value];
};

describe("the bar's panel", () => {
  it("says what no longer fits the machine after the far end changed, with the button that puts it right", () => {
    const html = sizes(project({ jaws, farEnd: "tailstock" }, { farEnd: "chuck" }));
    expect(html).toContain("The bar is set up in a second chuck, and the machine has a tailstock there.");
    expect(html).toContain("Put it on the tailstock, and type the length");
    expect(sizes(project({ jaws: "none", farEnd: "tailstock" }, { farEnd: "chuck" }))).toContain("Put it on the tailstock, and type the length");
    expect(sizes(project({ jaws, farEnd: "chuck" }, { farEnd: "chuck" }))).not.toContain("and the machine has");
  });

  it("has one length, named by what holds the far end, with the chucks with jaws or without", () => {
    for (const has of [{ jaws }, { jaws: "none" as const }]) {
      expect(lengthField(sizes(project({ ...has, farEnd: "chuck" }, { farEnd: "chuck" })))).toEqual(["Between the jaws (X)", "120"]);
      expect(lengthField(sizes(project({ ...has, farEnd: "tailstock" }, { farEnd: "tailstock" })))).toEqual(["Jaws to tailstock (X)", "120"]);
      expect(lengthField(sizes(project({ ...has, farEnd: "tailstock" })))).toEqual(["Out of the jaws (X)", "120"]);
    }
  });

  it("asks a length not typed with an empty field and the core's line, and writes no size beside the picture", () => {
    const unsaid = project({ jaws, farEnd: "chuck" }, { farEnd: "chuck", lengthNotSaid: true });
    expect(lengthField(sizes(unsaid))).toEqual(["Between the jaws (X)", ""]);
    expect(panel(unsaid, said)).not.toContain("between the jaws</text>");
    expect(panel(project({ jaws, farEnd: "chuck" }, { farEnd: "chuck" }), said)).toContain("120 between the jaws</text>");
  });

  it("offers the far end held or free only where the machine leaves a choice", () => {
    expect(sizes(project({ jaws, farEnd: "tailstock" }))).toContain("On the tailstock");
    expect(sizes(project({ jaws, farEnd: "chuck" }, { farEnd: "chuck" }))).not.toContain('role="group"');
  });

  it("marks the face the bar is on, and offers to put nothing", () => {
    const made = project({ jaws, farEnd: "chuck" }, { farEnd: "chuck", heldOn: "inner" });
    const html = panel(made, said);
    expect(html).not.toContain("Put it so");
    expect(html).not.toContain('inputMode="decimal"');
    expect(html).toContain('aria-pressed="true"><span>Reversed, inner</span>');
  });

  it("draws the line of what is swept from the core's radii, the chuck's body with them", () => {
    const html = panel(project({ jaws, farEnd: "tailstock" }), said);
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
