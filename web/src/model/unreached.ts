// What no side of the list reaches of a part (`modelUnreached`), kept for the visit as the notes of a part are: asked for when a
// card wants it, and asked again when what it hangs on changes: the part (its file, body, side up, tilt, place, turn and lift), the
// material's size, the list's turns and the lathe profiles of the part. Free of the window, the reader and the core, which it is given, so that it can be tested.

import type { PlacedModel, Project, Unreached } from "../core/types";
import { isTurn } from "../state/turn";
import { movesKey } from "./lie";
import { stanceOf } from "./stance";

/** The most answers kept at once: a part moved about is asked about at each place it comes to rest. */
const KEPT = 64;

/** Whether a turn over that counts stands in the list, as a text part of the key: which steps are turns, with which moves, and suppressed or not. */
const turnsOf = (project: Project): string => project.steps.filter((step) => isTurn(step.task)).map((step) => `${step.id}${step.task.type === "turn" ? movesKey(step.task) : ""}${step.suppressed ? "!" : ""}`).join(",");

/** The lathe profiles that turn the part, as a text part of the key: from where to where along it each goes, or which faces. Those suppressed turn nothing. */
const profilesOf = (project: Project, model: PlacedModel): string =>
  project.base.held !== "axis" ? "" : project.steps.flatMap((step) => (step.task?.type === "lathe" && !step.suppressed && step.task.model === model.id ? [step.task.faces ? JSON.stringify(step.task.faces.picked) : `${step.task.from ?? ""}-${step.task.to ?? ""}`] : [])).join(",");

/**
 * What the answer depends on, as a text: the part as it is placed, the material's size, the list's turns and what of the part is turned. Where the drawing
 * does not place the part, the part alone.
 */
export function unreachedKey(project: Project, model: PlacedModel): string {
  const design = project.design;
  const profiles = profilesOf(project, model);
  return JSON.stringify([project.id, model.id, model.fingerprint, model.body ?? null, stanceOf(model), model.at, model.turn ?? 0, model.lift ?? 0, model.size, project.base.thickness, design?.width, design?.height, design?.scale, design?.mirror, turnsOf(project), ...(profiles ? [profiles] : [])]);
}

/** The kept answers: `null` is an answer, for a list with no turn that counts. */
export function createUnreachedNotes(ask: (project: Project, model: PlacedModel) => Promise<Unreached | null>) {
  const known = new Map<string, { unreached: Unreached | null } | { failed: string }>();
  const asked = new Map<string, Promise<void>>();
  let looks = 0;
  const hearers = new Set<() => void>();
  const told = () => {
    looks++;
    for (const hearer of [...hearers]) hearer();
  };
  const keep = (key: string, value: { unreached: Unreached | null } | { failed: string }) => {
    known.delete(key);
    known.set(key, value);
    while (known.size > KEPT) known.delete(known.keys().next().value as string);
  };
  return {
    /**
     * What no side reaches of a part, as of the project now: an `Unreached`, or null where nothing is to be said (no turn that
     * counts, a part not placed, no triangles); undefined while it is not known, and when it could not be had.
     */
    get(project: Project, model: PlacedModel): Unreached | null | undefined {
      const one = known.get(unreachedKey(project, model));
      return one && "unreached" in one ? one.unreached : undefined;
    },
    /** Asks for a part's answer where none is kept, once for what it hangs on. Null when there is nothing to wait for. */
    ask(project: Project, model: PlacedModel): Promise<void> | null {
      const key = unreachedKey(project, model);
      if (known.has(key)) return null;
      let going = asked.get(key);
      if (!going) {
        going = ask(project, model).then(
          (unreached) => (keep(key, { unreached }), told()),
          (error: unknown) => (keep(key, { failed: error instanceof Error ? error.message : String(error) }), told()),
        );
        going.finally(() => asked.delete(key));
        asked.set(key, going);
      }
      return going;
    },
    /** Why an answer could not be had, for a part, or undefined. */
    failure(project: Project, model: PlacedModel): string | undefined {
      const one = known.get(unreachedKey(project, model));
      return one && "failed" in one ? one.failed : undefined;
    },
    /** Forgets what could not be had, so that it is asked again: for when a model's file has been brought. */
    lookAgain(): void {
      for (const [key, one] of known) if ("failed" in one) known.delete(key);
      told();
    },
    hear(hearer: () => void): () => void {
      hearers.add(hearer);
      return () => void hearers.delete(hearer);
    },
    looks: () => looks,
  };
}
