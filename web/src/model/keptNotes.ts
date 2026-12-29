// What the core found of a part that is no shape of it, kept in the browser from
// one visit to the next, beside the parts: by the model, its body, how it
// stands, and what made it, so that what an older core or reader found is never
// taken for the present one's. Free of the window and the store, which it is
// given, so that it can be tested. A store that fails is as one with nothing.

import type { PlacedModel } from "../core/types";
import { NOTES, type StoredPart } from "../storage/db";
import { standingKey, type KeptNotes, type NotesStore } from "./notes";

/** How the page makes its notes of what the core answers: raised when that changes, so that notes kept before are worked out anew. */
export const NOTES_MADE = 1;

export interface NotesPlace {
  get(key: string): Promise<StoredPart | undefined>;
  put(notes: StoredPart, same: string): Promise<unknown>;
}

const numbers = (value: unknown, n: number) => Array.isArray(value) && value.length === n && value.every((v) => typeof v === "number" && Number.isFinite(v));
const texts = (value: unknown) => Array.isArray(value) && value.every((v) => typeof v === "string");

/** True for what notes are. What was kept by a version that held them otherwise, or is broken, is not. */
export function isNotes(value: unknown): value is KeptNotes {
  const kept = value as Partial<KeptNotes> | null | undefined;
  const placed = kept?.placed as Partial<PlacedModel> | null | undefined;
  return (
    !!kept &&
    !!placed &&
    typeof placed.fingerprint === "string" &&
    typeof placed.up === "string" &&
    numbers(placed.at, 2) &&
    numbers(placed.size, 3) &&
    texts(kept.notes) &&
    texts(kept.holes) &&
    texts(kept.plain) &&
    (kept.unreached === undefined || (typeof kept.unreached === "number" && Number.isFinite(kept.unreached)))
  );
}

/**
 * The notes kept in `place`. `madeBy` names the core, the reader and how they are asked; with it "", which is where the core is not
 * known, nothing is kept and nothing read.
 */
export function createKeptNotes(place: NotesPlace, madeBy: string): NotesStore {
  const same = `${NOTES}${madeBy}|`;
  const keyOf = (model: PlacedModel) => `${same}${standingKey(model)}`;
  return {
    async get(model) {
      if (!madeBy) return undefined;
      try {
        const kept = (await place.get(keyOf(model)))?.part;
        return isNotes(kept) && standingKey(kept.placed) === standingKey(model) ? kept : undefined;
      } catch {
        return undefined;
      }
    },
    async put(model, notes) {
      if (!madeBy) return;
      try {
        await place.put({ key: keyOf(model), fingerprint: model.fingerprint, added: Date.now(), part: notes }, same);
      } catch {
        // Not kept: they are worked out again next time.
      }
    },
  };
}
