// A small part for tests that run the core itself: a plate 40 by 30 and 10 thick, as nine numbers a triangle, with a pocket 4 deep
// in its top and a recess 4 deep in its underside, each a rectangle, built as the core's own tests build theirs. Test only.

type Pt = [number, number];
type Tri = [[number, number, number], [number, number, number], [number, number, number]];

const rect = (x0: number, y0: number, x1: number, y1: number): Pt[] => [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];

/** The faces between two rings of as many points, at heights `za` and `zb`: a quad of two triangles to each side. */
function band(a: Pt[], za: number, b: Pt[], zb: number): Tri[] {
  return a.flatMap((_, i) => {
    const j = (i + 1) % a.length;
    return [
      [[a[i][0], a[i][1], za], [a[j][0], a[j][1], za], [b[j][0], b[j][1], zb]],
      [[a[i][0], a[i][1], za], [b[j][0], b[j][1], zb], [b[i][0], b[i][1], zb]],
    ] as Tri[];
  });
}

/** The two triangles of a rectangle at height `z`, facing up. */
function lid(r: Pt[], z: number, up = true): Tri[] {
  const [a, b, c, d] = r.map(([x, y]): [number, number, number] => [x, y, z]);
  return up ? [[a, b, c], [a, c, d]] : [[a, c, b], [a, d, c]];
}

/** The plate's size as the part stands, `up` +z: along x, along y and its height. */
export const PLATE_SIZE: [number, number, number] = [40, 30, 10];

/** The triangles of the plate, each rectangle given as x0, y0, x1, y1 inside the plate's, or none for a face left plain. */
export function plateMesh(pocket: [number, number, number, number] | null, recess: [number, number, number, number] | null): Float32Array {
  const plate = rect(0, 0, 40, 30);
  const tris: Tri[] = band(plate, 10, plate, 0);
  if (pocket) {
    const inner = rect(...pocket);
    tris.push(...band(plate, 10, inner, 10), ...band(inner, 10, inner, 6), ...lid(inner, 6));
  } else tris.push(...lid(plate, 10));
  if (recess) {
    const inner = rect(...recess);
    tris.push(...band(plate, 0, inner, 0), ...band(inner, 4, inner, 0), ...lid(inner, 4, false));
  } else tris.push(...lid(plate, 0, false));
  return Float32Array.from(tris.flat(2));
}
