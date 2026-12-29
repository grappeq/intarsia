// What the page says of a bar at a slant: the turn's panel, the headings and side words, the part's card and the file's card.

import { describe, expect, it, vi } from "vitest";

const asked: unknown[][] = [];
vi.mock("../core/client", () => ({ core: { call: (...args: unknown[]) => (asked.push(args), Promise.resolve([])) } }));

import { cardStock } from "../components/fileStatus";
import { axisFileSummary } from "../components/givenOut";
import { rapidSides } from "../components/useRapidMoves";
import type { Project, Step, StepSide, StockTimeline, TimelineStep } from "../core/types";
import { sideRows, type Say } from "../model/between";
import { FIRST_LIE } from "../model/lie";
import { unsaidRows } from "../model/notChecked";
import { placeWords } from "../model/sideLeft";
import { sideSentence } from "../model/stockSides";
import { slantRotation } from "../model/slant";
import { axisFileLine, axisHeading } from "./axisList";
import { lieOfAngle } from "./axisTurn";
import { axisFacts, sideOfTurn, upWords } from "./axisTurnPanel";
import { bringAsk, bringToAngle, faceClicks } from "./bringAsk";
import { faceRunAt, flatDirection, pressedFace } from "./bringUp";
import { turnTo } from "./axis";
import { newProject } from "./model";
import { turnView } from "../model/pickingFace";
import { firstDirection } from "./bringUp";
import { sideHeadings, type SideShown } from "./turn";

const turn = (id: string, to: number): Step => ({ id, name: id, regionIds: [], task: { type: "turn", to } }) as unknown as Step;
const cut = (id: string): Step => ({ id, name: id, regionIds: [], task: { type: "facing" } }) as unknown as Step;
const side = (stepId: string, n: number, angle: number, size: [number, number, number]): SideShown =>
  ({ stepId, side: n, sideName: `side ${n}`, stretch: n - 1, angle, size, face: angle % 90 === 0 ? "top" : null, lie: null, rotation: slantRotation(angle), bar: "rectangular" }) as unknown as SideShown;

const steps = [cut("a"), turn("t1", 90), cut("b"), turn("t2", 30), cut("c")];
const sides = [side("a", 1, 0, [200, 60, 40]), side("t1", 2, 90, [200, 40, 60]), side("b", 2, 90, [200, 40, 60]), side("t2", 3, 30, [200, 71.9615, 64.641]), side("c", 3, 30, [200, 71.9615, 64.641])];

describe("the headings at a slant", () => {
  it("say the angle and the core's size", () => {
    const heads = sideHeadings(steps, sides, "", [200, 60, 40]);
    expect(heads[4]).toMatchObject({ name: "Side 3", lie: "at 30°", size: "200 × 72, 64.6 tall" });
  });

  it("say no size where the core has said none: the page works none out", () => {
    expect(axisHeading(3, 30, "rectangular", [200, 60, 40]).size).toBeNull();
    expect(axisHeading(3, 30, "round", [200, 50, 50], [200, 50, 50]).size).toBe("200 long, 50 across");
  });

  it("are the words of 'Stock, step by step' too", () => {
    const timeline = sides.map((s) => ({ stepId: s.stepId, side: s })) as unknown as TimelineStep[];
    expect(sideSentence(timeline, timeline[4], "rectangular")).toBe("Side 3, at 30°.");
  });

  it("leave the one-file line counting the slant's side", () => {
    const result = {
      files: [{ built: { fileName: "Bar-01-stock.cnc" }, complete: true, errors: [] }],
      steps: [1, 2, 3].map((n) => ({ file: 0, stats: {}, side: { side: n } })),
    } as unknown as StockTimeline;
    expect(axisFileLine(result)).toBe("One file for all three sides: Bar-01-stock.cnc");
  });
});

