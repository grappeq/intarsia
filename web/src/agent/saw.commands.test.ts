// An agent asking for a saw step: no window and no core are needed for it.

import { describe, expect, it, vi } from "vitest";

vi.mock("../core/client", () => ({ core: { call: () => Promise.reject(new Error("no core in a test")) } }));

import type { Project, Step } from "../core/types";
import { DEFAULT_SETUP, newStep } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

/** A project with one V-carve inlay of a 1.5 mm saw gap, its pocket this far down. */
function app(startDepth: number) {
  const inlay: Step = { ...newStep("vcarve", [], [], DEFAULT_SETUP), name: "Star" };
  Object.assign(inlay.task, { sawGap: 1.5, startDepth });
  let state: AppState = { ...initial, ready: true, project: { ...initial.project, steps: [inlay] } as Project };
  const host: Host = {
    state: () => state,
    preview: (action: Action) => reducer(state, action),
    apply: async (action: Action) => (state = reducer(state, action)),
  };
  return { host, inlay, steps: () => state.project.steps };
}

describe("an agent's saw step", () => {
  it("is refused for a backer below the stock's surface, which would leave less than nothing", async () => {
    const { host, inlay, steps } = app(3);
    await expect(runCommand("step_add", { type: "saw", forInlay: inlay.id }, host)).rejects.toThrow(
      'The backer of "Star" lies below the stock\'s surface: there is no room to saw it off.',
    );
    expect(steps()).toHaveLength(1);
  });

  it("leaves what stands of a backer above the surface", async () => {
    const { host, inlay, steps } = app(1);
    await runCommand("step_add", { type: "saw", forInlay: inlay.id }, host);
    expect(steps()[1].task).toMatchObject({ type: "saw", leave: 0.5 });
  });
});
