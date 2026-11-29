// Turning a part read from a STEP file so that up is +Z, and standing it on
// z = 0. Free of the window and of the reader, so that it can be tested.

import type { Up } from "../core/types";

export type { Up };

export const UPS: readonly Up[] = ["+z", "-z", "+y", "-y", "+x", "-x"];

export type P = { x: number; y: number; z: number };

/** For each way up, the turn that takes it to +Z. Each is a turn and no mirror. */
export const TURN: Record<Up, (p: P) => P> = {
  "+z": (p) => ({ x: p.x, y: p.y, z: p.z }),
  "-z": (p) => ({ x: p.x, y: -p.y, z: -p.z }),
  "+y": (p) => ({ x: p.x, y: -p.z, z: p.y }),
  "-y": (p) => ({ x: p.x, y: p.z, z: -p.y }),
  "+x": (p) => ({ x: -p.z, y: p.y, z: p.x }),
  "-x": (p) => ({ x: p.z, y: p.y, z: -p.x }),
};

/**
 * Which way is up, as it was typed: one of the six, "auto", or `null` for
 * anything else. A plus sign in an address comes through as a space, so
 * " z" and "z" are "+z".
 */
export function upOf(text: string | null): Up | "auto" | null {
  if (text === null || text === "" || text === "auto") return "auto";
  const tidy = text.trim().toLowerCase();
  const up = (/^[+-]/.test(tidy) ? tidy : `+${tidy}`) as Up;
  return UPS.includes(up) ? up : null;
}

/** The finest and the coarsest the triangles are asked for, mm. Finer than the first takes minutes. */
export const DEFLECTION = { least: 0.001, most: 10, usual: 0.01 };

/** How far a triangle may lie off the true surface, as it was typed, or `null` for what is no such number. */
export function deflectionOf(text: string | null): number | null {
  if (text === null || text === "") return DEFLECTION.usual;
  const value = Number(text);
  return Number.isFinite(value) && value >= DEFLECTION.least && value <= DEFLECTION.most ? value : null;
}

/** Up along the part's thinnest side; of sides as thin as each other, the first of x, y, z. */
export function thinnest(size: readonly [number, number, number]): Up {
  const axis = (["x", "y", "z"] as const)[size.indexOf(Math.min(...size))];
  return `+${axis}`;
}

/**
 * The triangles of a mesh as nine numbers each, turned so that `up` is +Z
 * and stood on z = 0. `positions` are x, y, z per point, `indices` three
 * points per triangle.
 */
export function stood(positions: ArrayLike<number>, indices: ArrayLike<number>, up: Up): Float32Array {
  const turn = TURN[up];
  const triangles = new Float32Array(indices.length * 3);
  let low = Infinity;
  for (let i = 0; i < indices.length; i++) {
    const p = indices[i] * 3;
    const q = turn({ x: positions[p], y: positions[p + 1], z: positions[p + 2] });
    triangles.set([q.x, q.y, q.z], i * 3);
    low = Math.min(low, q.z);
  }
  for (let i = 2; i < triangles.length; i += 3) triangles[i] -= low;
  return triangles;
}
