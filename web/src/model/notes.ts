// What the core found of a part that is no shape of it: a round hole that
// opens downward or lies closed inside the part, one at a slant, one whose
// bottom is not given, faces it set aside. Said in sentences, worked out with
// the shapes, and not kept in the project: kept by the part's file, body and
// side up, for the visit and in the browser (keptNotes.ts), with the place it
// was worked out for, and carried to wherever the part lies now. Free of the
// window, the reader, the store and the core, which it is given, so that it
// can be tested.

import { isCancelled } from "../core/calls";
import type { Design, FoundShape, PlacedModel } from "../core/types";
import { fmt } from "../state/model";
import { FACES_SET_ASIDE } from "./faces";
import { carrying, isPlainEdge, sameStanding, shapesOf } from "./features";
import { stanceOf } from "./stance";
import type { Figures, HelpKind } from "./cardGroups";
import type { Go } from "./partCard";
import { isOtherFace } from "./shapeFaces";
import type { ReadPart } from "./reader";

/** What the core answers when it works out a part's shapes: the shapes, and what it found that is none. */
export interface Found {
  shapes: FoundShape[];
  notes: string[];
  /** The area of the part's faces that nothing reaches from above, mm²: 0 for none, and for a part without faces. Missing from a core before slice 3.6. */
  unreached?: number;
  /** Those of `notes` that say what went wrong this once, as a face whose shapes could not be found: said for the visit, and not kept for the next. */
  passing?: string[];
}

/** What is known of a part's notes: the sentences, carried to where the part lies, and the round holes the core tells apart, by key and how each ends. */
export interface Noted {
  notes: string[];
  holes: string[];
  /** The area not reached from above, mm², where the core said it: see `Found`. */
  unreached?: number;
  /** The keys of the plain edges the core finds of the part (`plainOf`). Missing where not known. */
  plain?: string[];
}

/** What the notes depend on: the part's file, body, side up and tilt. A move, a turn or a lift only moves where they say a hole is. */
export const standingKey = (model: PlacedModel): string => [model.fingerprint, model.body ?? "all", stanceOf(model)].join("|");

/** The round holes among shapes, as "key:end", for telling whether the drawing has them as the core now tells them apart. */
export function holesOf(shapes: readonly { feature?: FoundShape["feature"] }[]): string[] {
  return shapes.filter((shape) => shape.feature?.hole).map((shape) => `${shape.feature!.key}:${shape.feature!.hole!.end}`);
}

/** The keys of the plain edges among shapes: what tells whether the drawing has the part's plain edges as the core now finds them. */
export function plainOf(shapes: readonly { feature?: FoundShape["feature"] }[]): string[] {
  return shapes.filter((shape) => isPlainEdge(shape.feature)).map((shape) => shape.feature!.key);
}

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/** The sentences with the places they name, "at (x, y)" and "near (x, y)", carried from where the part lay, `from`, to where it lies, `to`. */
export function carryNotes(notes: readonly string[], from: PlacedModel, to: PlacedModel): string[] {
  const carry = sameStanding(from, to) ? carrying(from, to) : null;
  if (!carry) return [...notes];
  return notes.map((note) =>
    note.replace(/\b(at|near) \((-?[\d.]+), (-?[\d.]+)\)/g, (_all, word: string, x: string, y: string) => {
      const [[cx, cy]] = carry({ outer: [[Number(x), Number(y)]], holes: [] }).outer;
      return `${word} (${mm(cx)}, ${mm(cy)})`;
    }),
  );
}

/** What is kept of a part's notes: the sentences and keys, and the place they were worked out for. */
export interface KeptNotes {
  placed: PlacedModel;
  notes: string[];
  holes: string[];
  plain: string[];
  unreached?: number;
}

/** Where notes are kept from one visit to the next (`createKeptNotes`). */
export interface NotesStore {
  get(model: PlacedModel): Promise<KeptNotes | undefined>;
  put(model: PlacedModel, notes: KeptNotes): Promise<unknown>;
}

/**
 * The notes of the parts. `search` works out a part's shapes and notes through the core, for a part of which nothing is kept;
 * `signal` calls it off. `put` keeps what was worked out when its shapes were written. With `store`, what is kept is read
 * before anything is searched, and what is put is written there.
 */
