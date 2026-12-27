// What the 3D view of the stock draws of a bar on the 4th axis: the chuck, the tailstock or a second chuck, the bar's grey ends in the
// jaws and the circle the bar sweeps. Free of the window and of three.js, so that the sizes can be tested.
//
// Frame: the view's own. The stock as it lies stands with a corner at x 0, y 0, its top at z 0, so it lies in [0, length] x [0, depth] x
// [-thickness, 0]. The axis runs along X through the middle of that section, x 0 at the first chuck's jaws' tips. The stock turns
// about the axis and the chuck and the tailstock do not: at every quarter angle the two sides of the section change places, and the axis
// stays at its middle.
//
// The chucks and the tailstock are drawn as the core says no tool goes (`MaterialHeld.noToolGoes`), so as large as they are checked. How
// far outward they reach is the page's.

import type { JawsOnBar, MaterialHeld, Project } from "../core/types";
import { jawBlocks, type JawBlocks } from "./axisJawBlocks";
import { isSlantAngle } from "./slant";
import { AXIS_DEFAULTS } from "../state/machineAxis";

/** How far the chuck's body is drawn outward from the jaws' tips, mm. */
export const CHUCK_BODY = 46;
/** How far the tailstock is drawn outward from the bar's free end, mm. */
export const TAILSTOCK_BODY = 50;
/** The blue mark stands this much proud of the bar, mm, so that it lies over it. */
const PROUD = 0.1;

/** The tool drawn above the circle swept: how far over the circle it begins, how long it is and how thick, mm. */
const TOOL = { over: 8, long: 26, radius: 3 };
/** How far a label stands over what it names, mm. */
const LABEL_OVER = 6;

export type Point = [number, number, number];

/** A cylinder about the axis: from x `from` to x `to`. */
export interface Span {
  from: number;
  to: number;
  radius: number;
}

/** A grey end of the bar in a chuck's jaws, from x `from` to `to`, beyond the stock: a box's section for a rectangular bar, a round
 * bar's radius. `tilt`: at a slant, how far that section is turned about the axis, radians; at a quarter angle its sides have changed
 * places instead. */
export type End = { from: number; to: number } & ({ round: true; radius: number } | { round: false; deep: number; high: number; tilt?: number });

export interface AxisView {
  /** Where the axis stands in the view: it runs along x at this y and z. */
  y: number;
  z: number;
  /** How long the stock is: it lies from x 0, the first jaws' tips, to here. */
  length: number;
  /** The chuck: its body outward from the jaws' tips. */
  chuck: { body: Span };
  tailstock: Span | null;
  /** The second chuck, the first mirrored: its body outward from its jaws' tips. */
  secondChuck: { body: Span } | null;
  /** The stepped jaws of each chuck in place of its plain sweep, where a jaw is typed. */
  jaws: JawBlocks | null;
  /** The bar's grey ends in the jaws, where how far they take it in is known: no stock. */
  ends: End[];
  /** The circle the bar sweeps, about the axis at the bar's free end; null while no turn is open. */
  circle: { x: number; radius: number } | null;
  /** The blue mark of the face first up, turned with the bar: a rectangular bar's edge along it, on a round bar the line where its top was. */
  mark: { from: Point; to: Point; round: boolean };
  /** A plain tool above the circle swept, from and to; null while no turn is open, when no circle is drawn. */
  tool: { from: Point; to: Point; radius: number } | null;
  /** The names set over the things drawn, where each stands. `holding`: the name of a chuck or the tailstock, shown only with it. */
  labels: { at: Point; text: string; holding?: true }[];
  /** The stretch of the file's X0 along x: the Controller's point by the headstock, `jawsFace` before the jaws' face. Null while the bar's length is not said. */
  x0: number | null;
  /** What the camera has to have in view with what holds the bar shown. */
  box: ViewBox;
  /** What it has to have in view with that hidden: the bar with its grey ends and mark, and the circle and the tool where drawn. */
  barBox: ViewBox;
}

export interface ViewBox {
  centre: [number, number, number];
  size: [number, number, number];
}

