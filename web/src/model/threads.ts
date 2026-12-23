// A thread step's numbers that the page works out itself, with nothing of the window in them: the tables a thread is picked
// from, a thread's name, the drill it is usually made in, whether a tool goes into its hole, the lines of the panel and the
// section through a hole drawn to scale. What needs the thread's standard (the bores, the circle a tool's centre runs on, the
// passes) is the core's, asked through `threadNumbers`; the tables here are a copy of the core's, which a test there holds to it.

import tables from "../core/thread-tables.json";
import coreValues from "../core/core-values.json";
import type { Design, Hand, ThreadCircle, ThreadCutter, ThreadFacts, ThreadNumbers, ThreadOp, ThreadPass, ThreadStandard, Tool } from "../core/types";

/** The step's limits, as the core has them (`ThreadLimits` in project.rs), mm. */
export const THREAD_LIMITS = {
  diameter: coreValues.thread.diameter as [number, number],
  pitch: coreValues.thread.pitch as [number, number],
  passes: coreValues.thread.passes as [number, number],
  looser: coreValues.thread.looser as [number, number],
};

/** Passes in the radius of a thread whose step and tool's row give none. */
export const THREAD_PASSES = 2;

/** One thread of a table. */
export interface ThreadLine {
  name: string;
  diameter: number;
  pitch: number;
  drill: number;
}

/** What each table is called, in the order the panel offers them. */
export const STANDARDS: { standard: ThreadStandard; label: string }[] = [
  { standard: "metricCoarse", label: "ISO metric, coarse" },
  { standard: "metricFine", label: "ISO metric, fine" },
  { standard: "unc", label: "Unified coarse (UNC)" },
  { standard: "unf", label: "Unified fine (UNF)" },
];

const TABLES = tables as unknown as { standard: ThreadStandard; lines: ThreadLine[] }[];

/** The lines of one table, smallest first. */
export function tableLines(standard: ThreadStandard): ThreadLine[] {
  return TABLES.find((t) => t.standard === standard)?.lines ?? [];
}

/** Two numbers are the same thread's to a millionth of a mm, as the core finds a line. */
const same = (a: number, b: number) => Math.abs(a - b) < 1e-6;

/** The line of a table that is this thread, the tables taken in the order the panel has them; null for a thread typed by hand. */
export function threadLine(diameter: number, pitch: number): { standard: ThreadStandard; line: ThreadLine } | null {
  for (const { standard } of STANDARDS) {
    const line = tableLines(standard).find((l) => same(l.diameter, diameter) && same(l.pitch, pitch));
    if (line) return { standard, line };
  }
  return null;
}

const thousandths = (v: number) => String(Math.round(v * 1000) / 1000);

/** The line of a table nearest a width: the one it is close to, the finer pitch first among lines as wide. */
export function lineNear(standard: ThreadStandard, diameter: number): ThreadLine | undefined {
  const lines = tableLines(standard);
  return lines.reduce<ThreadLine | undefined>((best, l) => (best === undefined || Math.abs(l.diameter - diameter) < Math.abs(best.diameter - diameter) - 1e-9 ? l : best), undefined);
}

/** What a thread is called: its line's name, else "M" with its width and pitch, as "M4.2×0.6". */
export function threadName(diameter: number, pitch: number): string {
  return threadLine(diameter, pitch)?.line.name ?? `M${thousandths(diameter)}×${thousandths(pitch)}`;
}

/** The drill a thread's hole is usually made with: its line's, else the width less the pitch, to 0.1 mm. */
export function usualDrill(diameter: number, pitch: number): number {
  return threadLine(diameter, pitch)?.line.drill ?? Math.round((diameter - pitch) * 10) / 10;
}

/** The drilled hole of a thread step: what it says, else the thread's usual drill. */
export function holeOf(task: Pick<ThreadOp, "diameter" | "pitch" | "hole">): number {
  return task.hole ?? usualDrill(task.diameter, task.pitch);
}

