// The rows of a tied step's depth table: shapes that are alike and cut alike share one row, and an edit of it is an edit of them
// all. A row is a group: its kind and size, which shapes (or which levels of a part's outline, lettered A, B, C...), where it starts
// ("From") and where it ends ("To"), with what the part alone has, so that what is typed shows and can be given back. Free of the
// window and the core, so that it can be tested.

import type { Design, DesignRegion, FlatArea, LevelCut, Ring, ShapeCut, Step, StepWood, Task } from "../core/types";
import { fmt } from "../state/model";
import { wasWords } from "./built";
import { cutRow } from "./cuts";
import { isSlope, kindWord } from "./features";
import { endTyped, depthsHeld, depthTyped, sameDepth, startTyped, takesDepth, toThousandths, withEnd, withGroupEnd, type End, type Member } from "./depths";
import { chooseLevel, keysOf, withShapeTakenOut } from "./levels";
import { widthsHeld } from "./widths";
import { rowWarnings, type RowWarning, type WoodKnown } from "./rowWarnings";

const mm = (value: number) => fmt(Math.round(value * 100) / 100);

/** How near two sizes are to be one, mm: the length round to a hundredth, the area to what a hundredth of a mm makes of it. */
const SAME_MM = 0.01;

/** The size of a shape or a level, as words and as numbers that a turned or moved copy keeps. */
export interface Size {
  /** "39.5 × 6.5 mm", the longer side first, or "Ø 7.6 mm" for a round one. */
  words: string;
  /** The length round it and its holes, mm. */
  length: number;
  /** The area it encloses, less its holes, mm². */
  area: number;
}

const ringLength = (ring: Ring): number => ring.reduce((sum, p, i) => sum + Math.hypot(p[0] - ring[(i + 1) % ring.length][0], p[1] - ring[(i + 1) % ring.length][1]), 0);
const ringArea = (ring: Ring): number => Math.abs(ring.reduce((sum, p, i) => sum + p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1], 0)) / 2;

/** The sides of the smallest box round a ring, however it is turned: the longer first. At most 90 directions are tried, the ring's own edges. */
function boxOf(ring: Ring): [number, number] {
  const n = ring.length;
  const step = Math.max(1, Math.floor(n / 90));
  let best: [number, number] = [Infinity, Infinity];
  for (let i = 0; i < n; i += step) {
    const [a, b] = [ring[i], ring[(i + 1) % n]];
    const len = Math.hypot(b[0] - a[0], b[1] - a[1]);
    if (len < 1e-9) continue;
    const [ux, uy] = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
    let [lo, hi, lo2, hi2] = [Infinity, -Infinity, Infinity, -Infinity];
    for (const [x, y] of ring) {
      const [p, q] = [x * ux + y * uy, -x * uy + y * ux];
      lo = Math.min(lo, p);
      hi = Math.max(hi, p);
      lo2 = Math.min(lo2, q);
      hi2 = Math.max(hi2, q);
    }
    const sides: [number, number] = [hi - lo, hi2 - lo2];
    if (sides[0] * sides[1] < best[0] * best[1] - 1e-9) best = sides;
  }
  return best[0] === Infinity ? [0, 0] : [Math.max(...best), Math.min(...best)];
}

const sizes = new WeakMap<Ring, Map<number, Size>>();

/**
 * The size of an outline with its holes, `scale` mm to a unit of the drawing. A round one with no holes is told by its diameter: of
 * a part's round hole, `diameter` as the part has it.
 */
