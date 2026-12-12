// A V-bit of the tool list named for a bevel cut in layers: the core knows only the tools the project carries, those its steps use.

import { describe, expect, it } from "vitest";
import type { Project, Step, Tool } from "../core/types";
import { edgeFit, oneTrackAsk, oneTrackWidthsOf, plainCutOf, widthsById, withOneTrackBit } from "./edgeBits";

const row = (material = "hardwood", profile?: string) => ({ material, rpm: 18000, feed: 1000, plunge: 300, stepover: 0.5, stepdown: 0.5, ...(profile ? { profile } : {}) });
const vbit = (id: string, diameter: number, more: Partial<Tool> = {}): Tool => ({ id, name: `90° V Ø${diameter}`, kind: "v_bit", diameter, tipAngle: 90, shankDiameter: diameter, flutes: 2, cutting: [row()], ...more }) as unknown as Tool;

const small = vbit("v3", 3.175, { tipDiameter: 0.2 });
const project = { tools: [small], base: { material: "hardwood" } } as unknown as Pick<Project, "tools" | "base">;
const chamfer = (toolId: string | null = "v3", tipClearance?: number): Pick<Step, "task"> => ({ task: { type: "chamfer", side: "outside", width: 1, toolId, ...(tipClearance !== undefined ? { tipClearance } : {}), fromModel: {} } });
// The sentence exactly as the core writes it (the format strings in crates/inlay-core/src/build.rs, where its test
// `a_wide_bevel_is_cut_in_layers_and_a_narrow_shape_refused` pins its start and end): `withOneTrackBit` finds it by its words, so
// a change of the core's wording must change this, and the pattern in edgeBits.ts, together.
const LAYERED = '"90° V Ø3.175" bevels 1.27 mm from one track, so a 1.5 mm bevel is cut in 3 layers, 5 times round each outline.';

// What the core says each bit bevels from one track at a clearance (`oneTrackWidths`): stand-ins, the core's own sums being tested
// in the core (`one_track_widths`). At 0.2 mm, as far up the flank as the cutting edges reach, less 0.2; at 0.6, less 0.6.
const coreSays: Record<string, (clearance: number) => number> = { v6: (c) => 3 - c, v4: (c) => 2 - c, v3: (c) => 1.4875 - c, w: (c) => 3 - c, x: (c) => 3 - c, y: (c) => 3 - c };
const ask = async (tools: Tool[], clearance: number) => tools.map((t) => coreSays[t.id]?.(clearance) ?? null);
/** The widths the core would give for a step, as the panel and the agent ask for them. */
const widths = (step: Pick<Step, "task">, list: Tool[]) => {
  const asked = oneTrackAsk(step, project, list);
  return asked ? widthsById(asked.tools, asked.tools.map((t) => coreSays[t.id]?.(asked.tipClearance) ?? null)) : new Map<string, number>();
};

describe("what the core is asked of the bits that would bevel from one track", () => {
  const list = [vbit("v6", 6), vbit("v4", 4), small];
  it("is the V-bits of the list and the project of the bit's angle, not the bit, with a plain row for the material, at the step's clearance", () => {
    expect(oneTrackAsk(chamfer(), project, list)).toEqual({ tools: [list[0], list[1]], tipClearance: 0.2 });
    expect(oneTrackAsk(chamfer("v3", 0.6), project, list)?.tipClearance).toBe(0.6);
    const others = [small, vbit("w", 6, { tipAngle: 60 }), vbit("x", 6, { cutting: [row("softwood")] } as Partial<Tool>), vbit("y", 6, { cutting: [row("hardwood", "adaptive")] } as Partial<Tool>)];
    expect(oneTrackAsk(chamfer(), project, others)).toBeNull();
  });
  it("is nothing for another step, no bit, or a bit that is no V-bit", () => {
    expect(oneTrackAsk({ task: { type: "pocket" } } as unknown as Pick<Step, "task">, project, list)).toBeNull();
    expect(oneTrackAsk(chamfer(null), project, list)).toBeNull();
    const round = { ...vbit("r", 6), kind: "corner_round", cornerRadius: 2 } as unknown as Tool;
    expect(oneTrackAsk(chamfer("r"), { ...project, tools: [round] }, list)).toBeNull();
  });
  it("gives the core's answers by tool id, leaving out a tool it gave none for", () => {
    expect([...widthsById([list[0], list[1]], [2.8, null])]).toEqual([["v6", 2.8]]);
  });
  it("is asked once for each chamfer, and a chamfer the core fails on has none", async () => {
    const steps = [{ id: "c", ...chamfer() }, { id: "p", task: { type: "pocket" } }] as unknown as Step[];
    const got = await oneTrackWidthsOf(["c", "p", "c"], { ...project, steps }, list, ask);
    expect([...got.keys()]).toEqual(["c"]);
    expect([...got.get("c")!]).toEqual([["v6", 2.8], ["v4", 1.8]]);
    const failing = await oneTrackWidthsOf(["c"], { ...project, steps }, list, () => Promise.reject(new Error("no core")));
    expect(failing.size).toBe(0);
  });
});

describe("the core's sentence of a bevel cut in layers", () => {
  it("is the one `withOneTrackBit` reads: a note in these words is changed, one in other words is not", () => {
    const list = [vbit("v6", 6), vbit("v4", 4), small];
    expect(withOneTrackBit([LAYERED], chamfer(), project, list, widths(chamfer(), list))[0]).not.toBe(LAYERED);
    // Every edge of that width along part of its rim: the core says "along each edge", and the words stay as it said them.
    const along = LAYERED.replace("round each outline", "along each edge");
    expect(withOneTrackBit([along], chamfer(), project, list, widths(chamfer(), list))[0]).toBe(`${along} "90° V Ø4" would cut it from one track.`);
    expect(withOneTrackBit([LAYERED.replace("from one track", "in one track")], chamfer(), project, list, widths(chamfer(), list))[0]).toBe(LAYERED.replace("from one track", "in one track"));
  });
});

