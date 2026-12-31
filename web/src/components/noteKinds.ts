import { CHANGED_NOTE } from "../model/built";

// What a made file's messages are about, by how the core words them: each
// kind with a short title and a 16 by 16 symbol, for a row of marks.

export interface NoteKind {
  /** What the kind is called: on its mark's card, and as a check's line on a file's card. */
  title: string;
  /** What the core's sentence for it says. */
  says: RegExp;
  /** The symbol's path, on a 16 by 16 grid, drawn as a line. */
  glyph: string;
}

const G = {
  line: "M2 12l4-6 3 3 5-6",
  narrow: "M2 3l5 5-5 5M14 3l-5 5 5 5",
  outside: "M2 4h7v8H2zM8 8h6M12 6l2 2-2 2",
  unknown: "M6 5.5a2 2 0 1 1 2.8 1.8C8 7.7 8 8.3 8 9.5M8 12.5v.5",
  unused: "M3 8a5 5 0 1 0 10 0a5 5 0 1 0-10 0M4.5 11.5l7-7",
  corner: "M2 14V7a5 5 0 0 1 5-5h7v12z",
  overlap: "M2 2h8v8H2zM6 6h8v8H6z",
  outline: "M3 3h10v10H3zM8 3v10",
  square: "M3 3h10v10H3z",
  astray: "M2 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0M12 3v10",
  width: "M4 8a4 4 0 1 0 8 0a4 4 0 1 0-8 0M1 8h3M12 8h3",
  tabs: "M2 6h12M2 10h12M6 6v4M10 6v4",
  order: "M5 13V3M2 6l3-3 3 3M11 3v10M8 10l3 3 3-3",
  high: "M2 13h12M5 9h6V4H5z",
  saw: "M2 10l2-3 2 3 2-3 2 3 2-3 2 3",
  plunge: "M8 2v10M5 9l3 3 3-3M3 14h10",
  warn: "M8 3v6M8 12v.5",
  info: "M8 7v5M8 4v.5",
  row: "M2 4h12M2 8h12M2 12h8",
  flip: "M8 2v12M6 4L2 12h4zM10 4l4 8h-4z",
  passes: "M2 4h12M2 7h12M2 10h12M2 13h12",
  slow: "M8 2a6 6 0 1 0 .1 0M8 5v3l2 2",
  depth: "M3 2v12M1 14h4M7 3h6l-3 6z",
  layers: "M2 13l12-10M2 9l8-7M6 14l8-7",
  peck: "M8 2v12M5 5h6M5 9h6",
  loose: "M2 9h6v5H2zM9 7l5-5M10 2h4v4",
  into: "M2 6h12v8H2zM8 1v8M5 6l3 3 3-3",
};

/** What the core's simulation says of the pieces a step or a file cuts free. */
// The openings the core writes (crates/inlay-core/src/sim/mod.rs, `cut_free_check_naming`), and no other sentence that has "is cut free, "
// somewhere in it. Of the stock: "One piece is cut free, about …", "3 pieces are cut free, the largest about …". Of parts: 'The part "a" is cut
// free, …', 'The parts "a" and "b" are cut free together, …', 'A piece of the part "a" is cut free, …', '3 pieces of the parts "a" and "b" are
// cut free, the largest …'; and, after them in the one string, "One more piece is cut free, …", "3 more pieces are cut free, the largest …".
const CUT_FREE = /^(?:One piece is cut free, |\d+ pieces are cut free, the largest |The parts? ".+?" (?:is|are) cut free(?: together)?, |A piece of the parts? ".+?" is cut free, |\d+ pieces of the parts? ".+?" are cut free, the largest |One more piece is cut free, |\d+ more pieces are cut free, the largest )/;

/** Whether a sentence is what the simulation says of pieces cut free, also after a step's name. */
export function isCutFree(text: string): boolean {
  return CUT_FREE.test(bare(text));
}

/** What it says of a piece of a bar that a second chuck alone holds (crates/inlay-core/src/sim/on_a_bar.rs, `not_driven`). */
const NOT_DRIVEN = /^The bar is cut through: the second chuck alone holds the piece from /;

/** Whether a sentence is what the simulation says of a cut right through: pieces cut free, or one that nothing drives. */
export const isCutThrough = (text: string): boolean => isCutFree(text) || NOT_DRIVEN.test(bare(text));

/** The checks of a file simulated alone, less those of a cut right through that the list says too, with the parts' names. */
export const lessSaidByTheList = (own: string[], list: string[]): string[] =>
  own.filter((text) => !isCutThrough(text) || !list.some((said) => isCutThrough(said) && isCutFree(said) === isCutFree(text)));

