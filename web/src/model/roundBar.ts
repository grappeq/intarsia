// A bar turned on the 4th axis as the core gives it round, and the triangles it is drawn from. Free of the window and of three.js.
//
// The core's grid: column `i` has its middle at `start + (i + 0.5) * cell` mm along the bar, row `k` goes out from the axis at
// `k * 360 / rows` degrees. Row 0 is up as the bar first lay, and at 90 the back face is up.
//
// Frame: the 3D view's (model/axisView.ts). The bar lies along x, the first chuck's jaws' tips at x 0, about the axis at `y`, `z`, turned as
// `lie` says (`lieShownKey`: nine numbers row by row, empty for the first lie).

/** The round bar at one point of the list. */
export interface RoundBar {
  columns: number;
  rows: number;
  cell: number;
  start: number;
  /** The circle the bar sweeps, mm from the axis. */
  reaches: number;
  /** Row by row, mm from the axis; 0 where the bar is cut through or ends. */
  radii: Float32Array;
  /** As many: the difference from the part, mm, NaN where nothing is said. Empty where no part is checked. */
  against: Float32Array;
}

/** What a core's timeline gives of the round bar. All missing from a core older than it. */
export interface RoundCalls {
  roundGrid?: (at: number) => ArrayLike<number>;
  roundRadii?: (at: number) => Float32Array;
  roundAgainst?: (at: number) => Float32Array;
}

/** The round bar at point `at`, as `{ round }`; nothing where the core has no such calls or no round stock to show there. */
export function roundOf(timeline: RoundCalls, at: number): { round?: RoundBar } {
  if (typeof timeline.roundGrid !== "function" || typeof timeline.roundRadii !== "function") return {};
  const grid = timeline.roundGrid(at);
  if (!grid || grid.length !== 5) return {};
  const [columns, rows, cell, start, reaches] = Array.from(grid);
  if (!(columns > 0 && rows > 2 && cell > 0)) return {};
  const radii = timeline.roundRadii(at);
  if (radii.length !== rows * columns) return {};
  const against = typeof timeline.roundAgainst === "function" ? timeline.roundAgainst(at) : undefined;
  return { round: { columns, rows, cell, start, reaches, radii, against: against && against.length === radii.length ? against : new Float32Array(0) } };
}

/** The round bar a step's own preview gives beside it, as `{ round }`: the three getters of the core's preview, read once each. */
export function roundOfPreview(preview: { roundGrid?: ArrayLike<number>; roundRadii?: Float32Array; roundAgainst?: Float32Array }): { round?: RoundBar } {
  const { roundGrid: grid, roundRadii: radii, roundAgainst: against } = preview;
  if (!grid || !radii) return {};
  return roundOf({ roundGrid: () => grid, roundRadii: () => radii, ...(against ? { roundAgainst: () => against } : {}) }, 0);
}

/** A step this many cells high from one column to the next is a face whatever stands beside it. */
const STEEP = 1.5;
/** A step this many times those beside it, and over `LEAST` mm, is a shoulder and not part of a slope. */
const STANDS_OUT = 3;
const LEAST = 0.02;

/**
 * The radius of each column's two ends along row `k`, into `left` and `right`. On a slope two columns meet half way between their
 * radii; at a shoulder, an end of the bar or a gap each keeps its own, and a face stands between them.
 */
export function rowEnds(bar: RoundBar, k: number, left: Float32Array, right: Float32Array): void {
  const { columns, cell, radii } = bar;
  const from = k * columns;
  for (let i = 0; i < columns; i++) left[i] = right[i] = radii[from + i];
  for (let i = 0; i + 1 < columns; i++) {
    const a = radii[from + i];
    const b = radii[from + i + 1];
    if (!(a > 0 && b > 0)) continue;
    const step = Math.abs(b - a);
    if (step > STEEP * cell) continue;
    const before = i > 0 ? Math.abs(a - radii[from + i - 1]) : 0;
    const after = i + 2 < columns ? Math.abs(radii[from + i + 2] - b) : 0;
    if (step > STANDS_OUT * Math.max(before, after) + LEAST) continue;
    right[i] = left[i + 1] = (a + b) / 2;
  }
}

/** The nine numbers of a lie as the 2 by 2 that turns `[y, z]` about the axis: `[yy, yz, zy, zz]`. */
function about(lie: string): [number, number, number, number] {
  const m = lie === "" ? null : lie.split(",").map(Number);
  return m && m.length === 9 ? [m[4], m[5], m[7], m[8]] : [1, 0, 0, 1];
}

/** Which way row `k` goes out from the axis in the view, `[y, z]` per row, one after another. */
export function rowWays(rows: number, lie: string): Float64Array {
  const [yy, yz, zy, zz] = about(lie);
  const ways = new Float64Array(rows * 2);
  for (let k = 0; k < rows; k++) {
    const a = (k / rows) * Math.PI * 2;
    const [y, z] = [Math.sin(a), Math.cos(a)];
    ways[k * 2] = yy * y + yz * z;
    ways[k * 2 + 1] = zy * y + zz * z;
  }
  return ways;
}

export interface RoundMesh {
  positions: Float32Array;
  colors: Float32Array;
  index: Uint32Array;
}

/** The colour of a cell with this difference from the part (NaN: none is said), as linear red, green and blue. */
export type Paint = (difference: number) => ArrayLike<number>;

