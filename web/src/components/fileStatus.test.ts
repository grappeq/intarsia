import { describe, expect, it } from "vitest";
import type { BuildStats } from "../core/types";
import { aboutTime, cleanStatus, fileFacts } from "./fileStatus";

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

describe("a file's board, time and tools in one line", () => {
  const stats = (over: Partial<BuildStats>): BuildStats => ({
    lines: 56,
    cuttingLength: 20,
    minutes: 0.4,
    tools: ["Ø3 drill"],
    toolChanges: 1,
    toolChangeMinutes: 0,
    perTool: [{ number: 1, name: "Ø3 drill", cuttingLength: 20, minutes: 0.4, profile: { radius: 1.5, tipRadius: 0, slope: 0, round: 0 } }],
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
        { number: 1, name: "Ø6", cuttingLength: 1, minutes: 9, profile: { radius: 3, tipRadius: 3, slope: 0, round: 0 } },
        { number: 4, name: "60°", cuttingLength: 1, minutes: 3, profile: { radius: 6, tipRadius: 0, slope: 1, round: 0 } },
      ],
    });
    expect(fileFacts({ width: 115.163, height: 83.06, thickness: 11, through: 0 }, two)).toBe(
      "115.16 × 83.06 × 11 mm · about 13 min, with 2 tool changes · T1 Ø6 (9 min), T4 60° (3 min)",
    );
  });
});
