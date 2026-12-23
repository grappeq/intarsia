// A part's shapes seen with the bar turned to an angle, as the page asks the core for them: the part's triangles sent only when the
// core lacks them.

import { describe, expect, it, vi } from "vitest";

const { calls } = vi.hoisted(() => ({ calls: [] as unknown[][] }));
vi.mock("../core/client", () => ({
  core: {
    call: (...args: unknown[]) => {
      calls.push(args);
      // Without the part (the last argument) the core says it lacks it.
      return args[args.length - 1] === undefined ? Promise.reject(new Error(NOT_GIVEN)) : Promise.resolve({ shapes: [], notes: [] });
    },
  },
}));

import { NOT_GIVEN } from "./given";
import { angleNoted } from "./live";
import type { ReadPart } from "./reader";
import { plate, project, turn } from "./testParts";

describe("a part's shapes of an angle", () => {
  it("are asked for the angle, with the part's triangles the second time", async () => {
    const triangles = new Float32Array(9);
    const part = { triangles, bodies: [], faces: undefined } as unknown as ReadPart;
    expect(await angleNoted(part, plate(), project([turn()]), 22.5)).toMatchObject({ shapes: [] });
    expect(calls.map((c) => c[0])).toEqual(["modelFeaturesOfAngle", "modelFeaturesOfAngle"]);
    expect(calls[1][5]).toBe(22.5);
    expect(calls[1][6]).toEqual({ triangles });
  });
});