/** The box a view is fitted to, as "Show chucks" stands. */
export const fitBox = (view: AxisView, chucksShown: boolean): ViewBox => (chucksShown ? view.box : view.barBox);

/** The box round what lies from `low` to `high` and round `box`, raised by `lift`. */
export function boxWith(low: Point, high: Point, box: ViewBox, lift: number): ViewBox {
  const middle = [box.centre[0], box.centre[1], box.centre[2] + lift];
  const from = low.map((v, i) => Math.min(v, middle[i] - box.size[i] / 2));
  const to = high.map((v, i) => Math.max(v, middle[i] + box.size[i] / 2));
  return { centre: from.map((v, i) => (v + to[i]) / 2) as Point, size: from.map((v, i) => to[i] - v) as Point };
}

/** The bar as it lies, from how it first lay: `deep` and `high`. A quarter angle swaps them; the one that is up tells which. */
export function sectionLying(thickness: number, first: { depth: number; thickness: number }): { deep: number; high: number } {
  const swapped = Math.abs(thickness - first.depth) < 1e-6 && Math.abs(thickness - first.thickness) >= 1e-6;
  return swapped ? { deep: first.thickness, high: first.depth } : { deep: first.depth, high: first.thickness };
}

/** The nine numbers of a lie (`lieKey`), or of a slant's rotation (`lieShownKey`); null for the first lie. */
const rows = (lie: string): number[] | null => {
  const m = lie === "" ? null : lie.split(",").map(Number);
  return m && m.length === 9 ? m : null;
};

/** True where the stock drawn lies at a slant: its rotation is not all whole numbers. */
export const isSlantLie = (lie: string): boolean => !!rows(lie)?.some((v) => !Number.isInteger(v));

/** `[y, z]` about the axis as the bar first lay, turned as `lie` says (`lieKey`: nine numbers row by row, empty for the first lie). */
function turned(lie: string, y: number, z: number): [number, number] {
  const m = rows(lie);
  return m ? [m[4] * y + m[5] * z + 0, m[7] * y + m[8] * z + 0] : [y, z];
}

/**
 * What to draw for `held`, of a stock that stood `first.depth` deep and `first.thickness` high and is `thickness` high as it lies.
 * Null on the bed, and while the core has not said where no tool goes. `turnOpen`: a turn of the axis is open in the list.
 * `lie`: how the stock drawn lies against how it first lay (`lieShownKey`). At a slant the axis is in the middle of the page the stock
 * is drawn on, `seenDepth` deep and `thickness` high as the core says it; without that depth nothing is drawn.
 */
