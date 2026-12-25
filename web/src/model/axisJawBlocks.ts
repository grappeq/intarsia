// The stepped jaws of the chucks as the 3D view draws them: a block for each of the jaw's steps, as the core says they stand on the
// bar. Free of the window and of three.js.

import type { JawsOnBar, MaterialHeld } from "../core/types";

/** A block from x `from` to x `to`, from `inner` to `outer` from the axis. */
export interface JawBlock {
  from: number;
  to: number;
  inner: number;
  outer: number;
}

export interface JawBlocks {
  /** `face`: x of the chuck's face, behind the jaws. */
  first: { face: number; blocks: JawBlock[] };
  second: { face: number; blocks: JawBlock[] } | null;
  /** How thick a jaw is across, mm. */
  thick: number;
  /** How far the jaws are turned about the axis, radians: at a slant the bar is. */
  tilt: number;
}

/**
 * The jaws on the bar `held` describes, their tips where the bar says how much of it is in them. Null with no jaw typed, a face the
 * jaw does not have, or while it is not said how much of the bar is in the chuck. A second chuck not said how much it holds has none.
 */
export function jawBlocks(jaws: JawsOnBar | null | undefined, held: MaterialHeld, tilt = 0): JawBlocks | null {
  const thick = held.module.jaws?.value?.thick;
  if (!jaws?.chuck || !jaws.steps || thick === undefined || held.inChuck === null || held.inChuck === undefined) return null;
  // A step wholly past the axis is none.
  const steps = jaws.steps.filter((s) => s.outer > s.inner);
  const face = jaws.chuck.at(-1)!.from;
  // `towards`: which way from the tips the chuck lies, -1 the first and 1 the second.
  const chuck = (tips: number, towards: 1 | -1) => ({
    face: tips + towards * face,
    blocks: steps.map((s) => {
      const [a, b] = [tips + towards * s.from, tips + towards * s.to];
      return { from: Math.min(a, b), to: Math.max(a, b), inner: s.inner, outer: s.outer };
    }),
  });
  const far = held.noToolGoes?.secondChuck?.beginsAt;
  const second = far === null || far === undefined || held.inFarChuck === null || held.inFarChuck === undefined ? null : chuck(far, 1);
  return { first: chuck(held.inChuck, -1), second, thick, tilt };
}
