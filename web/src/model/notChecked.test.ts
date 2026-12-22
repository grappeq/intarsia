// The quiet line of what the check did not say once the material stood on an edge: its words, its two tones, and where it sits in a card.
import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { PartChecked, StockTimeline } from "../core/types";
import { sidesCache } from "../state/sidesCache";
import { sidesKey } from "../state/turn";
import { NOT_CHECKED_KEY, TONES, toneOf, unsaidRows } from "./notChecked";
import { cardOf, lineOf, partLines } from "./partCard";
import { pocket, project, topShapes, turn } from "./testParts";

describe("what the check did not say", () => {
  it("says a side cut standing on an edge was not checked, and what is left between the sides is not worked out", () => {
    const rows = unsaidRows({ notCheckedOn: [2], betweenUnsaid: "cutOnEdge" });
    expect(rows.map((row) => row.text)).toEqual(["Side 2 · Not checked against the part: cut standing on an edge", "Left between the sides: not worked out across an edge"]);
    expect(rows.map((row) => row.key)).toEqual([NOT_CHECKED_KEY, "between-unsaid"]);
  });

  it("names several sides together", () => {
    expect(unsaidRows({ notCheckedOn: [4, 2], betweenUnsaid: undefined })[0].text).toBe("Sides 2 and 4 · Not checked against the part: cut standing on an edge");
  });

  it("says nothing where the core says nothing, and never says none was found", () => {
    expect(unsaidRows({})).toEqual([]);
    expect(unsaidRows({ notCheckedOn: [], betweenUnsaid: undefined })).toEqual([]);
    for (const row of unsaidRows({ notCheckedOn: [2], betweenUnsaid: "endsOnEdge" })) expect(row.text).not.toMatch(/none|nothing|as the part has/i);
  });

  it("says on hover that the part as the edge sees it was not at hand, not that a cut on an edge goes unchecked", () => {
    expect(unsaidRows({ notCheckedOn: [2] })[0].title).toBe(
      "The part as the edge sees it was not at hand, so what side 2 cut is not held against the part: nothing was looked for there, so it is not a finding of none. The files are still given.",
    );
    const several = unsaidRows({ notCheckedOn: [4, 2] })[0].title;
    expect(several).toMatch(/so what sides 2 and 4 cut is not held against the part/);
    expect(several).not.toMatch(/standing on an edge/);
  });

  it("gives each its reason on hover, the list's end and the cut being different", () => {
    expect(unsaidRows({ betweenUnsaid: "endsOnEdge" })[0].title).toMatch(/ends with the material standing on an edge/);
    expect(unsaidRows({ betweenUnsaid: "cutOnEdge" })[0].title).toMatch(/was cut standing on an edge/);
  });
});

describe("how such a line looks", () => {
  it("is quiet by the owner's pick, for each fact: never a ▲", () => {
    expect(toneOf("notChecked")).toBe("quiet");
    expect(toneOf("between")).toBe("quiet");
    expect(unsaidRows({ notCheckedOn: [2], betweenUnsaid: "cutOnEdge" }).map((row) => row.tone)).toEqual(["quiet", "quiet"]);
    expect(Object.values(TONES)).not.toContain("check");
  });

  it("is a warning, with the ▲, where the pick is changed in the one place that holds it", () => {
    const warn = { notChecked: "check", between: "check" } as const;
    expect(toneOf("notChecked", warn)).toBe("check");
    expect(unsaidRows({ notCheckedOn: [2], betweenUnsaid: "cutOnEdge" }, warn).map((row) => row.tone)).toEqual(["check", "check"]);
    // Each fact on its own.
    expect(unsaidRows({ notCheckedOn: [2], betweenUnsaid: "cutOnEdge" }, { notChecked: "check", between: "quiet" }).map((row) => row.tone)).toEqual(["check", "quiet"]);
  });
});

describe("in a card and in the stock view's line", () => {
  const steps = [pocket("a", []), turn(), pocket("b", [])];
  const p = project(steps, topShapes());
  const checked = (extra: Partial<PartChecked>) => ({ model: 1, name: "plate.step", unchecked: null, why: null, cells: 100, end: { left: null, leftSloped: null, cutInto: null }, tied: null, drawn: null, ...extra }) as unknown as PartChecked;
  const timeline = (part: PartChecked) => ({ project: p, result: { steps: steps.map((s) => ({ stepId: s.id })), models: [part], smallest: 0.05, snapshots: [] } as unknown as StockTimeline });

  it("is a muted line in the card, and not 'every side is as the part has it'", async () => {
    sidesCache.ask(p.id, sidesKey(p.steps), async () => []);
    await Promise.resolve();
    const part = checked({ sides: [{ side: 1, sideName: "side 1", face: "top", tied: null, drawn: null }, { side: 2, sideName: "side 2", face: "front", tied: null, drawn: null, notChecked: true }], notCheckedOn: [2], betweenUnsaid: "cutOnEdge" });
    const card = cardOf(timeline(part), p, p.design!.models![0]);
    if (card.state !== "checked") throw new Error(card.state);
    const said = card.lines.map((l) => l.text);
    expect(said).toContain("Side 2 · Not checked against the part: cut standing on an edge");
    expect(said).toContain("Left between the sides: not worked out across an edge");
    expect(said.join("|")).not.toMatch(/Every side is as the part has it|The stock is as the part has it/);
    expect(card.lines.filter((l) => l.tone === "check")).toEqual([]);
  });

  it("does not say every side is as the part has it where only what is left between the sides was not worked out", async () => {
    sidesCache.ask(p.id, sidesKey(p.steps), async () => []);
    await Promise.resolve();
    const part = checked({ sides: [{ side: 1, sideName: "side 1", face: "top", tied: null, drawn: null }, { side: 2, sideName: "side 2", face: "back", tied: null, drawn: null }], notCheckedOn: [], betweenUnsaid: "endsOnEdge" });
    const card = cardOf(timeline(part), p, p.design!.models![0]);
    if (card.state !== "checked") throw new Error(card.state);
    const said = card.lines.map((l) => l.text);
    expect(said).toContain("Left between the sides: not worked out across an edge");
    expect(said.join("|")).not.toMatch(/Both sides are as the part has them|Every side is as the part has it/);
  });

  it("is the part's line in the stock view and Export where nothing else is to say, muted and without ▲", () => {
    const part = checked({ notCheckedOn: [2], betweenUnsaid: "endsOnEdge" });
    const card = cardOf(timeline(part), p, p.design!.models![0]);
    expect(lineOf(card)).toMatchObject({ key: NOT_CHECKED_KEY, tone: "quiet" });
    const [line] = partLines(timeline(part), p);
    expect(line).toMatchObject({ tone: "quiet", text: "Side 2 · Not checked against the part: cut standing on an edge" });
  });

  it("is said beside a line of something to cut, which would else leave it unsaid", () => {
    const part = checked({ shapes: [{ shape: 0, kind: "outline", verdict: "notCut", cells: 1, share: 1, shareInside: null, most: null, wall: null }] as never, notCheckedOn: [2] });
    const [line] = partLines(timeline(part), p);
    expect(line.text).toMatch(/To cut|Outline not cut yet/);
    expect(line.unsaid).toMatchObject({ tone: "quiet", text: "Side 2 · Not checked against the part: cut standing on an edge" });
  });
});
