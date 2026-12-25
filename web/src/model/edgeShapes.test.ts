// A part's shapes of an edge, kept in the drawing as the underside's are: which faces a list brings up, where the shapes move to with
// the stock and the part, when they are found and when they go, which steps wait for them and which kinds take them. Free of the core:
// `edgeShapesCore.test.ts` holds the arithmetic against it.

import { describe, expect, it } from "vitest";
import type { Face, FoundShape, Project, Step, StepSide } from "../core/types";
import { withUndersidesKept } from "../state/undersideKept";
import type { AppState } from "../state/store";
import { edgeShifted, edgeUnseen, EDGES, onPage, pageShift } from "./edgePage";
import { facesAsked, facesBroughtUp, facesHeld } from "./facesUp";
import { allShapesOf, carrying, countedIds, countedShapes, shapeCountOf, shapesOf, shapesOfFace, undersideOf } from "./features";
import { newStepPlace } from "./newStepPlace";
import { NOT_BUILT_AFTER_A_TURN, NOT_ON_EDGE, partShapesTaken } from "./partShapeKinds";
import { faceUpOn, isEdgeFace, isEdgeShape, isOtherFace } from "./shapeFaces";
import { shapeHidden } from "./tiedLook";
import { bottomShapes, feature, plate, pocket, project, square, topShapes, turn } from "./testParts";
import { stockOf, withStockCarried } from "./undersideThickness";
import { drawnOnEdgeWords, heldFor, stepWaiting } from "./undersideWaits";
import { createUndersideKeeper, faceFailed, faceWanted, withFaceFor, withFacesFound, withUndersideTrimmed } from "./undersides";
import { cannotSee, withUndersideUnlaid } from "./unlaid";

/** A turn about one axis. */
const quarter = (id: string, about: "x" | "y" | "z", angle: 90 | 180 | 270, extra: Partial<Step> = {}): Step => ({ ...turn(id, extra), task: { type: "turn", about, angle } });
/** Brings the front edge up, standing the material on its back edge. */
const tipAway = (id = "t1", extra: Partial<Step> = {}) => quarter(id, "x", 270, extra);
const tipToward = (id = "t2", extra: Partial<Step> = {}) => quarter(id, "x", 90, extra);

/** What the core finds of the plate from the front edge: its outline with the pocket as a level, and a hole into the face now up. */
const frontShapes = (): FoundShape[] => [
  { outer: square(10, 0, 50, 10), holes: [], feature: feature("front:outline@20.00,15.00,5.00", { kind: "outline", floor: 18, areas: [{ outer: square(10, 0, 50, 10), floor: 28, key: "front:area@20.00,0.00,5.00" }] }) },
  { outer: square(20, 2, 24, 6), holes: [], feature: feature("front:area@20.00,0.00,5.00", { kind: "area", top: 28, floor: 22, hole: { diameter: 4, end: "flat" } }) },
];

const sidesAfter = (steps: Step[], faces: Face[]): StepSide[] => steps.map((step, i) => ({ stepId: step.id, side: i + 1, sideName: `side ${i + 1}`, face: faces[i] ?? "top", stretch: i, lie: null, rotation: [[1, 0, 0], [0, 1, 0], [0, 0, 1]] }));

describe("the faces of a shape", () => {
  it("tell an edge's from the underside's and from the face first up's", () => {
    expect(EDGES.map((face) => isEdgeFace(face))).toEqual([true, true, true, true]);
    expect([isEdgeFace("top"), isEdgeFace("bottom")]).toEqual([false, false]);
    const [front] = frontShapes();
    expect([isEdgeShape(front.feature), isOtherFace(front.feature)]).toEqual([true, true]);
    expect([isEdgeShape(bottomShapes()[0].feature), isOtherFace(bottomShapes()[0].feature)]).toEqual([false, true]);
    expect([isEdgeShape(topShapes()[0].feature), isOtherFace(topShapes()[0].feature)]).toEqual([false, false]);
  });

  it("give the face up where a step stands, an edge among them", () => {
    const steps = [pocket("a", []), tipAway(), pocket("b", [])];
    const sides = sidesAfter(steps, ["top", "front", "front"]);
    expect(faceUpOn(sides, "a", steps)).toBe("top");
    expect(faceUpOn(sides, "b", steps)).toBe("front");
    expect(faceUpOn([], "b", steps)).toBe("top");
    // A step the sides do not know yet lies as the one above it.
    expect(faceUpOn(sides, "new", [...steps, { ...pocket("new", []) }])).toBe("front");
  });
});