export function sizeOf(outer: Ring, holes: readonly Ring[] | undefined, scale: number, diameter?: number): Size {
  const cached = sizes.get(outer)?.get(scale);
  if (cached && !holes?.length && diameter === undefined) return cached;
  const rings = [outer, ...(holes ?? [])];
  const length = rings.reduce((sum, ring) => sum + ringLength(ring), 0) * scale;
  const area = (ringArea(outer) - (holes ?? []).reduce((sum, ring) => sum + ringArea(ring), 0)) * scale * scale;
  const round = diameter !== undefined || (!holes?.length && length > 0 && (4 * Math.PI * area) / (length * length) > 0.99);
  let words: string;
  if (round) {
    // Seen from its box, so that a ring of straight sides is not a hair too small.
    const [xs, ys] = [outer.map((p) => p[0]), outer.map((p) => p[1])];
    words = `Ø ${mm(diameter ?? ((Math.max(...xs) - Math.min(...xs) + Math.max(...ys) - Math.min(...ys)) / 2) * scale)} mm`;
  }
  else {
    const [long, short] = boxOf(outer);
    words = `${mm(long * scale)} × ${mm(short * scale)} mm`;
  }
  const size = { words, length, area };
  if (!holes?.length && diameter === undefined) sizes.set(outer, (sizes.get(outer) ?? new Map()).set(scale, size));
  return size;
}

/** Whether two sizes are one: the length to 0.01 mm, the area to what 0.01 mm of the outline makes of it. */
export function sameSize(a: Size, b: Size): boolean {
  return Math.abs(a.length - b.length) <= SAME_MM + 1e-9 && Math.abs(a.area - b.area) <= (SAME_MM * Math.max(a.length, b.length)) / 2 + 1e-9;
}

/** The place of a level in its outline's list, the highest floor first: what rows are ordered by. Undefined for a key it has not. */
export function levelIndex(design: Design | null | undefined, shape: number, key: string): number | undefined {
  const at = keysOf(design?.regions.find((r) => r.id === shape)).indexOf(key);
  return at < 0 ? undefined : at;
}

/** One shape, or one level of a part's outline, as a row of the table holds it: how it is cut, and what the part alone cuts. */
export interface GroupMember extends Member {
  /** "area", "hole", "level", "slope" (a surface) or another kind of a part's shape. */
  kind: string;
  size: Size;
  /** Of a level: the letter the core gives it ("G", "Top"), as it says it. */
  letter?: string;
  /** What the drawing and the side view call it: the shape's id, or the level's letter with its outline's id before it where the step has more than one outline. */
  label: string;
  /** Its place for "A to E": the shape's id, or the level's place in its outline. */
  order: number;
  /** As cut: where it starts and where it ends, mm below the surface (a cut right through, past the bottom as the core says it). */
  start: number;
  end: number;
  through: boolean;
  /** Why there is nothing to cut, as the core says it. */
  nothing?: string;
  /** A start or an end is typed for it. */
  startTyped: boolean;
  endTyped: boolean;
  /** What the part alone has: where it starts, and where it ends, null for none. */
  ownStart: number;
  ownEnd: number | null;
  ownThrough: boolean;
  /** What it was when the step was last generated, where that differs. */
  was?: { text: string; title: string };
  /** The core's cut of it, as the row of an old step says it. */
  cut: ShapeCut;
  /** The sentence behind a drilling's end, and the word for it: "tip", "floor", "full width". */
  endTitle?: string;
  endWord?: string;
}

/** What a level of an outline is, given to `wasWords` and the rows as a shape's cut. */
export function levelAsCut(shape: number, level: LevelCut): ShapeCut {
  return {
    shape,
    start: level.start,
    depth: level.through ? null : level.depth,
    through: level.through,
    ...(level.nothingToCut ? { nothingToCut: level.nothingToCut } : {}),
    ...(level.part ? { part: level.part } : {}),
    recorded: level.recorded,
    ...(level.was ? { was: level.was } : {}),
    ...(level.wasThrough ? { wasThrough: true } : {}),
    end: level.depth,
  };
}

/** What `members` need of the world: the drawing, the stock and the step. */
export interface Making {
  step: Pick<Step, "regionIds" | "task"> & Step;
  design: Design | null | undefined;
  thickness: number;
  /** Only what is left is cleared: a From with none typed starts where the wood stands, where that is known and deeper. */
  rest: boolean;
  wood: StepWood | null;
}