/** The columns that lie between `from` and `to` along the bar, first and last; none where the last is before the first. */
function columnsWithin(bar: RoundBar, from: number, to: number): [number, number] {
  const { columns, cell, start } = bar;
  // A hair of a column is none.
  const first = Math.max(0, Math.floor((from - start) / cell + 1e-6));
  const last = Math.min(columns, Math.ceil((to - start) / cell - 1e-6)) - 1;
  return [first, last];
}

/**
 * The bar's surface: per column a ring of points at each of its two ends, a facet between two rows, a face wherever two columns
 * do not meet, and the two ends closed. Nothing is drawn of a stretch where the radius is 0. Each cell has its own colour.
 *
 * `ends`: where the bar itself begins and ends along x. The core's columns are whole cells, so the last can reach past the bar's end:
 * nothing is drawn outside the two.
 */
export function roundMesh(bar: RoundBar, axis: { y: number; z: number }, lie: string, paint: Paint, ends: [number, number] = [-Infinity, Infinity]): RoundMesh {
  const { columns, rows, cell, start, radii, against } = bar;
  const [first, last] = columnsWithin(bar, ends[0], ends[1]);
  const along = (i: number) => Math.min(ends[1], Math.max(ends[0], start + i * cell));
  const ringed = 2 * columns * rows;
  // Two points more, on the axis at the two ends.
  const positions = new Float32Array((ringed + 2) * 3);
  const colors = new Float32Array((ringed + 2) * 3);
  const ways = rowWays(rows, lie);
  const lefts = new Float32Array(columns);
  const rights = new Float32Array(columns);
  // The radius at each point of the rings.
  const at = new Float32Array(ringed);
  const point = (i: number, side: number, k: number) => (2 * i + side) * rows + k;
  for (let k = 0; k < rows; k++) {
    rowEnds(bar, k, lefts, rights);
    const y = ways[k * 2];
    const z = ways[k * 2 + 1];
    for (let i = 0; i < columns; i++) {
      const colour = paint(against.length ? against[k * columns + i] : NaN);
      for (let side = 0; side < 2; side++) {
        const v = point(i, side, k);
        const r = side ? rights[i] : lefts[i];
        at[v] = r;
        positions[v * 3] = along(i + side);
        positions[v * 3 + 1] = axis.y + r * y;
        positions[v * 3 + 2] = axis.z + r * z;
        colors[v * 3] = colour[0];
        colors[v * 3 + 1] = colour[1];
        colors[v * 3 + 2] = colour[2];
      }
    }
  }
  const plain = paint(NaN);
  [along(first), along(last + 1)].forEach((x, end) => {
    const v = ringed + end;
    positions.set([x, axis.y, axis.z], v * 3);
    colors.set([plain[0], plain[1], plain[2]], v * 3);
  });

  // At most a facet and a face of two triangles each for every cell, and the two ends.
  const index = new Uint32Array(columns * rows * 12 + rows * 6);
  let n = 0;
  const triangle = (a: number, b: number, c: number) => {
    index[n++] = a;
    index[n++] = b;
    index[n++] = c;
  };
  for (let i = first; i <= last; i++) {
    for (let k = 0; k < rows; k++) {
      const next = (k + 1) % rows;
      const [a, b, c, d] = [point(i, 0, k), point(i, 1, k), point(i, 1, next), point(i, 0, next)];
      // The column itself: none where there is no material either side of it.
      if (radii[k * columns + i] > 0 || radii[next * columns + i] > 0) {
        triangle(a, b, c);
        triangle(a, c, d);
      }
      if (i === first && (at[a] > 0 || at[d] > 0)) triangle(ringed, a, d);
      if (i === last) {
        if (at[b] > 0 || at[c] > 0) triangle(ringed + 1, c, b);
        continue;
      }
      // The face to the next column, where the two do not meet.
      const [e, f] = [point(i + 1, 0, k), point(i + 1, 0, next)];
      if (at[b] !== at[e] || at[c] !== at[f]) {
        triangle(b, e, f);
        triangle(b, f, c);
      }
    }
  }
  return { positions, colors, index: index.slice(0, n) };
}

/** The cell of the bar a point of its surface in the view lies on; null off the bar's length. */
export function roundCellAt(bar: RoundBar, axis: { y: number; z: number }, lie: string, point: { x: number; y: number; z: number }): { column: number; row: number; difference: number } | null {
  const { columns, rows, cell, start, radii, against } = bar;
  const [yy, yz, zy, zz] = about(lie);
  const [dy, dz] = [point.y - axis.y, point.z - axis.z];
  // Turned back to how the bar first lay.
  const angle = Math.atan2(yy * dy + zy * dz, yz * dy + zz * dz);
  const row = ((Math.round((angle / (Math.PI * 2)) * rows) % rows) + rows) % rows;
  const along = (point.x - start) / cell;
  if (along < -0.5 || along > columns + 0.5) return null;
  const inside = (i: number) => Math.min(columns - 1, Math.max(0, i));
  let column = inside(Math.floor(along));
  // On a face between two columns the point belongs to the one that stands further out.
  if (Math.abs(along - Math.round(along)) < 1e-3) {
    const [low, high] = [inside(Math.round(along) - 1), inside(Math.round(along))];
    column = radii[row * columns + low] > radii[row * columns + high] ? low : high;
  }
  return { column, row, difference: against.length ? against[row * columns + column] : NaN };
}
