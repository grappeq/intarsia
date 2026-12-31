import { describe, expect, it, vi } from "vitest";
import { dimensionMarks } from "../components/dimensions";
import type { Built, Project, StepSide, TimelineStep } from "../core/types";
import { axisView, isSlantLie } from "./axisView";
import { seenFromNote } from "./lookFaces";
import { askLook, cutAngles, fullerWords, lookButtons, lookStatus } from "./lookViews";
import { slantRotation } from "./slant";

const side = (angle: number, extra: Partial<StepSide> = {}): StepSide => ({ stepId: "x", side: 1, sideName: "side 1", face: null, stretch: 0, lie: null, rotation: slantRotation(angle), angle, ...extra });
const step = (angle: number, extra: Partial<TimelineStep> = {}): TimelineStep => ({ stepId: "s", byHand: false, file: 0, problems: [], errors: [], warnings: [], seat: null, startsAbove: null, suppressed: false, stats: null, path: new Float32Array(0), side: side(angle), ...extra });
const turnTo = (angle: number) => step(angle, { file: null, side: side(angle, { turnsOnAxis: true }) });
const onFace = (face: "top" | "front" | "back") => step({ top: 0, back: 90, front: 270 }[face], { side: side({ top: 0, back: 90, front: 270 }[face], { face }) });

const turn = (to: number) => ({ id: `t${to}`, name: "Turn", material: "hardwood", regionIds: [], task: { type: "turn", to } });
const project = (held: "bed" | "axis", turns: number[], bar?: "round"): Project => ({ base: { held, ...(bar ? { bar } : {}) }, steps: turns.map(turn) }) as unknown as Project;

const list = [step(0), turnTo(90), step(90), turnTo(30), step(30)];

describe("Look from in a list with a slant", () => {
  it("offers a chip for each angle that was cut up to the point, in the order of the list", () => {
    const slant = project("axis", [90, 30]);
    expect(lookButtons(list, 5, slant).map((b) => [b.look, b.label])).toEqual([[0, "0°"], [90, "90°"], [30, "30°"]]);
    expect(lookButtons(list, 3, slant).map((b) => b.label)).toEqual(["0°", "90°"]);
    expect(lookButtons(list, 0, slant)).toEqual([]);
  });
  it("leaves out turns and steps that cut nothing, and says an angle once", () => {
    expect(cutAngles([step(30, { errors: ["no"] }), step(45, { file: null }), step(60, { suppressed: true }), turnTo(75), step(0), step(360)], 6)).toEqual([0]);
  });
  it("says what a view is, and that one is not to be had, never naming another", () => {
    expect(lookStatus(30, undefined, "rectangular")).toBe("Looking with the bar turned to 30°…");
    expect(lookStatus(30, null, "rectangular")).toBe("No view at 30° is to be had here: work the stock out again. The stock is shown as it lies.");
    expect(lookStatus(30, {} as never, "rectangular")).toBe("Seen with the bar turned to 30°, as the stock stands here.");
  });
});

describe("Look from on the axis at quarter angles, and on the bed", () => {
  const faces = [onFace("top"), onFace("back"), onFace("front")];
  it("says the face on the axis and never an edge", () => {
    const buttons = lookButtons(faces, 3, project("axis", [90, 270]));
    expect(buttons.map((b) => b.label)).toEqual(["Face first up", "Back face"]);
    expect(buttons.map((b) => b.title).join(" ")).not.toMatch(/edge/);
    expect(seenFromNote("back", "rectangular")).toBe("Seen from the back face, as it stood when that face was up.");
  });
  it("says angles of a round bar, which has no faces", () => {
    const buttons = lookButtons(faces, 3, project("axis", [90, 270], "round"));
    expect(buttons.map((b) => b.label)).toEqual(["0°", "90°"]);
    expect(seenFromNote("back", "round")).toBe("Seen with the bar at 90°, as it stood when the bar was last there.");
    expect(lookStatus("back", null, "round")).toBe("No view at 90° is kept here: work the stock out again.");
  });
  it("keeps the bed's words", () => {
    expect(lookButtons(faces, 3, project("bed", []))).toEqual([
      { look: "top", label: "Face first up", title: "The stock as it stood when the face first up was up, with what was cut from it" },
      { look: "back", label: "Back edge", title: "The stock as it stood when the back edge was up, with what was cut from it" },
    ]);
    expect(seenFromNote("back")).toBe("Seen from the back edge, as it stood when that face was up.");
  });
});