/** The thread step's line in the list: the thread, its hand where it is left, how deep, and how many holes. */
export function threadSummary(task: ThreadOp, holes: number): string {
  const depth = task.depth === null ? "through" : `${thousandths(task.depth)} mm deep`;
  return `Thread ${threadName(task.diameter, task.pitch)}${task.hand === "left" ? " left hand" : ""}, ${depth}${task.startDepth ? ` from ${thousandths(task.startDepth)} mm` : ""}, ${holes} hole${holes === 1 ? "" : "s"}`;
}

/** The passes a thread step makes in the radius: its own, else its tool's row's, else two. */
export function passesOf(task: Pick<ThreadOp, "passes">, row: { passes?: number | null } | undefined): number {
  return Math.min(THREAD_LIMITS.passes[1], Math.max(THREAD_LIMITS.passes[0], Math.round(task.passes ?? row?.passes ?? THREAD_PASSES)));
}

/** What the core is asked of a thread step with a tool: the thread, the hole, the passes, and the tool's width, tooth, thread and feed. */
export function threadAsk(task: ThreadOp, tool: Tool | undefined, row: { passes?: number | null; feed: number } | undefined) {
  return {
    diameter: task.diameter,
    pitch: task.pitch,
    looser: task.looser,
    hole: task.hole,
    passes: passesOf(task, row),
    spring: task.spring,
    cutter: tool && tool.kind === "thread_mill"
      ? {
          diameter: tool.diameter,
          ...(tool.tipFlat !== undefined ? { tipFlat: tool.tipFlat } : {}),
          ...(tool.threadDiameter !== undefined ? { threadDiameter: tool.threadDiameter } : {}),
          ...(row ? { feed: row.feed } : {}),
        }
      : null,
  };
}

/** Whether the thread's numbers are ones the core takes: a width and a pitch in the limits, the pitch under half the width. */
export function threadFits(diameter: number, pitch: number): boolean {
  const [low, high] = THREAD_LIMITS.diameter;
  const [fine, coarse] = THREAD_LIMITS.pitch;
  return diameter >= low && diameter <= high && pitch >= fine && pitch <= coarse && pitch < diameter / 2;
}

const hundredths = (v: number) => String(Math.round(v * 100) / 100);

/** How the facts of a thread read, as `[value, label]` pairs: the bores, the usual drill and how deep the thread is cut from the hole. */
export function threadFactLines(facts: ThreadFacts, hole: number, diameter: number): { value: string; label: string }[] {
  return [
    { value: `${hundredths(facts.minor)}${facts.largest !== null ? ` to ${hundredths(facts.largest)}` : ""} mm`, label: "Bore" },
    { value: `${hundredths(facts.drill)} mm`, label: "Usual drill" },
    { value: `${hundredths(Math.max((diameter - hole) / 2, 0))} mm`, label: "Thread depth" },
  ];
}

/** One line of the table of passes. */
export interface PassRow {
  pass: string;
  /** The width the teeth reach out to. */
  out: string;
  /** The width of the circle the tool's centre runs on. */
  circle: string;
  feed: string;
}

/** The passes of a thread mill, a line each: the last run again is "again". */
export function passRows(passes: ThreadPass[]): PassRow[] {
  let n = 0;
  return passes.map((p) => ({
    pass: p.again ? "again" : String(++n),
    out: `Ø${hundredths(2 * p.reach)}`,
    circle: `Ø${hundredths(2 * Math.max(p.radius, 0))}`,
    feed: p.feed === null ? "–" : `${Math.round(p.feed)} mm/min`,
  }));
}

/** A loss smaller than this is nothing, mm. */
const NOTHING = 0.0005;

/** The two facts of what was done about the flanks a round cutter thins: what is taken back off the circle, and what is left. */
export function sizeFacts(circle: ThreadCircle, tipFlatGiven: boolean): { label: string; value: string }[] {
  const mm = (v: number) => `${(Math.round(v * 1000) / 1000).toFixed(3).replace(/0+$/, "").replace(/\.$/, "")} mm`;
  return [
    { label: "Taken back for the cutter's size", value: circle.takenBack > NOTHING ? mm(circle.takenBack) : tipFlatGiven ? "none" : "none: no tip flat given" },
    { label: "Flanks still thinned by", value: circle.leftAcross > NOTHING ? mm(circle.leftAcross) : "nothing" },
  ];
}

