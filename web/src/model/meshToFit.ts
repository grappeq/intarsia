// A body with more triangles than the core keeps of a part is meshed again,
// with its surface allowed to turn further from one triangle to the next, so
// that it can be cut. How far a triangle may lie off the true surface stays.
// Only types are imported: nothing here runs but what it is given.

import type { Mesh, OcctKernel, ShapeHandle } from "occt-wasm";
import type { ReadOptions } from "./readStep";

/** The most triangles a part may have for a step that needs it: the core's `BuildParts::MOST_TRIANGLES` (crates/inlay-wasm). */
export const MOST_TRIANGLES = 1_000_000;

/** The furthest the surface is ever let turn from one triangle to the next, radians. */
export const COARSEST_ANGLE = 0.2;

/** How full of the most a body that is meshed again is aimed to be. */
const AIM = 0.9;

/**
 * How many triangles of a mesh the core keeps, however the part is placed: it leaves out one with two corners at one point, which has
 * no size. It leaves out those that stand upright too, but which do hangs on how the part is placed, so they are counted here.
 */
function sized({ positions, indices }: Mesh): number {
  const same = (a: number, b: number) => positions[a * 3] === positions[b * 3] && positions[a * 3 + 1] === positions[b * 3 + 1] && positions[a * 3 + 2] === positions[b * 3 + 2];
  let count = 0;
  for (let i = 0; i < indices.length; i += 3) {
    const [a, b, c] = [indices[i], indices[i + 1], indices[i + 2]];
    if (!same(a, b) && !same(b, c) && !same(c, a)) count++;
  }
  return count;
}

/** The count that is held against `most`: the plain one where that is within it already, which needs no looking through. */
const countOf = (mesh: Mesh, most: number): number => (mesh.indices.length / 3 <= most ? mesh.indices.length / 3 : sized(mesh));

/** A body's mesh, the shape it was made of, whose faces its groups are, and the angle where it is not the one asked for. */
export interface Meshed {
  solid: ShapeHandle;
  mesh: Mesh;
  angle?: number;
}

/**
 * Meshes a body as `options` says. One with more than `most` triangles is meshed once more at the angle that should bring it to nine
 * tenths of that, and if that is not enough at `COARSEST_ANGLE`. One that does not fit even so is given as `options` says, for the
 * core to refuse.
 *
 * The reader keeps a shape's triangles on it, and gives them again whatever it is asked for next: each further mesh is of a copy of
 * the body, which has none.
 */
export function meshToFit(k: OcctKernel, solid: ShapeHandle, { deflection, angle }: ReadOptions, most = MOST_TRIANGLES): Meshed {
  const meshOf = (shape: ShapeHandle, angularDeflection: number) => k.meshShape(shape, { linearDeflection: deflection, angularDeflection });
  let count: number;
  // The first mesh is not held on to while another is made: the shape has it still, and gives it again.
  {
    const mesh = meshOf(solid, angle);
    count = countOf(mesh, most);
    if (count <= most) return { solid, mesh };
  }
  let coarser = Math.min(COARSEST_ANGLE, angle * Math.sqrt(count / (AIM * most)));
  while (coarser > angle) {
    let copy: ShapeHandle | undefined;
    try {
      copy = k.copy(solid);
      const mesh = meshOf(copy, coarser);
      if (mesh.indices.length >= 3 && countOf(mesh, most) <= most) return { solid: copy, mesh, angle: coarser };
    } catch {
      // As of a reader out of memory: the body is read as it was before.
    }
    if (copy !== undefined) k.release(copy);
    if (coarser >= COARSEST_ANGLE) break;
    coarser = COARSEST_ANGLE;
  }
  return { solid, mesh: meshOf(solid, angle) };
}
