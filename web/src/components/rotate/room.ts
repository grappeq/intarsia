// The room a view has for the Rotate mode's handles, as the page lays it out: the floating panels and buttons over the drawing and
// the 3D view, which a handle keeps clear of.

import { overlaps, type Rect } from "../../model/handlePlaces";

const OVER = ".canvas-bar > *, .canvas-zoom, .canvas-readout";

/** The boxes of what floats over the view `wrap`, in the window's pixels. */
export function blockersOf(wrap: Element | null | undefined): Rect[] {
  return [...(wrap?.querySelectorAll(OVER) ?? [])].map((one) => one.getBoundingClientRect()).filter((r) => r.width > 0 && r.height > 0).map((r) => [r.left, r.top, r.right, r.bottom]);
}

/** Calls `changed` when the view or what floats over it changes its size, comes or goes. Gives back what stops that. */
export function watchRoom(wrap: Element | null | undefined, changed: () => void): () => void {
  if (!wrap) return () => undefined;
  const sizes = new ResizeObserver(changed);
  const watch = () => {
    sizes.disconnect();
    sizes.observe(wrap);
    wrap.querySelectorAll(OVER).forEach((one) => sizes.observe(one));
  };
  const bar = wrap.querySelector(".canvas-bar");
  const comes = new MutationObserver(() => {
    watch();
    changed();
  });
  if (bar) comes.observe(bar, { childList: true, subtree: true });
  watch();
  return () => {
    sizes.disconnect();
    comes.disconnect();
  };
}

/** The readout tells of the selection and takes no press: where no place clear of it was left for a handle, or for the point
 * turned about, it makes way. Hidden, it keeps its box, so it is not shown and hidden by turns. */
export function clearReadout(handles: SVGGElement | null): void {
  const readout = handles?.ownerSVGElement?.parentElement?.querySelector(".canvas-readout");
  if (!readout) return;
  const box = (el: Element): Rect => {
    const r = el.getBoundingClientRect();
    return [r.left, r.top, r.right, r.bottom];
  };
  const under = [...handles!.querySelectorAll(".disc, .rotate-dot")].some((el) => overlaps(box(el), box(readout)));
  readout.classList.toggle("under-handle", under);
}
