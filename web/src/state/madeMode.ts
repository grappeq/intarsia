// What the modes that add a cuboid or a cylinder keep: the sizes typed, for each project on its own and for as long as the page is
// open, and whether a shape is being added. Which mode is on is `editMode.ts`'s. Free of the window.

import { useSyncExternalStore } from "react";
import type { Project } from "../core/types";
import { madeShape, type MadeKind, type MadeShape, type MadeSize } from "../model/madeShape";

type Typed = Partial<Record<MadeSize, number>>;

export interface MadeState {
  /** By the project and the kind: the sizes typed. A field left empty is NaN. */
  typed: ReadonlyMap<string, Typed>;
  /** A shape is being added. */
  adding: boolean;
}

let state: MadeState = { typed: new Map(), adding: false };
const listeners = new Set<() => void>();

function set(change: Partial<MadeState>): void {
  state = { ...state, ...change };
  listeners.forEach((listener) => listener());
}

const subscribe = (listener: () => void): (() => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

export const madeState = (): MadeState => state;
export const useMadeState = (): MadeState => useSyncExternalStore(subscribe, madeState, madeState);

const keyOf = (project: string, kind: MadeKind) => `${project}:${kind}`;

export function typeMade(project: string, kind: MadeKind, name: MadeSize, value: number): void {
  const key = keyOf(project, kind);
  set({ typed: new Map(state.typed).set(key, { ...state.typed.get(key), [name]: value }) });
}

export const setAdding = (adding: boolean): void => set({ adding });

/** Forgets what was typed, for the tests. */
export const forgetMade = (): void => set({ typed: new Map(), adding: false });

/** The sizes a kind starts at. Tall is the stock's thickness, but for a cylinder on the 4th axis, which lies along the bar. */
function starting(kind: MadeKind, project: Pick<Project, "base">): Typed {
  const { thickness, held } = project.base;
  if (kind === "cuboid") return { width: 40, height: 30, tall: thickness };
  return held === "axis" ? { diameter: Math.min(30, thickness), tall: 40 } : { diameter: 30, tall: thickness };
}

/** The shape as its fields have it: what was typed in this project, and the starting size where nothing was. */
export function madeNow(kind: MadeKind, project: Pick<Project, "id" | "base">, typed: MadeState["typed"] = state.typed): MadeShape {
  return madeShape(kind, { ...starting(kind, project), ...typed.get(keyOf(project.id, kind)) });
}
