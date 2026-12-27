// The pure parts of scripts/check.mjs: argument parsing, the scratch-file guard's name
// matching and the summary's text. Nothing here runs a command or reads the disk.

import { createHash } from "node:crypto";

// The names of scratch work that past sessions left in the tree. One list: add a pattern
// here and the guard, CI and the tests all follow. Each is matched, in lower case, on the
// file's own name and on the name of each folder it lies in. The list is a net for the
// names seen so far, not a proof: a scratch file under another name passes.
export const SCRATCH_PATTERNS = [
  { re: /^zz_/, why: "a name starts with zz_" },
  { re: /^scratch_/, why: "a name starts with scratch_" },
  { re: /throwaway/, why: "a name contains throwaway" },
  { re: /_probe/, why: "a name contains _probe" },
  { re: /^probe[_.-]/, why: "a name starts with probe" },
  { re: /\.(orig|rej|bak|swp)$/, why: "left by a merge, a patch or an editor" },
];

// The paths in what `git ls-files -z` prints: one after another, each ended by a NUL. With
// -z git writes a name as it is; without it, a name with a letter outside ASCII comes in
// quotes with its bytes as numbers, and no pattern below finds it. Nothing is trimmed: a
// name may begin or end with a space.
export function gitPaths(stdout) {
  return stdout.split("\0").filter((p) => p !== "");
}

// What to say when the page's core may be older than the code it was built from: both are
// times in milliseconds, the wasm's and the newest file's under crates/.
export function staleWasmNote(wasmTime, cratesTime) {
  if (wasmTime == null || cratesTime == null || wasmTime >= cratesTime) return null;
  return "web/src/wasm is older than a file in crates/: the page's tests ran on the old core. Run `npm run wasm` in web/, or `npm run check -- --full`.";
}

// The files among `paths` (as git lists them, with forward slashes) that look like scratch work.
export function scratchFiles(paths) {
  const found = [];
  for (const path of paths) {
    // The file's own name and each folder above it: a scratch folder holds scratch work.
    const names = path.toLowerCase().split("/");
    const hit = SCRATCH_PATTERNS.find((p) => names.some((name) => p.re.test(name)));
    if (hit) found.push({ path, why: hit.why });
  }
  return found;
}

// "--full" and "--guard" are the only options; anything else is an error.
export function parseArgs(argv) {
  const mode = { full: false, guard: false };
  const unknown = [];
  for (const arg of argv) {
    if (arg === "--full") mode.full = true;
    else if (arg === "--guard") mode.guard = true;
    else unknown.push(arg);
  }
  if (unknown.length) return { error: `Unknown option: ${unknown.join(" ")}. Use --full, --guard, or none.` };
  if (mode.full && mode.guard) return { error: "Use either --full or --guard, not both." };
  return { mode: mode.guard ? "guard" : mode.full ? "full" : "quick" };
}

// The steps of each mode as they run: `before` one after another, in this process, then
// `lanes`, which run side by side, each lane's steps in order. `cmd` is the command: cwd is
// relative to the repo root. Lane A (cargo test) comes first: it takes cargo's build-folder
// lock before the wasm build of lane B, which then builds while the tests run.
export function lanesFor(mode) {
  const guard = { name: "scratch-file guard", guard: "scratch" };
  const size = { name: "file-size guard", guard: "size" };
  const outside = { name: "outside-import guard", guard: "outside" };
  const heads = { name: "doc-heads guard", guard: "heads" };
  const mcp = { name: "MCP tests", cmd: "npm test", cwd: "." };
  const webTests = { name: "page tests", cmd: "npm test", cwd: "web", needs: ["node_modules", "wasm"] };
  if (mode === "guard") return { before: [guard, size, outside, heads], lanes: [] };
  if (mode === "quick") return { before: [guard, size, outside, heads], lanes: [[mcp, webTests]] };
  return {
    before: [guard, size, outside, heads],
    lanes: [
      [{ name: "cargo test", cmd: "cargo test --workspace", cwd: "." }],
      [
        { name: "wasm build", cmd: "npm run wasm", cwd: "web", needs: ["node_modules"], skipWhenUpToDate: true },
        webTests,
        { name: "page build", cmd: "npm run build", cwd: "web", needs: ["node_modules", "wasm"] },
      ],
      [mcp],
    ],
  };
}