describe("the faces a list brings up", () => {
  it("are those the turns that count leave up, the face first up never among them", () => {
    expect(facesBroughtUp([])).toEqual([]);
    expect(facesBroughtUp([pocket("a", [])])).toEqual([]);
    expect(facesBroughtUp([tipAway()])).toEqual(["front"]);
    expect(facesBroughtUp([tipToward()])).toEqual(["back"]);
    expect(facesBroughtUp([quarter("a", "y", 90), quarter("b", "y", 270)])).toEqual(["left"]);
    expect(facesBroughtUp([quarter("a", "y", 180)])).toEqual(["bottom"]);
    // A spin on the bed stands nothing up; a turn back to the first lie brings nothing new.
    expect(facesBroughtUp([quarter("a", "z", 90)])).toEqual([]);
    expect(facesBroughtUp([tipAway(), tipToward("b")])).toEqual(["front"]);
    expect(facesBroughtUp([tipAway(), tipAway("b")])).toEqual(["front", "bottom"]);
  });

  it("leave out a turn that is suppressed, and an inlay's turn with its inlay switched off", () => {
    expect(facesBroughtUp([tipAway("t", { suppressed: true })])).toEqual([]);
    expect(facesBroughtUp([tipAway("t", { suppressed: true }), quarter("b", "y", 90)])).toEqual(["left"]);
  });

  it("are asked of a part's shapes with those a step holds, whether or not a turn brings them up", () => {
    const p = project([pocket("a", [4]), tipToward()], [...topShapes(), ...bottomShapes(), ...frontShapes().map((s) => ({ ...s, feature: { ...s.feature, key: s.feature.key } }))]);
    // The ids: 0, 1, 2 top, 3, 4, 5 bottom, 6, 7 front. Step "a" holds 4, a bottom shape.
    expect(facesHeld(p)).toEqual(["bottom"]);
    expect(facesAsked(p).sort()).toEqual(["back", "bottom"]);
    expect(facesAsked({ ...p, design: null })).toEqual(["back"]);
  });
});

describe("an edge's page", () => {
  it("is laid by the part's axes: a move or a lift is a move of the page's place and height", () => {
    // Front edge up (about X by 270): X as the stock, Y up the thickness, the height from the back to the front.
    expect(onPage("front", [1, 2, 3])).toEqual([1, 3, -2]);
    // Back edge up (about X by 90): the height is the depth from the front.
    expect(onPage("back", [1, 2, 3])).toEqual([1, -3, 2]);
    expect(onPage("left", [1, 2, 3])).toEqual([3, 2, -1]);
    expect(onPage("right", [1, 2, 3])).toEqual([-3, 2, 1]);
  });

  it("shifts only what lies from the stock's far side when the stock is larger", () => {
    expect(pageShift("front", [70, 50, 20], [90, 64, 26])).toEqual([0, 0, 14]);
    expect(pageShift("back", [70, 50, 20], [90, 64, 26])).toEqual([0, 6, 0]);
    expect(pageShift("left", [70, 50, 20], [90, 64, 26])).toEqual([0, 0, 20]);
    expect(pageShift("right", [70, 50, 20], [90, 64, 26])).toEqual([6, 0, 0]);
    for (const face of EDGES) expect(pageShift(face, [70, 50, 20], [70, 50, 20])).toEqual([0, 0, 0]);
  });

  it("moves a shape's outline, the levels it keeps and every height together", () => {
    const [outline, hole] = frontShapes();
    const moved = edgeShifted({ ...outline, feature: { ...outline.feature, top: 30, hole: { diameter: 2, end: "point", tip: 15 } } }, [1, 2, 3]);
    expect(moved.outer[0]).toEqual([11, 2]);
    expect(moved.feature.floor).toBe(outline.feature.floor + 3);
    expect(moved.feature.top).toBe(33);
    expect(moved.feature.hole?.tip).toBe(18);
    expect(moved.feature.areas?.[0].outer[0]).toEqual([11, 2]);
    expect(moved.feature.areas?.[0].floor).toBe(31);
    expect(edgeShifted(hole, [0, 0, 0])).toBe(hole);
  });

  it("is seen by a part that stands inside the material, turned in whole quarter turns", () => {
    const stock = [70, 50, 20] as const;
    const model = plate({ size: [20, 14, 18] });
    for (const face of EDGES) expect(edgeUnseen(model, face, stock), face).toBeNull();
    expect(edgeUnseen({ ...model, at: [10, -1] }, "front", stock)).toBe("outside");
    expect(edgeUnseen({ ...model, at: [10, 37] }, "back", stock)).toBe("outside");
    expect(edgeUnseen({ ...model, at: [-1, 10] }, "left", stock)).toBe("outside");
    expect(edgeUnseen({ ...model, at: [51, 10] }, "right", stock)).toBe("outside");
    // Standing off the front edge matters to the edges it runs along, not the others: the part may reach past the left edge and be seen from the front.
    expect(edgeUnseen({ ...model, at: [-1, 10] }, "front", stock)).toBeNull();
    expect(edgeUnseen({ ...model, lift: 3 }, "front", stock)).toBe("outside");
    expect(edgeUnseen({ ...model, turn: 30 }, "front", stock)).toBe("turned");
    expect(edgeUnseen({ ...model, turn: 90, at: [15, 5] }, "front", stock)).toBeNull();
  });

  it("says a part cannot be seen from the underside as it said, and never of the face first up", () => {
    const stock = project([]).base;
    expect(cannotSee(plate({ lift: 3 }), "bottom", { design: project([]).design, base: stock })).toBe(true);
    expect(cannotSee(plate({ lift: 3 }), "top", { design: project([]).design, base: stock })).toBe(false);
  });
});

