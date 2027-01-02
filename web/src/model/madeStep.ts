// The STEP file of a shape of typed size, written here by hand (AP214, millimetres), with no reader needed, and known again from
// its bytes. The same sizes give the same bytes every time: no date of writing, no number that depends on anything else. The
// origin of the file is in the middle of the base, which lies at z = 0, so that a part made another size keeps its origin under its
// middle. Free of the window, the reader and the core.

import { madeFault, madeShape, type MadeShape } from "./madeShape";

/** What the header's description begins with; the shape and its sizes follow. */
const OURS = "Intarsia ";
/** The stamp the header gives for when the file was written: none is known, and one would make each writing another file. */
const STAMP = "2026-01-01T00:00:00";

const described = (shape: MadeShape): string =>
  shape.kind === "cuboid" ? `${OURS}cuboid ${shape.width} x ${shape.height} x ${shape.tall} mm` : `${OURS}cylinder ${shape.diameter} x ${shape.tall} mm`;

/** A number as a STEP file writes a real: with a point, and no zeros after the last digit. Halves of sizes of 0.001 mm need four places. */
const real = (value: number): string => (value + 0).toFixed(4).replace(/0+$/, "");

type Point = [number, number, number];
type Ref = string;

/** The entities of the file's data, numbered in the order they are added. */
function entities() {
  const lines: string[] = [];
  const add = (text: string): Ref => {
    lines.push(text);
    return `#${lines.length}`;
  };
  const point = (p: Point) => add(`CARTESIAN_POINT('',(${p.map(real).join(",")}))`);
  const direction = (d: Point) => add(`DIRECTION('',(${d.map(real).join(",")}))`);
  const placement = (at: Point, z: Point, x: Point) => add(`AXIS2_PLACEMENT_3D('',${point(at)},${direction(z)},${direction(x)})`);
  const vertex = (p: Point) => add(`VERTEX_POINT('',${point(p)})`);
  const edge = (from: Ref, to: Ref, curve: Ref) => add(`EDGE_CURVE('',${from},${to},${curve},.T.)`);
  const line = (from: Ref, to: Ref, a: Point, b: Point) => {
    const length = Math.hypot(b[0] - a[0], b[1] - a[1], b[2] - a[2]);
    const along = direction([(b[0] - a[0]) / length, (b[1] - a[1]) / length, (b[2] - a[2]) / length]);
    return edge(from, to, add(`LINE('',${point(a)},${add(`VECTOR('',${along},1.)`)})`));
  };
  /** A face on `surface`, bounded by the edges in order, each with whether it is gone along as it was made. */
  const face = (surface: Ref, loop: [Ref, boolean][], sense: boolean) => {
    const oriented = loop.map(([of, forward]) => add(`ORIENTED_EDGE('',*,*,${of},${forward ? ".T." : ".F."})`));
    const bound = add(`FACE_BOUND('',${add(`EDGE_LOOP('',(${oriented.join(",")}))`)},.T.)`);
    return add(`ADVANCED_FACE('',(${bound}),${surface},${sense ? ".T." : ".F."})`);
  };
  const plane = (at: Point, normal: Point, x: Point) => add(`PLANE('',${placement(at, normal, x)})`);
  return { lines, add, placement, vertex, edge, line, face, plane };
}

type Entities = ReturnType<typeof entities>;

/** The faces of a cuboid: six planes, each with its normal out of the solid and its corners anticlockwise seen from outside. */
function cuboidFaces(e: Entities, shape: Extract<MadeShape, { kind: "cuboid" }>): Ref[] {
  const [w, h, t] = [shape.width / 2, shape.height / 2, shape.tall];
  // A corner by its number: 1 for the far end of X, 2 of Y, 4 of Z.
  const at: Point[] = [0, 1, 2, 3, 4, 5, 6, 7].map((i) => [i & 1 ? w : -w, i & 2 ? h : -h, i & 4 ? t : 0]);
  const vertices = at.map(e.vertex);
  const edges = new Map<string, Ref>();
  const side = (from: number, to: number): [Ref, boolean] => {
    const [a, b] = from < to ? [from, to] : [to, from];
    const key = `${a}-${b}`;
    if (!edges.has(key)) edges.set(key, e.line(vertices[a], vertices[b], at[a], at[b]));
    return [edges.get(key)!, from < to];
  };
  const faces: [number[], Point, Point][] = [
    [[0, 2, 3, 1], [0, 0, -1], [1, 0, 0]],
    [[4, 5, 7, 6], [0, 0, 1], [1, 0, 0]],
    [[0, 1, 5, 4], [0, -1, 0], [1, 0, 0]],
    [[2, 6, 7, 3], [0, 1, 0], [1, 0, 0]],
    [[0, 4, 6, 2], [-1, 0, 0], [0, 1, 0]],
    [[1, 3, 7, 5], [1, 0, 0], [0, 1, 0]],
  ];
  return faces.map(([corners, normal, x]) => e.face(e.plane(at[corners[0]], normal, x), corners.map((corner, i) => side(corner, corners[(i + 1) % corners.length])), true));
}