/** The wood a member stands over and beside, from what the core said of the stock; null for each not known. `over` counts what the step's own earlier bands cleared, for a level as for a shape; `reachFrom` counts the wall beside the cut and is for the bit's reach only. */
export function woodAt(wood: StepWood | null, member: Member): WoodKnown & { found: boolean } {
  const at = member.key === undefined ? wood?.shapes?.[String(member.shape)] : wood?.levels?.[String(member.shape)]?.[member.key];
  if (!at) return { woodTop: null, reachFrom: null, found: false };
  return { woodTop: at.over, reachFrom: at.reachFrom, found: true };
}

const endOf = (cut: ShapeCut): number => cut.end ?? cut.depth ?? cut.start;

/** The member that a shape's cut makes, where the step takes a depth for it; undefined where it does not. */
function shapeMember(cut: ShapeCut, m: Making): GroupMember | undefined {
  const region = m.design?.regions.find((r) => r.id === cut.shape);
  const feature = region?.feature;
  const type = m.step.task.type;
  if (!region || !feature || !takesDepth(type, feature)) return undefined;
  const member = { shape: cut.shape };
  const [startTyped_, endTyped_] = [endTyped(m.step, member, "start") !== undefined, endTyped(m.step, member, "depth") !== undefined];
  const typed = startTyped_ || endTyped_;
  const ownStart = cut.part ? cut.part.start : cut.start;
  const ownEnd = typed ? (cut.part?.nothing ? null : (cut.partEnd ?? null)) : cut.nothingToCut ? null : endOf(cut);
  const wood = woodAt(m.wood, member);
  const shown = shownStart(cut.start, startTyped_, ownStart, m.rest, wood.woodTop);
  const row = cutRow(cut, feature, type, m.thickness);
  const point = feature.hole?.end === "point" && !cut.through;
  return {
    ...member,
    // A surface is a "slope" on the page: "Slope 12", "2 slopes".
    kind: kindWord(feature.kind),
    size: sizeOf(region.outer, feature.kind === "hole" ? undefined : region.holes, m.design?.scale ?? 1, feature.kind === "hole" ? feature.hole?.diameter : undefined),
    label: String(cut.shape),
    order: cut.shape,
    start: shown.start,
    end: endOf(cut),
    through: cut.through,
    ...(cut.nothingToCut ? { nothing: cut.nothingToCut } : {}),
    startTyped: startTyped_,
    endTyped: endTyped_,
    ownStart: shown.own,
    ownEnd,
    ownThrough: typed ? (cut.part?.through ?? false) : cut.through,
    ...(type === "drill" || type === "thread" ? { endTitle: row.end?.title, endWord: point ? "tip" : feature.hole?.end === "flat" && !cut.through ? "floor" : "full width" } : {}),
    ...wasOf(cut, type),
    cut,
  };
}

function wasOf(cut: ShapeCut, type: Task["type"]): { was?: { text: string; title: string } } {
  const was = wasWords(cut, type);
  return was ? { was } : {};
}

/**
 * Where a row starts as the table shows it: as cut, but with only what is left cleared and no start typed, where the wood stands
 * when that is known and deeper than the part starts it. That is then what the part's own number is as well.
 */
function shownStart(start: number, typed: boolean, own: number, rest: boolean, woodTop: number | null): { start: number; own: number } {
  if (rest && woodTop !== null && woodTop > own + 0.005) return { start: typed ? start : woodTop, own };
  return { start, own };
}

