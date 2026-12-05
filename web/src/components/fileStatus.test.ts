import { describe, expect, it } from "vitest";
import type { BuildStats } from "../core/types";
import { aboutTime, cleanStatus, fileChecks, fileFacts } from "./fileStatus";
import { checkCount } from "./noteKinds";

describe("what a file's card says when the simulation found no problems", () => {
  it("is all clear with nothing to check, whatever the notes", () => {
    expect(cleanStatus(0)).toEqual({ className: "ok", text: "Simulated without problems." });
  });

  it("is not all clear beside a check, and counts them", () => {
    const one = cleanStatus(1);
    expect(one.className.split(" ")).toContain("to-check");
    expect(one.className.split(" ")).not.toContain("ok");
    expect(one.text).toBe("▲ 1 thing to check. The simulation found no problems.");
    expect(cleanStatus(3).text).toContain("3 things to check");
  });
});

describe("what a file's card lists to check", () => {
  const own = "The outlines are too short for tabs, so none are left.";
  const freed = "One piece is cut free, about 30 by 20 mm, with its middle at X 20 Y 15 mm: it is loose once cut and can be thrown by the tool.";

  it("is the file's own warnings, then what its simulation found, each once", () => {
    expect(fileChecks([own], [freed])).toEqual([own, freed]);
    expect(fileChecks([own], [freed, freed, own])).toEqual([own, freed]);
    expect(cleanStatus(checkCount(fileChecks([], [freed]))).text).toBe("▲ 1 thing to check. The simulation found no problems.");
  });

  it("is the file's own alone from a core that gives no checks, and all clear without them", () => {
    expect(fileChecks([own], undefined)).toEqual([own]);
    // A preview or a part from an older core, without the field.
    const preview = { built: { warnings: [] as string[] } } as { built: { warnings: string[] }; checks?: string[] };
    const part = {} as { checks?: string[] };
    expect(fileChecks(preview.built.warnings, preview.checks)).toEqual([]);
    expect(cleanStatus(checkCount(fileChecks(preview.built.warnings, preview.checks))).text).toBe("Simulated without problems.");
    expect(fileChecks([], part.checks)).toEqual([]);
  });
});

describe("a file's board, time and tools in one line", () => {
  const stats = (over: Partial<BuildStats>): BuildStats => ({
    lines: 56,
    cuttingLength: 20,
    minutes: 0.4,
    tools: ["Ø3 drill"],
    toolChanges: 1,
    toolChangeMinutes: 0,
    perTool: [{ number: 1, toolId: "d", name: "Ø3 drill", cuttingLength: 20, minutes: 0.4, profile: { radius: 1.5, tipRadius: 0, slope: 0, round: 0 } }],
    ...over,
  });
  const board = { width: 80, height: 40, thickness: 5, through: 1.067 };

  it("says a short file takes under a minute, not about under a minute", () => {
    expect(aboutTime(0.4)).toBe("under a minute");
    expect(aboutTime(3)).toBe("about 3 min");
    expect(fileFacts(board, stats({}))).toBe("80 × 40 × 5 mm · under a minute, plus loading the tool · T1 Ø3 drill · cuts 1.07 mm past the bottom");
  });

  it("gives each of several tools its time, and the tool changes with the time when the machine has one for them", () => {
    const two = stats({
      minutes: 12,
      toolChanges: 2,
      toolChangeMinutes: 1,
      perTool: [
        { number: 1, toolId: "m", name: "Ø6", cuttingLength: 1, minutes: 9, profile: { radius: 3, tipRadius: 3, slope: 0, round: 0 } },
        { number: 4, toolId: "v", name: "60°", cuttingLength: 1, minutes: 3, profile: { radius: 6, tipRadius: 0, slope: 1, round: 0 } },
      ],
    });
    expect(fileFacts({ width: 115.163, height: 83.06, thickness: 11, through: 0 }, two)).toBe(
      "115.16 × 83.06 × 11 mm · about 13 min, with 2 tool changes · T1 Ø6 (9 min), T4 60° (3 min)",
    );
  });
});
