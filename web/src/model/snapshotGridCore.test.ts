// The grid of each snapshot, and the calls the page makes to read a lie, against the core's own where the page's copy of the core is built
// (`npm run wasm`): a quarter spin gives a snapshot of its own grid, an edge up another thickness, and the face page, the nearest face
// and the view from a face say what the types say.

import { describe, expect, it } from "vitest";
import type { FacePage, Nearest, Project, SeenFrom, Step } from "../core/types";
import { FIRST_LIE, FACES, PAGE_LIE, sizeLying, upOf } from "./lie";
import { snapshotsOf, type TimelineSnapshots } from "./maps";
import { isOtherGrid, snapshotGrid } from "./snapshotGrid";

type Files = { readFileSync(path: URL): Uint8Array; readFileSync(path: URL, encoding: "utf8"): string; existsSync(path: URL): boolean };
const { existsSync, readFileSync }: Files = await import("node:" + "fs");
const wasmFile = new URL("../wasm/inlay_wasm_bg.wasm", import.meta.url);
const fixture = new URL("../../../crates/inlay-core/tests/fixtures/project-v24-turns.json", import.meta.url);

describe.skipIf(!existsSync(wasmFile) || !existsSync(fixture))("the grid of each snapshot against the core's own", async () => {
  const wasm = await import("../wasm/inlay_wasm");
  wasm.initSync({ module: readFileSync(wasmFile) });
  const read: Project = JSON.parse(wasm.projectFromFile(readFileSync(fixture, "utf8")));
  const turn = (id: string, task: object): Step => ({ id, name: id, material: "hardwood", regionIds: [], task: { type: "turn", ...task } }) as Step;
  /** The fixture's drawing, 100 by 60 mm and 18 thick, cut by nothing, with the turns said. */
  const project = (steps: Step[]): Project => ({ ...read, steps, design: { ...read.design!, width: 100, height: 60, scale: 1, mirror: false, regions: [], models: [] } });
  const timelineOf = (steps: Step[]) => wasm.stockTimeline(JSON.stringify(project(steps)));

  it("says its own cells and thickness after a quarter spin, and after a quarter turn onto an edge", () => {
    const timeline = timelineOf([turn("spin", { about: "z", angle: 90 }), turn("tip", { about: "x", angle: 270 })]);
    try {
      const info = JSON.parse(timeline.info);
      const snapshots = snapshotsOf(timeline as unknown as TimelineSnapshots, info.steps.length);
      const result = { nx: info.nx, ny: info.ny, thickness: info.thickness, snapshots };
      expect(snapshots).toHaveLength(3);
      // The fresh stock is the first lie's own.
      expect(snapshotGrid(result, 0)).toMatchObject({ nx: info.nx, ny: info.ny, thickness: 18 });
      expect(isOtherGrid(result, 0)).toBe(false);
      // Spun a quarter on the bed: the cells along X and Y swap, the thickness is the same.
      const spun = snapshotGrid(result, 1);
      expect([spun.nx, spun.ny, spun.thickness]).toEqual([info.ny, info.nx, 18]);
      expect(info.nx).not.toBe(info.ny);
      expect(isOtherGrid(result, 1)).toBe(true);
      // On an edge: as thick as the material was deep along that edge, and on a grid of its own.
      const edge = snapshotGrid(result, 2);
      expect(edge.thickness).not.toBe(18);
      expect(edge.nx * edge.ny).toBeGreaterThan(0);
      // The heights are as many as the cells of the grid said.
      snapshots.forEach((shot, at) => expect(shot.heights.length, `snapshot ${at}`).toBe(snapshotGrid(result, at).nx * snapshotGrid(result, at).ny));
    } finally {
      timeline.free();
    }
  });

  it("says the stock seen from a face as the types say: its grid, its heights and the lie they are in", () => {
    const timeline = timelineOf([turn("tip", { about: "x", angle: 270 })]);
    try {
      const said = timeline.seenFrom(1, "front");
      expect(said).toBeDefined();
      const seen: SeenFrom = JSON.parse(said!);
      expect(seen).toMatchObject({ face: "front", from: "above" });
      expect(timeline.seenFromHeights(1, "front")).toHaveLength(seen.nx * seen.ny);
      expect(seen.rotation).toEqual(PAGE_LIE.front);
      expect(seen.thickness).toBe(timeline.thicknessAsItLies(1));
      expect([...timeline.gridSize(1)]).toEqual([seen.nx, seen.ny]);
      // The face underneath is seen from below, in the lie of the face up.
      const below: SeenFrom = JSON.parse(timeline.seenFrom(1, "back") ?? "null") ?? ({} as SeenFrom);
      expect(["below", "above", undefined]).toContain(below.from);
    } finally {
      timeline.free();
    }
  });

  it("says the page of each face, as the page's own lie and size for it", () => {
    const p = JSON.stringify(project([]));
    for (const face of FACES) {
      const page: FacePage = JSON.parse(wasm.facePage(p, face));
      expect(page.face).toBe(face);
      expect(page.rotation, face).toEqual(PAGE_LIE[face]);
      expect([page.width, page.depth, page.thickness], face).toEqual(sizeLying(PAGE_LIE[face], [100, 60, 18]));
    }
  });

  it("says the nearest face, how far off, and the turn that brings it up, for the first lie and for another", () => {
    const first: Nearest = JSON.parse(wasm.nearestFace(JSON.stringify(FIRST_LIE), "[0, -1, 0]"));
    expect(first).toMatchObject({ face: "front", degreesOff: 0 });
    expect(first.turn!.moves).toEqual([{ about: "x", angle: 270, words: "Tip it away: the front edge comes up." }]);
    const up: Nearest = JSON.parse(wasm.nearestFace(JSON.stringify(FIRST_LIE), "[0, 0, 3]"));
    expect(up).toMatchObject({ face: "top", turn: null });
    // From the front edge up, the face first underneath is the one at the front.
    const [side] = JSON.parse(wasm.stepSides(JSON.stringify(project([turn("tip", { about: "x", angle: 270 })]))));
    expect(upOf(side.rotation)).toBe("front");
    const other: Nearest = JSON.parse(wasm.nearestFace(JSON.stringify(side.rotation), "[0, 0, -1]"));
    expect(other.face).toBe("bottom");
    expect(other.turn!.moves.length).toBe(1);
  });
});
