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

/** How little of a triangle's normal may point up for the core to call it upright, and leave it out: its `UPRIGHT` (model.rs). */
const UPRIGHT = 1e-4;

/**
 * How many triangles of a mesh the core counts. It leaves out one of no size, and one that stands upright, which hangs on how the
 * part is placed: `least` is the count with the best of the file's three axes up, `most` that of any placing.
 */
function counted({ positions, indices }: Mesh): { least: number; most: number } {
  let most = 0;
  const upright = [0, 0, 0];
  for (let i = 0; i < indices.length; i += 3) {
    const [a, b, c] = [indices[i] * 3, indices[i + 1] * 3, indices[i + 2] * 3];
    const [ux, uy, uz] = [positions[b] - positions[a], positions[b + 1] - positions[a + 1], positions[b + 2] - positions[a + 2]];
    const [vx, vy, vz] = [positions[c] - positions[a], positions[c + 1] - positions[a + 1], positions[c + 2] - positions[a + 2]];
    const [x, y, z] = [uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx];
    const size = Math.sqrt(x * x + y * y + z * z);
    if (size === 0) continue;
    most++;
    if (Math.abs(x) <= UPRIGHT * size) upright[0]++;
    if (Math.abs(y) <= UPRIGHT * size) upright[1]++;
    if (Math.abs(z) <= UPRIGHT * size) upright[2]++;
  }
  return { least: most - Math.max(...upright), most };
}

/** `counted`, which looks through the triangles only where there are more than `most` of them. */
const countOf = (mesh: Mesh, most: number): { least: number; most: number } =>
  mesh.indices.length / 3 <= most ? { least: mesh.indices.length / 3, most: mesh.indices.length / 3 } : counted(mesh);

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
 * A body that a step takes today, lying on one side or another, is left as it is, whatever it has upright; one meshed again fits
 * however it is placed.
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
    const has = countOf(mesh, most);
    count = has.most;
    if (has.least <= most) return { solid, mesh };
  }
  let coarser = Math.min(COARSEST_ANGLE, angle * Math.sqrt(count / (AIM * most)));
  while (coarser > angle) {
    let copy: ShapeHandle | undefined;
    try {
      copy = k.copy(solid);
      const mesh = meshOf(copy, coarser);
      if (mesh.indices.length >= 3 && countOf(mesh, most).most <= most) return { solid: copy, mesh, angle: coarser };
    } catch {
      // As of a reader out of memory: the body is read as it was before.
    }
    if (copy !== undefined) k.release(copy);
    if (coarser >= COARSEST_ANGLE) break;
    coarser = COARSEST_ANGLE;
  }
  return { solid, mesh: meshOf(solid, angle) };
}
