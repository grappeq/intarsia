import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { readFileSync, readdirSync } from "node:fs";
import {
  LINE_LIMIT, SCRATCH_PATTERNS, allowedSize, gitPaths, guardReport, isMeasured, isTestFile, makeExceptions, measureFile, missingFor,
  parseArgs, readExceptions, scratchFiles, sizeFindings, sizeReport, staleWasmNote, stepsFor, summary, lanesFor, runLanes, wasmUpToDate, inputsFingerprint,
} from "./check-lib.mjs";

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
  assert.deepEqual(stepsFor("guard").map((s) => s.name), ["scratch-file guard", "file-size guard", "outside-import guard", "doc-heads guard"]);
  assert.deepEqual(stepsFor("quick").map((s) => s.name), ["scratch-file guard", "file-size guard", "outside-import guard", "doc-heads guard", "MCP tests", "page tests"]);
  const full = stepsFor("full").map((s) => s.name);
  assert.deepEqual(full, ["scratch-file guard", "file-size guard", "outside-import guard", "doc-heads guard", "cargo test", "wasm build", "page tests", "page build", "MCP tests"]);
});

test("lanesFor: full has cargo test first, then the wasm-tests-build lane, then MCP; the guards come before", () => {
  const { before, lanes } = lanesFor("full");
  assert.deepEqual(before.map((s) => s.name), ["scratch-file guard", "file-size guard", "outside-import guard", "doc-heads guard"]);
  assert.deepEqual(lanes.map((l) => l.map((s) => s.name)), [["cargo test"], ["wasm build", "page tests", "page build"], ["MCP tests"]]);
  assert.equal(lanes[1][0].skipWhenUpToDate, true);
  assert.deepEqual(lanesFor("guard").lanes, []);
  assert.equal(lanesFor("quick").lanes.length, 1);
});

test("wasmUpToDate: only the wasm the check built, from the inputs as they are now; doubt builds", () => {
  const stamp = { inputs: "aa", wasm: "ww" };
  assert.equal(wasmUpToDate(stamp, { inputs: "aa", wasm: "ww" }), true);
  // An input changed, added or deleted since.
  assert.equal(wasmUpToDate(stamp, { inputs: "bb", wasm: "ww" }), false);
  // The wasm built again by hand, from who knows what.
  assert.equal(wasmUpToDate(stamp, { inputs: "aa", wasm: "xx" }), false);
  // No stamp, a broken one, or a tree that could not be read.
  for (const [s, n] of [[null, stamp], [stamp, null], [{}, stamp], [{ inputs: "aa" }, stamp], [{ inputs: "", wasm: "" }, { inputs: "", wasm: "" }], [{ inputs: 1, wasm: 2 }, { inputs: 1, wasm: 2 }], ["aa", stamp]]) {
    assert.equal(wasmUpToDate(s, n), false, JSON.stringify([s, n]));
  }
});

test("inputsFingerprint: the same files in any order are the same; a file changed, added, deleted or renamed is not", () => {
  const a = { path: "crates/inlay-core/src/lib.rs", hash: "1" };
  const b = { path: "Cargo.lock", hash: "2" };
  const base = inputsFingerprint([a, b]);
  assert.equal(inputsFingerprint([b, a]), base);
  assert.notEqual(inputsFingerprint([a, { ...b, hash: "3" }]), base);
  assert.notEqual(inputsFingerprint([a, b, { path: "vendor/x.rs", hash: "4" }]), base);
  assert.notEqual(inputsFingerprint([a]), base);
  assert.notEqual(inputsFingerprint([a, { ...b, path: "Cargo.toml" }]), base);
  // A name and a hash cannot run into one another.
  assert.notEqual(inputsFingerprint([{ path: "a", hash: "bc" }]), inputsFingerprint([{ path: "ab", hash: "c" }]));
});

test("runLanes: a runner that answers nothing, or not a plain yes, has failed the step", async () => {
  const answers = { none: undefined, empty: {}, truthy: { ok: "yes" }, yes: { ok: true } };
  const results = await runLanes([Object.keys(answers).map((name) => ({ name }))], { run: async (step) => answers[step.name], have: () => ({ node_modules: true, wasm: true }), upToDate: () => null });
  assert.deepEqual(results.map((r) => r.status), ["failed", "failed", "failed", "passed"]);
});

const gate = () => {
  let open;
  const promise = new Promise((r) => (open = r));
  return { promise, open };
};
const quiet = (extra = {}) => ({ have: () => ({ node_modules: true, wasm: true }), upToDate: () => null, ...extra });

