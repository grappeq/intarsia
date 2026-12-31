// What a part's card says of the check round the bar, where a step turned the bar as it cut: what was cut into the part, what was
// not checked, what is left on it and how it hangs after a parting off. One short line each, the angle round the bar and the longer
// words on hover. An agent reads the same of the same fields (agent/checkRound.ts, agent/check.ts). Free of the window.

import type { CutRound, LeftRound, LeftStanding, Parted, PartChecked, PlacedModel, Step, StockTimeline } from "../core/types";
import type { CardLine, Go } from "./partCard";
import { NOT_CHECKED_KEY, TONES } from "./notChecked";
import { endOf, type PartEnd, turnedModel } from "./turningNew";

const usable = (n: unknown): n is number => typeof n === "number" && Number.isFinite(n);

/** How far a place of the part's outline may lie from where the check found material and still be it, mm. */
const SAME_PLACE = 0.5;

/** Whether step `id` is a lathe profile or a parting off: what such a step takes of a part is never as meant, tied or not. */
export function turnedStep(steps: readonly Pick<Step, "id" | "task">[], id: string): boolean {
  const step = steps.find((one) => one.id === id);
  return !!step?.task && turnedModel(step.task) !== null;
}

/** Whether the check found a cut into the part made as the bar turned: what stands below it, seen from above, is then not unknown. */
export const cutAsTurned = (part: Pick<PartChecked, "tiedRound" | "drawnRound">): boolean => usable(part.tiedRound?.most) || usable(part.drawnRound?.most);

/** What the card gives the lines: its own words for a name and a depth, and where a click leads. */
export interface Words {
  quoted: (name: string, short?: boolean) => string;
  depth: (mm: number) => string;
  toStep: (stepId: string) => Go | undefined;
  toEnd: Go;
}

/** The turning steps of the list that were not held against the part, as one quiet line; none where all were. */
function uncheckedRows(part: PartChecked, steps: readonly Step[], say: Words, taken: boolean): CardLine[] {
  const ids = part.notCheckedRoundSteps ?? [];
  if (ids.length === 0) return [];
  const names = ids.map((id) => steps.find((s) => s.id === id)?.name ?? id);
  const what = names.length === 1 ? say.quoted(names[0]) : `${names.length} turning steps`;
  return [
    {
      key: taken ? `${NOT_CHECKED_KEY}-round` : NOT_CHECKED_KEY,
      tone: TONES.notChecked,
      text: `Not checked: what ${what} cut as the bar turned`,
      title: `What ${names.map((n) => say.quoted(n, false)).join(", ")} cut while the bar turned is not held against the part: nothing was looked for, so it is not a finding of none.`,
    },
  ];
}

/** A number of mm or degrees along or round, to one decimal at most. */
const at = (n: number) => `${Math.round(n * 10) / 10 + 0}`;

/**
 * The lines of the check round the bar for part `model`: the faults, the line of what was not checked (`taken`: another such line
 * has the key already), and the plain facts, in that order on the card. `steps` are those the stock was worked out for.
 */
export function turnedRows(result: Pick<StockTimeline, "files">, part: PartChecked, model: Pick<PlacedModel, "id" | "at">, steps: readonly Step[], say: Words, taken = false, farStem = false): { faults: CardLine[]; unchecked: CardLine[]; facts: CardLine[] } {
  const faults: CardLine[] = [];
  const facts: CardLine[] = [];
  const nameOf = (id: string) => steps.find((s) => s.id === id)?.name;
  // The core counts along the bar from the jaws' tips; the card from the part's, as the steps' own `from` and `to` do.
  const low = model.at?.[0] ?? 0;
  const along = (x: number) => at(x - low);
  const place = (found: { along: number; round: number }) => `${along(found.along)} mm from the part's end by the chuck (${at(found.along)} mm along the bar), ${at(found.round)}° round it`;

  const cut = (key: "tiedRound" | "drawnRound", found: (CutRound & { stepId: string }) | undefined) => {
    if (!found || !usable(found.most)) return;
    const name = nameOf(found.stepId);
    const by = name !== undefined ? say.quoted(name) : "a step";
    const whole = name !== undefined ? say.quoted(name, false) : "A step";
    const fault = key === "tiedRound" || turnedStep(steps, found.stepId);
    (fault ? faults : facts).push({
      key,
      tone: fault ? "check" : "plain",
      text: `${fault ? "Cut into" : "Cut as drawn"} by ${by}: up to ${say.depth(found.most)} mm, ${along(found.along)} mm along`,
      row: fault ? undefined : { label: `By ${by}, ${along(found.along)} mm along`, value: `up to ${say.depth(found.most)} mm` },
      place: `deepest ${place(found)}`,
      figures: { step: name !== undefined ? say.quoted(name, false) : undefined, by: "step", amount: `${say.depth(found.most)} mm` },
      title: `${whole} took up to ${say.depth(found.most)} mm out of the part while the bar turned, deepest ${place(found)}.${fault ? " The file is still given where the step has one." : " As drawn, so no fault."}`,
      go: say.toStep(found.stepId),
    });
  };
  cut("tiedRound", part.tiedRound);
  cut("drawnRound", part.drawnRound);

  // The files that turn this part and no other: a joined file does not say which part a place of its outline is on.
  const own = (result.files ?? []).filter((file) => {
    const turned = file.stepIds.map((id) => steps.find((s) => s.id === id)).flatMap((step) => (step?.task ? [turnedModel(step.task)] : [])).filter((id) => id !== null);
    return turned.length > 0 && turned.every((id) => id === model.id);
  });
  const { overOutline, forOtherSteps } = part.leftRound ?? {};
  if (forOtherSteps && usable(forOtherSteps.most)) {
    facts.push({
      key: "otherSteps",
      tone: "plain",
      text: `Left for other steps: up to ${say.depth(forOtherSteps.most)} mm`,
      row: { label: "For other steps", value: `up to ${say.depth(forOtherSteps.most)} mm` },
      place: `thickest ${place(forOtherSteps)}`,
      figures: { amount: `${say.depth(forOtherSteps.most)} mm` },
      title: `On a flat or in a hole of the part, which no turning takes: no fault. Thickest ${place(forOtherSteps)}.`,
      go: say.toEnd,
    });
  }
  if (overOutline && usable(overOutline.most)) facts.push(overRow(overOutline, own.flatMap((file) => file.built?.leftStanding ?? []), say, along, place));

  // The last parting of each end, the one by the chuck first.
  const hangs = (result.files ?? []).flatMap((file) => (file.built?.parted ?? []).filter((one) => one.model === model.id).map((one) => ({ one, ids: file.stepIds })));
  for (const end of ["chuck", "far"] as const) {
    const last = hangs.filter((hang) => endOf(hang.one) === end).pop();
    if (last) facts.push(...partedRows(last.one, last.ids, steps, model, part, say, low));
  }
  // `farStem`: a profile left one at a held far end. Said until that end is parted off.
  if (farStem && !hangs.some((hang) => endOf(hang.one) === "far"))
    facts.push({ key: "farStem", tone: "plain", text: "Far end: still held by a stem", title: "The lathe profile leaves a stem at the far end. A part off at the far end cuts it." });

  return { faults, unchecked: uncheckedRows(part, steps, say, taken), facts };
}

