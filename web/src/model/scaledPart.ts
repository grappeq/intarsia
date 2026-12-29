// A part of another size than in its file. It is made here, once, of the part the reader gives, and is an ordinary part of that
// size from then on: its triangles and every length its faces say are larger or smaller, and nothing after this, on the page or in
// the core, multiplies by a scale. What a placing's `scale` is for elsewhere is to name which size is meant (`partName`), in every
// key a part, or anything worked out of one, is kept under. Free of the window, the reader and the core.

import type { PlacedModel } from "../core/types";
import { DEFLECTION, type PartFace, type ReadPart, type ReadWatch } from "./reader";

/** The least and the most a part may be of its size in the file: the core's `scaled::LEAST` and `MOST`. */
export const LEAST_SCALE = 0.1;
export const MOST_SCALE = 10;

/** Which part is meant: the model's file, and how many times its size the part is, missing for as it is. */
export type PartOf = Pick<PlacedModel, "fingerprint" | "scale">;

/**
 * What a part read is named by wherever it is kept or asked about: the fingerprint of its file, and after it the scale where it has
 * one. Of a type of its own, made here alone, so that a fingerprint by itself, which names a part of any size, is not taken for it.
 */
export type PartName = string & { readonly partName: unique symbol };

/** How many times the size in its file a part is: 1 where nothing is said. */
export const scaleOf = ({ scale }: Pick<PlacedModel, "scale">): number => scale ?? 1;

/** The name of a part: see `PartName`. The fingerprint alone for a part of its file's size, as before there was a scale. */
export const partName = (of: PartOf): PartName => (scaleOf(of) === 1 ? of.fingerprint : `${of.fingerprint}*${of.scale}`) as PartName;

/** A name's fingerprint of its file. */
export const fileOfName = (name: PartName): string => name.split("*")[0];

/** `rest` with `scale`, which is left out for 1, as the project's file has it. */
export function withScale<T extends { scale?: number }>(of: T, scale: number): T {
  const { scale: _was, ...rest } = of;
  return (scale === 1 ? rest : { ...rest, scale }) as T;
}

/**
 * How finely a file is to be read for a part of `scale` times its size, mm: so that the part, once scaled, lies as near its true
 * surface as one drawn at that size.
 */
export const deflectionFor = (scale: number): number => DEFLECTION / scale;

/** A face of a part `scale` times as large. Each length of it, its area by the square; directions, angles and what it meets as they are. */
function scaledFace(face: PartFace, scale: number): PartFace {
  const { at, radius, minor, area, ...same } = face;
  return {
    ...same,
    ...(at ? { at: [at[0] * scale, at[1] * scale, at[2] * scale] as [number, number, number] } : {}),
    ...(radius !== undefined ? { radius: radius * scale } : {}),
    ...(minor !== undefined ? { minor: minor * scale } : {}),
    area: area * scale * scale,
  };
}

/** The part `scale` times as large as `part`, which the reader gave, about the origin of its file. The part itself for 1. */
export function scaledPart(part: ReadPart, scale: number): ReadPart {
  if (scale === 1) return part;
  const { triangles, size, faces, ...same } = part;
  return {
    ...same,
    triangles: triangles.map((v) => v * scale),
    size: [size[0] * scale, size[1] * scale, size[2] * scale],
    ...(faces ? { faces: faces.map((face) => scaledFace(face, scale)) } : {}),
  };
}

/** What reads a STEP file's bytes at a scale, over what reads them so finely (`createReader`'s `read`). */
export const readScaled =
  (read: (bytes: Uint8Array, deflection: number, watch?: ReadWatch) => Promise<ReadPart>) =>
  async (bytes: Uint8Array, scale: number, watch?: ReadWatch): Promise<ReadPart> =>
    scaledPart(await read(bytes, deflectionFor(scale), watch), scale);
