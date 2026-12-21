// The rapid moves through material that the simulation found in a step's file, grouped by what they lie over: the level or the shape
// of a part, as a row of the depth table names it. With the one-line summary and, where it is certain, the cause. Free of the
// window and the core, so that it can be tested.

import type { Design, DesignRegion, Project, Ring, ShapeCut, SimProblem, Step, StepSide } from "../core/types";
import { fmt } from "../state/model";
import { endTyped, type Member } from "./depths";
import { groupsOf, membersOf, type GroupMember } from "./groups";
import { levelAt } from "./levels";
import { thicknessAtStep } from "./lyingAt";
import { lowPart, lowPartAdvice, lowPartSentence, rapidOf } from "./rapid";
import { isTied } from "./tie";

/** One rapid move of the file: its number among them, 1 for the first in the file, and what the simulation said of it. */
export interface RapidMove {
  n: number;
  problem: SimProblem;
}

/** The moves that lie over one level or shape, or over nothing the step cuts (`name` null). */
export interface RapidGroup {
  /** What the group is: the id of its member, or "" for the moves over nothing of the step. */
  key: string;
  /** As the depth table says it: "Level D", "Area 12". Null for the moves that lie over nothing of the step, and for every move of a step not tied to a part. */
  name: string | null;
  /** The level or shape the moves lie over; null with no name. */
  member: Member | null;
  /** Its label in the table: "D", "12". */
  label: string | null;
  /** Its kind: "level", "area", "hole". */
  kind: string | null;
  /** In the file's order. */
  moves: RapidMove[];
  /** The most any of them goes into material, mm: where the material stood less where the bit came. Null where none of the moves says. */
  deepest: number | null;
}

/** What is certain to be wrong, in a sentence, and what to do about it. */
export interface RapidCause {
  text: string;
  /** What to do, where there is a thing to do that is not a place to go to. */
  advice?: string;
  /** The member whose From is to be looked at. */
  go?: Member;
}

/** The rapid moves of a step's file. */
export interface RapidMoves {
  /** How many moves, all groups. */
  total: number;
  /** Named groups in the order of the depth table, the group with no name last. */
  groups: RapidGroup[];
  /** "9 rapid moves through material". */
  summary: string;
  /** "over levels D and E": only where every move has a group with a name. */
  over: string | null;
  /** The cause, where it is certain; else none. */
  cause: RapidCause | null;
}

/** How near two heights are to be one, mm: the least of a rapid's reach into material that is said to be above a From. */
const NEAR = 0.02;
/** A height this near the board's top is the board's top. */
const AT_TOP = 0.001;

/** Whether a ring holds a point, by the crossings of a line from it. */
function holds(ring: Ring, [x, y]: readonly [number, number]): boolean {
  let within = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i];
    const [xj, yj] = ring[j];
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) within = !within;
  }
  return within;
}

const lies = (region: DesignRegion, point: readonly [number, number]): boolean => !region.open && holds(region.outer, point) && !region.holes.some((hole) => holds(hole, point));

const ringArea = (ring: Ring): number => Math.abs(ring.reduce((sum, p, i) => sum + p[0] * ring[(i + 1) % ring.length][1] - ring[(i + 1) % ring.length][0] * p[1], 0)) / 2;

/** "a", "a and b", "a, b and c". */
export function joinedAnd(words: readonly string[]): string {
  return words.length < 2 ? (words[0] ?? "") : `${words.slice(0, -1).join(", ")} and ${words[words.length - 1]}`;
}

/** What members are, as words after "over" or "for": "levels D and E", "area 12", "hole 3 and area 12". */
export function membersWords(members: readonly GroupMember[]): string {
  if (members.length === 0) return "";
  const kinds = [...new Set(members.map((m) => m.kind))];
  if (kinds.length === 1) return `${kinds[0]}${members.length === 1 ? "" : "s"} ${joinedAnd(members.map((m) => m.label))}`;
  return joinedAnd(members.map((m) => `${m.kind} ${m.label}`));
}

/** The member the material lies over where a move went deepest: of the step's shapes whose outline holds the point, the smallest; for a part's outline with levels, the level there. */
function memberAt(point: readonly [number, number], step: Step, design: Design, members: readonly GroupMember[]): GroupMember | undefined {
  const found: { area: number; member: GroupMember }[] = [];
  for (const id of step.regionIds) {
    const region = design.regions.find((r) => r.id === id);
    if (!region) continue;
    const level = levelAt(region, point);
    const member = level ? members.find((m) => m.shape === id && m.key === level.key) : members.find((m) => m.shape === id && m.key === undefined);
    if (member && (level || lies(region, point))) found.push({ area: ringArea(level?.outer ?? region.outer), member });
  }
  found.sort((a, b) => a.area - b.area);
  return found[0]?.member;
}

/**
 * The rapid moves of a step's problems, grouped by what they lie over. For a step tied to a part, a move's place is looked up in the
 * step's shapes: the shape whose outline holds it, and for a part's outline with levels, the level under it. `cuts` are the core's
 * cuts of the step, which give the rows their letters; without them, or for a step not tied, or for a move with no place or over
 * nothing of the step, a move goes to the group with no name.
 */