describe("the turn's panel at a slant", () => {
  it("says between which faces the bar is up", () => {
    expect([30, 120, 210, 300].map((a) => upWords(a, "rectangular"))).toEqual([
      "between the face first up and the back face",
      "between the back face and the face first underneath",
      "between the face first underneath and the front face",
      "between the front face and the face first up",
    ]);
    expect(upWords(30, "round")).toBe("turned to 30°");
  });

  it("says how it lies by the core's size", () => {
    expect(axisFacts(30, "rectangular", [200, 71.9615, 64.641], false)[2]).toEqual({ label: "As it lies", text: "200 long, 72 wide, 64.6 tall" });
  });

  it("takes the core's answer for the angle of the turn alone", () => {
    const answer = sides[3];
    expect(sideOfTurn(answer, 30, 90, FIRST_LIE, false)).toBe(answer);
    expect(sideOfTurn(answer, 45, 90, FIRST_LIE, false)).toBeUndefined();
    // Suppressed: it lies as it did before the step.
    expect(sideOfTurn(answer, 120, 30, FIRST_LIE, true)).toBe(answer);
    expect(sideOfTurn(answer, 90, 0, FIRST_LIE, false)).toBeUndefined();
  });
});

describe("bringing a face up", () => {
  it("asks with the bar's angle before the turn and takes the angle", async () => {
    const call = vi.fn(async () => ({ angle: 120, there: false }));
    expect(await bringToAngle(steps, "t2", [0, 0, 1], call)).toEqual({ angle: 120 });
    expect(call).toHaveBeenCalledWith(90, [0, 0, 1]);
  });

  it("says the core's line where the face leans, or where the core fails", async () => {
    const refused = "The face leans along the bar: no turn on the 4th axis brings it straight up. Turned to 42° it comes nearest, and stays 12° off level.";
    expect(await bringToAngle(steps, "t2", [1, 0, 1], async () => ({ refused, nearest: 42, degreesOff: 12 }))).toEqual({ warn: refused });
    expect(await bringToAngle(steps, "t2", [1, 0, 0], () => Promise.reject(new Error("along the bar")))).toEqual({ warn: "along the bar" });
  });

  it("gives every clicked face to the turn that asks, until it is stopped", () => {
    const take = vi.fn();
    bringAsk.ask("t2", take);
    expect(bringAsk.stepId()).toBe("t2");
    bringAsk.take([0, 1, 0]);
    bringAsk.take([0, 0, 1]);
    expect(take.mock.calls).toEqual([[[0, 1, 0]], [[0, 0, 1]]]);
    expect(bringAsk.stepId()).toBe("t2");
    bringAsk.stop();
    bringAsk.take([0, 0, 1]);
    expect(take).toHaveBeenCalledTimes(2);
    expect(bringAsk.stepId()).toBeNull();
  });

  it("reads a face of a turned view in the material as it first lay", () => {
    // At 90 the face first at the back is up: what looks up in the view is +Y of the first lie.
    expect(firstDirection(lieOfAngle(90), [0, 0, 1]).map((v) => v + 0)).toEqual([0, 1, 0]);
  });
});

