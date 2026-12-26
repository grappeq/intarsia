// The fields of a finishing step, rendered to text: no window is needed for that.
import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import type { FinishOp, Tool } from "../core/types";
import { FinishFields } from "./FinishFields";

const task: FinishOp = { type: "finish", along: "x", ridge: 0.01, everything: false, toolId: "b", fromModel: { toModel: {} } };
const ball = { id: "b", name: "Ø3 Ball", kind: "ball_end", diameter: 3, shankDiameter: 6, cutting: [] } as Tool;

const panel = (over: Partial<FinishOp> = {}, chosen = true) =>
  renderToStaticMarkup(<FinishFields task={{ ...task, ...over }} ball={chosen ? ball : undefined} stepover={chosen ? 0.3458 : undefined} onChange={() => {}} onStepover={() => {}} />);

/** The value of each number field, in order, and whether it can be typed in. */
const inputs = (html: string) => [...html.matchAll(/<input[^>]*inputMode="decimal"[^>]*>/gi)].map((m) => ({ value: m[0].match(/value="([^"]*)"/)?.[1], disabled: m[0].includes("disabled") }));

describe("the cut of a finishing step", () => {
  it("has the ridge and the stepover, the way the passes run and the tick, in the mockup's words", () => {
    const html = panel();
    for (const words of ["Ridge height", "Stepover", "Each sets the other.", "The passes run, where it is gentle", "Along X", "Along Y", "Where it is steep they go round the part at even heights.", "Flat floors and upright walls too"])
      expect(html).toContain(words);
    expect(inputs(html)).toEqual([
      { value: "0.01", disabled: false },
      { value: "0.346", disabled: false },
    ]);
    expect(html).toContain("Ridges 0.01 mm high between passes 0.346 mm apart.");
    expect(html).not.toContain("wood");
  });

  it("shows no stepover with no ball end mill, and says what to choose", () => {
    const html = panel({ toolId: null }, false);
    expect(inputs(html)[1]).toEqual({ value: "", disabled: true });
    expect(html).toContain("Choose a ball end mill to see the stepover.");
  });

  it("marks the way the passes run and the tick", () => {
    const html = panel({ along: "y", everything: true });
    expect(html).toMatch(/aria-checked="true"[^>]*>(?:(?!<\/button>).)*Along Y/s);
    expect(html).toContain("checked=\"\"");
    expect(panel()).not.toContain("checked=\"\"");
  });
});