/** The circle of a cutter's answer, or null where it has none. */
export function circleOf(cutter: ThreadCutter | null | undefined): { circle: ThreadCircle; teethFeed: number | null; passes: ThreadPass[] } | null {
  return cutter && "circle" in cutter ? cutter : null;
}

/**
 * What keeps a thread mill from cutting this thread, as the core refuses it (`thread` in build/thread.rs), a sentence each, from the
 * numbers on the page: rows of teeth, the angle of the teeth, a flat too wide for the pitch, a tool wider than the hole, a hole as
 * wide as the thread, and a thread deeper than the tool reaches. `numbers` is the core's answer for the thread and the tool.
 * `thickness` and `throughCut` say how deep a thread right through goes.
 */
export function threadToolProblems(task: ThreadOp, tool: Tool, thickness: number, throughCut: number, numbers: ThreadNumbers | null, opts: { noReach?: boolean; roundBar?: boolean } = {}): string[] {
  const out: string[] = [];
  const name = threadName(task.diameter, task.pitch);
  const num = (v: number) => thousandths(v);
  out.push(...threadMillProblems(tool));
  if (tool.kind !== "thread_mill") return [`"${tool.name}" is not a thread mill: choose a thread mill.`];
  const cutter = numbers?.cutter;
  if (cutter && "error" in cutter) {
    out.push(
      cutter.error === "toothTooFlat"
        ? `The flat on the teeth of "${tool.name}" is ${num(tool.tipFlat ?? task.pitch / 8)} mm, too wide for a pitch of ${num(task.pitch)} mm: the finest it cuts is ${num(cutter.finest)} mm.`
        : `"${tool.name}" is ${num(tool.diameter)} mm across its teeth, too wide to go round inside ${name.startsWith("M") ? "an" : "a"} ${name} thread.`,
    );
  } else if (tool.tipFlat !== undefined && tool.tipFlat > task.pitch / 8 + 1e-9) {
    out.push(`The flat on the teeth of "${tool.name}" is ${num(tool.tipFlat)} mm, too wide for a pitch of ${num(task.pitch)} mm: the finest it cuts is ${num(tool.tipFlat * 8)} mm.`);
  }
  const usual = usualDrill(task.diameter, task.pitch);
  const hole = holeOf(task);
  if (hole <= tool.diameter + 1e-9) {
    out.push(`"${tool.name}" is ${num(tool.diameter)} mm across its teeth, and the hole is ${num(hole)} mm: it does not go in.${usual > tool.diameter + 1e-9 ? ` Drill the hole ${num(usual)} mm.` : ""}`);
  } else if (hole >= task.diameter || (circleOf(cutter)?.circle.radius !== undefined && hole / 2 >= circleOf(cutter)!.circle.radius + tool.diameter / 2 - 1e-9)) {
    // The core's rule: as wide as the thread, or past what the cutter's circle and its own width reach (`thread()` in build/thread.rs).
    out.push(`The hole is ${num(hole)} mm wide: nothing is left for ${name.startsWith("M") ? "an" : "a"} ${name} thread.`);
  }
  const reach = tool.shoulderLength ?? tool.fluteLength;
  const length = threadLength(task, thickness, throughCut);
  if (!opts.noReach && task.startDepth >= Math.min(task.startDepth + length, thickness) - 1e-9) {
    out.push(`The holes start ${num(task.startDepth)} mm deep, but ${task.depth === null ? (opts.roundBar ? `the bar is only ${num(thickness)} mm across` : `the stock is only ${num(thickness)} mm thick`) : `the thread ends ${hundredths(threadBottom(task, thickness, throughCut))} mm deep`}. Start them higher.`);
  }
  if (!opts.noReach && reach !== undefined && length > reach + 1e-9) out.push(`The thread goes ${hundredths(length)} mm deep, but "${tool.name}" reaches only ${num(reach)} mm.`);
  return out;
}

