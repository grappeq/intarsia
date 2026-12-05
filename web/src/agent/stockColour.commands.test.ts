// An agent setting and reading the stock's colour: the colour shown, picked by hand or suggested by the material.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Design, Project } from "../core/types";
import { DEFAULT_STOCK_COLOR } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { ALL_SWATCHES } from "../state/swatches";
import { AGAINST_COLOURS, againstColours } from "../components/against";
import { againstLegend } from "./check";
import { runCommand } from "./commands";
import { againstPixel, overlayAgainst } from "./render";
import type { Host } from "./host";

const named = (name: string) => ALL_SWATCHES.find((s) => s.name === name)!.color;

function app(): Host & { now(): AppState } {
  const design: Design = { sourceName: "", width: 80, height: 60, scale: 1, mirror: false, regions: [{ id: 0, outer: [[10, 10], [30, 10], [30, 30], [10, 30]], holes: [] }] };
  let state: AppState = {
    ...initial,
    ready: true,
    lists: { materials: [{ key: "aluminum" }, { key: "acrylic", label: "Acrylic", feedsAs: "plastic" }] },
    project: { ...initial.project, design } as Project,
  };
  return {
    state: () => state,
    now: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
}

async function run(host: Host, name: string, input: Record<string, unknown>): Promise<Record<string, any>> {
  try {
    return (await runCommand(name, input, host)) as Record<string, any>;
  } catch (e) {
    return { refused: (e as Error).message };
  }
}

describe("an agent and the stock's colour", () => {
  it("is told the colour shown: the tan for wood, and the one a material suggests until one is set", async () => {
    const host = app();
    expect((await run(host, "project_get", {})).stock.color).toBe(DEFAULT_STOCK_COLOR);
    expect((await run(host, "stock_set", { material: "aluminum" })).stock.color).toBe(named("Aluminium"));
    expect(host.now().project.base.color).toBeUndefined();
    // A material of the user's, by what it cuts like.
    expect((await run(host, "stock_set", { material: "acrylic" })).stock.color).toBe(named("White"));
    expect((await run(host, "project_get", {})).stock.color).toBe(named("White"));
  });

  it("keeps a colour set by hand whatever the material, and keeps the one the material suggests as none", async () => {
    const host = app();
    expect((await run(host, "stock_set", { material: "aluminum", color: "#FF0000" })).stock.color).toBe("#ff0000");
    expect(host.now().project.base.color).toBe("#ff0000");
    expect((await run(host, "stock_set", { material: "hardwood" })).stock.color).toBe("#ff0000");
    // Set to what the material suggests: none is kept, and the colour follows the material again.
    expect((await run(host, "stock_set", { color: DEFAULT_STOCK_COLOR })).stock.color).toBe(DEFAULT_STOCK_COLOR);
    expect(host.now().project.base.color).toBeUndefined();
    expect((await run(host, "stock_set", { material: "aluminum" })).stock.color).toBe(named("Aluminium"));
    // The tan of wood on aluminium is a colour picked by hand.
    await run(host, "stock_set", { color: DEFAULT_STOCK_COLOR });
    expect(host.now().project.base.color).toBe(DEFAULT_STOCK_COLOR);
  });

  it("refuses a colour that is not #rrggbb, and changes nothing", async () => {
    const host = app();
    expect((await run(host, "stock_set", { color: "red" })).refused).toMatch(/#rrggbb/);
    expect(host.now().project.base.color).toBeUndefined();
  });

  it("gives a new inlay a colour that stands out from the stock as shown", async () => {
    const host = app();
    await run(host, "stock_set", { color: named("Walnut") });
    await run(host, "step_add", { type: "vcarve", shapeIds: [0] });
    const inlay = host.now().project.steps[0];
    expect(inlay.color).toBeDefined();
    expect(inlay.color).not.toBe(named("Walnut"));
  });
});

describe("the colours of the difference an agent is told of", () => {
  it("are the ones chosen for the stock's colour: the usual ones on the tan, a stand-in for the red on red acrylic", () => {
    expect(againstLegend(0.05, DEFAULT_STOCK_COLOR).colours.map((c) => c.colour)).toEqual(Object.values(AGAINST_COLOURS));
    const red = named("Red");
    const legend = againstLegend(0.05, red);
    expect(legend.colours.map((c) => c.colour)).toEqual(Object.values(againstColours(red)));
    expect(legend.colours[2].colour).not.toBe(AGAINST_COLOURS.fault);
    expect(legend.colours[2].means).toContain("FAULT");
    expect(legend.elsewhere).toBe("the stock as in a picture without `against`");
  });

  it("are laid over the picture in those colours, the stock's being the colour of a hole", () => {
    const RED: [number, number, number] = [196, 32, 43];
    const data = new Uint8ClampedArray(4).fill(0);
    overlayAgainst(data, 1, 1, { diff: Float32Array.from([-0.5]), bits: Uint8Array.from([1]), smallest: 0.05 }, 1, 1, RED);
    const hex = (c: ArrayLike<number>) => `#${Array.from(c).slice(0, 3).map((v) => v.toString(16).padStart(2, "0")).join("")}`;
    expect(hex(data)).toBe(againstColours(named("Red")).fault);
    expect(againstPixel(RED, -0.5, 1, 0.05, named("Red"))).toEqual(Array.from(data.slice(0, 3)));
  });
});