/** The member that a level of an outline makes. */
function levelMember(shape: number, level: LevelCut, region: DesignRegion, area: FlatArea | undefined, m: Making): GroupMember {
  const member = { shape, key: level.key };
  const [startTyped_, endTyped_] = [endTyped(m.step, member, "start") !== undefined, endTyped(m.step, member, "depth") !== undefined];
  const typed = startTyped_ || endTyped_;
  const part = level.part;
  const ownStart = part ? part.start : level.start;
  const ownEnd = typed ? (part?.nothing ? null : (part?.depth ?? level.depth)) : level.nothingToCut ? null : level.depth;
  const wood = woodAt(m.wood, member);
  const shown = shownStart(level.start, startTyped_, ownStart, m.rest, wood.woodTop);
  const cut = levelAsCut(shape, level);
  return {
    ...member,
    kind: "level",
    letter: level.letter,
    size: area ? sizeOf(area.outer, area.holes, m.design?.scale ?? 1) : sizeOf(region.outer, region.holes, m.design?.scale ?? 1),
    label: "",
    order: levelIndex(m.design, shape, level.key) ?? 0,
    start: shown.start,
    end: level.depth,
    through: level.through,
    ...(level.nothingToCut ? { nothing: level.nothingToCut } : {}),
    startTyped: startTyped_,
    endTyped: endTyped_,
    ownStart: shown.own,
    ownEnd,
    ownThrough: typed ? (part?.through ?? false) : level.through,
    ...wasOf(cut, "pocket"),
    cut,
  };
}

/** A level's name for the rows, the drawing and the side view: the core's letter, with the outline's id before it where the step has more than one outline. */
export function letterWords(letter: string, shape: number, prefixed: boolean): string {
  if (!prefixed) return letter;
  return /^[A-Z]+\d*$/.test(letter) ?`${shape}${letter}` : `${shape} ${letter}`;
}

/** What the table has of a step's cuts: the members, and the cuts that no row of a group stands for (an outline without keys, say). */
export interface Members {
  members: GroupMember[];
  /** Of a shape that takes no depth, or an outline whose levels cannot be told apart: its row is words and an X. */
  plain: ShapeCut[];
}

/** The members of a tied pocket's, contour's or drilling's table, from the core's cuts, in the order of the cuts. */
export function membersOf(cuts: readonly ShapeCut[], making: Making): Members {
  const members: GroupMember[] = [];
  const plain: ShapeCut[] = [];
  for (const cut of cuts) {
    const region = making.design?.regions.find((r) => r.id === cut.shape);
    if (cut.levels && cut.levels.length > 0 && region) {
      const areas = region.feature?.areas ?? [];
      for (const level of cut.levels) members.push(levelMember(cut.shape, level, region, areas.find((a) => a.key === level.key), making));
      continue;
    }
    const one = shapeMember(cut, making);
    if (one) members.push(one);
    else plain.push(cut);
  }
  // The part's own top, a level whose floor is the stock's top, has nothing to cut and nothing typed for it: no row and no letter in
  // the drawing, unless the step has nothing else. The others keep their letters, by place in the outline's list.
  const topless = (m: GroupMember) => {
    if (m.key === undefined || m.nothing === undefined || m.startTyped || m.endTyped) return false;
    const area = making.design?.regions.find((r) => r.id === m.shape)?.feature?.areas?.find((a) => a.key === m.key);
    return area !== undefined && making.thickness - area.floor <= 0.005;
  };
  const kept = members.filter((m) => !topless(m));
  const shown = kept.length > 0 || plain.length > 0 ? kept : members;
  const prefixed = new Set(shown.filter((m) => m.key !== undefined).map((m) => m.shape)).size > 1;
  for (const m of shown) m.label = m.key === undefined ? String(m.shape) : letterWords(m.letter ?? "", m.shape, prefixed);
  return { members: shown, plain };
}

/**
 * The rows of a pocket down to the part: one to each of its slopes, alike slopes cut alike together as other shapes are, their From
 * and To as the core cuts them. Its outline has no row: the step's three numbers hold for the whole of it.
 */
export function slopeGroups(cuts: readonly ShapeCut[], making: Making, open: ReadonlySet<string> = new Set()): Group[] {
  const regions = new Map((making.design?.regions ?? []).map((r) => [r.id, r]));
  const slopes = cuts.filter((cut) => isSlope(regions.get(cut.shape)?.feature));
  return slopes.length === 0 ? [] : groupsOf(membersOf(slopes, making).members, open);
}