describe("a chamfer's note of a bevel cut in layers", () => {
  const list = [vbit("v6", 6), vbit("v4", 4), small];

  it("names the narrowest V-bit of the tool list of the same angle that cuts it from one track, where the core named none", () => {
    expect(withOneTrackBit([LAYERED, "Another note."], chamfer(), project, list, widths(chamfer(), list))).toEqual([`${LAYERED} "90° V Ø4" would cut it from one track.`, "Another note."]);
    // The note of a chamfer cut to its own numbers says "this" bevel.
    const own = LAYERED.replace("so a 1.5", "so this 1.5");
    expect(withOneTrackBit([own], chamfer(), project, list, widths(chamfer(), list))).toEqual([`${own} "90° V Ø4" would cut it from one track.`]);
  });

  it("names the narrowest in place of a wider one the core named from the project's tools, and keeps the core's where none fits", () => {
    const named = `${LAYERED} "90° V Ø6" would cut it from one track.`;
    expect(withOneTrackBit([named], chamfer(), project, list, widths(chamfer(), list))).toEqual([`${LAYERED} "90° V Ø4" would cut it from one track.`]);
    expect(withOneTrackBit([named], chamfer(), project, [small, vbit("v6", 6)], widths(chamfer(), [small, vbit("v6", 6)]))).toEqual([named]);
    // The core judged the width it rounded in the note; where nothing of the list fits that, its own stays.
    expect(withOneTrackBit([named], chamfer(), project, [small], widths(chamfer(), [small]))).toEqual([named]);
  });

  it("names none where the list has none that fits, of the angle, or with a plain row for the stock's material", () => {
    // Ø4 with a clearance of 0.6 bevels 1.4 from one track: too narrow. Ø6 does.
    expect(withOneTrackBit([LAYERED], chamfer("v3", 0.6), project, list, widths(chamfer("v3", 0.6), list))[0]).toContain('"90° V Ø6" would cut');
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("w", 6, { tipAngle: 60 })], widths(chamfer(), [small, vbit("w", 6, { tipAngle: 60 })]))).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("x", 6, { cutting: [row("softwood")] } as Partial<Tool>)], widths(chamfer(), [small, vbit("x", 6, { cutting: [row("softwood")] } as Partial<Tool>)]))).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(), project, [small, vbit("y", 6, { cutting: [row("hardwood", "adaptive")] } as Partial<Tool>)], widths(chamfer(), [small, vbit("y", 6, { cutting: [row("hardwood", "adaptive")] } as Partial<Tool>)]))).toEqual([LAYERED]);
  });

  it("is left as the core wrote it while the core's widths are not known", () => {
    const named = `${LAYERED} "90° V Ø6" would cut it from one track.`;
    expect(withOneTrackBit([named], chamfer(), project, list, undefined)).toEqual([named]);
    expect(withOneTrackBit([LAYERED], chamfer(), project, list, new Map())).toEqual([LAYERED]);
  });

  it("is left as it is for another step, another bit's note, or no bit chosen", () => {
    expect(withOneTrackBit([LAYERED], { task: { type: "pocket" } } as unknown as Pick<Step, "task">, project, list, new Map([["v6", 9]]))).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer("v6"), { ...project, tools: [] }, list, widths(chamfer("v6"), list))).toEqual([LAYERED]);
    expect(withOneTrackBit([LAYERED], chamfer(null), project, list, widths(chamfer(null), list))).toEqual([LAYERED]);
  });
});

describe("a plain edge, which the part neither bevels nor rounds", () => {
  const round = { id: "r3", name: "Round r3", kind: "corner_round", diameter: 12, cornerRadius: 3, shankDiameter: 6, flutes: 2, cutting: [row()] } as unknown as Tool;
  const v60 = vbit("v60", 6, { tipAngle: 60 });
  const plain = { side: "inside" as const, width: 0 };

  it("is bevelled at half the V-bit's angle, rounded by a corner-rounding bit to its radius, and else at 45°", () => {
    const list = { tools: [v60, round] };
    expect(plainCutOf("v60", list, [])).toEqual({ bevel: 30 });
    expect(plainCutOf("r3", list, [])).toEqual({ round: 3 });
    expect(plainCutOf("v3", { tools: [] }, [small])).toEqual({ bevel: 45 });
    expect(plainCutOf("v0", { tools: [vbit("v0", 6, { tipAngle: undefined })] }, [])).toEqual({ bevel: 45 });
    expect(plainCutOf(null, list, [])).toEqual({ bevel: 45 });
    expect(plainCutOf("gone", list, [])).toEqual({ bevel: 45 });
    expect(plainCutOf("r0", { tools: [{ ...round, id: "r0", cornerRadius: 0 } as Tool] }, [])).toEqual({ bevel: 45 });
  });

  it("is fit by any V-bit and any corner-rounding bit: nothing is said of the bits", () => {
    expect(edgeFit(plain, [v60], v60, "hardwood")).toBeNull();
    expect(edgeFit(plain, [round], round, "hardwood")).toBeNull();
    expect(edgeFit(plain, [], null, "hardwood")).toBeNull();
  });
});