describe("a part's shapes of an edge in the drawing", () => {
  const withFront = () => project([tipAway()], [...topShapes(), ...frontShapes()]);

  it("are no shapes of the face first up: the part's shapes, their count and the layers leave them out", () => {
    const design = withFront().design!;
    expect(shapesOf(design, 1)).toHaveLength(3);
    expect(allShapesOf(design, 1)).toHaveLength(5);
    expect(shapesOfFace(design, 1, "front")).toHaveLength(2);
    expect(shapesOfFace(design, 1, "back")).toHaveLength(0);
    expect(undersideOf(design, 1)).toEqual([]);
    expect(countedShapes(design.regions)).toHaveLength(3);
    expect(shapeCountOf(design)).toBe(3);
    expect(countedIds(design, [0, 3, 4])).toEqual([0]);
  });

  it("are hidden from the drawing and from a pick, as the underside's are, unless their edge is the face picked for", () => {
    const [outline] = frontShapes();
    expect(shapeHidden(outline.feature, null, false)).toBe(true);
    expect(shapeHidden(outline.feature, null, false, "bottom")).toBe(true);
    expect(shapeHidden(outline.feature, null, false, "front")).toBe(false);
    expect(shapeHidden(outline.feature, null, true, "front")).toBe(true);
  });

  it("move with the part's move and lift, and are marked lost, to be found again, by its turn in place", () => {
    const [outline] = frontShapes();
    const before = plate({ size: [20, 14, 18] });
    const lifted = carrying(before, { ...before, lift: 2 })!(outline);
    // Lifting the part up the stock moves it along the front edge's page.
    expect(lifted.feature.floor).toBe(outline.feature.floor);
    expect(lifted.outer[0]).toEqual([10, 2]);
    const moved = carrying(before, { ...before, at: [13, 7] })!(outline);
    expect(moved.outer[0]).toEqual([13, 0]);
    expect(moved.feature.floor).toBe(outline.feature.floor + 3);
    const turned = carrying(before, { ...before, turn: 90, at: [12, 8] })!(outline);
    expect(turned.feature.lost).toBe(true);
    expect(turned.outer).toEqual(outline.outer);
    // The underside's go by the same call as they did.
    const [under] = bottomShapes();
    expect(carrying(before, { ...before, lift: 2 })!(under).feature.floor).toBe(under.feature.floor - 2);
  });

  it("are raised or moved by the stock's change of size in the change itself, the underside's by the thickness alone", () => {
    const p = project([tipAway()], [...topShapes(), ...bottomShapes(), ...frontShapes()]);
    const deeper: Project = { ...p, design: { ...p.design!, height: p.design!.height + 6 } };
    const carried = withStockCarried(p, deeper);
    const [front, under] = [shapesOfFace(carried.design!, 1, "front"), shapesOfFace(carried.design!, 1, "bottom")];
    expect(front.map((r) => r.feature!.floor)).toEqual(frontShapes().map((s) => s.feature.floor + 6));
    expect(front[0].outer).toEqual(frontShapes()[0].outer);
    expect(under.map((r) => r.feature!.floor)).toEqual(bottomShapes().map((s) => s.feature.floor));
    const thicker: Project = { ...p, base: { ...p.base, thickness: 15 } };
    const raised = withStockCarried(p, thicker);
    expect(shapesOfFace(raised.design!, 1, "bottom").map((r) => r.feature!.floor)).toEqual(bottomShapes().map((s) => s.feature.floor + 3));
    expect(shapesOfFace(raised.design!, 1, "front").map((r) => r.feature!.floor)).toEqual(frontShapes().map((s) => s.feature.floor));
    // Wider: a front edge's page does not change.
    const wider: Project = { ...p, design: { ...p.design!, width: 90 } };
    expect(withStockCarried(p, wider)).toBe(wider);
    expect(stockOf(wider)).toEqual([90, 50, 12]);
    // A project with no shape of another face is returned as it is.
    const plain = project([], topShapes());
    const bigger: Project = { ...plain, design: { ...plain.design!, height: 99 } };
    expect(withStockCarried(plain, bigger)).toBe(bigger);
  });

  it("are carried by the store in the change that changes the stock, and not on loading, opening or undoing", () => {
    const p = withFront();
    const deeper: Project = { ...p, design: { ...p.design!, height: 56 } };
    const kept = withUndersidesKept({ project: p }, { project: deeper } as AppState, { type: "updateProject" });
    expect(shapesOfFace(kept.project.design!, 1, "front").map((r) => r.feature!.floor)).toEqual(frontShapes().map((s) => s.feature.floor + 6));
    for (const type of ["loaded", "openProject", "undoDrawing", "redoDrawing"]) expect(withUndersidesKept({ project: p }, { project: deeper } as AppState, { type }).project).toBe(deeper);
  });
});