/** A row of the table: shapes or levels alike and cut alike. */
export interface Group {
  /** Its first member, by which the row is known: "12", or "13/area@…" for a level. */
  id: string;
  kind: string;
  members: GroupMember[];
  /** "5 areas", "1 level". */
  name: string;
  /** "39.5 × 6.5 mm". */
  size: string;
  /** "A to E", "7, 8", "13A, 13B". */
  which: string;
  /** The bucket of members alike by nature that the row is of, named by its first member: what the triangle opens. */
  bucket: string;
  /** Carries the triangle that opens its bucket: the first row of a bucket that has more than one member. */
  head: boolean;
  /** Where the members start and end: as the first cuts. */
  start: number;
  end: number;
  through: boolean;
  nothing?: string;
  startTyped: boolean;
  endTyped: boolean;
  ownStart: number;
  ownEnd: number | null;
  ownThrough: boolean;
  /** A word for what a drilling's end is, and the sentence behind it. */
  endWord?: string;
  endTitle?: string;
}

/** The id of a member, as a row is known by: "12", or "13/area@…". */
export const memberId = (member: Member): string => (member.key === undefined ? String(member.shape) : `${member.shape}/${member.key}`);

/** Whether two members are one. */
export const sameMember = (a: Member, b: Member): boolean => a.shape === b.shape && a.key === b.key;

const PLURAL: Record<string, string> = { area: "areas", hole: "holes", level: "levels", edge: "edges", outline: "outlines", slope: "slopes" };

/** What a group of `count` members of a kind is called: "5 areas", "1 hole". */
export function groupName(kind: string, count: number): string {
  return `${count} ${count === 1 ? kind : (PLURAL[kind] ?? `${kind}s`)}`;
}

/** Whether `next` comes right after `member` in a run: the next shape, or the next level of the same outline. */
const follows = (member: GroupMember, next: GroupMember): boolean =>
  member.key === undefined ? next.key === undefined && next.shape === member.shape + 1 : next.key !== undefined && next.shape === member.shape && next.order === member.order + 1;

/**
 * Which members, as the row says it: ids in order, a run of more than two in a row as "1 to 5", else "7, 8". Levels are lettered by
 * their place in their outline's list, with the outline's id before the letter where `prefixed`. Runs are within one outline.
 */
export function whichWords(members: readonly GroupMember[], prefixed: boolean): string {
  const sorted = [...members].sort((a, b) => a.shape - b.shape || a.order - b.order);
  const name = (m: GroupMember) => (m.key === undefined ? String(m.shape) : letterWords(m.letter ?? "", m.shape, prefixed));
  const out: string[] = [];
  for (let i = 0; i < sorted.length; ) {
    let j = i;
    while (j + 1 < sorted.length && follows(sorted[j], sorted[j + 1])) j++;
    // A run of more than two, as "A to E"; of two, both named.
    if (j - i >= 2) out.push(`${name(sorted[i])} to ${name(sorted[j])}`);
    else for (let k = i; k <= j; k++) out.push(name(sorted[k]));
    i = j + 1;
  }
  return out.join(", ");
}

const near = (x: number | null, y: number | null) => (x === null || y === null ? x === y : sameDepth(x, y));

/** Whether two members are alike by nature: one kind and size, the part's depths the same, and the same typed. Those that are, and are cut alike too, share a row; the triangle opens such a bucket. */
function alikeByNature(a: GroupMember, b: GroupMember): boolean {
  return (
    a.kind === b.kind &&
    sameSize(a.size, b.size) &&
    near(a.ownStart, b.ownStart) &&
    near(a.ownEnd, b.ownEnd) &&
    a.ownThrough === b.ownThrough &&
    (a.nothing === undefined) === (b.nothing === undefined) &&
    a.startTyped === b.startTyped &&
    a.endTyped === b.endTyped
  );
}

/** Whether two members are cut alike, to the thousandth, and are alike by nature. */
function alikeMembers(a: GroupMember, b: GroupMember): boolean {
  return alikeByNature(a, b) && near(a.start, b.start) && near(a.end, b.end) && a.through === b.through;
}

const inOrder = (a: Member & { order: number }, b: Member & { order: number }) => a.shape - b.shape || a.order - b.order;
const capital = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

