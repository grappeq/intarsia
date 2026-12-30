// The draws of a 3D view, no more than one a frame however many things ask for one. Free of the window: the frames are handed in.

export interface Draws {
  /** Draws with the next frame, once for all that ask before it. */
  ask(): void;
  /** Draws at once, in the place of a draw that was asked for. */
  now(): void;
  /** Lets go of a draw that was asked for: the view is taken down. */
  stop(): void;
}

export function drawOnce(draw: () => void, frame: (then: () => void) => number = requestAnimationFrame, drop: (id: number) => void = cancelAnimationFrame): Draws {
  let due: number | null = null;
  const stop = () => {
    if (due !== null) drop(due);
    due = null;
  };
  return {
    ask() {
      due ??= frame(() => {
        due = null;
        draw();
      });
    },
    now() {
      stop();
      draw();
    },
    stop,
  };
}