export function createFeatureNotes(search: (model: PlacedModel, signal: AbortSignal) => Promise<Found>, store?: NotesStore) {
  const known = new Map<string, KeptNotes | { failed: string }>();
  const asked = new Map<string, { going: Promise<void>; stop: AbortController }>();
  /** By file, body and side up: what was said of a part besides what the core found of it, such as that its underside could not be found. */
  const said = new Map<string, string[]>();
  let looks = 0;
  const hearers = new Set<() => void>();
  const told = () => {
    looks++;
    for (const hearer of [...hearers]) hearer();
  };

  /** Ends what is being asked of a key: nothing of it is remembered. */
  function callOff(key: string): void {
    const going = asked.get(key);
    if (!going) return;
    asked.delete(key);
    going.stop.abort();
  }

  function put(model: PlacedModel, found: Found): void {
    // The notes say what is of the part's top: the shapes of its other faces, found with them, are not what the drawing is held against.
    const top = found.shapes.filter((shape) => !isOtherFace(shape.feature));
    const key = standingKey(model);
    const notes: KeptNotes = { placed: model, notes: found.notes, holes: holesOf(top), plain: plainOf(top), ...(found.unreached !== undefined ? { unreached: found.unreached } : {}) };
    known.set(key, notes);
    // A search for these is needless now.
    callOff(key);
    told();
    const passing = found.passing ?? [];
    void store?.put(model, passing.length > 0 ? { ...notes, notes: notes.notes.filter((note) => !passing.includes(note)) } : notes).catch(() => undefined);
  }

  /** Reads what is kept, or else searches. Whatever was put meanwhile, or called off, is left as it is. */
  async function find(model: PlacedModel, key: string, signal: AbortSignal): Promise<void> {
    const before = store ? await store.get(model).catch(() => undefined) : undefined;
    const over = () => signal.aborted || known.has(key);
    if (store && over()) return;
    if (before) {
      known.set(key, before);
      told();
      return;
    }
    try {
      const found = await search(model, signal);
      if (!over()) put(model, found);
    } catch (error) {
      if (!over() && !isCancelled(error)) known.set(key, { failed: error instanceof Error ? error.message : String(error) });
    }
  }

  return {
    put,
    /** Says a sentence on the part's card, once: kept for the visit, and forgotten when its file is looked for again. */
    say(model: PlacedModel, note: string): void {
      const key = standingKey(model);
      const now = said.get(key) ?? [];
      if (now.includes(note)) return;
      said.set(key, [...now, note]);
      told();
    },
    /** What is known of a part's notes, carried to where it lies; undefined while nothing is, or when they could not be had. */
    get(model: PlacedModel): Noted | undefined {
      const one = known.get(standingKey(model));
      if (!one || "failed" in one) return undefined;
      return { notes: [...carryNotes(one.notes, one.placed, model), ...(said.get(standingKey(model)) ?? [])], holes: one.holes, plain: one.plain, ...(one.unreached !== undefined ? { unreached: one.unreached } : {}) };
    },
    /** Reads or works out a part's notes when nothing is known of them: once for a file, body and side up. Null when there is nothing to wait for. */
    ask(model: PlacedModel): Promise<void> | null {
      const key = standingKey(model);
      if (known.has(key)) return null;
      const now = asked.get(key);
      if (now) return now.going;
      const stop = new AbortController();
      const one = { going: Promise.resolve(), stop };
      asked.set(key, one);
      one.going = find(model, key, stop.signal).finally(() => {
        if (asked.get(key) === one) asked.delete(key);
      });
      return one.going;
    },
    /** Calls off what is asked of parts that are none of `models`, the parts of the open project. They are asked again when wanted. */
    only(models: readonly PlacedModel[]): void {
      const wanted = new Set(models.map(standingKey));
      for (const key of [...asked.keys()]) if (!wanted.has(key)) callOff(key);
    },
    /** Whether a part's notes are at hand, known or kept, so that they need not be searched for. */
    async kept(model: PlacedModel): Promise<boolean> {
      if (known.has(standingKey(model))) return true;
      return !!(await store?.get(model).catch(() => undefined));
    },
    /** Forgets what could not be had of a model, so that it is asked again: for when its file has been brought. */
    lookAgain(fingerprint: string): void {
      for (const [key, one] of known) if (key.startsWith(`${fingerprint}|`) && "failed" in one) known.delete(key);
      for (const key of [...said.keys()]) if (key.startsWith(`${fingerprint}|`)) said.delete(key);
      told();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => void hearers.delete(hearer);
    },
    looks: () => looks,
  };
}

