import { describe, expect, it } from "vitest";
import type { GrooveList } from "../core/types";
import { ANOTHER_KIND, type P3 } from "./grooves";
import { facesPicking, groovePicking, type GroovePickingInput } from "./partPicking";

const groove = (i: number, alike: number): GrooveList["grooves"][number] => ({ at: [0, i, 0], from: 0, to: 1, length: 1, width: 1, depth: 1, alike });
// Triangles 0 and 1 are of the first groove, 2 of the second, 3 of the third, another kind, and 4 of none.
const LIST: GrooveList = { grooves: [groove(0, 0), groove(1, 0), groove(2, 1)], of: [1, 1, 2, 3, 0], cannot: [], threads: [] };
const at = (i: number): P3 => LIST.grooves[i].at;

function picking(free: boolean, picked: P3[], more: Partial<GroovePickingInput> = {}) {
  const set: [number, P3[]][] = [];
  const said: boolean[] = [];
  const one = groovePicking({ free, key: "", list: (part) => (part === 1 ? LIST : null), picked: () => picked, lit: false, set: (part, next) => set.push([part, next]), onPicked: (on) => said.push(on), ...more });
  return { one, set, said };
}

describe("grooves as the view asks of them", () => {
  it("tell a triangle of a groove from any other, and another part", () => {
    const { one } = picking(false, []);
    expect(one.hit(1, 2)).toEqual({ pick: 1 });
    expect(one.hit(1, 4)).toBeNull();
    expect(one.hit(2, 0)).toBeNull();
    expect(one.through).toBe(false);
  });

  it("light the picked and the pointed at, and all picked while the row is pointed at", () => {
    expect([...picking(false, [at(0)]).one.looks(1, 5, 2)]).toEqual([1, 1, 0, 2, 0]);
    expect([...picking(false, [at(0)], { lit: true }).one.looks(1, 5, -1)]).toEqual([2, 2, 0, 0, 0]);
    expect([...picking(false, [at(0)]).one.looks(2, 5, -1)]).toEqual([0, 0, 0, 0, 0]);
  });

  it("with a step open say why a groove of another kind is not picked, and pick nothing", () => {
    const { one, set } = picking(false, [at(0)]);
    expect(one.hit(1, 3)).toEqual({ reason: ANOTHER_KIND });
    one.click(1, 2);
    expect(set).toEqual([]);
    one.click(1, 1);
    one.click(1, 0);
    expect(set).toEqual([[1, [at(0), at(1)]], [1, []]]);
  });

  it("with no step open start the choice anew with a groove of another kind, and leave the rest to the shapes", () => {
    const { one, set } = picking(true, [at(0)]);
    expect(one.through).toBe(true);
    expect(one.hit(1, 3)).toEqual({ pick: 2 });
    one.click(1, 2);
    expect(set).toEqual([[1, [at(2)]]]);
  });

  it("say whether a picked groove is pointed at", () => {
    const { one, said } = picking(false, [at(0)]);
    one.point!({ part: 1, pick: 0 });
    one.point!({ part: 1, pick: 1 });
    one.point!(null);
    expect(said).toEqual([true, false, false]);
  });

  it("change their key with the row's pointing", () => {
    expect(picking(false, [], { lit: true }).one.key).not.toBe(picking(false, []).one.key);
  });
});

describe("faces as the view asks of them", () => {
  const face = (first: number, along: boolean) => ({ kind: "plane", surface: 1, reversed: false, off: 0, along, pick: { first, count: 1, area: 1, middle: [0, 0, 0] as P3 } }) as never;

  it("pick a face of their part, say why not, and keep the shapes out of it", () => {
    const toggled: number[] = [];
    const one = facesPicking({ model: 1, faces: [face(0, false), face(1, true)], why: null, picked: [] }, (i) => toggled.push(i));
    expect(one.through).toBe(false);
    expect(one.hit(1, 0)).toEqual({ pick: 0 });
    expect(one.hit(1, 1)).toHaveProperty("reason");
    expect(one.hit(2, 0)).toBeNull();
    one.click(1, 0);
    expect(toggled).toEqual([0]);
    expect([...one.looks(1, 2, 0)]).toEqual([2, 0]);
  });
});