/** What keeps a thread mill from cutting a thread here whatever the thread is: more rows of teeth than one, or teeth that are not 60°, in the build's words. */
export function threadMillProblems(tool: Tool): string[] {
  const out: string[] = [];
  if (tool.teethRows !== undefined && tool.teethRows > 1) out.push(`"${tool.name}" has ${tool.teethRows} rows of teeth: a thread mill with more than one is not cut with yet. Choose one with a single row.`);
  if (tool.tipAngle !== undefined && Math.abs(tool.tipAngle - 60) > 0.5) out.push(`The teeth of "${tool.name}" are ${thousandths(tool.tipAngle)}°, and a thread here has a 60° profile.`);
  return out;
}

/** How deep below where the holes start the tool's end goes: the thread's length, or right through the stock and a pitch past it. */
export function threadLength(task: Pick<ThreadOp, "depth" | "pitch" | "startDepth">, thickness: number, throughCut: number): number {
  return threadBottom(task, thickness, throughCut) - task.startDepth;
}

/** How deep the tool's end goes: to the thousandth, upwards, as the file is written. */
export function threadBottom(task: Pick<ThreadOp, "depth" | "pitch" | "startDepth">, thickness: number, throughCut: number): number {
  return task.depth === null ? Math.ceil((thickness + throughCut + task.pitch) * 1000 - 1e-6) / 1000 : task.startDepth + task.depth;
}

/** The warnings the panel says before the file is built, as the core words them: the hole too wide for the standard, and flanks left thin. */
export function threadWarnings(task: ThreadOp, tool: Tool | undefined, numbers: ThreadNumbers | null): string[] {
  const out: string[] = [];
  if (!numbers) return out;
  const hundred = (v: number) => hundredths(v);
  const name = numbers.thread.name;
  const hole = numbers.hole;
  if (numbers.thread.largest !== null && hole > numbers.thread.largest + 1e-9) {
    const share = Math.max((task.diameter - hole) / 2 / numbers.thread.depth, 0);
    const said = share >= 0.45 && share <= 0.55 ? "half" : `${Math.round(share * 20) * 5}%`;
    out.push(`The hole is ${hundred(hole)} mm wide, and ${name} wants ${hundred(numbers.thread.minor)} to ${hundred(numbers.thread.largest)} mm: the thread comes out about ${said} as deep as it should.`);
  }
  const circle = circleOf(numbers.cutter)?.circle;
  if (tool && circle?.warns) {
    out.push(`"${tool.name}" is ${Math.round((tool.diameter / task.diameter) * 100)}% of the thread's width: the flanks come out ${thousandths(circle.leftAcross)} mm thin. A looser fit, not a fault.`);
  }
  return out;
}

const TAN_30 = Math.tan(Math.PI / 6);

/** What a section through a hole is drawn from. */
export interface SectionIn {
  /** The thread's width, and its pitch. */
  diameter: number;
  pitch: number;
  /** The drilled hole's width. */
  hole: number;
  /** How deep the holes start. */
  start: number;
  /** The thread's length, mm below the start; null right through the stock. */
  length: number | null;
  thickness: number;
  throughCut: number;
  /** The tool, where one is chosen: its width, how deep it reaches, its shank, neck and the flat on its teeth, where given. */
  tool?: { diameter: number; reach?: number; shank: number; neck?: number; tipFlat?: number };
  /** The radius the tool's centre runs on in the last pass, and the radii its teeth reach in each pass, as the core has them. */
  circle?: number;
  reaches?: number[];
}

/** One groove of the thread in a wall of the hole, where it meets the wall (`a` to `b`) and its flat at the bottom (`from` to `to`), depths mm. */
export interface Groove {
  side: -1 | 1;
  a: number;
  b: number;
  from: number;
  to: number;
}

