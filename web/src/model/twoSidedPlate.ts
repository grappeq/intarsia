// The shapes the core gives for a test plate of the project's own making, 100 x 60 x 10 in stock 10 thick: on top a pocket 4 deep and a
// 6 mm hole right through; underneath a recess 3 deep, an 11 mm counterbore 4 deep on the same hole and a blind 8 mm hole 2.5 deep.
// Ids from 0 in this order. A recess of a face is a level of its outline (an entry of `areas`), not a shape of its own. Test only.

import type { FlatArea, Feature, FoundShape, Ring } from "../core/types";
import { square } from "./testParts";

const box = (x: number, y: number, r: number): Ring => square(x - r, y - r, x + r, y + r);
const shape = (key: string, kind: Feature["kind"], floor: number, ring: Ring, extra: Partial<Feature> = {}): FoundShape => ({ outer: ring, holes: [], feature: { model: 1, key, kind, floor, ...extra } });
const area = (key: string, floor: number, ring: Ring): FlatArea => ({ key, floor, outer: ring });
const plain = (key: string, x: number, y: number, r: number) => shape(key, "edge", 10, box(x, y, r), { top: 10, edge: { side: "outside", width: 0 } } as Partial<Feature>);

export const twoSidedPlate = (): FoundShape[] => [
  shape("outline@50.00,30.00,0.00", "outline", 0, square(0, 0, 100, 60), { areas: [area("area@50.00,30.00,10.00", 10, square(0, 0, 100, 60)), area("area@27.50,30.00,6.00", 6, square(10, 10, 45, 50))] }),
  plain("edge@50.00,30.00,10.00/plain-out", 50, 30, 50),
  plain("edge@27.50,30.00,10.00/plain-in", 27.5, 30, 17),
  shape("area@75.00,51.00,0.00/d6.00", "area", 0, box(75, 51, 3), { top: 10, hole: { diameter: 6, end: "through" } }),
  plain("edge@75.00,51.00,10.00/plain-in", 75, 51, 3),
  shape("bottom:outline@50.00,30.00,10.00", "outline", 0, square(0, 0, 100, 60), {
    areas: [
      area("bottom:area@50.00,30.00,0.00", 10, square(0, 0, 100, 60)),
      area("bottom:area@71.00,27.00,3.00", 7, square(60, 15, 82, 39)),
      area("bottom:area@75.00,51.00,4.00", 6, box(75, 51, 5.5)),
      area("bottom:area@20.00,30.00,2.50", 7.5, box(20, 30, 4)),
    ],
  }),
  plain("bottom:edge@50.00,30.00,0.00/plain-out", 50, 30, 50),
  plain("bottom:edge@71.00,27.00,0.00/plain-in", 71, 27, 11),
  shape("bottom:area@75.00,51.00,4.00", "area", 6, box(75, 51, 5.5), { top: 10, hole: { diameter: 11, end: "flat" } }),
  plain("bottom:edge@75.00,51.00,0.00/plain-in", 75, 51, 5.5),
  shape("bottom:area@20.00,30.00,2.50", "area", 7.5, box(20, 30, 4), { top: 10, hole: { diameter: 8, end: "flat" } }),
  plain("bottom:edge@20.00,30.00,0.00/plain-in", 20, 30, 4),
  shape("bottom:area@75.00,51.00,10.00/d6.00", "area", 0, box(75, 51, 3), { top: 6, hole: { diameter: 6, end: "through" } }),
  plain("bottom:edge@75.00,51.00,4.00/plain-in", 75, 51, 3),
];
