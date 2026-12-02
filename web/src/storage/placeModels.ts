// The models of the projects in the place in use. A project kept in a
// folder or on a server has its models kept there too, unless no place has
// them; the browser's own store stays what the page reads models from, and
// is, with a folder or a server, a copy filled from the place when a model
// is wanted and not there. Free of the window, the storage and the core,
// which it is given, so that it can be tested.

import type { Model, ModelStore } from "./modelFile";
import { isFingerprint } from "./modelFile";

/** A place's models, as a folder and a server keep them: by fingerprint, without a name. */
export interface ModelPlace {
  /** The models among `fingerprints` that the place does not keep, or keeps in a file that is not what its name says. */
  lackingModels(fingerprints: string[]): Promise<string[]>;
  /** A model's bytes, or undefined when the place keeps none. */
  getModel(fingerprint: string): Promise<{ bytes: Uint8Array } | undefined>;
  /** Keeps a model. One that is kept already is left as it is. */
  putModel(model: Model): Promise<unknown>;
  /** Takes away the models no project kept there names, but for those in `keep` and those changed since `before`. */
  sweepModels(keep: string[], before: number): Promise<string[]>;
}

/** A place's refusal of a model that is final: putting it again would be refused again, as one too large or not what it says. */
export class RefusedModel extends Error {}

export type FingerprintOf = (bytes: Uint8Array) => Promise<string> | string;

/** Bytes a place gave for a model, when they are what its fingerprint says; undefined when they are not, which is as good as none. */
export async function trusted(fingerprint: string, bytes: Uint8Array, fingerprintOf: FingerprintOf): Promise<Uint8Array | undefined> {
  return (await fingerprintOf(bytes)) === fingerprint ? bytes : undefined;
}

/** A place whose models are checked against their fingerprints as they are read from it: one that is not what it says is not there. */
export function checkedPlace<P extends Pick<ModelPlace, "getModel">>(place: P, fingerprintOf: FingerprintOf): P {
  return {
    ...place,
    getModel: async (fingerprint: string) => {
      const got = await place.getModel(fingerprint);
      return got && (await trusted(fingerprint, got.bytes, fingerprintOf)) ? got : undefined;
    },
  };
}

/** The name a model goes by where none is kept with it: the one the placed part has, where it is known, else the start of its fingerprint. */
export function modelName(fingerprint: string, placed?: string): string {
  return placed || `${fingerprint.slice(0, 12)}.step`;
}

/** What `createSettling` works with. */
export interface Settling {
  /** The place in use, where it is a folder or a server; null where it is the browser, whose store is the place. */
  place(): Promise<Pick<ModelPlace, "lackingModels" | "putModel"> | null>;
  /** The browser's store, which models are taken from. */
  browser: Pick<ModelStore, "get">;
  /**
   * Told when a model could not be put in the place, once until all that is owed has been put. With `refused`, the place's reason
   * for refusing it for good: it is not tried again in this visit, and is told of once.
   */
  failed?(fingerprints: string[], refused?: string): void;
  /** Now, ms since 1970. */
  now?(): number;
}

/** How long a model that could not be put, for want of an answer, is left before it is tried again, ms: a minute. */
export const RETRY_AFTER = 60_000;

/**
 * After a project is put in the place in use, the models it names that the place lacks are put there from the browser's store. A
 * model that could not be put is owed, and is tried again at the next settling, and at `retry`, but not within a minute of the last
 * time it failed, so that a place that does not answer is not sent the same bytes at every save. One the place refused for good
 * (`RefusedModel`) is not tried again in this visit. A model the browser does not have either is passed over: no place has it. Nothing here
 * throws: the project is kept whatever becomes of its models.
 */
