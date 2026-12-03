// The work origin: the point of the board every G-code file of the project
// counts from. X and Y are one of nine points of the board, Z0 its top face
// or the bed under it. Pure: nothing here reaches the window.

export type OriginX = "left" | "middle" | "right";
export type OriginY = "bottom" | "middle" | "top";
export type OriginZ = "top" | "bed";

export interface Origin {
  x: OriginX;
  y: OriginY;
  z: OriginZ;
}

/** What the project file keeps: each key only when it is not the default. */
export type OriginSetting = Partial<Origin>;

export const ORIGIN_XS: readonly OriginX[] = ["left", "middle", "right"];
export const ORIGIN_YS: readonly OriginY[] = ["bottom", "middle", "top"];
export const ORIGIN_ZS: readonly OriginZ[] = ["top", "bed"];

export const DEFAULT_ORIGIN: Origin = { x: "left", y: "bottom", z: "top" };

/** The full origin of a project's setting: what is missing is the default. */
export function originOf(setting: OriginSetting | undefined): Origin {
  return { x: setting?.x ?? "left", y: setting?.y ?? "bottom", z: setting?.z ?? "top" };
}

/** The setting to keep: only what differs from the default, or undefined when nothing does. */
export function originToKeep(origin: Origin): OriginSetting | undefined {
  const out: OriginSetting = {};
  if (origin.x !== DEFAULT_ORIGIN.x) out.x = origin.x;
  if (origin.y !== DEFAULT_ORIGIN.y) out.y = origin.y;
  if (origin.z !== DEFAULT_ORIGIN.z) out.z = origin.z;
  return Object.keys(out).length > 0 ? out : undefined;
}

/** "bottom left", "top middle", "middle right", "centre". */
export function pointName(origin: Pick<Origin, "x" | "y">): string {
  if (origin.x === "middle" && origin.y === "middle") return "centre";
  if (origin.x === "middle") return `${origin.y} middle`;
  return `${origin.y} ${origin.x}`;
}

/** The first letter capital: "Bottom left". */
export function pointTitle(origin: Pick<Origin, "x" | "y">): string {
  const name = pointName(origin);
  return name.charAt(0).toUpperCase() + name.slice(1);
}

export function faceName(z: OriginZ): string {
  return z === "bed" ? "bed" : "top face";
}

/** For a card: "top right, bed". */
export function originShort(origin: Origin): string {
  return `${pointName(origin)}, ${faceName(origin.z)}`;
}

/** Whether the origin is the usual one: bottom left, on the top face. */
export function isDefaultOrigin(origin: Origin): boolean {
  return origin.x === "left" && origin.y === "bottom" && origin.z === "top";
}

/** The origin's point on a board, as [x, y, z] in the board's own frame (bottom left, top face = 0). */
export function originPoint(origin: Origin, width: number, height: number, thickness: number): [number, number, number] {
  const x = origin.x === "left" ? 0 : origin.x === "middle" ? width / 2 : width;
  const y = origin.y === "bottom" ? 0 : origin.y === "middle" ? height / 2 : height;
  const z = origin.z === "top" ? 0 : -thickness;
  return [x, y, z];
}

/**
 * The sizes of the origin's marker in the drawing, in the drawing's units (mm),
 * for `pixel` mm to a screen pixel: every one of them, the white edge round its
 * labels too, is a fixed number of screen pixels whatever the board's size.
 */
export function markerSizes(pixel: number): { arrow: number; head: number; font: number; halo: number; dot: number } {
  return { arrow: 28 * pixel, head: 7 * pixel, font: 11 * pixel, halo: 3 * pixel, dot: 6 * pixel };
}