test("runLanes: lanes run at the same time, a lane's steps in order, the first lane starts first", async () => {
  const log = [];
  const g = gate();
  const lanes = [[{ name: "a1" }, { name: "a2" }], [{ name: "b1" }], [{ name: "c1" }]];
  const run = async (step) => {
    log.push(`start ${step.name}`);
    if (step.name === "a1") await g.promise;
    log.push(`end ${step.name}`);
    return { ok: true, output: step.name };
  };
  const pending = runLanes(lanes, quiet({ run }));
  await new Promise((r) => setImmediate(r));
  // a1 is still open while b1 and c1 ran: the lanes overlap.
  assert.deepEqual(log.filter((l) => l.startsWith("start")), ["start a1", "start b1", "start c1"]);
  assert.ok(!log.includes("start a2"));
  g.open();
  const results = await pending;
  assert.ok(log.indexOf("end a1") < log.indexOf("start a2"));
  assert.deepEqual(results.map((r) => r.name), ["a1", "a2", "b1", "c1"]);
  assert.ok(results.every((r) => r.status === "passed"));
});

test("runLanes: a failure stops no lane, the later steps of its lane still run, and every failure is in the results", async () => {
  const lanes = [[{ name: "a1" }, { name: "a2" }], [{ name: "b1" }, { name: "b2" }]];
  const ran = [];
  const run = async (step) => {
    ran.push(step.name);
    return { ok: step.name !== "a1" && step.name !== "b2", output: `out ${step.name}` };
  };
  const results = await runLanes(lanes, quiet({ run }));
  assert.deepEqual([...ran].sort(), ["a1", "a2", "b1", "b2"]);
  assert.deepEqual(results.filter((r) => r.status === "failed").map((r) => r.name).sort(), ["a1", "b2"]);
  assert.equal(results.find((r) => r.name === "a1").output, "out a1");
});

test("runLanes: a step that throws is a failure; a missing need is skipped, read when the step starts", async () => {
  let wasm = false;
  const lanes = [[{ name: "build" }, { name: "tests", needs: ["wasm"] }], [{ name: "boom" }, { name: "needs node", needs: ["node_modules"] }]];
  const run = async (step) => {
    if (step.name === "boom") throw new Error("no shell");
    if (step.name === "build") wasm = true;
    return { ok: true, output: "" };
  };
  const have = () => ({ node_modules: false, wasm });
  const results = await runLanes(lanes, { run, have, upToDate: () => null });
  const by = Object.fromEntries(results.map((r) => [r.name, r]));
  assert.equal(by.tests.status, "passed");
  assert.equal(by.boom.status, "failed");
  assert.match(by.boom.output, /no shell/);
  assert.equal(by["needs node"].status, "skipped");
  assert.match(by["needs node"].note, /npm ci/);
  const text = summary(results);
  assert.match(text, /FAILED: boom, needs node/);
});

test("runLanes: a step with skipWhenUpToDate is left out with the note, and not run, when it is up to date", async () => {
  const ran = [];
  const run = async (step) => (ran.push(step.name), { ok: true, output: "" });
  const lanes = [[{ name: "wasm build", skipWhenUpToDate: true }, { name: "page tests" }]];
  let results = await runLanes(lanes, quiet({ run, upToDate: () => "built after crates/ last changed" }));
  assert.deepEqual(ran, ["page tests"]);
  assert.equal(results[0].status, "uptodate");
  results = await runLanes(lanes, quiet({ run, upToDate: () => null }));
  assert.equal(results[0].status, "passed");
});

test("runLanes: calls onStart and onEnd for each step", async () => {
  const events = [];
  await runLanes([[{ name: "x" }]], quiet({ run: async () => ({ ok: true, output: "o" }), onStart: (s) => events.push(`s ${s.name}`), onEnd: (s, r) => events.push(`e ${s.name} ${r.status}`) }));
  assert.deepEqual(events, ["s x", "e x passed"]);
});

