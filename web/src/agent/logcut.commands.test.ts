// tool_log_cut adds an entry to a cutting row's log, or with `entry` corrects one in place, keeping its numbers.
import { describe, expect, it, vi } from "vitest";
const hooks = vi.hoisted(() => ({ whileChecked: undefined as (() => void) | undefined }));
vi.mock("../core/client", () => ({
  core: {
    call: (name: string) => {
      if (name === "validateTool") return Promise.resolve(null);
      if (name === "libraryToFile") {
        hooks.whileChecked?.();
        return Promise.resolve("");
      }
      return Promise.reject(new Error("no core in a test"));
    },
  },
}));
import type { CutResult, Tool } from "../core/types";
import { correctedLog } from "../state/model";
import { initial, reducer, type Action, type AppState } from "../state/store";
import { runCommand } from "./commands";
import type { Host } from "./host";

const AT = { rpm: 12000, feed: 900, plunge: 300, stepover: 1, stepdown: 1 };
const OLD = { rpm: 10000, feed: 600, plunge: 200, stepover: 1, stepdown: 0.5 };
const log: CutResult[] = [
  { date: "2026-01-01", outcome: "provisional", at: OLD, text: "Clean, to confirm." },
  { date: "2026-01-02", outcome: "failed", at: AT, text: "Burned." },
];
const tool = { id: "m", name: "End mill", kind: "flat_end", diameter: 3.175, flutes: 1, cutting: [{ material: "hardwood", ...AT, log }] } as unknown as Tool;
function app() {
  let state: AppState = { ...initial, ready: true, tools: [tool] };
  const host: Host & { now(): AppState } = { state: () => state, now: () => state, preview: (a: Action) => reducer(state, a), apply: async (a: Action) => (state = reducer(state, a)) };
  return host;
}
const logOf = (host: { now(): AppState }) => host.now().tools[0].cutting[0].log!;
async function refused(host: Host, input: Record<string, unknown>): Promise<string | null> {
  try { await runCommand("tool_log_cut", input, host); return null; } catch (e) { return (e as Error).message; }
}
const base = { toolId: "m", row: "hardwood" };

