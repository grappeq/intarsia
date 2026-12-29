// The panel of a turn on the 4th axis at a slant, rendered to text: no window and no core are needed for that.
import { describe, expect, it, vi } from "vitest";

const seen = vi.hoisted(() => ({ project: undefined as unknown, sides: [] as unknown[] }));

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")), work: () => Promise.reject(new Error("no core in a test")), cancel: () => undefined } }));
vi.mock("../state/store", () => ({ useApp: () => ({ project: seen.project }), useDispatch: () => () => undefined }));
vi.mock("../state/useStepSides", () => ({ useStepSides: () => seen.sides }));
vi.mock("../state/useMaterialHeld", () => ({ useMaterialHeld: () => undefined, useAxisEdit: () => () => null }));

import { renderToStaticMarkup } from "react-dom/server";
import type { Step, TurnStep } from "../core/types";
import { newProject } from "../state/model";
import { turnSolidChoice } from "../state/solidView";
import { AxisTurnPanel } from "./AxisTurnPanel";

const step = { id: "t", name: "Turn 1", regionIds: [], task: { type: "turn", to: 30 } } as unknown as Step & { task: TurnStep & { to: number } };

/** The panel of a turn to 30° of a bar 200 long; `size` is what the core has said of the bar there, or nothing yet. */
function panel(bar: "rectangular" | "round", size: [number, number, number] | null, models: unknown[] = []): string {
  const made = newProject();
  seen.project = { ...made, base: { ...made.base, held: "axis", bar, thickness: bar === "round" ? 50 : 40 }, design: { sourceName: "", width: 200, height: bar === "round" ? 50 : 60, scale: 1, mirror: false, regions: [], layers: [], models }, steps: [step] };
  seen.sides = size ? [{ stepId: "t", angle: 30, face: null, size }] : [];
  return renderToStaticMarkup(<AxisTurnPanel step={step} />);
}

const fact = (html: string, label: string) => new RegExp(`<dt>${label}</dt><dd>([^<]*)</dd>`).exec(html)?.[1];

describe("the panel of a turn at a slant", () => {
  it("has the four quarter chips with none pressed", () => {
    const chips = panel("rectangular", null).match(/<button class="chip axis-angle"[^>]*>/g)!;
    expect(chips).toHaveLength(4);
    for (const chip of chips) expect(chip).toContain('aria-pressed="false"');
  });

  it("says between which faces the bar is up", () => {
    expect(fact(panel("rectangular", null), "Up")).toBe("between the face first up and the back face");
  });

  it("says no size before the core has answered, and the core's once it has", () => {
    expect(fact(panel("rectangular", null), "As it lies")).toBeUndefined();
    expect(fact(panel("rectangular", [200, 71.9615, 64.641]), "As it lies")).toBe("200 long, 72 wide, 64.6 tall");
    expect(fact(panel("round", [200, 50, 50]), "As it lies")).toBe("200 long, 50 across");
  });
});

describe("bringing a face up from the panel", () => {
  it("has no button to press first, only a line, while 3D is there", () => {
    turnSolidChoice.set("t", true);
    const html = panel("round", null, [{ id: 1 }]);
    expect(html).toContain("Click a face of the part in 3D.");
    expect(html).not.toContain("Show in 3D");
    expect(html).not.toContain("Pick a face");
  });

  it("offers 3D again where it was switched off for this turn, not for another", () => {
    turnSolidChoice.set("t", false);
    expect(panel("round", null, [{ id: 1 }])).toContain("Show in 3D");
    turnSolidChoice.set("another", false);
    expect(panel("round", null, [{ id: 1 }])).not.toContain("Show in 3D");
  });

  it("says nothing of faces with no part", () => {
    expect(panel("round", null)).not.toContain("Bring a face up");
  });
});

