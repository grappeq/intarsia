// What an agent is told of a Facing that cuts into a part of a 3D model: a FAULT, though a Facing is tied to nothing and its shapes are
// drawn ones, since no Facing is meant to cut a part. The core keeps such a cut apart (`faced`) from a tied step's and a drawn step's.
// Free of the window and of the core.

const r3 = (n: number) => Math.round(n * 1000) / 1000;

/** Said once with the answer, after what a tied step's cut is. */
export const FACING_MEANING =
  " A Facing that took material out of a part (tookOutByFacing) made a FAULT too, though it is not tied to the model: report it to the user. Its step's warning names a depth that stays clear of the part, where one can be named.";

/** The line of a Facing's cut; `by` says which Facing. */
export function facingSays(by: string, most: number): string {
  return `FAULT: ${by} took up to ${r3(most)} mm out of the part`;
}
