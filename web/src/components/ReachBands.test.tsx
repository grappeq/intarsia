// The reach's switch over the flat drawing: only while the material is on the 4th axis, and off until it is switched on.

import { describe, expect, it, vi } from "vitest";

// The page's stores give no snapshot for a server: in a render to text they give the one they have.
vi.mock("react", async (original) => {
  const react = await original<typeof import("react")>();
  return { ...react, useSyncExternalStore: <T,>(hear: (on: () => void) => () => void, get: () => T) => react.useSyncExternalStore(hear, get, get) };
});
vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

const seen = vi.hoisted(() => ({ shown: false, app: null as object | null }));
vi.mock("../state/reachView", () => ({ reachView: { set: () => undefined }, useReachSwitchedOn: () => seen.shown }));
vi.mock("../state/store", async (original) => {
  const store = await original<typeof import("../state/store")>();
  return { ...store, useApp: () => ({ ...store.useApp(), ...seen.app }) };
});

import { renderToStaticMarkup } from "react-dom/server";
import { initial } from "../state/store";
import { ReachBandsLayer, ReachSwitch, ReachTold, useReach, type Reach } from "./ReachBands";
import type { Design } from "../core/types";
import { noteStepOpen } from "../state/reachBit";

const design: Design = { sourceName: "", width: 100, height: 20, scale: 1, mirror: false, regions: [] };
const stretch = (from: number, to: number, cuts: number) => ({ from, to, deepest: cuts, cuts, boundBy: "axis" as const, toTheAxis: null, why: null });
const answered = {
  on: true,
  answer: { reach: { stretches: [stretch(10, 30, 4), stretch(30, 90, 10)] }, spots: [], said: { marked: [2], line: null, detail: null }, also: [], note: null },
} as unknown as Reach;
const layer = (reach: Reach, changing = false) =>
  renderToStaticMarkup(<svg><ReachBandsLayer reach={reach} design={design} pixel={0.5} laid={null} pathOf={(id) => `M${id} 0Z`} changing={changing} /></svg>);

describe("the reach over the drawing", () => {
  it("draws the bands with their depths, the deepest left clear, and outlines the refused shape", () => {
    const out = layer(answered);
    expect([...out.matchAll(/<rect x="(\d+)" y="0" width="(\d+)" height="20"/g)].map((m) => [m[1], m[2]])).toEqual([["0", "10"], ["10", "20"], ["90", "10"]]);
    for (const label of [">no cut<", ">to 4<", ">to 10<"]) expect(out).toContain(label);
    expect(out).toContain('<path class="reach-refused" d="M2 0Z">');
  });

  it("dims the bands and says no depth where the core refuses altogether", () => {
    const stopped = { ...answered, answer: { ...answered.answer!, said: { marked: [], line: "No step is cut.", detail: null, stopped: true } } } as Reach;
    const out = layer(stopped);
    expect(out).toContain('class="reach-bands stopped"');
    expect(out).not.toContain("<text");
  });

  it("rims the refused outline, so that it shows on the fill of a selected shape", () => {
    expect(layer(answered)).toContain('<path class="reach-refused-rim" d="M2 0Z"></path><path class="reach-refused" d="M2 0Z">');
  });

  it("marks no shape while one is dragged, and draws nothing while off or unanswered", () => {
    expect(layer(answered, true)).not.toContain("reach-refused");
    expect(layer({ ...answered, on: false })).toBe("<svg></svg>");
    expect(layer({ ...answered, answer: null })).toBe("<svg></svg>");
  });
});

const draw = (held: "bed" | "axis", shown: boolean, flat = true) => {
  seen.shown = shown;
  seen.app = { activeStepId: null, project: { ...initial.project, base: { ...initial.project.base, held } } };
  function Page() {
    const reach = useReach(flat);
    return (
      <>
        <ReachSwitch reach={reach} />
        <ReachTold reach={reach} />
      </>
    );
  }
  return renderToStaticMarkup(<Page />);
};

describe("the switch Clearances over the drawing", () => {
  it("is not there for material on the bed, nor where the flat drawing is not shown", () => {
    expect(draw("bed", true)).toBe("");
    expect(draw("axis", true, false)).toBe("");
  });

  it("is off on the 4th axis until switched on, with no line", () => {
    const out = draw("axis", false);
    expect(out).toContain('aria-label="Clearances"');
    expect(out).toContain('aria-pressed="true">Off');
    expect(out).not.toContain("Open a step");
  });

  it("says a step is to be open when on", () => {
    expect(draw("axis", true)).toContain("Open a step to see how deep its bit reaches.");
  });
});

describe("the bands through Edit", () => {
  it("stay those of the step last open, named, though no step is open", () => {
    const step = { id: "s", name: "Pocket 1", regionIds: [], task: { type: "pocket", clearingToolIds: ["m"] } };
    const project = { ...initial.project, base: { ...initial.project.base, held: "axis" as const }, steps: [step], tools: [{ id: "m", name: "Six" }] };
    noteStepOpen(project.id, "s", ["m"]);
    seen.shown = true;
    seen.app = { activeStepId: null, arranging: true, project, tools: [] };
    function Page() {
      const reach = useReach(true);
      return (
        <>
          <ReachSwitch reach={reach} />
          <ReachTold reach={reach} />
        </>
      );
    }
    const out = renderToStaticMarkup(<Page />);
    expect(out).toContain("<b>Pocket 1</b>");
    expect(out).toContain("Six");
  });
});