/** A section through one hole, in mm: depths down from the surface, widths from the hole's axis. */
export interface Section {
  /** Where the tool's end goes: below the stock's bottom, for a thread right through. */
  bottom: number;
  through: boolean;
  /** How thick the stock is. */
  thickness: number;
  /** The hole's radius, and the thread's. */
  holeRadius: number;
  radius: number;
  /** How deep the section is drawn to: a spoilboard's worth under a hole right through. */
  floor: number;
  /** Where the thread starts and ends along the hole. */
  top: number;
  end: number;
  grooves: Groove[];
  /** The radii the teeth reach in each pass. */
  passes: number[];
  tool: null | {
    /** Where its axis is in the last pass. */
    axis: number;
    half: number;
    neckHalf: number;
    shankHalf: number;
    /** The depths of the ring of teeth: from where it is widest to where it ends below. */
    teethTop: number;
    teethBottom: number;
    /** The flat on a tooth, mm, and the depth of its middle. */
    flat: number;
    middle: number;
    /** Where its cutting edges end, a depth; null while they are not known. */
    reachTo: number | null;
    /** The thread is deeper than the tool reaches. */
    short: boolean;
  };
  /** The half-width of the material drawn. */
  halfWidth: number;
}

/** The neck of a thread mill as drawn where it is not given: as deep under the teeth as the thread is cut, 5H / 8 = 0.5413 × the pitch. */
export function neckHalfOf(tool: { diameter: number; neck?: number }, pitch: number): number {
  if (tool.neck !== undefined && tool.neck > 0) return Math.min(tool.neck, tool.diameter) / 2;
  return Math.max(tool.diameter / 2 - 0.5413 * pitch, tool.diameter * 0.25);
}

/** The section through one hole of a thread step, drawn from the numbers and not from the stock. */
export function threadSection(g: SectionIn): Section {
  const through = g.length === null;
  const bottom = threadBottom({ depth: g.length, pitch: g.pitch, startDepth: g.start }, g.thickness, g.throughCut);
  const radius = g.diameter / 2;
  const holeRadius = g.hole / 2;
  const end = Math.min(bottom, g.thickness);
  const toolIn = g.tool;
  const half = toolIn ? toolIn.diameter / 2 : 0;
  const axis = g.circle ?? 0;
  const neckHalf = toolIn ? neckHalfOf(toolIn, g.pitch) : 0;
  const flat = toolIn ? (toolIn.tipFlat ?? g.pitch / 8) : g.pitch / 8;
  // The ring of teeth ends at the tool's end and is as high as its flanks make it from the neck out to its width.
  const teethHeight = flat + 2 * Math.max(half - neckHalf, 0) * TAN_30;
  const middle = bottom - teethHeight / 2;
  const grooves: Groove[] = [];
  const reachIn = radius - holeRadius;
  if (reachIn > 0) {
    const bottomFlat = g.pitch / 8;
    const wide = bottomFlat + 2 * reachIn * TAN_30;
    for (const side of [1, -1] as const) {
      // The wall opposite is half a pitch off: a thread is a helix.
      let z = middle - (side < 0 ? g.pitch / 2 : 0);
      for (let guard = 0; z - wide / 2 > g.start - g.pitch && guard < 400; guard++, z -= g.pitch) {
        const a = Math.max(z - wide / 2, g.start);
        const b = Math.min(z + wide / 2, g.thickness);
        if (b <= a) continue;
        grooves.push({ side, a, b, from: Math.max(z - bottomFlat / 2, a), to: Math.min(z + bottomFlat / 2, b) });
      }
    }
  }
  const reach = toolIn?.reach;
  const wide = Math.max(radius, toolIn ? axis + Math.max(half, toolIn.shank / 2) : 0);
  return {
    bottom,
    through,
    thickness: g.thickness,
    holeRadius,
    radius,
    floor: through ? bottom + 0.4 : g.thickness,
    top: g.start,
    end,
    grooves,
    passes: g.reaches ?? [],
    tool: toolIn
      ? {
          axis,
          half,
          neckHalf,
          shankHalf: toolIn.shank / 2,
          teethTop: bottom - teethHeight,
          teethBottom: bottom,
          flat,
          middle,
          reachTo: reach === undefined ? null : bottom - reach,
          short: reach !== undefined && bottom - g.start > reach + 1e-9,
        }
      : null,
    halfWidth: wide + 1.6,
  };
}

/** Which way the tool goes along the hole, for the picture's caption: a right-hand thread climbs from the bottom, a left-hand one descends. */
export function handWords(hand: Hand): string {
  return hand === "right" ? "Climbs from the bottom" : "Descends from the top";
}