describe("the edge's shapes go with the turn that brought the edge up", () => {
  it("but for those a step holds, which stay as they are", () => {
    const p = project([tipAway(), pocket("a", [4])], [...topShapes(), ...frontShapes()]);
    const without: Project = { ...p, steps: p.steps.filter((s) => s.id !== "t1") };
    const trimmed = withUndersideTrimmed(without);
    expect(shapesOfFace(trimmed.design!, 1, "front").map((r) => r.id)).toEqual([4]);
    expect(shapesOf(trimmed.design!, 1)).toHaveLength(3);
    // Another edge or the underside is another matter: it goes if no turn brings it up, and stays where one does.
    const both = project([tipAway(), tipAway("t2"), pocket("a", [])], [...topShapes(), ...frontShapes(), ...bottomShapes()]);
    expect(withUndersideTrimmed(both)).toBe(both);
    const frontOnly: Project = { ...both, steps: both.steps.filter((s) => s.id !== "t2") };
    expect(shapesOfFace(withUndersideTrimmed(frontOnly).design!, 1, "front")).toHaveLength(2);
    expect(shapesOfFace(withUndersideTrimmed(frontOnly).design!, 1, "bottom")).toEqual([]);
    const none: Project = { ...both, steps: both.steps.filter((s) => s.id === "a") };
    expect(allShapesOf(withUndersideTrimmed(none).design!, 1)).toHaveLength(3);
  });

  it("in the same change that takes the turn away, and a turn that is switched off or moved takes them too", () => {
    const p = project([pocket("a", []), tipAway()], [...topShapes(), ...frontShapes()]);
    const off: Project = { ...p, steps: p.steps.map((s) => (s.id === "t1" ? { ...s, suppressed: true } : s)) };
    const kept = withUndersidesKept({ project: p }, { project: off } as AppState, { type: "updateStep" });
    expect(shapesOfFace(kept.project.design!, 1, "front")).toEqual([]);
    expect(shapesOf(kept.project.design!, 1)).toHaveLength(3);
    // A turn that stays and another that goes: only the face that went.
    const two = project([tipAway(), quarter("t2", "y", 90)], [...topShapes(), ...frontShapes(), ...frontShapes().map((s) => ({ ...s, feature: { ...s.feature, key: s.feature.key.replace("front", "left") } }))]);
    const one: Project = { ...two, steps: two.steps.filter((s) => s.id !== "t2") };
    const left = withUndersidesKept({ project: two }, { project: one } as AppState, { type: "deleteStep" });
    expect(shapesOfFace(left.project.design!, 1, "left")).toEqual([]);
    expect(shapesOfFace(left.project.design!, 1, "front")).toHaveLength(2);
  });
});