describe("the question for a view", () => {
  const p = project("axis", [30]);
  const given = { seen: { angle: 30 }, heights: new Float32Array(1) };
  const page = { angle: 30, width: 70, depth: 53, thickness: 48 };
  const answers = (seen: unknown, of: unknown) => vi.fn(async (name: string) => (name === "anglePage" ? of : seen)) as never;
  it("gives an angle's view with its page", async () => {
    await expect(askLook(answers(given, page), p, 1, 30)).resolves.toEqual({ ...given, page });
  });
  it("gives none where the core has none, fails, or answers for another angle", async () => {
    await expect(askLook(answers(null, page), p, 1, 30)).resolves.toBeNull();
    await expect(askLook(answers(given, page), p, 1, 45)).resolves.toBeNull();
    await expect(askLook(answers(given, { ...page, angle: 0 }), p, 1, 30)).resolves.toBeNull();
    await expect(askLook(vi.fn(async () => Promise.reject(new Error("no"))) as never, p, 1, 30)).resolves.toBeNull();
  });
  it("asks a face's view as before", async () => {
    const call = answers(given, page);
    await expect(askLook(call, p, 2, "back")).resolves.toEqual(given);
    expect(call).toHaveBeenCalledWith("seenFrom", p, 2, "back");
  });
});

describe("how much fuller the stock may be said", () => {
  it("is a cell and a half of the view shown, rounded up, in a list with a slant alone", () => {
    expect(fullerWords(project("axis", [30]), 0.12)).toBe("At a slant the stock may be said up to 0.2 mm fuller than it is.");
    expect(fullerWords(project("axis", [30]), 0.2)).toBe("At a slant the stock may be said up to 0.3 mm fuller than it is.");
    expect(fullerWords(project("axis", [30]), 0.28)).toBe("At a slant the stock may be said up to 0.5 mm fuller than it is.");
    expect(fullerWords(project("axis", [90]), 0.12)).toBeNull();
    expect(fullerWords(project("bed", []), 0.12)).toBeNull();
  });
});

describe("the chuck and the tailstock about a bar at a slant", () => {
  const held = {
    held: "axis",
    bar: "rectangular",
    length: 160,
    jawsGrip: { chuck: 15, secondChuck: null },
    sweptDiameter: 53.3,
    noToolGoes: { chuck: { diameter: 50, reachesTo: 0 }, tailstock: { diameter: 70, beginsAt: 160 }, clearance: 2 },
    module: { jawsFace: { value: 44 } },
  } as never;
  const lie = slantRotation(30).flat().join(",");
  const [deep, high] = [53.105117766515306, 47.98076211353316];
  const view = axisView(held, { depth: 44, thickness: 30 }, high, true, lie, deep)!;

  it("tells a slant from a quarter angle", () => {
    expect(isSlantLie(lie)).toBe(true);
    expect(isSlantLie("")).toBe(false);
    expect(isSlantLie("1,0,0,0,0,-1,0,1,0")).toBe(false);
  });
  it("stands on the axis in the middle of the page as the bar is seen", () => {
    expect([view.y, view.z]).toEqual([deep / 2, -high / 2]);
    expect(view.x0).toBe(-44);
  });
  it("turns the grey end with the bar's own section, and the mark with its face", () => {
    expect(view.ends).toHaveLength(1);
    expect(view.ends[0]).toMatchObject({ from: -15, to: 0, round: false, deep: 44, high: 30 });
    expect((view.ends[0] as { tilt: number }).tilt).toBeCloseTo(Math.PI / 6);
    const [c, s] = [Math.cos(Math.PI / 6), 0.5];
    expect(view.mark.out[0]).toBeCloseTo(-s);
    expect(view.mark.out[1]).toBeCloseTo(c);
    expect(view.mark.side[0]).toBeCloseTo(c);
    expect(view.mark.side[1]).toBeCloseTo(s);
    expect(view.mark.face).toBe(15);
  });
  it("draws nothing at a slant without the depth of the page", () => {
    expect(axisView(held, { depth: 44, thickness: 30 }, high, true, lie)).toBeNull();
  });
  it("says how high a slanted bar stands, never how thick", () => {
    const built = { stock: { width: 160, height: deep, thickness: high } } as Built;
    expect(dimensionMarks(built, false, true).marks.map((m) => m.text)).toContain("47.98 high");
    expect(dimensionMarks(built).marks.map((m) => m.text)).toContain("47.98 thick");
  });
});