/**
 * The thread mill a thread step starts with, from the tool list: the one sold for the thread, else the only one there is, else
 * none. A thread mill is sold for a width and a pitch (`threadDiameter`, `pitch`); a tool that gives neither is nobody's in
 * particular.
 */
export function threadMillFor(tools: Tool[], diameter: number, pitch: number): Tool | undefined {
  // A mill with more rows of teeth than one, or teeth that are not 60°, is not cut with: it is not chosen.
  const mills = tools.filter((t) => t.kind === "thread_mill" && threadMillProblems(t).length === 0);
  return mills.find((t) => t.threadDiameter !== undefined && t.pitch !== undefined && same(t.threadDiameter, diameter) && same(t.pitch, pitch)) ?? (mills.length === 1 ? mills[0] : undefined);
}

/**
 * The circles a thread step's holes are drawn with after a build: the outlines the core gives, one thread's outer width to each
 * hole, and a circle of the drilled width at the centre of each. A ring is a hole's disc, so its centre is the mean of its points.
 */
export function withHoleCircles(rings: [number, number][][], hole: number | ((x: number, y: number) => number)): [number, number][][] {
  const circles = rings.filter((ring) => ring.length >= 3).map((ring): [number, number][] => {
    const cx = ring.reduce((sum, p) => sum + p[0], 0) / ring.length;
    const cy = ring.reduce((sum, p) => sum + p[1], 0) / ring.length;
    const width = typeof hole === "number" ? hole : hole(cx, cy);
    return Array.from({ length: 64 }, (_, k): [number, number] => [cx + (width / 2) * Math.cos((k / 64) * 2 * Math.PI), cy + (width / 2) * Math.sin((k / 64) * 2 * Math.PI)]);
  });
  return [...rings, ...circles];
}

/**
 * The widths of the holes a tied thread step threads, as the part has them (`feature.hole.diameter`), each once, in the order
 * of the step's shapes. A shape that is no round hole of the part has none.
 */
export function partHoles(regionIds: number[], design: Design | null): number[] {
  const out: number[] = [];
  for (const id of regionIds) {
    const width = design?.regions.find((r) => r.id === id)?.feature?.hole?.diameter;
    if (width !== undefined && !out.some((w) => Math.abs(w - width) < 1e-6)) out.push(width);
  }
  return out;
}

/**
 * A tied thread as the panel draws it: the drilled hole is the part's first one, and the length and start, which the part gives
 * each hole, are a sample (twice the thread's width, from the surface) for the picture alone.
 */
export function tiedSample(task: ThreadOp, holes: number[]): ThreadOp {
  return { ...task, hole: holes[0] ?? null, startDepth: 0, depth: 2 * task.diameter };
}

/** What a tied thread's picture is drawn for, in a line: the first hole's width, and that others differ. */
export function tiedCaption(holes: number[]): string {
  if (holes.length === 0) return "No hole of the part is picked yet: drawn for the thread's usual drill.";
  const first = `Drawn for the first hole, Ø${thousandths(holes[0])} mm: its width, start and end come from the part.`;
  if (holes.length < 2) return first;
  // Each width is said once, with how many holes have it: eight holes of one width are not a line of eight numbers.
  const counts = new Map<string, number>();
  for (const w of holes) counts.set(thousandths(w), (counts.get(thousandths(w)) ?? 0) + 1);
  if (counts.size === 1) return `${first} ${holes.length === 2 ? "Both" : `All ${holes.length}`} holes are that wide.`;
  return `${first} Widths: ${[...counts].map(([w, n]) => (n > 1 ? `${n} × Ø${w}` : `Ø${w}`)).join(", ")} mm.`;
}

/**
 * What picking a thread sets: its width and pitch, the usual drill again, and the tool. The tool is kept where it is a thread mill
 * that suits the new pitch; it is changed where none is chosen or the chosen one is no thread mill (to the mill sold for the thread,
 * else the only one), and where its pitch differs from the new thread's and a mill sold for the new thread is in the list.
 */