/** True when the drawing's shapes of a part lack a round hole as the core now tells it apart: shapes written before it told holes by how they end. */
export function holesBehind(noted: Noted, design: Design, modelId: number): boolean {
  const written = new Set(holesOf(shapesOf(design, modelId)));
  return noted.holes.some((hole) => !written.has(hole));
}

/**
 * True when the core finds plain edges of a part and the drawing has none of them: its shapes were written before the app found plain
 * edges, and a chamfer has none to take until they are written anew.
 */
export function plainBehind(noted: Noted, design: Design, modelId: number): boolean {
  if (!noted.plain || noted.plain.length === 0) return false;
  return !shapesOf(design, modelId).some((region) => isPlainEdge(region.feature));
}

/** What the card says of a part whose shapes have no plain edges yet: its mark, and the sentence behind it. */
export const PLAIN_BEHIND = {
  help: "no-plain-edges",
  text: "No plain edges yet",
  title: "Its shapes were written before the app found a part's plain edges, its sharp rims, which a chamfer can bevel. Write the shapes anew for them.",
} as const;

/** A mark in a part's row in the layers: a few words, with the core's sentences behind them. */
export interface NoteMark {
  text: string;
  title: string;
  /** Of the slopes' mark: how many shapes the core says it made of the part's sloped faces, read from its sentence. */
  slopes?: number;
  /** Where a click on it leads: the shapes it counts, lit in the drawing. A mark without it is no link. */
  go?: Go;
  /** A fact, no warning: not counted among the row's warnings. */
  quiet?: boolean;
  /** What sort of fact it is. */
  help?: HelpKind;
  /** The words as the part's opened row sets them, where they are not the mark's own. */
  row?: { label: string; value?: string };
  figures?: Figures;
}

/** The numbers a kind's sentences give, added up: "790 mm²" in each, or "12 faces". */
const total = (sentences: readonly string[], unit: RegExp): number =>
  sentences.reduce((sum, sentence) => sum + [...sentence.matchAll(unit)].reduce((one, m) => one + Number(m[1]), 0), 0);
/** The area the sentences give, as a mark says it: "under 1" where all of it is less than 1 mm², as the core says such an area. */
const area = (sentences: readonly string[]) => {
  const mm2 = total(sentences, /(?<!under )([\d.]+) mm²/g);
  return mm2 < 1 ? "under 1" : String(Math.round(mm2));
};

/**
 * The kinds of note, each with what its sentences say and the few words of its mark for them. Sorted by the first that a sentence
 * is of, in this order; one of none of them is "N notes". To be added to as the core says more: a sentence is of a kind by its words.
 */
export const NOTE_KINDS: { kind: string; help: HelpKind; says: RegExp; mark: (n: number, sentences: readonly string[]) => string; title?: string }[] = [
  // What faces of the part look down, or lie under what is higher, and are not reached from above: said with their area (3.6).
  { kind: "unreached", help: "face-not-reached", says: /mm².*not reached|not reached.*mm²/i, mark: (_n, sentences) => `${area(sentences)} mm² not reached` },
  // A hole the tool cannot come to from above: it opens downward, lies closed inside, or is at a slant.
  { kind: "not reached", help: "hole-not-reached", says: /not reached|is not cut from above/, mark: (n) => (n === 1 ? "1 hole not reached" : `${n} holes not reached`) },
  // A hole whose bottom cannot be told: it opens below into something wider, narrows to the bottom, ends in a point not read.
  { kind: "bottom unknown", help: "hole-bottom-unknown", says: /its bottom is not given/, mark: (n) => (n === 1 ? "1 hole's bottom unknown" : `${n} holes' bottoms unknown`) },
  // A bevel or a rounding along part of an edge that is not one even strip, which a chamfer does not cut. One that is an even strip is
  // a shape of its own and is cut. The core's sentence counts them ("…that is not one even strip: 3, not cut…"); one without a count is one.
  // Older files say it as "…part of an edge only: 3, not cut by a chamfer.": the same mark.
  { kind: "edge in part", help: "uneven-bevel", says: /part of an edge|not cut by a chamfer/, mark: (_n, sentences) => {
    const edges = sentences.reduce((sum, sentence) => sum + Number(/:\s*(\d+)\s*,/.exec(sentence)?.[1] ?? 1), 0);
    return `${edges} uneven bevel${edges === 1 ? "" : "s"} along an edge: not cut`;
  }, title: "A chamfer cuts a bevel or rounding along part of an edge where it is one even strip. This one is not, so it is not cut." },
  // Faces sloped or curved in height, each group that hangs together and is seen from above a slope, a shape of kind surface that a
  // pocket down to the part can be held to (5.8). Said with how many slopes; the core's sentence on hover. Too small to be shapes:
  // said so. The part's row counts the slopes the drawing has, and a click lights them (`shapeMarks`).
  { kind: "sloped", help: "slopes", says: /sloped or curved/i, mark: (_n, sentences) => {
    const shapes = slopesSaid(sentences);
    if (shapes !== undefined) return shapes > 0 ? `Slopes: ${shapes}` : SLOPES_TOO_SMALL;
    if (sentences.some((sentence) => /not seen from above|none of them seen from above/.test(sentence))) return SLOPES_NOT_SEEN;
    const faces = total(sentences, /(\d+) faces?/g);
    return faces > 0 ? `Sloped faces: ${faces}` : "Sloped faces";
  } },
  // The part's faces not used: they could not be read, or do not fit its triangles. Its holes are told from its triangles alone.
  { kind: "faces set aside", help: "faces-set-aside", says: /faces do not fit|faces could not be read/, mark: () => "Faces set aside" },
  // The faces used, but doubted about a wall: the faces say a hole and the triangles a pin, or the other way, and the triangles win.
  { kind: "faces doubted", help: "faces-doubted", says: /the triangles are believed/, mark: (n) => (n === 1 ? "Faces doubted at 1 wall" : `Faces doubted at ${n} walls`) },
];