/**
 * The rows of the table: the members that are alike and cut alike in one, kinds together, each kind's rows in the order of the
 * letters (or ids) of their first members. A bucket of members alike by nature that is named in `open` (by its first member's id)
 * has a row to each member: its triangle is open. Alike is a size within 0.01 mm, the same kind, the same depths of the part, and
 * the same start and end as cut; one changed is no longer alike to the rest, though it stays in the bucket.
 */
export function groupsOf(members: readonly GroupMember[], open: ReadonlySet<string> = new Set()): Group[] {
  const sorted = [...members].sort(inOrder);
  const kinds = [...new Set(members.map((m) => m.kind))];
  const prefixed = new Set(sorted.filter((m) => m.key !== undefined).map((m) => m.shape)).size > 1;
  const out: Group[] = [];
  for (const kind of kinds) {
    const buckets: GroupMember[][] = [];
    for (const member of sorted.filter((m) => m.kind === kind)) {
      const into = buckets.find((b) => alikeByNature(b[0], member));
      if (into) into.push(member);
      else buckets.push([member]);
    }
    const rows: { row: GroupMember[]; bucket: GroupMember[] }[] = [];
    for (const bucket of buckets) {
      const here: GroupMember[][] = [];
      for (const member of bucket) {
        const into = open.has(memberId(bucket[0])) ? undefined : here.find((row) => alikeMembers(row[0], member));
        if (into) into.push(member);
        else here.push([member]);
      }
      for (const row of here) rows.push({ row, bucket });
    }
    rows.sort((x, y) => inOrder(x.row[0], y.row[0]));
    const seen = new Set<GroupMember[]>();
    for (const { row, bucket } of rows) {
      const first = row[0];
      const head = !seen.has(bucket) && bucket.length > 1;
      seen.add(bucket);
      out.push({
        id: memberId(first),
        kind,
        members: row,
        name: row.length === 1 ? (first.letter === "Top" ? "Top of the part" : `${capital(kind)} ${first.label}`) : groupName(kind, row.length),
        size: first.size.words,
        which: whichWords(row, prefixed),
        bucket: memberId(bucket[0]),
        head,
        start: first.start,
        end: first.end,
        through: first.through,
        ...(first.nothing !== undefined ? { nothing: first.nothing } : {}),
        startTyped: first.startTyped,
        endTyped: first.endTyped,
        ownStart: first.ownStart,
        ownEnd: first.ownEnd,
        ownThrough: first.ownThrough,
        ...(first.endWord ? { endWord: first.endWord, endTitle: first.endTitle } : {}),
      });
    }
  }
  return out;
}

/** The row the side view shows: the picked one; where none is picked, or the pick is no longer among the rows, the first with something to cut. */
export const pickedRow = (groups: readonly Group[], picked: readonly Member[]): Group | undefined => groups.find((g) => isPicked(g, picked)) ?? firstToCut(groups);

/** The row the side view cuts through where none is picked: the first with something to cut, else the first. */
export const firstToCut = (groups: readonly Group[]): Group | undefined => groups.find((g) => g.nothing === undefined) ?? groups[0];

/** The members of a group, as the picked group holds them: for slice 4's side view to read. */
export const membersOfGroup = (group: Group): Member[] => group.members.map(({ shape, key }) => (key === undefined ? { shape } : { shape, key }));

/** Whether a group holds any of the members picked. */
export const isPicked = (group: Group, picked: readonly Member[]): boolean => group.members.some((m) => picked.some((p) => sameMember(p, m)));

/**
 * What a From or To field of a group does with its text when it is taken, on Enter or on leaving the field (`leaving`): the text
 * refused in a sentence; or the group's members all changed in one step, a number that is the part's own for a member being none
 * typed for it; or nothing where the number is the one shown. On leaving, a refused field shows what it showed again.
 */
export interface GroupFieldTaken {
  text: string;
  refused: string | null;
  /** The step with the number typed for every member, absent where nothing changes. */
  step?: Step;
  /** What was typed, undefined for an emptied field. */
  value?: number;
}