describe("the part that cannot be seen from an edge", () => {
  it("has its shapes of that edge taken out where no step holds them and marked lost where one does, in the change that moves it", () => {
    const p = project([tipAway(), pocket("a", [4])], [...topShapes(), ...frontShapes()]);
    const model = { ...p.design!.models![0], size: [20, 14, 8] as [number, number, number] };
    const fine: Project = { ...p, design: { ...p.design!, models: [{ ...model, at: [10, 10] }] } };
    expect(withUndersideUnlaid(fine)).toBe(fine);
    const out: Project = { ...p, design: { ...p.design!, models: [{ ...model, at: [10, -3] }] } };
    const made = withUndersideUnlaid(out);
    // Shape 4, held by a step, stays, marked lost, and 3, held by none, goes.
    expect(shapesOfFace(made.design!, 1, "front").map((r) => [r.id, r.feature!.lost])).toEqual([[4, true]]);
    expect(shapesOf(made.design!, 1)).toHaveLength(3);
    expect(withUndersideUnlaid(made)).toBe(made);
    // Not for the other edges the part stands inside: a part off the front edge is seen from the left.
    const left = project([quarter("t", "y", 90)], [...topShapes(), ...frontShapes().map((s) => ({ ...s, feature: { ...s.feature, key: s.feature.key.replace("front", "left") } }))]);
    const offFront: Project = { ...left, design: { ...left.design!, models: [{ ...model, at: [10, -3] }] } };
    expect(withUndersideUnlaid(offFront)).toBe(offFront);
  });
});