// Every step of a mode in one list, the guards and then each lane's steps.
export function stepsFor(mode) {
  const { before, lanes } = lanesFor(mode);
  return [...before, ...lanes.flat()];
}

// One line for everything the page's core is built from. `entries`: [{ path, hash }], a
// file each, in any order. A file added, taken away, renamed or changed gives another line.
export function inputsFingerprint(entries) {
  const sum = createHash("sha256");
  for (const e of [...entries].sort((a, b) => (a.path < b.path ? -1 : a.path > b.path ? 1 : 0))) sum.update(`${e.path}\0${e.hash}\n`);
  return sum.digest("hex");
}

// Whether the page's core is the one the full check last built from the inputs as they are
// now. `stamp` is what that build left beside the wasm: { inputs, wasm }, the fingerprint
// of the inputs taken before it began and the hash of the .wasm it made. `now` is the same
// of the tree as it is. File times are not asked: a file deleted, a branch switched, a file
// changed while the build ran or a wasm built by hand all leave times that look right.
// Anything missing or unlike is doubt, and doubt means build.
export function wasmUpToDate(stamp, now) {
  const text = (v) => typeof v === "string" && v !== "";
  if (!stamp || !now || !text(stamp.inputs) || !text(stamp.wasm) || !text(now.inputs) || !text(now.wasm)) return false;
  return stamp.inputs === now.inputs && stamp.wasm === now.wasm;
}

// What to say of a failed step whose output says a test or a hook ran out of its time: on a busy machine a sound one can, so
// it is told apart from a test that found something wrong. Null when none did. The words are vitest's own.
export function timedOutNote(output) {
  return /\b(Test|Hook) timed out in \d+ms/.test(output) ? "a test ran out of time (see above): a busy machine, or a test that is stuck" : null;
}

// Runs the lanes at the same time, each lane's steps one after another, and returns the
// results in the order of the lanes. A step that fails or is skipped does not stop its
// lane or the others. `deps`:
//   run(step)        -> Promise<{ ok, output? }>; called as soon as the step starts
//   have()           -> { node_modules, wasm }, read when a step is about to start
//   upToDate(step)   -> a note when the step need not run, else null (only asked of steps
//                       with skipWhenUpToDate)
//   onStart(step), onEnd(step, result)   -> progress, optional
// A result is { name, status: "passed" | "failed" | "skipped" | "uptodate", seconds, output, note? }.
export async function runLanes(lanes, deps) {
  const runOne = async (step) => {
    deps.onStart?.(step);
    const start = Date.now();
    let result;
    const lacks = missingFor(step, deps.have());
    let note = null;
    if (lacks.length) {
      result = { name: step.name, status: "skipped", seconds: 0, output: lacks.join("\n"), note: lacks.join("; ") };
    } else if (step.skipWhenUpToDate && (note = deps.upToDate(step))) {
      result = { name: step.name, status: "uptodate", seconds: 0, output: "", note };
    } else {
      let res;
      try {
        res = await deps.run(step);
      } catch (e) {
        res = { ok: false, output: `${e?.message ?? e}` };
      }
      // Only a plain yes passes: a runner that answers nothing has not shown the step sound.
      result = { name: step.name, status: res?.ok === true ? "passed" : "failed", seconds: (Date.now() - start) / 1000, output: res?.output ?? "" };
      const late = result.status === "failed" ? timedOutNote(result.output) : null;
      if (late) result.note = late;
    }
    deps.onEnd?.(step, result);
    return result;
  };
  // Started in order, and a lane's first step is called before the next lane begins.
  const done = lanes.map(async (lane) => {
    const results = [];
    for (const step of lane) results.push(await runOne(step));
    return results;
  });
  return (await Promise.all(done)).flat();
}

// What a step lacks, in plain words, from what is in the tree: `have` is { node_modules, wasm }.
export function missingFor(step, have) {
  const lacks = [];
  if (step.needs?.includes("node_modules") && !have.node_modules) {
    lacks.push("web/node_modules is missing: run `npm ci` in web/");
  }
  if (step.needs?.includes("wasm") && !have.wasm) {
    lacks.push("web/src/wasm is missing: run `npm run wasm` in web/ (needs wasm-pack)");
  }
  return lacks;
}