export function axisView(held: MaterialHeld | undefined, first: { depth: number; thickness: number }, thickness: number, turnOpen: boolean, lie = "", seenDepth?: number, onBar?: JawsOnBar | null): AxisView | null {
  if (!held || held.held !== "axis" || !held.noToolGoes || held.length === null || held.length === undefined) return null;
  const length = held.length;
  const slant = isSlantLie(lie) ? rows(lie) : null;
  if (slant && !(seenDepth !== undefined && seenDepth > 0)) return null;
  const { deep, high } = slant ? { deep: seenDepth!, high: thickness } : sectionLying(thickness, first);
  const [y, z] = [deep / 2, -high / 2];
  const { chuck, tailstock } = held.noToolGoes;
  const tail: Span | null = tailstock && tailstock.beginsAt !== null ? { from: tailstock.beginsAt, to: tailstock.beginsAt + TAILSTOCK_BODY, radius: tailstock.diameter / 2 } : null;
  const second = held.noToolGoes.secondChuck ?? null;
  const tips = second?.beginsAt ?? null;
  const secondChuck: AxisView["secondChuck"] = second ? { body: { from: tips ?? length, to: (tips ?? length) + CHUCK_BODY, radius: second.diameter / 2 } } : null;
  // With a second chuck the circle is drawn just off its jaws' tips, on the bar, and not inside it.
  const circle = turnOpen && held.sweptDiameter ? { x: second ? (tips ?? length) - 0.5 : length + 0.5, radius: held.sweptDiameter / 2 } : null;
  // A rectangular bar's own section, turned with it at a slant; the page's box is wider and higher than the bar there.
  const section = slant ? { deep: first.depth, high: first.thickness } : { deep, high };
  const end = (from: number, to: number): End =>
    held.bar === "round"
      ? { from, to, round: true, radius: high / 2 }
      : { from, to, round: false, deep: section.deep, high: section.high, ...(slant ? { tilt: Math.atan2(slant[7], slant[4]) } : {}) };
  const grip = held.jawsGrip;
  const ends: End[] = [];
  if (grip?.chuck) ends.push(end(-grip.chuck, 0));
  if (grip?.secondChuck && tips !== null) ends.push(end(tips, tips + grip.secondChuck));
  // Just proud of the bar, so that it is not lost in the surface it lies on; hidden behind the bar it is not seen, as any line.
  const [markY, markZ] = held.bar === "round" ? turned(lie, 0, first.thickness / 2 + PROUD) : turned(lie, -first.depth / 2 - PROUD, first.thickness / 2 + PROUD);
  const mark: AxisView["mark"] = { from: [0, y + markY, z + markZ], to: [tips ?? length, y + markY, z + markZ], round: held.bar === "round" };
  const tool: AxisView["tool"] = circle
    ? { from: [length / 2, y, z + circle.radius + TOOL.over], to: [length / 2, y, z + circle.radius + TOOL.over + TOOL.long], radius: TOOL.radius }
    : null;
  const labels: AxisView["labels"] = [{ at: [-CHUCK_BODY / 2, y, z + chuck.diameter / 2 + LABEL_OVER], text: "chuck", holding: true }];
  if (tail) labels.push({ at: [(tail.from + tail.to) / 2, y, z + tail.radius + LABEL_OVER], text: "tailstock", holding: true });
  if (secondChuck) labels.push({ at: [length + CHUCK_BODY / 2, y, z + secondChuck.body.radius + LABEL_OVER], text: "second chuck", holding: true });
  if (tool) labels.push({ at: [tool.to[0], y, tool.to[2] + LABEL_OVER], text: "tool, above the circle swept" });
  // With the jaws drawn, each chuck is its body behind them and nothing over the bar.
  const tilt = slant ? Math.atan2(slant[7], slant[4]) : 0;
  const jaws = jawBlocks(onBar, held, tilt);
  const bodies = jaws && {
    first: { from: jaws.first.face - CHUCK_BODY, to: jaws.first.face, radius: held.module.chuckDiameter.value / 2 },
    second: jaws.second && { from: jaws.second.face, to: jaws.second.face + CHUCK_BODY, radius: held.module.farChuckDiameter.value / 2 },
  };
  const from = bodies ? Math.min(bodies.first.from, -CHUCK_BODY) : -CHUCK_BODY;
  const to = tail ? tail.to : secondChuck ? Math.max(secondChuck.body.to, bodies?.second?.to ?? 0) : length;
  const across = Math.max(chuck.diameter, tail ? tail.radius * 2 : 0, secondChuck ? secondChuck.body.radius * 2 : 0, circle ? circle.radius * 2 : 0, deep, high);
  // The tool and its name stand above the circle swept, further from the axis than anything else: the view takes them in too.
  const boxOver = (low: number, high: number, wide: number, names: AxisView["labels"]): ViewBox => {
    const above = Math.max(wide / 2, ...names.map((label) => label.at[2] - z + LABEL_OVER));
    return { centre: [(low + high) / 2, y, z + (above - wide / 2) / 2], size: [high - low, wide, above + wide / 2] };
  };
  // The bar alone: the mark lies just proud of it.
  const barWide = Math.max(circle ? circle.radius * 2 : 0, deep, high, 2 * Math.abs(mark.from[1] - y), 2 * Math.abs(mark.from[2] - z));
  const barBox = boxOver(Math.min(0, ...ends.map((e) => e.from)), Math.max(length, tips ?? 0, circle?.x ?? 0, ...ends.map((e) => e.to)), barWide, labels.filter((label) => !label.holding));
  return {
    y,
    z,
    length,
    chuck: { body: bodies ? bodies.first : { from, to: 0, radius: chuck.diameter / 2 } },
    tailstock: tail,
    secondChuck: bodies?.second ? { body: bodies.second } : secondChuck,
    jaws,
    ends,
    circle,
    mark,
    tool,
    labels,
    x0: axisX0(held.lengthNotSaid, held.module.jawsFace.value),
    box: boxOver(from, to, across, labels),
    barBox,
  };
}