describe("tool_log_cut", () => {
  it("still adds an entry, at the row's numbers, and says its place", async () => {
    const host = app();
    const answer = (await runCommand("tool_log_cut", { ...base, text: "  Fine.  ", outcome: "ok", date: "2026-02-01" }, host)) as { entry: number };
    expect(logOf(host)).toHaveLength(3);
    expect(logOf(host)[2]).toEqual({ date: "2026-02-01", outcome: "ok", at: AT, text: "Fine." });
    expect(logOf(host).slice(0, 2)).toEqual(log);
    expect(answer.entry).toBe(2);
  });

  it("still needs text for a new entry", async () => {
    expect(await refused(app(), { ...base })).toMatch(/text is needed/);
    expect(await refused(app(), { ...base, text: " " })).toMatch(/text is needed/);
  });

  it("corrects the outcome only, keeping text, date and numbers, and adds nothing", async () => {
    const host = app();
    await runCommand("tool_log_cut", { ...base, entry: 0, outcome: "ok" }, host);
    expect(logOf(host)).toHaveLength(2);
    expect(logOf(host)[0]).toEqual({ date: "2026-01-01", outcome: "ok", at: OLD, text: "Clean, to confirm." });
    expect(logOf(host)[1]).toEqual(log[1]);
  });

  it("corrects the text only, keeping the outcome and the numbers", async () => {
    const host = app();
    const answer = (await runCommand("tool_log_cut", { ...base, entry: 1, text: " Burned at the corners. " }, host)) as { was: CutResult; entry: number };
    expect(logOf(host)[1]).toEqual({ date: "2026-01-02", outcome: "failed", at: AT, text: "Burned at the corners." });
    expect(answer.entry).toBe(1);
    expect(answer.was).toEqual(log[1]);
  });

  it("keeps the numbers the entry was cut at unless at is given", async () => {
    const host = app();
    await runCommand("tool_log_cut", { ...base, entry: 0, outcome: "ok", text: "Confirmed." }, host);
    expect(logOf(host)[0].at).toEqual(OLD);
    await runCommand("tool_log_cut", { ...base, entry: 0, at: AT, date: "2026-03-03" }, host);
    expect(logOf(host)[0]).toMatchObject({ at: AT, date: "2026-03-03", outcome: "ok", text: "Confirmed." });
  });

  it("refuses an entry that is not there and names those that are", async () => {
    const host = app();
    const why = await refused(host, { ...base, entry: 5, outcome: "ok" });
    expect(why).toMatch(/no log entry 5/);
    expect(why).toMatch(/0: 2026-01-01 provisional/);
    expect(why).toMatch(/1: 2026-01-02 failed/);
    expect(logOf(host)).toEqual(log);
  });

  it("refuses a correction that names nothing to change", async () => {
    expect(await refused(app(), { ...base, entry: 0 })).toMatch(/Name what to correct/);
  });

  it("refuses an empty text in a correction", async () => {
    const host = app();
    expect(await refused(host, { ...base, entry: 0, text: "" })).toMatch(/text is needed/);
    expect(logOf(host)).toEqual(log);
  });

  it("says a log is empty where it is", async () => {
    const host = app();
    expect(await refused(host, { toolId: "m", row: "hardwood", entry: 0, text: "x" }).then(() => null)).toBeNull();
    const bare = { ...tool, cutting: [{ ...tool.cutting[0], log: undefined }] } as Tool;
    const empty = app();
    await empty.apply({ type: "setTools", tools: [bare] });
    expect(await refused(empty, { ...base, entry: 0, text: "x" })).toMatch(/log is empty/);
  });

  it("changes nothing with dryRun, and says what it would make", async () => {
    const host = app();
    const answer = (await runCommand("tool_log_cut", { ...base, entry: 0, outcome: "ok", dryRun: true }, host)) as { dryRun: boolean; logged: CutResult; was: CutResult };
    expect(answer).toMatchObject({ dryRun: true, logged: { outcome: "ok", at: OLD }, was: { outcome: "provisional" } });
    expect(logOf(host)).toEqual(log);
  });
});

describe("tool_log_cut: more of a correction", () => {
  it("makes an entry a plain remark again with outcome null, and only then", async () => {
    const host = app();
    await runCommand("tool_log_cut", { ...base, entry: 0, outcome: null }, host);
    expect(logOf(host)[0]).toEqual({ date: "2026-01-01", at: OLD, text: "Clean, to confirm." });
    expect("outcome" in logOf(host)[0]).toBe(false);
    expect(await refused(host, { ...base, text: "New.", outcome: null })).toMatch(/outcome null is for correcting/);
    expect(logOf(host)).toHaveLength(2);
  });

  it("overwrites nothing where the log shifted between the read and the write", async () => {
    const host = app();
    hooks.whileChecked = () => {
      hooks.whileChecked = undefined;
      // The user takes the first entry out while the check runs.
      void host.apply({ type: "setTools", tools: [{ ...tool, cutting: [{ ...tool.cutting[0], log: [log[1]] }] } as Tool] });
    };
    const why = await refused(host, { ...base, entry: 0, outcome: "ok" });
    hooks.whileChecked = undefined;
    expect(why).toMatch(/changed somewhere else.*nothing was overwritten|nothing was overwritten/);
    expect(logOf(host)).toEqual([log[1]]);
  });
});

describe("correctedLog", () => {
  it("replaces what is named, takes away a key given as undefined, and leaves the other entries", () => {
    const out = correctedLog(log, 0, { outcome: undefined, text: "Note." });
    expect(out[0]).toEqual({ date: "2026-01-01", at: OLD, text: "Note.", outcome: undefined });
    expect(out[1]).toBe(log[1]);
    expect(correctedLog(log, 9, { text: "x" })).toEqual(log);
  });
});
