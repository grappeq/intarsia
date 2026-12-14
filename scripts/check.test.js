import assert from "node:assert/strict";
import { test } from "node:test";
import { SCRATCH_PATTERNS, gitPaths, guardReport, missingFor, parseArgs, scratchFiles, staleWasmNote, stepsFor, summary } from "./check-lib.mjs";

test("gitPaths: names come whole from git's NUL-ended list, with their spaces and letters outside ASCII", () => {
  const listed = "web/src/zz_żółw.ts\0docs/notes é.bak\0 leading space.ts\0trailing space \0plain.rs\0";
  const paths = gitPaths(listed);
  assert.deepEqual(paths, ["web/src/zz_żółw.ts", "docs/notes é.bak", " leading space.ts", "trailing space ", "plain.rs"]);
  assert.deepEqual(scratchFiles(paths).map((f) => f.path), ["web/src/zz_żółw.ts", "docs/notes é.bak"]);
  assert.deepEqual(gitPaths(""), []);
});

test("scratchFiles: a file in a scratch-named folder is flagged, and one in a folder with letters outside ASCII is still found", () => {
  const paths = gitPaths("web/zz_tries/ordinary.ts\0crates/inlay-core/tests/Scratch_runs/a.rs\0café/a.bak\0web/src/zzz/ordinary.ts\0");
  assert.deepEqual(scratchFiles(paths).map((f) => f.path), ["web/zz_tries/ordinary.ts", "crates/inlay-core/tests/Scratch_runs/a.rs", "café/a.bak"]);
});

test("staleWasmNote: speaks only when the wasm is older than the newest file in crates/", () => {
  assert.match(staleWasmNote(1000, 2000), /older than a file in crates/);
  assert.equal(staleWasmNote(2000, 1000), null);
  assert.equal(staleWasmNote(2000, 2000), null);
  assert.equal(staleWasmNote(null, 2000), null);
  assert.equal(staleWasmNote(2000, null), null);
});

test("parseArgs: no option is quick, --full and --guard pick their mode", () => {
  assert.deepEqual(parseArgs([]), { mode: "quick" });
  assert.deepEqual(parseArgs(["--full"]), { mode: "full" });
  assert.deepEqual(parseArgs(["--guard"]), { mode: "guard" });
});

test("parseArgs: unknown options and both modes are errors", () => {
  assert.match(parseArgs(["--fulll"]).error, /Unknown option: --fulll/);
  assert.match(parseArgs(["--full", "--guard"]).error, /not both/);
});

test("scratchFiles: flags the names past agents used, in any folder", () => {
  const paths = [
    "web/src/zz_throwaway_a.test.ts",
    "crates/inlay-core/tests/scratch_dump.rs",
    "web/src/foo_probe.ts",
    "web/src/my_throwaway.ts",
    "web/src/ZZ_Upper.ts",
    "probe_x.js",
    "web/src/a.ts.orig",
  ];
  assert.deepEqual(scratchFiles(paths).map((f) => f.path), paths);
});

test("scratchFiles: leaves ordinary files alone, also those in a folder that only resembles the words", () => {
  const ok = [
    "web/src/app.ts",
    "mcp/src/link.js",
    "mcp/tests/relay.test.js",
    "docs/scratch/readme.md",
    "web/src/scratchpad.ts",
    "web/src/probeRelay.ts",
    "crates/inlay-core/src/zigzag.rs",
  ];
  assert.deepEqual(scratchFiles(ok), []);
});

test("every pattern has a reason, so the report can say why", () => {
  for (const p of SCRATCH_PATTERNS) assert.ok(p.re instanceof RegExp && p.why);
});

test("guardReport names each file", () => {
  assert.equal(guardReport([]), "No scratch files.");
  const text = guardReport(scratchFiles(["a/zz_x.ts", "b/scratch_y.rs"]));
  assert.match(text, /a\/zz_x\.ts/);
  assert.match(text, /b\/scratch_y\.rs/);
  assert.match(text, /\(2\)/);
});

test("stepsFor: quick is guard, MCP, page tests; full builds the wasm before the page's tests", () => {
  assert.deepEqual(stepsFor("guard").map((s) => s.name), ["scratch-file guard"]);
  assert.deepEqual(stepsFor("quick").map((s) => s.name), ["scratch-file guard", "MCP tests", "page tests"]);
  const full = stepsFor("full").map((s) => s.name);
  assert.deepEqual(full, ["scratch-file guard", "cargo test", "wasm build", "page tests", "page build", "MCP tests"]);
});

test("missingFor: says what to run when the page's dependencies or wasm are absent", () => {
  const page = stepsFor("quick")[2];
  assert.deepEqual(missingFor(page, { node_modules: true, wasm: true }), []);
  const both = missingFor(page, { node_modules: false, wasm: false });
  assert.equal(both.length, 2);
  assert.match(both[0], /npm ci/);
  assert.match(both[1], /npm run wasm/);
  assert.deepEqual(missingFor(stepsFor("quick")[1], { node_modules: false, wasm: false }), []);
});

test("summary: one line per step with its seconds, and a verdict", () => {
  const ok = summary([
    { name: "MCP tests", status: "passed", seconds: 3.04 },
    { name: "page tests", status: "passed", seconds: 12.5 },
  ]);
  assert.match(ok, /MCP tests\s+PASSED\s+3\.0s/);
  assert.match(ok, /All passed\./);
  const bad = summary([
    { name: "a", status: "failed", seconds: 1 },
    { name: "b", status: "skipped", seconds: 0, note: "web/node_modules is missing" },
  ]);
  assert.match(bad, /FAILED: a, b/);
  assert.match(bad, /SKIPPED/);
});