export function withThreadPicked(task: Pick<ThreadOp, "toolId">, tools: Tool[], diameter: number, pitch: number): Partial<ThreadOp> {
  const now = task.toolId === null ? undefined : tools.find((t) => t.id === task.toolId);
  const sold = threadMillFor(tools, diameter, pitch);
  const exact = sold !== undefined && sold.threadDiameter !== undefined && sold.pitch !== undefined && same(sold.threadDiameter, diameter) && same(sold.pitch, pitch);
  const swap = now === undefined || now.kind !== "thread_mill" ? sold !== undefined : exact && now.pitch !== undefined && !same(now.pitch, pitch) && sold.id !== now.id;
  return { diameter, pitch, hole: null, ...(swap && sold ? { toolId: sold.id } : {}) };
}

/** A hole of a tied thread step: its shape, its width as the part has it, and where its cut starts and ends where the core has said so (end null: right through). */
export interface TiedHole {
  shape: number;
  width: number;
  cut: { start: number; end: number | null } | null;
}

/** The holes of a tied thread step in the order of its shapes, with each one's start and end from the core's cuts where they are known. */
export function tiedHoles(regionIds: number[], design: Design | null, cuts: { shape: number; start: number; depth: number | null; through: boolean }[] | null): TiedHole[] {
  const out: TiedHole[] = [];
  for (const id of regionIds) {
    const width = design?.regions.find((r) => r.id === id)?.feature?.hole?.diameter;
    if (width === undefined) continue;
    const cut = cuts?.find((c) => c.shape === id);
    out.push({ shape: id, width, cut: cut ? { start: cut.start, end: cut.through || cut.depth === null ? null : cut.depth } : null });
  }
  return out;
}

/** A hole of a tied step as a thread step of its own numbers: the width, start and length the part gives it. Null where they are not known. */
export function tiedTask(task: ThreadOp, hole: TiedHole): ThreadOp | null {
  if (!hole.cut) return null;
  return { ...task, hole: hole.width, startDepth: hole.cut.start, depth: hole.cut.end === null ? null : Math.max(hole.cut.end - hole.cut.start, 0.001) };
}

/** The width of the part's hole at a point of the drawing, for the circles of a tied step; `fallback` where no hole of the step is near it. */
export function holeWidthAt(regionIds: number[], design: Design | null, fallback: number): (x: number, y: number) => number {
  const centres = regionIds.flatMap((id) => {
    const region = design?.regions.find((r) => r.id === id);
    const width = region?.feature?.hole?.diameter;
    if (!region || width === undefined) return [];
    const ring = region.holes.length > 0 ? region.holes[0] : region.outer;
    if (ring.length === 0) return [];
    return [{ x: ring.reduce((s, p) => s + p[0], 0) / ring.length, y: ring.reduce((s, p) => s + p[1], 0) / ring.length, width }];
  });
  return (x, y) => {
    let best: { d: number; width: number } | null = null;
    for (const c of centres) {
      const d = Math.hypot(c.x - x, c.y - y);
      if (best === null || d < best.d) best = { d, width: c.width };
    }
    return best !== null && best.d < 1 ? best.width : fallback;
  };
}

/** What a thread step's answer from the core is worth now: only an answer to the question asked now. */
export function answerFor<T>(key: string, answer: { key: string; numbers: T | null }): T | null {
  return key !== "" && answer.key === key ? answer.numbers : null;
}

/**
 * What keeps the tool out of a thread step's holes, in the build's words. A tied step is judged hole by hole, each at its own width,
 * start and end where the core has given them; where it has not, the reach is not judged. Each sentence once.
 */
export function threadProblemsFor(task: ThreadOp, tool: Tool, thickness: number, throughCut: number, numbers: ThreadNumbers | null, tied: TiedHole[] | null, roundBar = false): string[] {
  if (tied === null) return threadToolProblems(task, tool, thickness, throughCut, numbers, { roundBar });
  if (tied.length === 0) return threadToolProblems(task, tool, thickness, throughCut, numbers, { noReach: true, roundBar });
  return [...new Set(tied.flatMap((h) => {
    const own = tiedTask(task, h);
    return threadToolProblems(own ?? { ...task, hole: h.width }, tool, thickness, throughCut, numbers, { noReach: own === null, roundBar });
  }))];
}