describe("the keeper of the shapes of other faces", () => {
  const setup = (find: (face: Face) => FoundShape[] = (face) => (face === "front" ? frontShapes() : face === "bottom" ? bottomShapes() : [])) => {
    const asked: [Project, Face][] = [];
    const keeper = createUndersideKeeper(async (_model, p, face) => {
      asked.push([p, face]);
      return find(face);
    });
    let current: Project;
    const look = async (p: Project) => {
      current = p;
      await Promise.all(keeper(p, (update) => void (current = update(current))));
      return current;
    };
    return { asked, look, keeper };
  };

  it("finds and writes an edge's shapes once a turn brings the edge up, once, and says its face to the core", async () => {
    const { asked, look } = setup();
    const written = await look(project([pocket("a", []), tipAway()], topShapes()));
    expect(asked.map(([, face]) => face)).toEqual(["front"]);
    expect(shapesOfFace(written.design!, 1, "front")).toHaveLength(2);
    expect(shapesOfFace(written.design!, 1, "bottom")).toEqual([]);
    await look(written);
    expect(asked).toHaveLength(1);
  });

  it("asks for each face the list brings up, and for none that it does not", async () => {
    const { asked, look } = setup();
    const written = await look(project([tipAway(), tipAway("t2"), pocket("a", [])], topShapes()));
    expect(asked.map(([, face]) => face).sort()).toEqual(["bottom", "front"]);
    expect(shapesOfFace(written.design!, 1, "bottom")).toHaveLength(3);
    // The list's turn about Z brings up no face.
    const spun = setup();
    await spun.look(project([quarter("t", "z", 90)], topShapes()));
    expect(spun.asked).toEqual([]);
  });

  it("writes only what is of the face asked, and nothing of a turned part's shapes, which are another's", async () => {
    // An answer with shapes of two faces: only the face's own are written.
    const { look } = setup(() => [...frontShapes(), ...bottomShapes()]);
    const written = await look(project([tipAway()], topShapes()));
    expect(shapesOfFace(written.design!, 1, "front")).toHaveLength(2);
    expect(shapesOfFace(written.design!, 1, "bottom")).toEqual([]);
    // The part turned in its place while the answer was on its way: the answer is not written, and asked for again.
    const p = project([tipAway()], topShapes());
    let answer!: (shapes: FoundShape[]) => void;
    const keeper = createUndersideKeeper(() => new Promise((resolve) => (answer = resolve)));
    let current: Project = p;
    const waiting = keeper(p, (update) => void (current = update(current)));
    current = { ...p, design: { ...p.design!, models: [plate({ turn: 90 })] } };
    answer(frontShapes());
    await Promise.all(waiting);
    expect(shapesOfFace(current.design!, 1, "front")).toEqual([]);
    expect(keeper(current, () => undefined)).toHaveLength(1);
  });

  it("does not write what was found for another size of the stock than now, and asks again for the new one", async () => {
    const p = project([tipAway()], topShapes());
    const answers: ((shapes: FoundShape[]) => void)[] = [];
    const keeper = createUndersideKeeper(() => new Promise((resolve) => answers.push(resolve)));
    let current: Project = p;
    const apply = (update: (p: Project) => Project) => void (current = update(current));
    const first = keeper(p, apply);
    current = { ...p, design: { ...p.design!, height: 60 } };
    const second = keeper(current, apply);
    expect(answers).toHaveLength(2);
    answers[0](frontShapes());
    await Promise.all(first);
    expect(shapesOfFace(current.design!, 1, "front")).toEqual([]);
    answers[1](frontShapes());
    await Promise.all(second);
    expect(shapesOfFace(current.design!, 1, "front")).toHaveLength(2);
  });

  it("asks nothing of a part that has the shapes, whatever the stock's size: the store carries them", async () => {
    const { asked, look } = setup();
    const opened = project([tipAway()], [...topShapes(), ...frontShapes()]);
    await look(opened);
    await look({ ...opened, design: { ...opened.design!, height: 70 } });
    expect(asked).toHaveLength(0);
  });

  it("says once, in the core's words, that an edge's shapes could not be found", async () => {
    const said: string[] = [];
    const words = "\"plate.step\" does not stand inside the material with the front edge up: it has no shapes seen from it.";
    const keeper = createUndersideKeeper(async () => Promise.reject(new Error(words)), (_model, note) => said.push(note));
    const p = project([tipAway()], topShapes());
    await Promise.all(keeper(p, () => undefined));
    await Promise.all(keeper(p, () => undefined));
    expect(said).toEqual([`${faceFailed("front")}: ${words.replace(/\.$/, "")}.`]);
    expect(faceFailed("front")).toBe("The part's shapes seen from the front edge could not be found");
  });

  it("says a face of a bar on the 4th axis, in the keeper's note and in the note of a part read", async () => {
    const said: string[] = [];
    const keeper = createUndersideKeeper(async () => Promise.reject(new Error("No.")), (_model, note) => said.push(note));
    const p = project([tipAway()], topShapes());
    await Promise.all(keeper({ ...p, base: { ...p.base, held: "axis" } }, () => undefined));
    expect(said).toEqual(["The part's shapes seen from the front face could not be found: No."]);
    const got = await withFacesFound({ shapes: [], notes: [] }, [["back", async () => Promise.reject(new Error("No."))]], true);
    expect(got.notes).toEqual(["The part's shapes seen from the back face could not be found: No."]);
    expect(faceFailed("bottom", true)).toBe(faceFailed("bottom"));
  });

  it("wants an edge's shapes only for a face a turn brings up, a part with none of them, and not for a part stood off the underside", () => {
    const p = project([tipAway()], topShapes());
    const model = p.design!.models![0];
    expect(faceWanted(p, model, "front")).toBe(true);
    expect(faceWanted(p, model, "back")).toBe(false);
    expect(faceWanted(p, model, "bottom")).toBe(false);
    expect(faceWanted(project([tipAway()], [...topShapes(), ...frontShapes()]), model, "front")).toBe(false);
    // Shapes all lost are wanted again.
    const lost = project([tipAway()], [...topShapes(), ...frontShapes().map((s) => ({ ...s, feature: { ...s.feature, lost: true } }))]);
    expect(faceWanted(lost, model, "front")).toBe(true);
    // An edge is asked of a part that stands off it, so that the core says why.
    const off = { ...model, at: [10, -3] as [number, number] };
    expect(faceWanted(p, off, "front")).toBe(true);
  });

  it("writes an edge's shapes found for a part moved meanwhile as carried to where it lies, and not for one turned", () => {
    const p = project([tipAway()], topShapes());
    const before = p.design!.models![0];
    const moved: Project = { ...p, design: { ...p.design!, models: [{ ...before, at: [13, 7] }] } };
    const written = withFaceFor(moved, p.id, before, "front", frontShapes())!;
    expect(shapesOfFace(written.design!, 1, "front")[0].outer[0]).toEqual([13, 0]);
    const turned: Project = { ...p, design: { ...p.design!, models: [{ ...before, turn: 90 }] } };
    expect(withFaceFor(turned, p.id, before, "front", frontShapes())).toBeNull();
  });
});