/** The faces of a cylinder: its round side with one seam, and the two planes that end it. */
function cylinderFaces(e: Entities, shape: Extract<MadeShape, { kind: "cylinder" }>): Ref[] {
  const [r, t] = [shape.diameter / 2, shape.tall];
  const [low, high]: Point[] = [[r, 0, 0], [r, 0, t]];
  const [a, b] = [e.vertex(low), e.vertex(high)];
  const circle = (z: number, on: Ref) => e.edge(on, on, e.add(`CIRCLE('',${e.placement([0, 0, z], [0, 0, 1], [1, 0, 0])},${real(r)})`));
  const [bottom, top] = [circle(0, a), circle(t, b)];
  const seam = e.line(a, b, low, high);
  const round = e.add(`CYLINDRICAL_SURFACE('',${e.placement([0, 0, 0], [0, 0, 1], [1, 0, 0])},${real(r)})`);
  return [
    e.face(round, [[top, false], [seam, false], [bottom, true], [seam, true]], true),
    e.face(e.plane([0, 0, t], [0, 0, 1], [1, 0, 0]), [[top, true]], true),
    e.face(e.plane([0, 0, 0], [0, 0, 1], [1, 0, 0]), [[bottom, false]], false),
  ];
}

/** The STEP file of a shape of sizes `madeFault` has nothing against: one solid. Fails for sizes that are none. */
export function stepOfMade(given: MadeShape): Uint8Array {
  const shape = madeShape(given.kind, given as Partial<Record<"width" | "height" | "tall" | "diameter", number>>);
  const fault = madeFault(shape);
  if (fault) throw new Error(fault);
  const e = entities();
  const name = shape.kind;
  const app = e.add("APPLICATION_CONTEXT('core data for automotive mechanical design processes')");
  e.add(`APPLICATION_PROTOCOL_DEFINITION('international standard','automotive_design',2000,${app})`);
  const product = e.add(`PRODUCT('${name}','${name}','',(${e.add(`PRODUCT_CONTEXT('',${app},'mechanical')`)}))`);
  e.add(`PRODUCT_RELATED_PRODUCT_CATEGORY('part',$,(${product}))`);
  const formation = e.add(`PRODUCT_DEFINITION_FORMATION('','',${product})`);
  const definition = e.add(`PRODUCT_DEFINITION('design','',${formation},${e.add(`PRODUCT_DEFINITION_CONTEXT('part definition',${app},'design')`)})`);
  const shaped = e.add(`PRODUCT_DEFINITION_SHAPE('','',${definition})`);
  const millimetre = e.add("( LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.) )");
  const radian = e.add("( NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.) )");
  const steradian = e.add("( NAMED_UNIT(*) SI_UNIT($,.STERADIAN.) SOLID_ANGLE_UNIT() )");
  const uncertainty = e.add(`UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-07),${millimetre},'distance_accuracy_value','confusion accuracy')`);
  const context = e.add(
    `( GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((${uncertainty})) GLOBAL_UNIT_ASSIGNED_CONTEXT((${millimetre},${radian},${steradian})) REPRESENTATION_CONTEXT('','') )`,
  );
  const origin = e.placement([0, 0, 0], [0, 0, 1], [1, 0, 0]);
  const faces = shape.kind === "cuboid" ? cuboidFaces(e, shape) : cylinderFaces(e, shape);
  const solid = e.add(`MANIFOLD_SOLID_BREP('',${e.add(`CLOSED_SHELL('',(${faces.join(",")}))`)})`);
  const representation = e.add(`ADVANCED_BREP_SHAPE_REPRESENTATION('',(${origin},${solid}),${context})`);
  e.add(`SHAPE_DEFINITION_REPRESENTATION(${shaped},${representation})`);
  const text = [
    "ISO-10303-21;",
    "HEADER;",
    `FILE_DESCRIPTION(('${described(shape)}'),'2;1');`,
    `FILE_NAME('${name}','${STAMP}',(''),(''),'Intarsia','Intarsia','');`,
    "FILE_SCHEMA(('AUTOMOTIVE_DESIGN { 1 0 10303 214 1 1 1 1 }'));",
    "ENDSEC;",
    "DATA;",
    ...e.lines.map((line, i) => `#${i + 1} = ${line};`),
    "ENDSEC;",
    "END-ISO-10303-21;",
    "",
  ].join("\n");
  return new TextEncoder().encode(text);
}

/** How far into a file its description is looked for, bytes: more than our header takes. */
const HEAD = 200;

/**
 * The sizes of a file the app wrote, or null for any other: the header's description says the shape, and only a file that is to the
 * byte what `stepOfMade` writes of those sizes is taken for one, so that a file changed by anyone is never taken for ours.
 */
export function madeOfStep(bytes: Uint8Array): MadeShape | null {
  const head = new TextDecoder().decode(bytes.subarray(0, HEAD));
  const said = /FILE_DESCRIPTION\(\('Intarsia (cuboid|cylinder) ([\d.]+) x ([\d.]+)(?: x ([\d.]+))? mm'\)/.exec(head);
  if (!said) return null;
  const [, kind, a, b, c] = said;
  const shape: MadeShape =
    kind === "cuboid" ? { kind: "cuboid", width: Number(a), height: Number(b), tall: Number(c) } : { kind: "cylinder", diameter: Number(a), tall: Number(b) };
  if (madeFault(shape)) return null;
  const ours = stepOfMade(shape);
  return ours.length === bytes.length && ours.every((byte, i) => byte === bytes[i]) ? shape : null;
}
