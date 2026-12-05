// A V-bit of the tool list named for a bevel cut in layers: the core knows only the tools the project carries, those its steps use.

import { describe, expect, it } from "vitest";
import type { Project, Step, Tool } from "../core/types";
import { oneTrackWidth, withOneTrackBit } from "./edgeBits";

const row = (material = "hardwood", profile?: string) => ({ material, rpm: 18000, feed: 1000, plunge: 300, stepover: 0.5, stepdown: 0.5, ...(profile ? { profile } : {}) });
const vbit = (id: string, diameter: number, more: Partial<Tool> = {}): Tool => ({ id, name: `90° V Ø${diameter}`, kind: "v_bit", diameter, tipAngle: 90, shankDiameter: diameter, flutes: 2, cutting: [row()], ...more }) as unknown as Tool;

const small = vbit("v3", 3.175, { tipDiameter: 0.2 });
const project = { tools: [small], base: { material: "hardwood" } } as unknown as Pick<Project, "tools" | "base">;
const chamfer = (toolId: string | null = "v3", tipClearance?: number): Pick<Step, "task"> => ({ task: { type: "chamfer", side: "outside", width: 1, toolId, ...(tipClearance !== undefined ? { tipClearance } : {}), fromModel: {} } });
// The sentence exactly as the core writes it (the format strings in crates/inlay-core/src/build.rs, where its test
// `a_wide_bevel_is_cut_in_layers_and_a_narrow_shape_refused` pins its start and end): `withOneTrackBit` finds it by its words, so
// a change of the core's wording must change this, and the pattern in edgeBits.ts, together.
const LAYERED = '"90° V Ø3.175" bevels 1.27 mm from one track, so a 1.5 mm bevel is cut in 3 layers, 5 times round each outline.';

describe("how wide a V-bit bevels from one track", () => {
  it("is as far up its flank as its cutting edges reach, less the tip's clearance, as the core has it", () => {
    expect(oneTrackWidth(vbit("a", 4), 0.2)).toBeCloseTo(1.8);
    expect(oneTrackWidth(small, 0.2)).toBeCloseTo(3.175 / 2 - 0.1 - 0.2);
    // Flutes shorter than the flank: as far as they reach.
    expect(oneTrackWidth(vbit("b", 6, { fluteLength: 1 }), 0.2)).toBeCloseTo(0.8);
    // A 60° bit's flank is steeper: tan 30° of its height.
    expect(oneTrackWidth(vbit("c", 6, { tipAngle: 60, fluteLength: 3 }), 0)).toBeCloseTo(3 * Math.tan(Math.PI / 6));
    expect(oneTrackWidth({ ...vbit("d", 6), kind: "flat_end" } as Tool, 0.2)).toBe(0);
  });
});

describe("the core's sentence of a bevel cut in layers", () => {
  it("is the one `withOneTrackBit` reads: a note in these words is changed, one in other words is not", () => {
    const list = [vbit("v6", 6), vbit("v4", 4), small];
    expect(withOneTrackBit([LAYERED], chamfer(), project, list)[0]).not.toBe(LAYERED);
    expect(withOneTrackBit([LAYERED.replace("from one track", "in one track")], chamfer(), project, list)[0]).toBe(LAYERED.replace("from one track", "in one track"));
  });
});

describe("a chamfer's note of a bevel cut in layers", () => {
  const list = [vbit("v6", 6), vbit("v4", 4), small];

  it("names the narrowest V-bit of the tool list of the same angle that cuts it from one track, where the core named none", () => {
    expect(withOneTrackBit([LAYERED, "Another note."], chamfer(), project, list)).toEqual([`${LAYERED} "90° V Ø4" would cut it from one track.`, "Another note."]);
    // The note of a chamfer cut to its own numbers says "this" bevel.
    const own = LAYERED.replace("so a 1.5", "so this 1.5");
    expect(withOneTrackBit([own], chamfer(), project, list)).toEqual([`${own} "90° V Ø4" would cut it from one track.`]);
  });

  it("names the narrowest in place of a wider one the core named from the project's tools, and keeps the core's where none fits", () => {
    const named = `${LAYERED} "90° V Ø6" would cut it from one track.`;
    expect(withOneTrackBit([named], chamfer(), project, list)).toEqual([`${LAYERED} "90° V Ø4" would cut it from one track.`]);
    expect(withOneTrackBit([named], chamfer(), project, [small, vbit("v6", 6)])).toEqual([named]);
    // The core judged the width it rounded in the note; where nothing of the list fits that, its own stays.
    expect(withOneTrackBit([named], chamfer(), project, [small])).toEqual([named]);
  });

  it("names none where the list has none that fits, of the angle, or with a plain row for the stock's material", () => {
    // Ø4 with a clearance of 0.6 bevels 1.4 from one track: too narrow. Ø6 does.
    expect(withOneTrackBit([LAYERED], chamfer("v3", 0.6), project, list)[0]).toContain('"90° V Ø6" would cut');
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("w", 6, { tipAngle: 60 })])).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("x", 6, { cutting: [row("softwood")] } as Partial<Tool>)])).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("y", 6, { cutting: [row("hardwood", "adaptive")] } as Partial<Tool>)])).toEqual([LAYERED]);
  });

  it("is left as it is for another step, another bit's note, or no bit chosen", () => {
    expect(withOneTrackBit([LAYERED], { task: { type: "pocket" } } as unknown as Pick<Step, "task">, project, list)).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer("v6"), { ...project, tools: [] }, list)).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(null), project, list)).toEqual([LAYERED]);
  });
});
