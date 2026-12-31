// What the 3D view asks of whatever is being picked on the parts there, the faces of a lathe profile or grooves: what a triangle is,
// how each is lit, and what a click does. The view knows no word of either. Free of the window.

import type { GrooveList } from "../core/types";
import { clickThread } from "./barPicking";
import { ANOTHER_KIND, clickGroove, pickedGrooves, type P3 } from "./grooves";
import { faceHit, faceLooks, type FacePicking } from "./latheFaces";

/** Something to pick, by its number, or why nothing is picked there. */
export type PickHit = { pick: number } | { reason: string };

export interface PartPicking {
  /** Whether a triangle with nothing here is left to the shapes, as where no step is open. */
  through: boolean;
  /** A change of it means the parts are to be lit anew. */
  key: string;
  /** What the triangle of the part's mesh is; null for nothing of this picking. */
  hit(part: number, triangle: number): PickHit | null;
  /** By triangle of the part's mesh, of `count`: 1 picked, 2 pointed at, 0 neither. `hot` is the pick of this part pointed at, or -1. */
  looks(part: number, count: number, hot: number): Uint8Array;
  click(part: number, pick: number): void;
  /** What is pointed at, or null. */
  point?(hot: { part: number; pick: number } | null): void;
}

export function facesPicking(picking: FacePicking, toggle: (face: number) => void): PartPicking {
  return {
    through: false,
    key: `faces:${picking.model}:${picking.picked.map((one) => one.first).join(",")}:${picking.faces?.length}`,
    hit(part, triangle) {
      const found = faceHit(picking, part, triangle);
      return found && "face" in found ? { pick: found.face } : found;
    },
    looks: (part, count, hot) => faceLooks(picking, part, count, hot),
    click: (_, pick) => toggle(pick),
  };
}

export interface GroovePickingInput {
  /** No step is open: a groove of another kind starts the choice anew, and every other triangle is the shapes'. */
  free: boolean;
  key: string;
  /** The list of a part that is picked on, null for any other and while it is not known. */
  list(part: number): GrooveList | null;
  picked(part: number): readonly P3[];
  /** The panel's row is pointed at: the picked grooves are lit as pointed at. */
  lit: boolean;
  set(part: number, picked: P3[]): void;
  /** A picked groove is pointed at, or nothing is. */
  onPicked?(pointed: boolean): void;
  /** By triangle of a part, its drawn thread from 1 (`threadTriangles`): with no step open a click anywhere on one picks it whole. */
  surface?(part: number): Uint16Array | null;
  /** Grooves lit as pointed at besides, as of a thread whose row is. */
  alsoHot?(part: number): readonly number[];
  /** The groove pointed at, or null. */
  onHot?(hot: { part: number; groove: number } | null): void;
  /** Why a click does nothing on a part whose list is not known yet, or null for a part that is not picked on. */
  unread?(part: number): string | null;
}

export function groovePicking(input: GroovePickingInput): PartPicking {
  const grooveAt = (list: GrooveList, triangle: number) => (list.of[triangle] ?? 0) - 1;
  // With no step open a drawn thread is one thing, its crests with it.
  const threadAt = (list: GrooveList, surface: Uint16Array | null, triangle: number) => (input.free && surface ? list.threads[(surface[triangle] ?? 0) - 1] : undefined);
  const threadOf = (list: GrooveList, groove: number) => (input.free ? list.threads.find((thread) => thread.grooves.includes(groove)) : undefined);
  return {
    through: input.free,
    key: `grooves:${input.free}:${input.lit}:${input.key}`,
    hit(part, triangle) {
      const list = input.list(part);
      const why = list ? null : (input.unread?.(part) ?? null);
      if (why) return { reason: why };
      const thread = list && threadAt(list, input.surface?.(part) ?? null, triangle);
      const at = thread ? thread.grooves[0] : list ? grooveAt(list, triangle) : -1;
      if (!list || at < 0) return null;
      const clicked = clickGroove(list, input.picked(part), at);
      return "refused" in clicked && !input.free ? { reason: ANOTHER_KIND } : { pick: at };
    },
    looks(part, count, hot) {
      const looks = new Uint8Array(count);
      const list = input.list(part);
      if (!list) return looks;
      const picked = new Set(pickedGrooves(list, input.picked(part)));
      const surface = input.surface?.(part) ?? null;
      const also = new Set(input.alsoHot?.(part));
      const hotThread = threadOf(list, hot);
      for (let i = 0; i < count; i++) {
        const thread = threadAt(list, surface, i);
        const at = thread ? thread.grooves[0] : grooveAt(list, i);
        if (at < 0) continue;
        if (at === hot || (hotThread && hotThread === thread) || also.has(at) || (input.lit && picked.has(at))) looks[i] = 2;
        else if (picked.has(at)) looks[i] = 1;
      }
      return looks;
    },
    click(part, pick) {
      const list = input.list(part);
      if (!list) return;
      const thread = threadOf(list, pick);
      if (thread) {
        const whole = clickThread(list, input.picked(part), thread);
        // Another kind picked before: the thread starts the choice anew.
        input.set(part, "picked" in whole ? whole.picked : thread.grooves.map((groove) => list.grooves[groove].at));
        return;
      }
      const clicked = clickGroove(list, input.picked(part), pick);
      if ("picked" in clicked) input.set(part, clicked.picked);
      else if (input.free) input.set(part, [list.grooves[pick].at]);
    },
    point(hot) {
      const list = hot && input.list(hot.part);
      input.onPicked?.(!!list && pickedGrooves(list, input.picked(hot.part)).includes(hot.pick));
      input.onHot?.(list && hot ? { part: hot.part, groove: hot.pick } : null);
    },
  };
}
