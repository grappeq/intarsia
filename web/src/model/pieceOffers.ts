// The button of a row of a pocket's depth table that adds the other pieces of a level the step holds some pieces of. Free of the
// window and the core, so that it can be tested.

import type { Design, Step } from "../core/types";
import { floorKey, isPiece, piecesOfFloor } from "./floorPieces";
import { keysOf, stepPicked, withLevels, targetOfMembers, type Target } from "./levels";
import { letterWords } from "./groups";
import { tieOf } from "./tie";

/** What a row of the table offers: the pieces of a level of outline `shape` that the step does not hold, in the outline's order. */
export interface PieceOffer {
  shape: number;
  keys: string[];
  /** The level's letter as the rows say it: "C", "13C", "13 Top". */
  letter: string;
}

/** The rows' members that matter here: a level of an outline, with its letter. */
interface Row {
  id: string;
  members: readonly { shape: number; key?: string; letter?: string }[];
}

/**
 * The letter of the level whose piece has `letter`, where the level's own piece (its largest, the first of its pieces, which has the
 * bare name) is not among the letters known: the others are named "C1", "AA12" for a lettered level and "Top-1", "Top 2-1" for a top.
 */
const levelLetter = (letter: string): string => (/^[A-Z]+\d+$/.test(letter) ? letter.replace(/\d+$/, "") : letter.replace(/-\d+$/, ""));

/**
 * The offers of each row, by row id, for a pocket's `rows` (in order): the first row that holds a piece of a split level, where the
 * step holds some pieces of it and not all. A row holds one offer for each such level among its pieces, in the row's order. None for
 * an outline held whole, a level that is not split, or a level held whole. A piece that the part no longer has is neither held nor
 * missing.
 */
export function pieceOffers(step: Step, design: Design | null | undefined, rows: readonly Row[]): Map<string, PieceOffer[]> {
  const offers = new Map<string, PieceOffer[]>();
  if (!design || step.task.type !== "pocket" || !tieOf(step)) return offers;
  const held = stepPicked(step).levels;
  const prefixed = new Set(rows.flatMap((row) => row.members).filter((m) => m.key !== undefined).map((m) => m.shape)).size > 1;
  const offered = new Set<string>();
  // The letters the rows say, by outline and piece: a level's own is the letter of its first piece.
  const letters = new Map<string, string>();
  for (const row of rows) for (const m of row.members) if (m.key !== undefined && m.letter !== undefined) letters.set(`${m.shape}:${m.key}`, m.letter);
  for (const row of rows) {
    for (const member of row.members) {
      if (member.key === undefined || !isPiece(member.key) || !step.regionIds.includes(member.shape)) continue;
      const has = held[String(member.shape)];
      if (has === undefined) continue;
      const level = `${member.shape}:${floorKey(member.key)}`;
      if (offered.has(level)) continue;
      const all = keysOf(design.regions.find((region) => region.id === member.shape));
      if (!all.includes(member.key)) continue;
      const missing = piecesOfFloor(all, member.key).filter((key) => !has.includes(key));
      if (missing.length === 0) continue;
      offered.add(level);
      const largest = piecesOfFloor(all, member.key)[0];
      const own = (largest !== undefined ? letters.get(`${member.shape}:${largest}`) : undefined) ?? levelLetter(member.letter ?? "");
      const list = offers.get(row.id) ?? [];
      list.push({ shape: member.shape, keys: missing, letter: letterWords(own, member.shape, prefixed) });
      offers.set(row.id, list);
    }
  }
  return offers;
}

/** What the button says, pointed at, and to a screen reader. */
export const pieceWords = (offer: PieceOffer): { label: string; title: string; aria: string } => {
  const n = offer.keys.length;
  const title = n === 1 ? `Add the 1 other level of ${offer.letter}` : `Add the ${n} other levels of ${offer.letter}`;
  return { label: `+ ${n} of ${offer.letter}`, title, aria: `${title}, of shape ${offer.shape}` };
};

/** What the button points at on the part: the pieces it adds. */
export const pieceTarget = (offer: PieceOffer): Target | null => targetOfMembers(offer.keys.map((key) => ({ shape: offer.shape, key })));

/**
 * The step with the offer's pieces put in, in the outline's order, one change. What was typed for other pieces stays, and a piece
 * the part no longer has stays picked. The same step where the outline is held whole or the step is not tied.
 */
export function withPiecesAdded(step: Step, design: Design | null | undefined, offer: PieceOffer): Step {
  const has = stepPicked(step).levels[String(offer.shape)];
  if (!tieOf(step) || has === undefined || !step.regionIds.includes(offer.shape)) return step;
  const all = keysOf(design?.regions.find((region) => region.id === offer.shape));
  const next = new Set([...has, ...offer.keys.filter((key) => all.includes(key))]);
  const keys = [...all.filter((key) => next.has(key)), ...has.filter((key) => !all.includes(key))];
  return withLevels(step, { ...stepPicked(step).levels, [String(offer.shape)]: keys });
}