/** What stands further out than the part, in a groove or under a neck or a stem where a step's own list of such places has one there. */
function overRow(left: LeftRound, standing: LeftStanding[], say: Words, along: (x: number) => string, place: (found: LeftRound) => string): CardLine {
  const where = Number(along(left.along));
  const match = standing.filter((s) => where >= s.from - SAME_PLACE && where <= s.to + SAME_PLACE).sort((a, b) => b.deep - a.deep)[0];
  const text = match?.groove
    ? `Material left: ${say.depth(left.most)} mm in a groove at ${at(match.from)} mm`
    : `Material left: up to ${say.depth(left.most)} mm at ${at(where)} mm`;
  const why = match?.groove ? ` The groove, ${at(match.from)} to ${at(match.to)} mm, is too close for the mills.` : match?.neck ? " A neck or a stem covers the part there." : "";
  const row = match?.groove
    ? { label: `In a groove at ${at(match.from)} mm`, value: `${say.depth(left.most)} mm` }
    : { label: `Further out, at ${at(where)} mm`, value: `up to ${say.depth(left.most)} mm` };
  return { key: "overOutline", tone: "plain", text, row, figures: { amount: `${say.depth(left.most)} mm` }, place: `thickest ${place(left)}`, title: `Further out than the part, which turning leaves. Thickest ${place(left)}.${why}`, go: say.toEnd };
}

/** What each end of a part is called in a line of its own. */
const END_NAMED: Record<PartEnd, { line: string; neck: string }> = { chuck: { line: "By the chuck", neck: "Neck by the chuck" }, far: { line: "Far end", neck: "Neck at the far end" } };

/** How the part hangs on the bar after a parting off, at that end. Nothing of one by the chuck of a part cut free where the card says it is loose. */
function partedRows(parted: Parted, ids: readonly string[], steps: readonly Step[], model: Pick<PlacedModel, "id">, part: PartChecked, say: Words, low: number): CardLine[] {
  const end = endOf(parted);
  const off = steps.find((s) => ids.includes(s.id) && s.task?.type === "part_off" && s.task.model === model.id && endOf(s.task) === end);
  const go = off ? say.toStep(off.id) : undefined;
  const key = end === "far" ? "parted-far" : "parted";
  const where = `${at(parted.at - low)} mm from the part's end by the chuck (${at(parted.at)} mm along the bar)`;
  if (parted.neck > 0) {
    const across = `${at(parted.neck)} mm`;
    return [{ key, tone: "plain", text: `${END_NAMED[end].line}: held by a neck of ${across}`, row: { label: END_NAMED[end].neck, value: across }, help: "held-neck", figures: { amount: across }, title: `${parted.neck} mm across, ${where}. Stop the spindle, then saw it.`, go }];
  }
  const by = off ? say.quoted(off.name) : "parting off";
  // At the far end a cut through frees only the bar past the part: the chuck still has it.
  if (end === "far") return [{ key, tone: "plain", help: "other", text: `${END_NAMED.far.line}: cut through by ${by}`, title: `Cut right through ${where}.`, go }];
  if (part.cutLoose) return [];
  return [{ key, tone: "plain", text: `${END_NAMED.chuck.line}: cut free by ${by}`, title: `Cut right through ${where}.`, go }];
}