/**
 * What the core says of tabs as a check: one cut into by the cut beside it, "No tabs are left: the outlines are kept free of them.",
 * a placed tab on a cut that leaves none or too far from any outline to stand ("… place it again."), a part held by one tab only, an
 * outline with no room for the tool between its tabs; each also of many ("3 tabs are cut into …").
 */
const TABS_CHECK = /\btabs? (?:is|are) cut into\b|kept free of (?:them|tabs)|placed tabs? .*\bleaves? no tabs|place (?:it|them) again|held by (?:one|a single) tab\b|no room for the tool between/i;

/** What may not come out as drawn or meant: shown openly. */
export const CHECKS: NoteKind[] = [
  { title: "Open lines left out", says: /open lines? (?:is|are) left out/, glyph: G.line },
  { title: "Too narrow for the plug", says: /too narrow for the plug to seat/, glyph: G.narrow },
  // Of a step tied to the model: a shape past the stock's edge, or of which nothing lies within it.
  { title: "Shapes outside the stock", says: /lie outside the stock|past the edge of the stock|lies (?:within|outside) the stock|kept within the stock/, glyph: G.outside },
  // Not the note of what changed since a step was last generated, which may say that a shape has nothing to cut now.
  { title: "Nothing to cut", says: /^(?!Since it was last generated:).*(?:has nothing to cut|leaves nothing of shape|lies wholly under another part)/, glyph: G.unused },
  { title: "No tool fits a shape", says: /No end mill of the step fits in (?:an area of )?shape/, glyph: G.width },
  { title: "Short of an open edge", says: /past the part's open edges|where its open edges meet its walls/, glyph: G.corner },
  { title: "Flute length unknown", says: /flute length of .* is unknown/, glyph: G.unknown },
  { title: "A tool is not used", says: /so it is not used/, glyph: G.unused },
  { title: "Not cut as drawn", says: /cannot follow the drawing exactly|of the shapes is not cut|is left on the shapes/, glyph: G.corner },
  { title: "The insert does not fit", says: /overlaps the stock/, glyph: G.overlap },
  { title: "Cut on the outlines", says: /are cut on their outlines/, glyph: G.outline },
  { title: "Not a circle", says: /not (?:a circle|circles):/, glyph: G.square },
  { title: "A hole lands outside its shape", says: /(?:bent round|hollow at) (?:its|their) centre of area/, glyph: G.astray },
  { title: "Not drilled as wide as drawn", says: / drawn [\d.]+(?: to [\d.]+)? mm wide, but |(?:is a hole|are holes) wider than/, glyph: G.width },
  { title: "Not drilled to its point", says: /ends in a point whose depth is not known|leaves a flat floor in shape|is blunter than that of shape/, glyph: G.depth },
  { title: "A point in a flat hole", says: /leaves a point in (?:it|them)/, glyph: G.depth },
  { title: "No tabs", says: /too short for tabs/, glyph: G.tabs },
  // Tabs placed and edges kept free, and what of the tabs a cut leaves: matched by their gist, so that the core's wording may change.
  { title: "Tabs", says: TABS_CHECK, glyph: G.tabs },
  { title: "Glued in before its pocket", says: /is cut later in the list/, glyph: G.order },
  { title: "Sits higher than designed", says: /higher than designed/, glyph: G.high },
  { title: "Nothing to saw off", says: /nothing to saw off/, glyph: G.saw },
  { title: "The facing starts in the material", says: /into the material at once/, glyph: G.plunge },
  { title: "Needs an end mill that cuts at its centre", says: /is plunged straight down/, glyph: G.plunge },
  { title: "Not drilled to full width", says: /drill's point is .* long, so a hole this shallow/, glyph: G.depth },
  // A tied chamfer's round bit, which does not reach into a corner of an edge.
  { title: "Left in the corners", says: /is left in its corners|is left at (?:its end|its ends),/, glyph: G.corner },
  // Below a step that turns the bar whose file has a problem: the step was simulated on the bar as that file cuts it.
  { title: "A step above has a problem", says: /above (?:has a problem|have problems), and this step was checked as if (?:its file|their files) had been cut/, glyph: G.order },
  // Below a step that turns the bar and is not in this file: the step was simulated on the bar as that step cuts it.
  { title: "A step above is cut first", says: /above (?:is|are) not in this file, and this step was checked as if (?:it|they) had been cut/, glyph: G.order },
  // Found by the simulation, where a step or a file cuts a piece of the stock or of a board loose.
  { title: "Cut free", says: CUT_FREE, glyph: G.loose },
  { title: "Nothing drives a piece", says: NOT_DRIVEN, glyph: G.loose },
  // Found as the stock is taken through the list: a step tied to the model that cuts into a part of it.
  { title: "Cut into the part", says: /^Cuts into the part ".*": up to [\d.]+ mm deep/, glyph: G.into },
  // A lathe profile over the whole bar with more left for its finish than a mill's row goes down at a time.
  { title: "The finish may cut deeper than its row", says: /is left for the finish, more than the/, glyph: G.depth },
];
/** A check the table does not know: its line is the core's sentence itself. */
export const OTHER_CHECK: NoteKind = { title: "Check", says: /./, glyph: G.warn };

/** What the file does as asked: kept small. */
export const NOTES: NoteKind[] = [
  { title: "Cutting settings", says: /runs its .* row:/, glyph: G.row },
  { title: "Tool barely used", says: /removes only/, glyph: G.unused },
  { title: "Mirrored", says: /mirrored: glue/, glyph: G.flip },
  { title: "Inserts cut out", says: /cuts the inserts out/, glyph: G.corner },
  { title: "Tabs", says: /\d+ tabs? [\d.]+ mm wide|No tabs are left: they hold what is cut right through/i, glyph: G.tabs },
  { title: "Passes", says: /takes passes .* apart/, glyph: G.passes },
  { title: "Slower floor", says: /flat floor on its own/, glyph: G.slow },
  { title: "Room for glue", says: /to leave room for glue/, glyph: G.narrow },
  { title: "Cut through", says: /cut right through as holes|cut right through the stock, as/, glyph: G.plunge },
  { title: "Above the surface", says: /above the stock's surface/, glyph: G.high },
  { title: "Past the area", says: /beyond it\.$/, glyph: G.outside },
  // A facing whose tool stops inside its area, and what that leaves.
  { title: "Inside the area", says: /^The tool stays (?:inside the area|on the stock):|is left in the corners of the area/, glyph: G.corner },
  { title: "Hole depth", says: /The depth is measured to|is drilled to (?:its point|[\d.]+ mm above its point)/, glyph: G.depth },
  { title: "Pecking", says: / at a time, its depth per pass/, glyph: G.peck },
  // The walls' finishing pass, gone down by the tool's stepdown where what it takes off is more than a tenth of its width.
  { title: "Walls finished in steps", says: /finishes the walls [\d.]+ mm at a time/, glyph: G.passes },
  { title: "Layers", says: /bevels .* from one track/, glyph: G.layers },
  // A step tied to the model whose shapes cut otherwise than when it was last generated: said once, by the Generate that records it.
  { title: "Changed since last generated", says: CHANGED_NOTE, glyph: G.depth },
];
export const OTHER_NOTE: NoteKind = { title: "Note", says: /./, glyph: G.info };

/**
 * What is to be done at the Controller before a file of a bar on the 4th axis is run: each of the core's lines (`axis::NEWER_FIRMWARE`, `BEFORE_RUN` and
 * `KEEP_A0`), with its short name. The card says the core's own sentence. `strong`: the words of the name said in bold.
 */
export const BEFORE_AXIS = [
  { title: "Community firmware 2.2.0c or later", strong: "2.2.0c or later", begins: /^Have the community firmware 2\.2\.0c or later/, glyph: "M4 4h8v8H4zM6 1v3M10 1v3M6 12v3M10 12v3M1 6h3M1 10h3M12 6h3M12 10h3" },
  { title: "Z probe ticked: it touches the module", strong: "Z probe ticked", begins: /^Tick the Z probe in the Controller: it touches the module/, glyph: "M8 2v8M5 7l3 3 3-3M3 14h10" },
  { title: "Soft Limits on: a height out of reach stops it", strong: "Soft Limits on", begins: /^Switch on Soft Limits in the Controller/, glyph: "M3 3h10M8 14V6M5 9l3-3 3 3" },
  { title: "Origin: 4th axis, 0 and 0 typed", strong: "0 and 0 typed", begins: /^Set the origin for the 4th axis in the Controller with 0 and 0 typed/, glyph: "M3 2v11h11M3 13l6-6M6 7h3v3" },
  { title: "Levelling cleared", strong: "", begins: /^Clear any levelling kept in the machine/, glyph: "M2 11h12M2 6l4-2 4 3 4-2" },
  { title: "A0 set. A rectangular bar: the face first up level", strong: "", begins: /^Have A0 set with the bar as it first lay/, glyph: "M3 8a5 5 0 1 0 10 0a5 5 0 1 0-10 0M8 3v5h5" },
  { title: "Spindle at the back before a run, a homing or a reset", strong: "at the back", begins: /^Have the spindle at the back, behind the module/, glyph: "M2 3h12v3H2zM8 14V7M5.5 9.5L8 7l2.5 2.5" },
  { title: "Started elsewhere: clear only beside the bar out of the jaws", strong: "", begins: /^From elsewhere those go in a slant/, glyph: "M3 13l7-7M10 6v5M10 6H5M13 3v10" },
  { title: "A0 left where it was", strong: "", begins: /^Leave A0 where it was for the cuts before/, glyph: "M4 8V5a4 4 0 0 1 8 0v3M3 8h10v6H3z" },
];

/** The kinds of the lines before a run for this bar: a round one has no face to level, and its A0 is said without it. */
export function beforeAxisOf(roundBar: boolean): typeof BEFORE_AXIS {
  return roundBar ? BEFORE_AXIS.map((k) => (k.title.startsWith("A0 set.") ? { ...k, title: "A0 set" } : k)) : BEFORE_AXIS;
}

/** The lines before a run that are the axis's, each with its kind, in the order they come, and the others. */
export function splitBeforeAxis(texts: string[], names: string[] = [], roundBar = false): { lines: { kind: (typeof BEFORE_AXIS)[number]; sentence: string }[]; rest: string[] } {
  const lines: { kind: (typeof BEFORE_AXIS)[number]; sentence: string }[] = [];
  const rest: string[] = [];
  for (const text of texts) {
    const sentence = bare(text, names);
    const kind = beforeAxisOf(roundBar).find((k) => k.begins.test(sentence));
    if (!kind) rest.push(text);
    else if (!lines.some((l) => l.kind.title === kind.title)) lines.push({ kind, sentence });
  }
  return { lines, rest };
}

/**
 * A joined file says each thing after the name of the step it is for:
 * `"Pocket 1: Put a spoilboard…"`. With the steps' names that is taken off
 * whatever the sentence begins with; without them, only before a capital,
 * as a sentence of its own may hold a colon early on. What is left for a
 * finish is said with a mill's name early on, which may hold one too.
 */
export function bare(text: string, names: string[] = []): string {
  const name = names.filter((n) => n && text.startsWith(`${n}: `)).sort((a, b) => b.length - a.length)[0];
  if (name !== undefined) return text.slice(name.length + 2);
  return text.replace(/^(?![\d.]+ mm is left for the finish)[^:]{1,60}: (?=[A-Z])/, "");
}

/** The kind a sentence is of, or `other`. */
export function kindOf<K extends { says?: RegExp; begins?: RegExp }>(sentence: string, kinds: K[], other: K): K {
  return kinds.find((k) => (k.says ?? k.begins)!.test(sentence)) ?? other;
}

/**
 * The sentences by kind, in the order the kinds first come, each said once.
 * With `alone`, a sentence of no known kind stands by itself, under its
 * own words; else all of them go under `other`. `names` are the steps'
 * names a joined file may say them after.
 */
export function byKind<K extends { title: string; says?: RegExp; begins?: RegExp }>(
  texts: string[],
  kinds: K[],
  other: K,
  alone = false,
  names: string[] = [],
): { kind: K; title: string; sentences: string[] }[] {
  const out: { kind: K; title: string; sentences: string[] }[] = [];
  for (const text of texts) {
    const sentence = bare(text, names);
    const kind = kindOf(sentence, kinds, other);
    const title = alone && kind === other ? sentence : kind.title;
    const found = out.find((g) => g.kind === kind && g.title === title);
    if (!found) out.push({ kind, title, sentences: [sentence] });
    else if (!found.sentences.includes(sentence)) found.sentences.push(sentence);
  }
  return out;
}

/** The checks that are written out as lines where there is room: what the stock's list says of the parts, which is what to mend. */
export const LINE_CHECKS = ["Cut into the part", "Cut free", "Nothing drives a piece"];

/** The sentences to write out as lines, and those to leave as marks. */
export function splitChecks(texts: string[], names: string[] = []): { lines: string[]; marks: string[] } {
  const lines: string[] = [];
  const marks: string[] = [];
  for (const text of texts) (LINE_CHECKS.includes(kindOf(bare(text, names), CHECKS, OTHER_CHECK).title) ? lines : marks).push(text);
  return { lines, marks };
}

/** How many lines of checks a file's card shows for these sentences. */
export function checkCount(texts: string[]): number {
  return byKind(texts, CHECKS, OTHER_CHECK, true).length;
}
