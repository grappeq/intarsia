// A size typed in the Scale mode for a cuboid or a cylinder made here. The core takes a while, so it waits in the same line as the
// other scalings of a part (`scaleParts.ts`): it is made after those asked before it, on the sizes the part has then, and never
// while a handle is held. Free of the window: the store and the core are given to it.

import type { Fractions } from "../model/resizeMade";
import type { MadeSize } from "../model/madeShape";
import type { Replaced } from "../model/replace";
import { ANCHORS } from "./anchors";
import { editMode } from "./editMode";
import type { Turned } from "./rotateTurned";
import { setScaleFault } from "./scaleMode";
import { freePartLine, queuePart, takePartLine } from "./scaleParts";

export interface MadeHost {
  /** The open project's id. */
  project(): string;
  /** Whether the open project has this part. */
  has(part: number): boolean;
  /** `resizeMade`, with the part shown as being written meanwhile. */
  resize(part: number, sizes: Partial<Record<MadeSize, number>>, about: Fractions): Promise<Replaced>;
  say(notice: { kind: "info" | "error"; text: string }): void;
}

interface Asked {
  /** What was selected and the reference point: `Turned.key`. */
  key: string;
  name: MadeSize;
  value: number;
}

interface MadeSizes {
  /** Typed and not yet made or refused, oldest first: what the fields show meanwhile. */
  asked: readonly Asked[];
  /** How many of each field's sizes have been made or refused: it then shows what holds. */
  settled: Record<MadeSize, number>;
}

const NONE = { width: 0, height: 0, tall: 0, diameter: 0 };
const HEIGHT = { bottom: 0, middle: 0.5, top: 1 } as const;
const GONE = "Not resized: it is no longer there, or another project is open.";

let state: MadeSizes = { asked: [], settled: NONE };
const listeners = new Set<() => void>();

function set(change: Partial<MadeSizes>): void {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
}

export const madeState = (): MadeSizes => state;

export function subscribeMadeSizes(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

/** The sizes typed for what `key` names that are still to be made, the last of each. */
export const madeAsked = (key: string, of: MadeSizes = state): Partial<Record<MadeSize, number>> =>
  Object.fromEntries(of.asked.filter((one) => one.key === key).map((one) => [one.name, one.value]));

/** Forgets what was asked, for the tests. */
export const forgetMadeSizes = (): void => set({ asked: [], settled: NONE });

/** A size is over: the oldest asked leaves the list and the next one begins. */
function done(name: MadeSize): void {
  set({ asked: state.asked.slice(1), settled: { ...state.settled, [name]: state.settled[name] + 1 } });
  freePartLine();
}

/** Said in the mode's row, or as a notice where the mode is over. */
function refused(host: MadeHost, key: string, text: string): void {
  if (editMode() === "scale") setScaleFault({ key, text });
  else host.say({ kind: "error", text: /resized/.test(text) ? text : `Not resized. ${text}` });
}

/** A size typed into one of the fields of the part `turned` is of. */
export function typeMadeSize(host: MadeHost, turned: Turned, name: MadeSize, value: number): void {
  const part = turned.part?.id;
  if (part === undefined || !Number.isFinite(value)) return;
  const { key, target } = turned;
  // The reference point as it was when the size was typed.
  const about: Fractions = [...ANCHORS[target.anchor].at, HEIGHT[target.zRef]];
  setScaleFault(null);
  set({ asked: [...state.asked, { key, name, value }] });
  queuePart(() => {
    takePartLine();
    if (host.project() !== target.project || !host.has(part)) {
      host.say({ kind: "info", text: GONE });
      return done(name);
    }
    void host
      .resize(part, { [name]: value }, about)
      .then((got) => {
        if (got.how !== "same") host.say({ kind: "info", text: got.text });
      })
      .catch((error: unknown) => refused(host, key, error instanceof Error ? error.message : String(error)))
      .finally(() => done(name));
  });
}