describe("the part's card at a slant", () => {
  it("says in two quiet lines what is not worked out, beside a side not checked", () => {
    const rows = unsaidRows({ notCheckedOn: [2], betweenUnsaid: "hasSlant", sides: [{ side: 2, face: null, angle: 30 }] as never });
    expect(rows.map((r) => [r.tone, r.text])).toEqual([
      ["quiet", "Side 2 at 30° · Not checked: the part or the bar as seen from there was not at hand"],
      ["quiet", "Left between the sides: not worked out at a slant"],
      ["quiet", "Still joined: not worked out at a slant"],
    ]);
    for (const row of rows) expect(`${row.text} ${row.title}`).not.toMatch(/tabs/i);
  });

  it("says face on the axis and edge on the bed", () => {
    expect(placeWords([1, 2], "back", true, 90)).toBe(", deepest at X 1.0 Y 2.0 mm on the back face as it stands");
    expect(placeWords([1, 2], "back")).toBe(", deepest at X 1.0 Y 2.0 mm on the back edge as it stands");
    const onAxis = { notCheckedOn: [2], betweenUnsaid: "endsOnEdge" as const, sides: [{ side: 2, face: "back", angle: 90 }] as never };
    expect(unsaidRows(onAxis).map((r) => r.text)).toEqual(["Side 2 · Not checked: the part from this face was not at hand", "Left between the sides: not worked out across a face"]);
    const say: Say = { names: new Map(), quoted: (n) => n, unaccounted: () => null, toStep: () => undefined, toEnd: { to: "stock", at: 0, colours: false } };
    const found = { most: 1, at: [1, 2] as [number, number], area: 1, cells: 1 };
    const uncut = sideRows([{ side: 2, sideName: "side 2", face: "back", angle: 90, tied: null, drawn: null, end: { left: found, leftSloped: null, cutInto: null } }] as never, say, undefined, { outlineNotCut: true, drilled: () => [] });
    expect(uncut.facts[0].text).toBe("Side 2 · Uncut over the face: up to 1 mm");
    expect(uncut.facts[0].title).toMatch(/^Seen from the back face,.* on the back face as it stands/);
  });
});

describe("the file's card at a slant", () => {
  const project = { steps, base: { held: "axis", thickness: 40 }, design: { width: 200, height: 60, scale: 1 } } as unknown as Project;
  const built = { width: 200, height: 72, thickness: 64.6, through: 0 };

  it("says the sides, the turns and the tools in the mockup's words", () => {
    expect(axisFileSummary([sides[0], sides[2], sides[4]], 2)).toBe("Sides 1 to 3 · turns to 90° and 30° · 2 tools");
  });

  it("says the stock of a step's file by the core's size, and without one the bar's own", () => {
    expect(cardStock(project, "c", built, sides[4] as StepSide)).toMatchObject({ width: 200, height: 72, thickness: 64.6 });
    expect(cardStock(project, "c", built)).toMatchObject({ width: 200, height: 60, thickness: 40 });
    // An answer for another angle is not said.
    expect(cardStock(project, "c", built, sides[2] as StepSide)).toMatchObject({ height: 60, thickness: 40 });
  });
});

describe("the sides asked for a file's rapid moves", () => {
  it("go with the drawing at a slant, and without it otherwise", async () => {
    const design = { width: 200, height: 60, scale: 1 };
    await rapidSides({ steps, design } as unknown as Project);
    await rapidSides({ steps: [cut("a"), turn("t1", 90)], design } as unknown as Project);
    expect(asked.map((a) => (a[1] as Project).design)).toEqual([design, null]);
  });
});

describe("faces clicked one after another on an open turn", () => {
  /** A core that answers when told to, in any order. */
  const slow = () => {
    const waiting: ((answer: { angle: number; there: boolean }) => void)[] = [];
    const call = vi.fn(() => new Promise<{ angle: number; there: boolean }>((done) => waiting.push(done)));
    return { call, answer: (i: number, angle: number) => waiting[i]({ angle, there: false }) };
  };
  const settled = () => new Promise((done) => setTimeout(done, 0));

  it("keeps the last click's answer, whichever comes first", async () => {
    for (const order of [[0, 1], [1, 0]]) {
      const core = slow();
      const done = vi.fn();
      const clicks = faceClicks("t2", () => steps, core.call, done);
      void clicks.take([0, 1, 0]);
      void clicks.take([0, 0, 1]);
      for (const i of order) {
        core.answer(i, i === 0 ? 60 : 120);
        await settled();
      }
      expect(done.mock.calls).toEqual([[{ angle: 120 }]]);
    }
  });

  it("drops an answer that comes after the panel is left or an angle is typed, and takes the next click", async () => {
    const core = slow();
    const done = vi.fn();
    const clicks = faceClicks("t2", () => steps, core.call, done);
    void clicks.take([0, 1, 0]);
    clicks.drop();
    core.answer(0, 60);
    await settled();
    expect(done).not.toHaveBeenCalled();
    void clicks.take([0, 1, 0]);
    core.answer(1, 90);
    await settled();
    expect(done.mock.calls).toEqual([[{ angle: 90 }]]);
  });

  it("reads the steps as they are at the click", async () => {
    let now: Step[] = steps;
    const call = vi.fn(async () => ({ angle: 0, there: true }));
    const clicks = faceClicks("t2", () => now, call, () => undefined);
    await clicks.take([0, 0, 1]);
    now = [turn("t1", 180), turn("t2", 30)];
    await clicks.take([0, 0, 1]);
    expect(call.mock.calls.map((c) => (c as unknown[])[0])).toEqual([90, 180]);
  });
});