// The text for a failed guard: each file, then what to do.
export function guardReport(found) {
  if (!found.length) return "No scratch files.";
  const lines = found.map((f) => `  ${f.path}  (${f.why})`);
  return [`Scratch files in the tree (${found.length}):`, ...lines, "Delete them, or rename them if they are meant to stay."].join("\n");
}

// The one summary at the end. `results`: [{ name, status: "passed" | "failed" | "skipped" |
// "uptodate", seconds, note? }]. "uptodate" is a step left out because its work was done,
// and is not a failure; a step skipped for a lack is. `wallSeconds`, when given, ends it.
export function summary(results, wallSeconds) {
  const width = Math.max(...results.map((r) => r.name.length));
  const label = (r) => (r.status === "uptodate" ? "UP TO DATE" : r.status.toUpperCase());
  const lines = results.map((r) => {
    const secs = r.status === "skipped" || r.status === "uptodate" ? "" : `${r.seconds.toFixed(1)}s`;
    const note = r.note ? `  ${r.note}` : "";
    return `  ${r.name.padEnd(width)}  ${label(r).padEnd(10)} ${secs.padStart(7)}${note}`;
  });
  const bad = results.filter((r) => r.status !== "passed" && r.status !== "uptodate");
  const verdict = bad.length ? `FAILED: ${bad.map((r) => r.name).join(", ")}` : "All passed.";
  const out = ["", "Summary", ...lines, verdict];
  if (wallSeconds != null) out.push(`Whole check: ${wallSeconds.toFixed(1)}s`);
  return out.join("\n");
}

// ---- The file-size guard -------------------------------------------------------------
// No source file may grow into one nobody can read. One limit, for a file's code and, apart,
// for a file's tests. Files over it when the guard began are in size-exceptions.json with the
// size each had then: they may grow by 5% and no more, and the guard asks for them to be
// taken off the list once they are down to the limit.

export const LINE_LIMIT = 2500;
export const GROWTH_ALLOWED = 0.05;

const MEASURED_EXT = /\.(rs|ts|tsx|js|mjs|css)$/;
const MEASURED_ROOTS = ["crates/", "web/src/", "web/build/", "mcp/", "scripts/"];
// Not ours, generated, fetched, or data: a folder of any of these names, or the page's wasm.
const SKIPPED_FOLDERS = new Set(["vendor", "node_modules", "fixtures", "fixture", "testdata", "data", "pkg", "dist", "target"]);

// Whether the guard measures the file at `path` (as git lists it, with forward slashes).
export function isMeasured(path) {
  if (!MEASURED_EXT.test(path) || !MEASURED_ROOTS.some((r) => path.startsWith(r))) return false;
  if (path.startsWith("web/src/wasm/")) return false;
  return !path.split("/").slice(0, -1).some((d) => SKIPPED_FOLDERS.has(d));
}

// Whether the whole file is tests: under a tests/ folder, or named *.test.* or tests.rs.
export function isTestFile(path) {
  const parts = path.split("/");
  const name = parts[parts.length - 1];
  return parts.slice(0, -1).includes("tests") || /\.test\.(ts|tsx|js|mjs)$/.test(name) || name === "tests.rs";
}

// A file's lines, whatever its line endings: a final newline does not make one more.
export function splitLines(text) {
  if (text === "") return [];
  const lines = text.split("\n").map((l) => (l.endsWith("\r") ? l.slice(0, -1) : l));
  if (lines[lines.length - 1] === "") lines.pop();
  return lines;
}

// { code, tests } line counts of a file. In a Rust file the tests start at the first line
// that is exactly `#[cfg(test)]` at column 0 and is followed, past blank lines and other
// attributes, by a `mod` line; `#[cfg(test)]` on a function or an import does not start
// them. Code that follows the test module is counted with the tests.
export function measureFile(path, text) {
  const lines = splitLines(text);
  if (isTestFile(path)) return { code: 0, tests: lines.length };
  if (path.endsWith(".rs")) {
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].trimEnd() !== "#[cfg(test)]") continue;
      let j = i + 1;
      // Past blank lines, comments and further attributes, as `#[allow(...)]` between the two.
      while (j < lines.length && (lines[j].trim() === "" || /^\s*(#\[.*\]|\/\/.*)\s*$/.test(lines[j]))) j++;
      if (j < lines.length && /^\s*(pub(\([^)]*\))?\s+)?mod\s/.test(lines[j])) return { code: i, tests: lines.length - i };
    }
  }
  return { code: lines.length, tests: 0 };
}

