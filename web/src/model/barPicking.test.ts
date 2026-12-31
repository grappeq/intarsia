import { describe, expect, it, vi } from "vitest";
import type { BarThreadStep, DrawnThread, GrooveList, PegList } from "../core/types";
import { defaultInlay } from "../state/model";
import { pickedOnPart } from "../state/solidView";
import { ANOTHER_PART, barThreadPicking, clickThread, NEITHER, READING, threadPicked, UNLISTED, type BarPickingInput } from "./barPicking";
import { ANOTHER_KIND, type P3 } from "./grooves";
import { groovePicking } from "./partPicking";

const groove = (at: number, alike = 0): GrooveList["grooves"][number] => ({ at: [at, 0, 0], from: 4, to: 14, length: 10, width: 1, depth: 0.6, alike });
const THREAD: DrawnThread = { at: [80, 0, 0], grooves: [1, 2], from: 76, to: 88, lead: 2, pitch: 1, starts: 2, hand: "right", root: 4.77, crest: 5.9, name: "M6×1" };
/** A plain groove, the thread's two, and one of another kind. Triangles: none, the plain one, a start of the thread, the other start. */
const LIST: GrooveList = { grooves: [groove(10), groove(80), groove(81), groove(20, 1)], of: [0, 1, 2, 3, 0], cannot: [], threads: [THREAD] };
/** The last triangle is a crest of the thread. */
const SURFACE = new Uint16Array([0, 0, 1, 1, 1]);
const PEGS: PegList = { pegs: [{ from: 40, to: 52, across: 6, threads: [{ standard: "metricCoarse", name: "M6×1", diameter: 6, pitch: 1 }] }], of: [1, 0, 0, 0, 0] };
const task = (more: Partial<BarThreadStep> = {}): BarThreadStep => ({ ...(defaultInlay("bar_thread") as BarThreadStep), model: 1, ...more });
const picking = (more: Partial<BarPickingInput> = {}) => {
  const choose = vi.fn();
  const made = barThreadPicking({ model: 1, key: "", lists: { grooves: LIST, pegs: PEGS }, refused: false, task: task(), threads: SURFACE, pointed: null, choose, ...more });
  return { made, choose };
};

describe("a click with a thread on the bar open", () => {
  it("is taken on the part in 3D", () => {
    expect(pickedOnPart(task())).toBe(true);
  });

  it("puts the thread on a peg, as the peg's row does", () => {
    const { made, choose } = picking();
    const hit = made.hit(1, 0);
    expect(hit).toEqual({ pick: 1 });
    made.click(1, 1);
    expect(choose).toHaveBeenCalledWith({ drawn: undefined, from: 40, to: 52, diameter: 6, pitch: 1 });
  });

  it("picks a drawn thread anywhere on it, its crests too", () => {
    const { made, choose } = picking();
    expect([1, 2, 3, 4].map((i) => made.hit(1, i))).toEqual([{ reason: NEITHER }, { pick: 0 }, { pick: 0 }, { pick: 0 }]);
    made.click(1, 0);
    expect(choose).toHaveBeenCalledWith({ drawn: [80, 0, 0] });
  });

  it("changes nothing on what is picked already", () => {
    const { made, choose } = picking({ task: task({ from: 40, to: 52 }) });
    made.click(1, 1);
    expect(choose).not.toHaveBeenCalled();
  });

  it("says why nothing is picked: another part, neither, lists being read or refused", () => {
    expect(picking().made.hit(2, 0)).toEqual({ reason: ANOTHER_PART });
    expect(picking({ lists: null }).made.hit(1, 0)).toEqual({ reason: READING });
    const half = picking({ refused: true, lists: { grooves: LIST, pegs: null } }).made;
    expect([half.hit(1, 0), half.hit(1, 2)]).toEqual([{ reason: UNLISTED }, { pick: 0 }]);
  });

  it("lights the picked place, and the one pointed at by its row or in the view", () => {
    expect([...picking({ task: task({ drawn: [81, 0, 0] }) }).made.looks(1, 5, -1)]).toEqual([0, 0, 1, 1, 1]);
    expect([...picking({ task: task({ from: 40, to: 52 }), pointed: "drawn-0" }).made.looks(1, 5, -1)]).toEqual([1, 0, 2, 2, 2]);
    expect([...picking().made.looks(1, 5, 1)]).toEqual([2, 0, 0, 0, 0]);
    expect([...picking().made.looks(2, 5, 0)]).toEqual([0, 0, 0, 0, 0]);
  });

  it("tells which row the view points at", () => {
    const onPointed = vi.fn();
    const { made } = picking({ onPointed });
    made.point!({ part: 1, pick: 1 });
    made.point!({ part: 1, pick: 0 });
    made.point!(null);
    expect(onPointed.mock.calls).toEqual([["peg-0"], ["drawn-0"], [null]]);
  });
});

describe("a drawn thread picked as grooves", () => {
  const at = (i: number): P3 => LIST.grooves[i].at;

  it("takes all its starts at once, and a second click takes them out", () => {
    expect(clickThread(LIST, [at(0)], THREAD)).toEqual({ picked: [at(0), at(1), at(2)] });
    expect(clickThread(LIST, [at(1)], THREAD)).toEqual({ picked: [at(1), at(2)] });
    expect(clickThread(LIST, [at(0), at(1), at(2)], THREAD)).toEqual({ picked: [at(0)] });
    expect(clickThread(LIST, [at(3)], THREAD)).toEqual({ refused: ANOTHER_KIND });
    expect(threadPicked(LIST, [at(2), at(1)], THREAD)).toBe(true);
    expect(threadPicked(LIST, [at(2)], THREAD)).toBe(false);
  });

  const grooves = (free: boolean, picked: P3[]) => {
    const set = vi.fn();
    const made = groovePicking({ free, key: "", list: (part) => (part === 1 ? LIST : null), picked: () => picked, lit: false, set, surface: free ? () => SURFACE : undefined });
    return { made, set };
  };

  it("is picked whole by a click on a crest with no step open", () => {
    const { made, set } = grooves(true, [at(3)]);
    expect(made.hit(1, 4)).toEqual({ pick: 1 });
    made.click(1, 1);
    // Another kind picked before gives way.
    expect(set).toHaveBeenCalledWith(1, [at(1), at(2)]);
    expect([...made.looks(1, 5, 2)]).toEqual([0, 0, 2, 2, 2]);
    expect([...grooves(true, [at(1), at(2)]).made.looks(1, 5, -1)]).toEqual([0, 0, 1, 1, 1]);
  });

  it("is still picked a groove at a time with a grooves step open", () => {
    const { made, set } = grooves(false, []);
    expect(made.hit(1, 2)).toEqual({ pick: 1 });
    expect(made.hit(1, 4)).toBeNull();
    made.click(1, 1);
    expect(set).toHaveBeenCalledWith(1, [at(1)]);
  });

  it("says a click came while the list is read, and lights a thread pointed at by its row", () => {
    const made = groovePicking({ free: false, key: "", list: () => null, picked: () => [], lit: false, set: () => {}, unread: () => "reading" });
    expect(made.hit(1, 0)).toEqual({ reason: "reading" });
    const lit = groovePicking({ free: false, key: "", list: () => LIST, picked: () => [], lit: false, set: () => {}, alsoHot: () => THREAD.grooves });
    expect([...lit.looks(1, 5, -1)]).toEqual([0, 0, 2, 2, 0]);
  });
});
