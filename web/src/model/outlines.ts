// What is known of the outlines of placed models: each worked out once by
// the core from the part the reader gave, and kept for the visit. Free of the
// window, the reader and the core, which it is given, so that it can be
// tested.

import type { PlacedModel } from "../core/types";
import { atCorner, outlineKey, type Outline } from "./outline";
import { MissingModel } from "./parts";
import type { ReadPart } from "./reader";

/**
 * What is known of what is worked out from a model, its outline unless said otherwise: that, or that the model's file is not kept
 * here, or that it could not be read.
 */
export type Known<T = Outline[]> = { outlines: T } | { missing: true } | { failed: string };

/** How long it is taken as known that an outline could not be had, ms. After that it is tried again when it is next asked for. */
export const TRY_AGAIN = 10_000;

/**
 * The outlines of placed models. `partOf` gives a model's part, failing as a `MissingModel` for one that is not kept; `outlineOf`
 * is the core's working out of the outline of a part placed as a model says. It is given the model at the stock's corner, on its
 * bottom, so that what it works out serves wherever the part lies. Whatever else is worked out from a part so placed, such as its
 * triangles for showing it, is kept the same way.
 */
export function createOutlines<T = Outline[]>(
  partOf: (fingerprint: string) => Promise<ReadPart>,
  outlineOf: (part: ReadPart, model: PlacedModel) => Promise<T>,
  now: () => number = Date.now,
) {
  const known = new Map<string, { what: Known<T>; at: number }>();
  const asked = new Map<string, Promise<void>>();
  // How often a model has been looked for again, and who is to hear of it: a drawing on screen then asks anew.
  let looks = 0;
  const hearers = new Set<() => void>();

  /** True when nothing more is to be found out: the outline is had, or it was found a moment ago that it cannot be. */
  function settled(key: string): boolean {
    const one = known.get(key);
    return one !== undefined && ("outlines" in one.what || now() - one.at < TRY_AGAIN);
  }

  /** Finds out a model's outline, unless that is settled: answers when it is known, or null when there is nothing to wait for. */
  function ask(model: PlacedModel): Promise<void> | null {
    const key = outlineKey(model);
    if (settled(key)) return null;
    let going = asked.get(key);
    if (!going) {
      const began = looks;
      going = partOf(model.fingerprint)
        .then((part) => outlineOf(part, atCorner(model)))
        .then(
          (outlines) => {
            known.set(key, { what: { outlines }, at: now() });
            return false;
          },
          (error: unknown) => {
            // Looked for again while this was under way: what it lacked may be there now, so it says nothing and is tried anew.
            if (looks !== began) return true;
            known.set(key, { what: error instanceof MissingModel ? { missing: true } : { failed: error instanceof Error ? error.message : String(error) }, at: now() });
            return false;
          },
        )
        .then((again) => {
          asked.delete(key);
          if (again) return ask(model) ?? undefined;
        });
      asked.set(key, going);
    }
    return going;
  }

  return {
    ask,
    /** What is known of a model's outline, or undefined while it is first being found out. */
    get: (model: PlacedModel): Known<T> | undefined => known.get(outlineKey(model))?.what,
    /** Forgets that a model's outline could not be had, so that it is looked for again: for when its file has been brought. */
    lookAgain(fingerprint: string): void {
      for (const [key, one] of known) if (key.startsWith(`${fingerprint}|`) && !("outlines" in one.what)) known.delete(key);
      looks++;
      for (const hearer of [...hearers]) hearer();
    },
    /** Tells `hearer` whenever a model is looked for again. Gives back what stops that. */
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => void hearers.delete(hearer);
    },
    /** How often a model has been looked for again. */
    looks: () => looks,
  };
}

/** What is said beside a part's name of an outline that is not there, or nothing. `where` ends "not kept ...": where models are kept. */
export function unreadNote(known: Known<unknown> | undefined, where = "in this browser"): string {
  if (!known || "outlines" in known) return "";
  return "missing" in known ? ` (its STEP file is not kept ${where})` : " (its STEP file could not be read)";
}