export function createSettling(given: Settling) {
  const owed = new Set<string>();
  const refused = new Set<string>();
  // When each model owed last failed.
  const failedAt = new Map<string, number>();
  const now = given.now ?? Date.now;
  // One settling at a time, so that two saves do not put one model twice at once.
  let turn: Promise<unknown> = Promise.resolve();
  let told = false;

  async function work(named: string[], lacking: string[] | undefined): Promise<void> {
    const place = await given.place().catch(() => null);
    if (!place) return;
    const at = now();
    // Refused for good, or failed a moment ago: left out of this round.
    const resting = (fingerprint: string) => refused.has(fingerprint) || (owed.has(fingerprint) && at - (failedAt.get(fingerprint) ?? -Infinity) < RETRY_AFTER);
    const project = [...new Set(named.filter(isFingerprint))];
    const said = lacking?.filter(isFingerprint);
    if (said) {
      // Of the project's models, the place has those it did not say it lacks, whether they were owed or not.
      for (const fingerprint of project) if (!said.includes(fingerprint)) settled(fingerprint);
    }
    // What the place is asked about: the project's models when it did not say, and what is owed from before, which may have been
    // put from elsewhere since.
    const ask = [...new Set([...(said ? [] : project), ...owed])].filter((fingerprint) => !said?.includes(fingerprint) && !resting(fingerprint));
    const wanted = new Set((said ?? []).filter((fingerprint) => !resting(fingerprint)));
    if (ask.length > 0) {
      try {
        const lacks = await place.lackingModels(ask);
        for (const fingerprint of ask) {
          if (lacks.includes(fingerprint)) wanted.add(fingerprint);
          else settled(fingerprint);
        }
      } catch {
        // The place cannot say: what it was asked about is owed, to be asked again.
        for (const fingerprint of ask) owe(fingerprint);
      }
    }
    for (const fingerprint of wanted) {
      try {
        const model = await given.browser.get(fingerprint);
        if (!model) {
          // In no place: nothing to put, and nothing owed.
          settled(fingerprint);
          continue;
        }
        await place.putModel({ fingerprint, name: model.name, bytes: model.bytes });
        settled(fingerprint);
      } catch (error) {
        if (error instanceof RefusedModel) {
          settled(fingerprint);
          refused.add(fingerprint);
          given.failed?.([fingerprint], error.message);
        } else owe(fingerprint);
      }
    }
    say();
  }

  function owe(fingerprint: string): void {
    owed.add(fingerprint);
    failedAt.set(fingerprint, now());
  }
  function settled(fingerprint: string): void {
    owed.delete(fingerprint);
    failedAt.delete(fingerprint);
  }

  /** Says, once, that something is owed; and is ready to say so again once nothing is. */
  function say(): void {
    if (owed.size === 0) told = false;
    else if (!told) {
      told = true;
      given.failed?.([...owed]);
    }
  }

  function queued(named: string[], lacking: string[] | undefined): Promise<void> {
    const done = turn.then(() => work(named, lacking)).catch(() => undefined);
    turn = done;
    return done;
  }

  return {
    /**
     * Puts the models a project names that the place lacks, and tries again what is owed. `lacking` is what the place said it lacks
     * when the project was put, as a server does; without it, the place is asked.
     */
    settle: (named: string[], lacking?: string[]): Promise<void> => queued(named, lacking),
    /** Tries again to put what is owed. */
    retry: (): Promise<void> => (owed.size === 0 ? turn.then(() => undefined) : queued([], undefined)),
    /** The fingerprints of the models owed to the place. */
    owed: (): string[] => [...owed],
    /** The fingerprints of the models the place refused for good, in this visit. */
    refused: (): string[] => [...refused],
  };
}

/** What `createFetching` works with. */
export interface Fetching {
  /** The browser's store. */
  browser: Pick<ModelStore, "get" | "put" | "has">;
  /** The place in use, where it is a folder or a server, its models checked as they are read (`checkedPlace`); null where it is the browser. */
  place(): Promise<Pick<ModelPlace, "getModel" | "lackingModels"> | null>;
  /** The name of the part placed of a model in the open project, where there is one. */
  nameOf?(fingerprint: string): string | undefined;
}

/**
 * The models as the page has them: from the browser's store, and when it has not one, fetched from the place in use, checked, and
 * kept in the browser. A model fetched is kept under the name its part has where that is known.
 */
export function createFetching(given: Fetching): ModelStore {
  const fetching = new Map<string, Promise<Model | undefined>>();

  async function fetched(fingerprint: string): Promise<Model | undefined> {
    const place = await given.place();
    if (!place) return undefined;
    const got = await place.getModel(fingerprint);
    if (!got) return undefined;
    const model: Model = { fingerprint, name: modelName(fingerprint, given.nameOf?.(fingerprint)), bytes: got.bytes };
    // Read all the same when it cannot be kept: it is what the place has.
    await given.browser.put(model).catch(() => undefined);
    return model;
  }

  return {
    async get(fingerprint) {
      const here = await given.browser.get(fingerprint);
      if (here) return here;
      let going = fetching.get(fingerprint);
      if (!going) {
        going = fetched(fingerprint).finally(() => fetching.delete(fingerprint));
        fetching.set(fingerprint, going);
      }
      return going;
    },
    put: (model) => given.browser.put(model),
    async has(fingerprint) {
      if (await given.browser.has(fingerprint)) return true;
      const place = await given.place();
      return !!place && (await place.lackingModels([fingerprint])).length === 0;
    },
  };
}