describe("an open turn to a slant", () => {
  it("is shown at its angle, with the side the core has given it or the first", () => {
    const open = turn("t", 60) as Parameters<typeof turnView>[2];
    expect(turnView([], [open], open)).toEqual({ side: 1, face: "top", lie: null, turn: true, angle: 60 });
    expect(turnView([{ side: 2, stepId: "t" } as never], [open], open).side).toBe(2);
    const quarter = turn("t", 90) as Parameters<typeof turnView>[2];
    expect(turnView([], [quarter], quarter)).not.toHaveProperty("angle");
  });

  it("lights the whole face the triangle under the pointer is of", () => {
    const faces = [{ first: 0, count: 2 }, { first: 2, count: 4 }];
    expect(faceRunAt(faces, 1)).toBe(faces[0]);
    expect(faceRunAt(faces, 5)).toBe(faces[1]);
    expect(faceRunAt(faces, 6)).toBeNull();
    expect(faceRunAt(undefined, 0)).toBeNull();
  });
});

describe("the angle a turn already has", () => {
  it("leaves the project as it is", () => {
    const made = newProject();
    const project = { ...made, base: { ...made.base, held: "axis" as const }, steps: [turn("t", 60)] };
    const same = turnTo(project, "t", 60);
    expect("project" in same && same.project).toBe(project);
    const other = turnTo(project, "t", 120);
    expect("project" in other && other.project).not.toBe(project);
  });
});

describe("where a flat face looks", () => {
  it("is one direction from all its triangles, whichever way each is wound, on the side that was clicked", () => {
    // A face up at z 1: a large triangle, one wound the other way, and a sliver that is a little off level.
    const mesh = new Float32Array([0, 0, 1, 10, 0, 1, 0, 10, 1, 0, 0, 1, 0, 10, 1, -10, 0, 1, 0, 0, 1, 5, 0, 1, 2, 0.001, 1.00001]);
    const face = { first: 0, count: 3 };
    const up = flatDirection(mesh, face, [0, 0.01, 1]);
    expect(up[2]).toBeGreaterThan(0.99999999);
    expect(Math.abs(up[1])).toBeLessThan(1e-6);
    expect(flatDirection(mesh, face, [0, 0, -1])[2]).toBeLessThan(-0.99999999);
  });

  it("is what was clicked where the triangles say none", () => {
    expect(flatDirection(new Float32Array(9), { first: 0, count: 1 }, [0, 1, 0])).toEqual([0, 1, 0]);
  });
});

describe("a press on a face of an open turn", () => {
  const press = { id: 1, x: 10, y: 10, direction: [0, 0, 1] as [number, number, number] };

  it("takes the face pressed, when let go where it went down", () => {
    expect(pressedFace(press, 1, 11, 10)).toEqual([0, 0, 1]);
  });

  it("takes nothing for a drag, another pointer or a press on no face", () => {
    expect(pressedFace(press, 1, 60, 10)).toBeNull();
    expect(pressedFace(press, 2, 10, 10)).toBeNull();
    expect(pressedFace(null, 1, 10, 10)).toBeNull();
  });
});