describe("what is found of a part's faces", () => {
  const top = { shapes: topShapes(), notes: ["n"] };
  it("is the face first up's and then each face asked for, in order, and a face that fails is a note while the others come", async () => {
    const got = await withFacesFound(top, [["front", async () => ({ shapes: frontShapes(), notes: [] })], ["back", async () => Promise.reject(new Error("It is outside."))], ["bottom", async () => ({ shapes: bottomShapes(), notes: [] })]]);
    expect(got.shapes).toHaveLength(3 + 2 + 3);
    expect(got.shapes.slice(3, 5).every((s) => s.feature.key.startsWith("front:"))).toBe(true);
    expect(got.notes).toEqual(["n", `${faceFailed("back")}: It is outside.`]);
    expect(await withFacesFound(top, [])).toBe(top);
  });
});

describe("a step on an edge's shapes", () => {
  const steps = (before: boolean): Step[] => {
    const drilling = pocket("d", [4]);
    return before ? [drilling, tipAway()] : [tipAway(), drilling];
  };
  const p = (list: Step[]) => project(list, [...topShapes(), ...frontShapes()]);

  it("waits before the turn that brings the edge up, in words, and is free after it", () => {
    const [before, after] = [steps(true), steps(false)];
    const a = stepWaiting(before[0], p(before).design, sidesAfter(before, ["top", "front"]), before);
    expect(a?.line).toBe("Shapes are on side 2");
    expect(a?.faces).toEqual(["front"]);
    expect(stepWaiting(after[1], p(after).design, sidesAfter(after, ["front", "front"]), after)).toBeNull();
  });

  it("says which edge where no turn brings it up", () => {
    const list = [pocket("d", [4])];
    const said = stepWaiting(list[0], p(list).design, [], list);
    expect(said?.line).toBe("Shapes are on the front edge");
    expect(said?.detail).toBe("Its shapes are on the front edge, and no turn brings it up. No file until a turn stands before it or you pick shapes of side 1.");
    // The underside keeps the words it had.
    const under = [pocket("u", [3])];
    expect(stepWaiting(under[0], project(under, [...topShapes(), ...bottomShapes()]).design, [], under)?.line).toBe("Shapes are underneath");
  });

  it("waits on the shapes of the face first up when the material stands on an edge", () => {
    const list = [tipAway(), pocket("t", [1])];
    expect(stepWaiting(list[1], p(list).design, sidesAfter(list, ["front", "front"]), list)?.line).toBe("Shapes are on the face first up");
  });

  it("is held back, with no file, while the sides are not known and the list stands the material on an edge", () => {
    const [list] = [steps(false)];
    const project1 = p(list);
    expect(heldFor(project1, list[1])?.line).toBe("Sides not known yet");
    expect(heldFor(project1, list[1])?.faces).toEqual(["front"]);
  });
});

