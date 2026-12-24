// What both pointer kits, the flat drawing's and the 3D view's, do with a drag: hold one at a time, and see that every end that
// is not a release puts it back. Escape and a change of mode do, so a mode cannot forget them. Free of the window but for where
// keys are heard, which can be given.

import { dragKey, holdDrag, type HandleDrag } from "../../state/editMode";

/** How far a press on what is selected moves before it is a drag of it, in pixels of the screen. */
export const SLOP = 4;

/** The keys held with a move of a drag. */
export const keysOf = (e: { shiftKey: boolean; ctrlKey: boolean; metaKey: boolean }) => ({ shift: e.shiftKey, ctrl: e.ctrlKey || e.metaKey });

type Keys = Pick<Window, "addEventListener" | "removeEventListener">;

/** One drag at a time, held by the pointer that began it, with `tag` said of it. */
export function dragHolder<T = unknown>(keys: () => Keys = () => window) {
  let drag: { held: HandleDrag; pointer: number; tag: T; end: () => void } | null = null;
  const of = (pointer?: number) => (drag && (pointer === undefined || drag.pointer === pointer) ? drag : null);
  const cancel = (pointer?: number): boolean => {
    const now = of(pointer);
    if (!now) return false;
    now.held.cancel();
    now.end();
    return true;
  };
  return {
    /** The drag held and what was said of it, or null. */
    held: (): { tag: T } | null => drag,
    /**
     * Takes the drag `start` makes, unless one is held or it makes none. `start` is given what to call if the drag ends by
     * itself. `over` is called once, however the drag ends.
     */
    take(pointer: number, tag: T, start: (ended: () => void) => HandleDrag | null, over?: () => void): boolean {
      if (drag) return false;
      let done = false;
      let undo: (() => void) | null = null;
      const end = () => {
        if (done) return;
        done = true;
        undo?.();
      };
      const held = start(end);
      if (!held || done) return false;
      const to = keys();
      const onKey = dragKey(() => void cancel()) as unknown as EventListener;
      to.addEventListener("keydown", onKey, true);
      const letGo = holdDrag(() => void cancel());
      undo = () => {
        to.removeEventListener("keydown", onKey, true);
        letGo();
        drag = null;
        over?.();
      };
      drag = { held, pointer, tag, end };
      return true;
    },
    move(pointer: number, at: [number, number], held: { shift?: boolean; ctrl?: boolean }): void {
      of(pointer)?.held.move(at, held);
    },
    /** True where the pointer was the drag's. */
    release(pointer: number): boolean {
      const now = of(pointer);
      if (!now) return false;
      now.held.release();
      now.end();
      return true;
    },
    /** Puts the drag back: that of `pointer`, or whichever is held. */
    cancel,
  };
}