/** The mark of a part's sloped faces where none of them is seen from above. */
export const SLOPES_NOT_SEEN = "Sloped faces: none seen from above";

/** The mark of a part's sloped faces where none of them is large enough to be a slope. */
export const SLOPES_TOO_SMALL = "Sloped faces: none large enough to be a shape";

/** How many slopes the core's sentences of sloped faces say it made, "as 3 shapes", 0 for "too small to be shapes"; undefined where they say neither. */
export function slopesSaid(sentences: readonly string[]): number | undefined {
  let said: number | undefined;
  for (const sentence of sentences) {
    const shapes = /\bas (\d+) shapes?\b/.exec(sentence);
    if (shapes) said = (said ?? 0) + Number(shapes[1]);
    else if (/too small to be shapes/.test(sentence)) said ??= 0;
  }
  return said;
}

/** Between the sentences of a mark's title: one to a line. */
const NEWLINE = "\n";

/** The kinds of note that say what a tool from above cannot reach: where a turn over brings the underside up, they are facts of where the part is cut from, not warnings. */
export const NOT_REACHED_KINDS: readonly string[] = ["unreached", "not reached"];

/**
 * The notes as marks for the card, one to each kind they are of, in the order of the kinds, with the sentences behind each. With
 * `undersideUp`, a turn over in the list brings the underside up: what is not reached from above is no mark of the part; it is said
 * as what the other side brings up (`fromOtherSides`), and what no side reaches is a table of its own (`unreachedRows`).
 */
export function noteMarks(notes: readonly string[], undersideUp = false): NoteMark[] {
  const out: NoteMark[] = [];
  const left = [...notes];
  for (const kind of NOTE_KINDS) {
    const mine = left.filter((note) => kind.says.test(note));
    if (mine.length === 0) continue;
    for (const note of mine) left.splice(left.indexOf(note), 1);
    if (undersideUp && NOT_REACHED_KINDS.includes(kind.kind)) continue;
    const slopes = kind.kind === "sloped" ? slopesSaid(mine) : undefined;
    out.push({ text: kind.mark(mine.length, mine), title: kind.title ?? mine.join(NEWLINE), help: kind.help, ...(slopes !== undefined ? { slopes } : {}) });
  }
  if (left.length > 0) out.push({ text: left.length === 1 ? "1 note" : `${left.length} notes`, title: left.join(NEWLINE), help: "core-notes" });
  return out;
}

/** The notes without the area of faces not reached from above, for a part turned all over its length. The holes not reached stay. */
export const notesTurnedWhole = (notes: readonly string[]): string[] => notes.filter((note) => !NOTE_KINDS[0].says.test(note));

/** What the core found, with, for a part whose faces were set aside when it was read or kept, that said: the core was given none to set aside itself. */
export function withSetAside(found: Found, part: Pick<ReadPart, "facesSetAside">): Found {
  return part.facesSetAside && !found.notes.includes(FACES_SET_ASIDE) ? { ...found, notes: [FACES_SET_ASIDE, ...found.notes] } : found;
}
