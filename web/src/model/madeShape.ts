// A part of typed size, a cuboid or a cylinder, which the app writes a STEP file for itself (madeStep.ts): its sizes in mm, what
// they may be, and what they come to. Free of the window, the reader and the core.

import type { PlacedModel } from "../core/types";
import { stoodSize } from "./place";

/** The sizes of a shape made here, mm, along the axes of its file: width along X, height along Y, tall along Z, and a cylinder's axis along Z. */
export type MadeShape = { kind: "cuboid"; width: number; height: number; tall: number } | { kind: "cylinder"; diameter: number; tall: number };

export type MadeKind = MadeShape["kind"];

/** The least and the most a size of a made shape may be, mm. */
export const LEAST_MADE = 0.1;
export const MOST_MADE = 5000;

/** The names of the sizes of each kind, in the order they are said. */
export const MADE_SIZES = { cuboid: ["width", "height", "tall"], cylinder: ["diameter", "tall"] } as const;

export type MadeSize = "width" | "height" | "tall" | "diameter";

/** What a kind is called. */
export const MADE_NAMES: Record<MadeKind, string> = { cuboid: "Cuboid", cylinder: "Cylinder" };

/** A size as it is kept: to a thousandth of a mm. */
const r3 = (mm: number) => Math.round(mm * 1000) / 1000 + 0;

/** The sizes of `shape` by name. */
export const madeValues = (shape: MadeShape): Partial<Record<MadeSize, number>> => {
  const { kind: _kind, ...sizes } = shape;
  return sizes;
};

/** A shape of `kind` with the sizes named, each rounded to 0.001. Sizes the kind does not have are left out; one it has and is not given is NaN, which `madeFault` says. */
export function madeShape(kind: MadeKind, sizes: Partial<Record<MadeSize, number>>): MadeShape {
  return { kind, ...Object.fromEntries(MADE_SIZES[kind].map((name) => [name, r3(sizes[name] ?? NaN)])) } as MadeShape;
}

/** Why these sizes are none a shape can be made of, in plain words, or null where they are. */
export function madeFault(shape: MadeShape): string | null {
  const values = madeValues(shape);
  for (const name of MADE_SIZES[shape.kind]) {
    const value = values[name];
    // Named as its field and an agent's input are.
    const said = name[0].toUpperCase() + name.slice(1);
    if (value === undefined || !Number.isFinite(value)) return `${said} is not given.`;
    if (r3(value) < LEAST_MADE) return `${said} must be at least ${LEAST_MADE} mm.`;
    if (r3(value) > MOST_MADE) return `${said} must be at most ${MOST_MADE} mm.`;
  }
  return null;
}

/** The size of the box round a shape along its file's X, Y and Z, mm. */
export const madeBox = (shape: MadeShape): [number, number, number] =>
  shape.kind === "cuboid" ? [shape.width, shape.height, shape.tall] : [shape.diameter, shape.diameter, shape.tall];

/** The sizes of a part of `scale` times the shape its file is of: what the part measures. */
export const madeShown = (shape: MadeShape, scale = 1): MadeShape =>
  madeShape(shape.kind, Object.fromEntries(Object.entries(madeValues(shape)).map(([name, value]) => [name, value * scale])));

/**
 * The size a part is said to be, mm, along X, Y and its height as it stands before its turn: of a made shape its typed sizes at the
 * part's scale, not the box round its triangles, which is a hair inside a round side; of any other part, and of a tilted one, that box.
 */
export const sizeShown = (model: Pick<PlacedModel, "size" | "up" | "tilt" | "scale">, made: MadeShape | undefined): [number, number, number] =>
  made && !model.tilt ? stoodSize(madeBox(madeShown(made, model.scale ?? 1)), model.up) : model.size;

/** The sizes in a few words: "40 × 30 × 20 mm", or "⌀20 × 30 mm". */
export const madeWords = (shape: MadeShape): string =>
  shape.kind === "cuboid" ? `${shape.width} × ${shape.height} × ${shape.tall} mm` : `⌀${shape.diameter} × ${shape.tall} mm`;