export function groupFieldTaken(step: Step, group: Group, end: End, text: string, shown: string, thickness: number, leaving: boolean, fresh = true): GroupFieldTaken {
  if (text.trim() === shown) return { text: shown, refused: null };
  const read = end === "start" ? startTyped(text, thickness) : depthTyped(text, thickness);
  if ("refused" in read) return { text: leaving ? shown : text, refused: read.refused };
  // The part's own numbers are those of the core's answer: while it is not of the step as it stands, what is typed is kept, and dropped as the part's own once a fresh answer says so.
  const owns = group.members.map((m) => (!fresh ? null : end === "start" ? m.ownStart : m.ownEnd));
  const next = group.members.reduce((out, member, n) => withEnd(out, member, end, read.depth, owns[n]), step);
  const own = !fresh ? null : end === "start" ? group.ownStart : group.ownEnd;
  const showing = read.depth === undefined || (own !== null && sameDepth(read.depth, own)) ? (own ?? read.depth ?? 0) : read.depth;
  return { text: fmt(toThousandths(showing)), refused: null, ...(next !== step ? { step: next, value: read.depth } : {}) };
}

/** The step with the part's own start and end given back to every member of a group. */
export function withGroupGivenBack(step: Step, group: Group): Step {
  return group.members.reduce((out, member) => withEnd(withEnd(out, member, "start", undefined), member, "depth", undefined), step);
}

/** The step with a group taken out, in one change: its shapes as a click takes them out, its levels as a click takes them, and what was typed for them gone. */
export function withGroupTakenOut(step: Step, design: Design | null | undefined, members: readonly Member[]): Step {
  let out = step;
  for (const member of members) {
    if (member.key === undefined) out = withShapeTakenOut(out, design, member.shape);
    else if (design) {
      const chosen = chooseLevel(out, design, { shape: member.shape, key: member.key }, "take");
      if ("step" in chosen) out = chosen.step;
    }
  }
  return widthsHeld(depthsHeld(out));
}

/** The warnings of a group's row, one line each: see `rowWarnings`. */
export function groupWarnings(group: Group, wood: StepWood | null, edge: number | null): RowWarning[] {
  // A row with nothing to cut says nothing of the wood or the bit.
  if (group.nothing !== undefined) return [];
  return rowWarnings(
    group.members.map((m) => ({ start: m.start, end: m.end, wood: woodAt(wood, m), partEnd: m.ownEnd, through: m.through })),
    edge,
    group.startTyped,
    group.endTyped,
  );
}

/** The words of the button that gives the part's numbers back: "Part's: 3 to 22.75", "Part's: 0 to through", "Part's: none". */
export function partsWords(group: Pick<Group, "ownStart" | "ownEnd" | "ownThrough">): string {
  if (group.ownEnd === null) return "Part's: none";
  return `Part's: ${mm(group.ownStart)} to ${group.ownThrough ? "through" : mm(group.ownEnd)}`;
}

/**
 * The From and To of a row that takes nothing typed, as text: of a pocket down to the part, whose three numbers hold for the whole
 * step. "through" for a cut right through; the start and the end mm below the top, to the thousandth, as a field shows them.
 */
export function readOnlyEnds(group: Pick<Group, "start" | "end" | "through">): { from: string; to: string } {
  return { from: fmt(toThousandths(group.start)), to: group.through ? "through" : fmt(toThousandths(group.end)) };
}

/** The step has a typed start or end among the members. */
export const anyTyped = (group: Pick<Group, "startTyped" | "endTyped">): boolean => group.startTyped || group.endTyped;

/** The step with `value` typed for one end of every member of a group, the part's own being none typed: as a field or a drag of the side view does it. */
export function withGroupEndOwn(step: Step, group: Group, end: End, value: number | undefined, fresh = true): Step {
  return withGroupEnd(step, membersOfGroup(group), end, value, group.members.map((m) => (!fresh ? null : end === "start" ? m.ownStart : m.ownEnd)));
}
