/** The room left between a menu and the window's edge, in px. */
const EDGE = 4;

/**
 * Where the top left corner of a menu opened by a right click goes, in px of
 * the window: at the pointer, or as near it as keeps the whole menu inside.
 */
export function menuPlace(at: { x: number; y: number }, menu: { width: number; height: number }, room: { width: number; height: number }): { left: number; top: number } {
  const along = (from: number, size: number, whole: number) => Math.max(EDGE, Math.min(from, whole - size - EDGE));
  return { left: along(at.x, menu.width, room.width), top: along(at.y, menu.height, room.height) };
}
