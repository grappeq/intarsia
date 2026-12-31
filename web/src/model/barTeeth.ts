// The picture of a thread on the bar: the peg cut along its middle, upper half, with the thread's teeth over the stretch and the V
// cutter in the turn nearest the shoulder. A schematic of the 60 degree profile the thread in a hole is drawn with: its depth is the
// core's (a screw's thread as `threadNumbers` gives it, or the depth of the part's own). Free of the window.

export interface TeethIn {
  /** The radius of the thread's crests, of its roots, and of the peg as the part has it. */
  crest: number;
  root: number;
  peg: number;
  pitch: number;
  /** Where the thread goes, mm from the part's low end. */
  from: number;
  to: number;
  /** The radius of the part just past each end of the stretch, 0 past the part's end: higher than the peg is a shoulder. */
  beyond: { from: number; to: number };
  /** The V cutter chosen: its angle, degrees, the flat at its tip and its width, mm. */
  vee: { angle: number; tip: number; diameter: number } | null;
  /** The first place and the last at which the V is down on a groove's middle, mm, where the core has said them. */
  down?: [number, number] | null;
}

export interface Teeth {
  width: number;
  height: number;
  /** The peg's section, closed, and the cutter's where one is chosen: SVG paths. */
  body: string;
  cutter: string | null;
  labels: { text: string; x: number; y: number; end: "start" | "end" }[];
}

const [WIDE, HIGH, TOP] = [340, 150, 34];
/** Of a long thread, so many pitches are shown, by its shoulder. */
const SHOWN = 9;
const TAN_30 = Math.tan(Math.PI / 6);
/** So much higher than the peg the part is a shoulder there, mm of radius. */
const HIGHER = 0.02;

export function teethOf(g: TeethIn): Teeth | null {
  const depth = g.crest - g.root;
  if (!(depth > 0) || !(g.pitch > 0) || !(g.to > g.from) || !(g.peg > 0)) return null;
  const shoulder = (r: number) => r > g.peg + HIGHER;
  // By the shoulder, else from where it starts.
  const atHigh = !shoulder(g.beyond.from) && shoulder(g.beyond.to);
  const length = Math.min(g.to - g.from, SHOWN * g.pitch);
  const [first, last] = atHigh ? [g.to - length, g.to] : [g.from, g.from + length];
  const pad = 2 * g.pitch;
  const [left, right] = [first - pad, last + pad];
  const base = g.root - 2 * depth;
  // Heights and lengths to one scale, but for a shoulder, which is cut off at the top.
  const scale = Math.min(WIDE / (right - left), (HIGH - TOP) / (Math.max(g.peg, g.crest) + depth - base));
  const X = (mm: number) => (WIDE - (right - left) * scale) / 2 + (mm - left) * scale;
  const Y = (mm: number) => Math.max(TOP - 14, HIGH - (mm - base) * scale);
  const surface = (x: number): number => {
    if (x < g.from) return g.beyond.from;
    if (x > g.to) return g.beyond.to;
    const off = Math.abs((((x - g.from) % g.pitch) + g.pitch) % g.pitch - g.pitch / 2);
    return Math.min(g.peg, g.root + Math.max(0, off - g.pitch / 16) / TAN_30);
  };
  const steps = 480;
  const points: string[] = [];
  for (let i = 0; i <= steps; i++) {
    const x = left + ((right - left) * i) / steps;
    const r = Math.max(base, surface(x));
    points.push(`${X(x).toFixed(1)} ${Y(r).toFixed(1)}`);
  }
  const body = `M${X(left).toFixed(1)} ${Y(base).toFixed(1)}L${points.join("L")}L${X(right).toFixed(1)} ${Y(base).toFixed(1)}Z`;
  let cutter: string | null = null;
  if (g.vee && g.vee.angle > 0 && g.vee.angle < 180) {
    // The groove by the shoulder, else the first one.
    const turns = Math.max(1, Math.floor((g.to - g.from) / g.pitch));
    // In the turn where it first comes down beside a shoulder, so that it is not drawn through it.
    const clear = g.down ? Math.round(((atHigh ? g.down[1] : g.down[0]) - g.from) / g.pitch - 0.5 + (atHigh ? -0.49 : 0.49)) : atHigh ? turns - 1 : 0;
    const middle = g.from + g.pitch * (Math.max(0, Math.min(turns - 1, clear)) + 0.5);
    const rise = (HIGH - (TOP - 20) - (Y(base) - Y(g.root))) / scale;
    const half = Math.min(g.vee.diameter / 2, g.vee.tip / 2 + rise * Math.tan((g.vee.angle * Math.PI) / 360));
    const top = g.root + (half - g.vee.tip / 2) / Math.tan((g.vee.angle * Math.PI) / 360);
    const at = (x: number, r: number) => `${X(x).toFixed(1)} ${Math.max(4, HIGH - (r - base) * scale).toFixed(1)}`;
    cutter = `M${at(middle - g.vee.tip / 2, g.root)}L${at(middle + g.vee.tip / 2, g.root)}L${at(middle + half, top)}V4H${X(middle - half).toFixed(1)}L${at(middle - half, top)}Z`;
  }
  const labels: Teeth["labels"] = [];
  const end = (r: number, x: number, side: "start" | "end") => {
    const text = shoulder(r) ? "Shoulder" : r <= 0 ? "Open end" : null;
    // Over the teeth, which it is wider than the air beside; under them where the cutter stands.
    const over = r <= 0 && (side === "end" || atHigh);
    if (text) labels.push({ text, x, y: over ? 14 : HIGH - 4, end: side });
  };
  if (first <= g.from) end(g.beyond.from, 4, "start");
  if (last >= g.to) end(g.beyond.to, WIDE - 4, "end");
  return { width: WIDE, height: HIGH, body, cutter, labels };
}