/**
 * How far from a box's middle the camera stands, looking at it from `direction` (a unit, not straight down) with Z up, so that all
 * eight corners are in a view `fov` degrees high and `aspect` wide, with `room` of the half view left round them.
 */
export function boxDistance(direction: Point, size: Point, fov: number, aspect: number, room = 0.9): number {
  const [dx, dy, dz] = direction;
  const flat = Math.hypot(dx, dy) || 1;
  const right: Point = [-dy / flat, dx / flat, 0];
  const up: Point = [(-dz * dx) / flat, (-dz * dy) / flat, flat];
  const tall = Math.tan((fov * Math.PI) / 360) * room;
  const dot = (a: Point, b: Point) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
  let distance = 0;
  for (const sx of [-1, 1]) {
    for (const sy of [-1, 1]) {
      for (const sz of [-1, 1]) {
        const p: Point = [(sx * size[0]) / 2, (sy * size[1]) / 2, (sz * size[2]) / 2];
        distance = Math.max(distance, dot(p, direction) + Math.max(Math.abs(dot(p, right)) / (tall * aspect), Math.abs(dot(p, up)) / tall));
      }
    }
  }
  return distance;
}

/** What the 3D view of the parts says while a turn to a slant is open: it has no slant to draw, and faces are picked on the bar as it first lay. */
export const slantDrawn = (task: { type: string; to?: number } | undefined): string | null =>
  task?.type === "turn" && task.to !== undefined && isSlantAngle(task.to) ? "Drawn as the bar first lay" : null;

/** The line under the view: what the marks drawn are. `stockShown`: the marks on the stock are hidden with it. */
export function axisCaption(view: AxisView, stockShown = true): string {
  const said: string[] = [];
  if (stockShown) said.push(view.mark.round ? "Blue line: where the top was as the bar first lay." : "Blue edge: the face first up.");
  if (stockShown && view.ends.length > 0) said.push("Grey ends: in the jaws, not stock.");
  if (view.circle) said.push("Dotted: the circle the bar sweeps.");
  return said.join(" ");
}

/** Where the file's X0 stands along the bar, mm from the jaws' tips: the Controller's point by the headstock, `jawsFace` before them. Null while the bar's length is not said. */
export const axisX0 = (lengthNotSaid: boolean | undefined, jawsFace: number): number | null => (lengthNotSaid ? null : -jawsFace);

/** `axisX0` of a project on the 4th axis: undefined on the bed, null where the place is not known. */
export function axisOriginX(project: Project): number | null | undefined {
  if (project.base.held !== "axis") return undefined;
  return axisX0(project.base.lengthNotSaid, project.machine.axis?.jawsFace ?? AXIS_DEFAULTS.jawsFace);
}

/**
 * The work origin of a bar on the axis in the 3D view's frame, on the axis, for a stock `depth` deep and `thickness` high as it lies.
 * Undefined on the bed, whose origin is the project's; null where it is not known, and then none is shown: never a corner.
 */
export function axisZero(project: Project, depth: number, thickness: number): [number, number, number] | null | undefined {
  const x = axisOriginX(project);
  return x === undefined || x === null ? x : [x, depth / 2, -thickness / 2];
}

/**
 * The work origin of a bar on the axis in the drawing from above, `depth` mm deep, in the drawing's picture (mm, y downward).
 * Undefined on the bed, null where it is not known.
 */
export function axisDrawingMark(project: Project, depth: number): [number, number] | null | undefined {
  const x = axisOriginX(project);
  if (x === undefined || x === null) return x;
  return [x, depth / 2];
}