test("missingFor: says what to run when the page's dependencies or wasm are absent", () => {
  const page = stepsFor("quick")[5];
  assert.deepEqual(missingFor(page, { node_modules: true, wasm: true }), []);
  const both = missingFor(page, { node_modules: false, wasm: false });
  assert.equal(both.length, 2);
  assert.match(both[0], /npm ci/);
  assert.match(both[1], /npm run wasm/);
  assert.deepEqual(missingFor(stepsFor("quick")[4], { node_modules: false, wasm: false }), []);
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

test("summary: an up-to-date step reads plainly and is no failure; the last line has the wall seconds", () => {
  const text = summary([
    { name: "wasm build", status: "uptodate", seconds: 0, note: "built after crates/ last changed" },
    { name: "page tests", status: "passed", seconds: 2 },
  ], 12.34);
  assert.match(text, /wasm build\s+UP TO DATE\s+built after crates\/ last changed/);
  assert.match(text, /All passed\./);
  assert.ok(text.endsWith("Whole check: 12.3s"));
  assert.ok(!summary([{ name: "a", status: "passed", seconds: 1 }]).includes("Whole check"));
});

// ---- The file-size guard ----

const lines = (n, from = 0) => Array.from({ length: n }, (_, i) => `line ${from + i}`).join("\n") + "\n";

test("measureFile: a Rust file with an inline test module counts code and tests apart", () => {
  const text = lines(10) + "#[cfg(test)]\nmod tests {\n    fn a() {}\n}\n";
  assert.deepEqual(measureFile("crates/x/src/a.rs", text), { code: 10, tests: 4 });
});

test("measureFile: blank lines between #[cfg(test)] and mod do not hide the module; pub mod counts too", () => {
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\n\n\nmod t {}\n"), { code: 3, tests: 4 });
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\npub(crate) mod t {}\n"), { code: 3, tests: 2 });
});

test("measureFile: another attribute between #[cfg(test)] and mod does not hide the module, and one before a function starts nothing", () => {
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\n#[allow(clippy::too_many_lines)]\n\nmod tests {\n}\n"), { code: 3, tests: 5 });
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\n#[allow(dead_code)]\nfn helper() {}\n"), { code: 6, tests: 0 });
});

test("measureFile: a comment between, or a space after #[cfg(test)], does not hide the module", () => {
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\n// the tests\nmod tests {\n}\n"), { code: 3, tests: 4 });
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]  \nmod tests {\n}\n"), { code: 3, tests: 3 });
});

test("readExceptions: a good list is read, and a broken one is told in plain words", () => {
  assert.deepEqual(readExceptions('{"a.rs":{"code":3000,"tests":2600}}'), { exceptions: { "a.rs": { code: 3000, tests: 2600 } } });
  assert.deepEqual(readExceptions("{}"), { exceptions: {} });
  assert.match(readExceptions("{ not json").error, /is not valid JSON/);
  assert.match(readExceptions("null").error, /must be an object/);
  assert.match(readExceptions("[]").error, /must be an object/);
  assert.match(readExceptions('{"a.rs":3000}').error, /the entry of a\.rs/);
  assert.match(readExceptions('{"a.rs":{"code":"abc"}}').error, /whole number of lines, not "abc"/);
  assert.match(readExceptions('{"a.rs":{"code":2600.5}}').error, /whole number/);
  assert.match(readExceptions('{"a.rs":{"cod":3000}}').error, /only "code" and "tests"/);
});

test("sizeFindings: a listed file that has shrunk but is still over the limit is asked to lower its number", () => {
  const { failures, notes } = sizeFindings([{ path: "a.rs", code: 2800, tests: 0 }], { "a.rs": { code: 3000 } });
  assert.deepEqual(failures, []);
  assert.equal(notes.length, 1);
  assert.match(notes[0], /down from 3000 to 2800 lines: lower it to 2800/);
  assert.deepEqual(sizeFindings([{ path: "a.rs", code: 3000, tests: 0 }], { "a.rs": { code: 3000 } }), { failures: [], notes: [] });
});

test("measureFile: no test module is all code", () => {
  assert.deepEqual(measureFile("crates/x/src/a.rs", lines(7)), { code: 7, tests: 0 });
  assert.deepEqual(measureFile("web/src/a.ts", lines(7)), { code: 7, tests: 0 });
});

test("measureFile: #[cfg(test)] on a function or an import does not start the tests", () => {
  const text = lines(5) + "#[cfg(test)]\nfn helper() {}\n" + lines(5) + "#[cfg(test)]\nuse a::b;\n" + lines(2) + "    #[cfg(test)]\n    mod indented {}\n";
  assert.deepEqual(measureFile("a.rs", text), { code: 5 + 2 + 5 + 2 + 2 + 2, tests: 0 });
});

test("measureFile: the first real test module starts the tests, even after a cfg(test) function", () => {
  const text = lines(2) + "#[cfg(test)]\nfn helper() {}\n" + lines(2) + "#[cfg(test)]\nmod tests {\n}\n";
  assert.deepEqual(measureFile("a.rs", text), { code: 6, tests: 3 });
});

test("measureFile: a file that is all tests counts as tests", () => {
  assert.deepEqual(measureFile("crates/x/src/build/tests/facing.rs", lines(9)), { code: 0, tests: 9 });
  assert.deepEqual(measureFile("crates/x/src/tests.rs", lines(9)), { code: 0, tests: 9 });
  assert.deepEqual(measureFile("web/src/a.test.ts", lines(9)), { code: 0, tests: 9 });
  assert.deepEqual(measureFile("scripts/check.test.js", lines(9)), { code: 0, tests: 9 });
  assert.equal(isTestFile("web/src/latests.ts"), false);
  assert.equal(isTestFile("web/src/contest.rs"), false);
});

test("measureFile: CRLF counts as LF, and a missing final newline adds nothing", () => {
  const lf = lines(12) + "#[cfg(test)]\nmod t {\n}\n";
  assert.deepEqual(measureFile("a.rs", lf.replace(/\n/g, "\r\n")), measureFile("a.rs", lf));
  assert.deepEqual(measureFile("a.ts", lines(5)), { code: 5, tests: 0 });
  assert.deepEqual(measureFile("a.ts", lines(5).trimEnd()), { code: 5, tests: 0 });
  assert.deepEqual(measureFile("a.ts", lines(5).replace(/\n/g, "\r\n").trimEnd()), { code: 5, tests: 0 });
  assert.deepEqual(measureFile("a.ts", ""), { code: 0, tests: 0 });
  assert.deepEqual(measureFile("a.rs", lines(3) + "#[cfg(test)]\r\nmod t {}"), { code: 3, tests: 2 });
});

test("isMeasured: sources under the five roots, not vendor, wasm, fixtures, data or other file types", () => {
  for (const p of ["crates/a/src/x.rs", "web/src/app.css", "web/src/a.tsx", "web/build/b.mjs", "mcp/src/a.js", "scripts/check.mjs", "crates/a/tests/x.rs"]) assert.equal(isMeasured(p), true, p);
  for (const p of ["vendor/a/x.rs", "crates/a/vendor/x.rs", "web/src/wasm/a.js", "web/node_modules/a.js", "crates/a/tests/fixtures/x.rs", "web/src/data/a.ts", "docs/a.js", "web/package-lock.json", "crates/a/src/x.json", "web/index.html", "mcp/package-lock.json"]) assert.equal(isMeasured(p), false, p);
});

const none = {};

test("sizeFindings: a file at the limit passes, one over it fails, for code and tests apart", () => {
  const ok = sizeFindings([{ path: "a.rs", code: LINE_LIMIT, tests: LINE_LIMIT }], none);
  assert.deepEqual(ok, { failures: [], notes: [] });
  const bad = sizeFindings([{ path: "a.rs", code: LINE_LIMIT + 1, tests: LINE_LIMIT + 1 }], none);
  assert.equal(bad.failures.length, 2);
  assert.match(bad.failures[0], /a\.rs: 2501 lines of code, over the limit of 2500: split it by concern into files of its own\./);
  assert.match(bad.failures[1], /2501 lines of tests.*move the tests to a file of their own beside the code/);
  assert.equal(sizeFindings([{ path: "a.rs", code: 10, tests: LINE_LIMIT + 1 }], none).failures.length, 1);
});

test("sizeFindings: a listed file passes at its size, at +5% rounded up, and fails one past it", () => {
  const listed = { "a.rs": { code: 3001, tests: 2600 } };
  assert.equal(allowedSize(3001), 3152);
  assert.equal(allowedSize(2600), 2730);
  assert.deepEqual(sizeFindings([{ path: "a.rs", code: 3001, tests: 2600 }], listed), { failures: [], notes: [] });
  assert.deepEqual(sizeFindings([{ path: "a.rs", code: 3152, tests: 2730 }], listed), { failures: [], notes: [] });
  const past = sizeFindings([{ path: "a.rs", code: 3153, tests: 2731 }], listed);
  assert.equal(past.failures.length, 2);
  assert.match(past.failures[0], /a\.rs: its code was already over the limit of 2500 and has grown from 3001 to 3153 lines/);
  assert.match(past.failures[1], /its tests was already over.*from 2600 to 2731.*move the tests/);
});

test("sizeFindings: a part not listed fails even when the other part of the file is", () => {
  const r = sizeFindings([{ path: "a.rs", code: 3000, tests: 2600 }], { "a.rs": { code: 3000 } });
  assert.equal(r.failures.length, 1);
  assert.match(r.failures[0], /2600 lines of tests, over the limit/);
});

test("sizeFindings: a listed file down to the limit or under is a note, not a failure; a missing one too", () => {
  const listed = { "a.rs": { code: 3000 }, "gone.rs": { tests: 4000 } };
  const r = sizeFindings([{ path: "a.rs", code: LINE_LIMIT, tests: 0 }], listed);
  assert.deepEqual(r.failures, []);
  assert.equal(r.notes.length, 2);
  assert.match(r.notes[0], /a\.rs: its code is down to 2500 lines.*take its code off the list/);
  assert.match(r.notes[1], /gone\.rs: on the list.*not there any more/);
});

test("sizeReport: failures with their notes, or one line when all is well", () => {
  assert.match(sizeReport({ failures: [], notes: [] }), /^No file over 2500 lines of code or of tests, beyond those listed\.$/);
  const text = sizeReport({ failures: ["a.rs: x"], notes: ["b.rs: y"] });
  assert.match(text, /Files too long \(1\):\n  a\.rs: x\nNotes \(1\):\n  b\.rs: y/);
  assert.doesNotMatch(text, /No file over/);
  assert.match(sizeReport({ failures: [], notes: ["b.rs: y"] }), /Notes \(1\)[\s\S]*No file over/);
});

test("makeExceptions: lists the parts over the limit, in path order", () => {
  const r = makeExceptions([
    { path: "z.rs", code: 2600, tests: 10 },
    { path: "b.rs", code: 5, tests: 2501 },
    { path: "ok.rs", code: 2500, tests: 2500 },
  ]);
  assert.deepEqual(r, { "b.rs": { tests: 2501 }, "z.rs": { code: 2600 } });
  assert.deepEqual(Object.keys(r), ["b.rs", "z.rs"]);
});

test("size-exceptions.json: every listed part is over the limit", () => {
  const listed = JSON.parse(readFileSync(new URL("./size-exceptions.json", import.meta.url), "utf8"));
  for (const [path, parts] of Object.entries(listed)) {
    for (const n of Object.values(parts)) assert.ok(n > LINE_LIMIT, path);
  }
});

// check.mjs itself: what the tests above do not load. A slip in it would otherwise show
// only when someone ran the check.
test("check.mjs: runs, refuses an unknown option with 2, and passes its guards on this tree", () => {
  const script = fileURLToPath(new URL("./check.mjs", import.meta.url));
  const bad = spawnSync(process.execPath, [script, "--nope"], { encoding: "utf8" });
  assert.equal(bad.status, 2, bad.stderr);
  assert.match(bad.stderr, /Unknown option: --nope/);
  const guard = spawnSync(process.execPath, [script, "--guard"], { encoding: "utf8" });
  assert.match(guard.stdout, /Summary[\s\S]*scratch-file guard[\s\S]*file-size guard[\s\S]*outside-import guard[\s\S]*doc-heads guard[\s\S]*Whole check:/);
  assert.equal(guard.status, /FAILED/.test(guard.stdout) ? 1 : 0, guard.stdout);
});

// .config/nextest.toml names tests by their functions. A test renamed would drop out of the
// list without a word, and be timed beside others on CI again.
test("nextest.toml: every test it names is a test function in crates/", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const named = [...readFileSync(`${root}.config/nextest.toml`, "utf8").matchAll(/test\(([a-z0-9_]+)\)/g)].map((m) => m[1]);
  assert.ok(named.length >= 4, `${named}`);
  const rust = readdirSync(`${root}crates`, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith(".rs"))
    .map((e) => readFileSync(`${e.parentPath}/${e.name}`, "utf8"))
    .join("\n");
  for (const name of named) assert.equal(rust.split(`fn ${name}()`).length - 1, 1, name);
});

test("runLanes: a failed step says when a test ran out of time, and says nothing of it for a wrong answer or a pass", async () => {
  const outputs = {
    late: { ok: false, output: "Error: Test timed out in 30000ms.\n" },
    hook: { ok: false, output: "Error: Hook timed out in 10000ms.\n" },
    wrong: { ok: false, output: "AssertionError: expected 1 to be 2\n" },
    named: { ok: true, output: "✓ says Test timed out in 30000ms.\n" },
  };
  const results = await runLanes([Object.keys(outputs).map((name) => ({ name }))], { run: async (step) => outputs[step.name], have: () => ({ node_modules: true, wasm: true }), upToDate: () => null });
  assert.deepEqual(results.map((r) => /ran out of time/.test(r.note ?? "")), [true, true, false, false]);
});