const WHAT_TO_DO = {
  code: "split it by concern into files of its own",
  tests: "move the tests to a file of their own beside the code",
};

// The list of exceptions from the text of size-exceptions.json: { exceptions }, or { error }
// in plain words when the text is not a list of files with whole numbers for code and tests.
export function readExceptions(text) {
  const where = "scripts/size-exceptions.json";
  let data;
  try {
    data = JSON.parse(text);
  } catch (e) {
    return { error: `${where} is not valid JSON (${e.message}). It holds { "path": { "code": lines, "tests": lines } }.` };
  }
  if (data === null || typeof data !== "object" || Array.isArray(data)) {
    return { error: `${where} must be an object of { "path": { "code": lines, "tests": lines } }.` };
  }
  for (const [path, entry] of Object.entries(data)) {
    if (entry === null || typeof entry !== "object" || Array.isArray(entry)) return { error: `${where}: the entry of ${path} must be { "code": lines, "tests": lines }.` };
    for (const [part, n] of Object.entries(entry)) {
      if (part !== "code" && part !== "tests") return { error: `${where}: ${path} has "${part}"; only "code" and "tests" are known.` };
      if (!Number.isInteger(n) || n <= 0) return { error: `${where}: the ${part} of ${path} must be a whole number of lines, not ${JSON.stringify(n)}.` };
    }
  }
  return { exceptions: data };
}

// The most a listed size may reach: the listed size plus 5%, rounded up.
export function allowedSize(listed) {
  return Math.ceil(listed * (1 + GROWTH_ALLOWED));
}

// Judges the sizes. `sizes`: [{ path, code, tests }] of the files measured; `exceptions`:
// { path: { code?, tests? } } the sizes each had when listed. Returns { failures, notes }.
export function sizeFindings(sizes, exceptions) {
  const failures = [];
  const notes = [];
  const seen = new Set();
  for (const f of sizes) {
    seen.add(f.path);
    const listed = exceptions[f.path] ?? {};
    for (const part of ["code", "tests"]) {
      const n = f[part];
      const was = listed[part];
      if (was != null && n <= LINE_LIMIT) {
        notes.push(`${f.path}: its ${part} is down to ${n} lines, at or under ${LINE_LIMIT}: take its ${part} off the list in scripts/size-exceptions.json.`);
      } else if (n > LINE_LIMIT && was == null) {
        failures.push(`${f.path}: ${n} lines of ${part}, over the limit of ${LINE_LIMIT}: ${WHAT_TO_DO[part]}.`);
      } else if (n > LINE_LIMIT && n > allowedSize(was)) {
        failures.push(`${f.path}: its ${part} was already over the limit of ${LINE_LIMIT} and has grown from ${was} to ${n} lines (at most ${allowedSize(was)} is allowed): ${WHAT_TO_DO[part]}.`);
      } else if (n > LINE_LIMIT && n < was) {
        // The list only goes down: a file that has shrunk must not be free to grow back.
        notes.push(`${f.path}: its ${part} is down from ${was} to ${n} lines: lower it to ${n} in scripts/size-exceptions.json.`);
      }
    }
  }
  for (const path of Object.keys(exceptions)) {
    if (!seen.has(path)) notes.push(`${path}: on the list in scripts/size-exceptions.json but not there any more: take it off the list.`);
  }
  return { failures, notes };
}

// The text for the file-size guard: the failures, then the notes, or one line when all is well.
export function sizeReport({ failures, notes }) {
  const lines = [];
  if (failures.length) lines.push(`Files too long (${failures.length}):`, ...failures.map((f) => `  ${f}`));
  if (notes.length) lines.push(`Notes (${notes.length}):`, ...notes.map((n) => `  ${n}`));
  if (!failures.length) lines.push(`No file over ${LINE_LIMIT} lines of code or of tests, beyond those listed.`);
  return lines.join("\n");
}

// The list of exceptions for the tree as it is: every part over the limit, with its size.
export function makeExceptions(sizes) {
  const out = {};
  for (const f of [...sizes].sort((a, b) => (a.path < b.path ? -1 : 1))) {
    const entry = {};
    if (f.code > LINE_LIMIT) entry.code = f.code;
    if (f.tests > LINE_LIMIT) entry.tests = f.tests;
    if (Object.keys(entry).length) out[f.path] = entry;
  }
  return out;
}