describe("a step on drawn shapes where the material stands on an edge", () => {
  const drawn = { id: 9, outer: square(0, 0, 10, 10), holes: [] };
  const design = () => ({ ...project([]).design!, regions: [drawn] });
  const list = [tipAway(), pocket("d", [9])];

  it("is refused in the core's words, and gives no file", () => {
    const waiting = stepWaiting(list[1], design(), sidesAfter(list, ["front", "front"]), list);
    expect(waiting?.detail).toBe("An edge has no page to draw on yet: drawn shapes are not cut with the front edge up. Choose the part's shapes seen from the front edge, which can be cut, or move the step.");
    expect(waiting?.detail).toBe(drawnOnEdgeWords("front"));
    expect(waiting?.faces).toEqual([]);
    expect(waiting?.sides).toEqual([]);
    for (const [about, angle, edge] of [["x", 90, "back"], ["y", 90, "left"], ["y", 270, "right"]] as const) {
      const turns = [quarter("t", about, angle), pocket("d", [9])];
      expect(stepWaiting(turns[1], design(), sidesAfter(turns, [edge, edge]), turns)?.detail).toBe(drawnOnEdgeWords(edge));
    }
  });

  it("is not refused with the face first up or the one underneath up, and not before the turn", () => {
    const before = [pocket("d", [9]), tipAway()];
    expect(stepWaiting(before[0], design(), sidesAfter(before, ["top", "front"]), before)).toBeNull();
    const over = [quarter("t", "y", 180), pocket("d", [9])];
    expect(stepWaiting(over[1], design(), sidesAfter(over, ["bottom", "bottom"]), over)).toBeNull();
    expect(stepWaiting(before[0], design(), [], before)).toBeNull();
  });

  it("is held back where the sides are not known, only in a list that stands the material on an edge", () => {
    const edgeList = project(list);
    const withDrawn: Project = { ...edgeList, design: design() };
    expect(heldFor(withDrawn, list[1])?.line).toBe("Sides not known yet");
    const over = project([quarter("t", "y", 180), pocket("d", [9])]);
    expect(heldFor({ ...over, design: design() }, over.steps[1])).toBeNull();
  });
});

describe("the kinds of step an edge takes", () => {
  it("are the kinds the core builds after a turn; a glue-up and a sawing off are refused with an edge up, in the core's words", () => {
    for (const type of ["pocket", "contour", "drill", "thread", "chamfer"] as const) expect(partShapesTaken(type, true, true)).toEqual({ ok: true });
    expect(partShapesTaken("facing", true, true)).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
    expect(partShapesTaken("saw", true, true)).toEqual({ ok: false, why: NOT_ON_EDGE });
    expect(partShapesTaken("glue", true, true)).toEqual({ ok: false, why: NOT_ON_EDGE });
    // Not on an edge: as it was.
    expect(partShapesTaken("saw", true)).toEqual({ ok: false, why: NOT_BUILT_AFTER_A_TURN });
    expect(partShapesTaken("glue", true).ok).toBe(false);
  });

  it("go to the end of the side that has the edge up when added, which takes what an edge takes", () => {
    const list = [pocket("a", []), tipAway("t1"), pocket("b", []), quarter("t2", "x", 90), pocket("c", [])];
    const sides = sidesAfter(list, ["top", "front", "front", "top", "top"]).map((s, i) => ({ ...s, side: [1, 2, 2, 3, 3][i] }));
    const design = project([], [...topShapes(), ...frontShapes()]).design!;
    // The front edge's shapes picked, the switch where it will: to the end of side 2, before the turn that ends it.
    const place = newStepPlace(sides, null, design, [4]);
    expect(place.side).toBe(2);
    expect(place.afterTurn).toBe(true);
    expect(place.index(list)).toBe(3);
    expect(newStepPlace(sides, 1, design, [4]).side).toBe(2);
    expect(place.takes("pocket")).toEqual({ ok: true });
    expect(place.takes("facing").ok).toBe(false);
    expect(place.takes("glue")).toEqual({ ok: false, why: NOT_ON_EDGE });
    // Shapes of the face first up: the switch now offers the sides a list with an edge up has, so they go to the first side, before its turn.
    expect(newStepPlace(sides, null, design, [0]).side).toBe(1);
    expect(newStepPlace(sides, null, design, [0]).index(list)).toBe(1);
    // An edge no turn brings up: the step goes where the switch says, and will wait.
    expect(newStepPlace(sides.map((s) => ({ ...s, face: "top" as const })), null, design, [4]).side).toBe(null);
  });
});