export function rapidMoves(problems: readonly SimProblem[], project: Pick<Project, "steps" | "design" | "base">, stepId: string, cuts: readonly ShapeCut[] | null, sides: readonly StepSide[] = []): RapidMoves {
  const step = project.steps.find((s) => s.id === stepId);
  const design = project.design;
  const moves: RapidMove[] = rapidOf(problems).map((problem, i) => ({ n: i + 1, problem }));
  const members = step && design && isTied(step) && cuts ? membersOf(cuts, { step, design, thickness: thicknessAtStep(sides, stepId, design, project.base.thickness), rest: false, wood: null }).members : [];
  const scale = design?.scale || 1;
  const byMember = new Map<GroupMember, RapidMove[]>();
  const nameless: RapidMove[] = [];
  for (const move of moves) {
    const at = move.problem.at;
    const member = at && step && design && members.length > 0 ? memberAt([at.x / scale, at.y / scale], step, design, members) : undefined;
    if (!member) nameless.push(move);
    else byMember.set(member, [...(byMember.get(member) ?? []), move]);
  }
  const deepestOf = (list: RapidMove[]): number | null => {
    const depths = list.flatMap((m) => (m.problem.at ? [m.problem.at.stood - m.problem.at.bit] : []));
    return depths.length > 0 ? Math.max(...depths) : null;
  };
  const sorted = [...byMember.entries()].sort(([a], [b]) => a.shape - b.shape || a.order - b.order);
  const named = sorted
    .map(([member, list]): RapidGroup => ({ key: member.key === undefined ? String(member.shape) : `${member.shape}/${member.key}`, name: groupsOf([member])[0].name, member: { shape: member.shape, ...(member.key !== undefined ? { key: member.key } : {}) }, label: member.label, kind: member.kind, moves: list, deepest: deepestOf(list) }));
  const groups = nameless.length > 0 ? [...named, { key: "", name: null, member: null, label: null, kind: null, moves: nameless, deepest: deepestOf(nameless) }] : named;
  const total = moves.length;
  const over = total > 0 && nameless.length === 0 ? `over ${membersWords(sorted.map(([member]) => member))}` : null;
  return { total, groups, summary: `${total} rapid move${total === 1 ? "" : "s"} through material`, over, cause: step ? causeOf(moves, [...byMember.entries()], project, step, cuts, sides) : null };
}

/** Where the part alone would start the cut of a member, mm below the top, from the core's cuts; null where they do not say. */
function partStart(cuts: readonly ShapeCut[] | null, member: Member): number | null {
  const cut = cuts?.find((c) => c.shape === member.shape);
  const part = member.key !== undefined ? cut?.levels?.find((l) => l.key === member.key)?.part : cut?.part;
  return part && !part.nothing ? part.start : null;
}

/**
 * The cause of the moves, where it is certain, else none. For every move: it has a place and lies over a level or shape of the step.
 * Then either a From is typed for each member the moves lie over, the material stood higher than it, the bit came no deeper than it
 * and deeper than where the part alone starts (known from the cuts); or no From is typed for any of them, the material stood at the
 * board's top, and the bit came no deeper than the top of the lowest part the step cuts, which lies below the stock's top, with no
 * facing before it.
 */
function causeOf(moves: readonly RapidMove[], over: readonly [GroupMember, RapidMove[]][], project: Pick<Project, "steps" | "design" | "base">, step: Step, cuts: readonly ShapeCut[] | null, sides: readonly StepSide[]): RapidCause | null {
  if (moves.length === 0 || moves.some((m) => !m.problem.at)) return null;
  if (over.reduce((sum, [, list]) => sum + list.length, 0) !== moves.length) return null;
  const typedOf = over.map(([member]) => endTyped(step, member, "start"));
  if (typedOf.every((from) => from !== undefined)) {
    const froms = over.map(([member, list], n) => {
      const from = typedOf[n]!;
      const own = partStart(cuts, member);
      const sure = own !== null && list.every(({ problem: { at } }) => at!.stood > -from + NEAR && at!.bit >= -from - NEAR && at!.bit < -own - NEAR);
      return sure ? { member, from } : null;
    });
    if (froms.every((f) => f !== null)) {
      const typed = froms as { member: GroupMember; from: number }[];
      const same = typed.every((f) => Math.abs(f.from - typed[0].from) < 0.0005);
      return { text: `From${same ? ` ${fmt(typed[0].from)} mm` : ""} is typed for ${membersWords(typed.map((f) => f.member))}. Material stands higher there.`, go: { shape: typed[0].member.shape, ...(typed[0].member.key !== undefined ? { key: typed[0].member.key } : {}) } };
    }
    return null;
  }
  if (typedOf.some((from) => from !== undefined)) return null;
  const low = lowPart(project, step.id, sides);
  if (!low || !project.design) return null;
  const ofLow = over.every(([member]) => project.design!.regions.find((r) => r.id === member.shape)?.feature?.model === low.model);
  if (ofLow && moves.every(({ problem: { at } }) => at!.stood >= -AT_TOP && at!.bit >= -low.below - NEAR)) return { text: lowPartSentence(low), advice: lowPartAdvice(low) };
  return null;
}
