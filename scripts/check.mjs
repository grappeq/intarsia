// One command for every check. `npm run check` (quick), `npm run check -- --full` (what CI
// runs), `npm run check -- --guard` (only the guards: scratch files, file sizes, imports from outside web/
// and the docs' heads and links). See check-lib.mjs for the parts that are tested.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gitPaths, guardReport, isMeasured, inputsFingerprint, lanesFor, measureFile, parseArgs, readExceptions, runLanes, scratchFiles, sizeFindings, sizeReport, staleWasmNote, summary, wasmUpToDate } from "./check-lib.mjs";
import { outsideImports, outsideReport } from "./outside-imports.mjs";
import { docFaults, headsReport } from "./doc-heads.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

// Tracked, plus untracked and not ignored. A tracked file that is deleted and not yet
// staged is still listed, so only what is on the disk counts. Null when git fails.
function listFiles() {
  const out = spawnSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (out.status !== 0) {
    console.log(`git ls-files failed: ${out.stderr || out.error}`);
    return null;
  }
  return gitPaths(out.stdout).filter((p) => existsSync(join(root, p)));
}

function runScratchGuard() {
  const paths = listFiles();
  if (!paths) return false;
  const found = scratchFiles(paths);
  console.log(guardReport(found));
  return found.length === 0;
}

function runSizeGuard() {
  const paths = listFiles();
  if (!paths) return false;
  const sizes = paths.filter(isMeasured).map((path) => ({ path, ...measureFile(path, readFileSync(join(root, path), "utf8")) }));
  const listPath = join(root, "scripts", "size-exceptions.json");
  if (!existsSync(listPath)) {
    console.log("scripts/size-exceptions.json is missing: the list of files known to be over the limit. Bring it back from git.");
    return false;
  }
  const { exceptions, error } = readExceptions(readFileSync(listPath, "utf8"));
  if (error) {
    console.log(error);
    return false;
  }
  const findings = sizeFindings(sizes, exceptions);
  console.log(sizeReport(findings));
  return findings.failures.length === 0;
}

function runOutsideGuard() {
  const paths = listFiles();
  if (!paths) return false;
  const result = outsideImports(paths, (path) => readFileSync(join(root, path), "utf8"));
  console.log(outsideReport(result));
  return !result.error && result.found.length === 0;
}

function runHeadsGuard() {
  const paths = listFiles();
  if (!paths) return false;
  const faults = docFaults(paths, (path) => readFileSync(join(root, path), "utf8"));
  console.log(headsReport(faults));
  return faults.length === 0;
}

const GUARDS = { scratch: runScratchGuard, size: runSizeGuard, outside: runOutsideGuard, heads: runHeadsGuard };

// The newest change time among the files under `dir`, or null when there are none.
function newestIn(dir) {
  let newest = null;
  for (const entry of readdirSync(dir, { withFileTypes: true, recursive: true })) {
    if (!entry.isFile()) continue;
    const time = statSync(join(entry.parentPath, entry.name)).mtimeMs;
    if (newest == null || time > newest) newest = time;
  }
  return newest;
}

// The newest change time of the inputs of the page's core: every file under crates/inlay-core,
// crates/inlay-wasm and vendor/, and the root Cargo.toml and Cargo.lock. Null on any doubt.
function inputsTime() {
  try {
    const times = ["crates/inlay-core", "crates/inlay-wasm", "vendor"].map((d) => newestIn(join(root, d)));
    for (const f of ["Cargo.toml", "Cargo.lock"]) times.push(statSync(join(root, f)).mtimeMs);
    const known = times.filter((t) => t != null);
    return known.length ? Math.max(...known) : null;
  } catch {
    return null;
  }
}

// The newest change time of a .wasm file in web/src/wasm, or null when there is none.
function wasmTime() {
  try {
    const wasm = join(root, "web", "src", "wasm");
    const built = readdirSync(wasm).filter((f) => f.endsWith(".wasm")).map((f) => statSync(join(wasm, f)).mtimeMs);
    return built.length ? Math.max(...built) : null;
  } catch {
    return null;
  }
}

const hashOf = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");
const wasmDir = join(root, "web", "src", "wasm");
// Left beside the wasm by a full check that built it: see wasmUpToDate. The folder is ignored by git.
const stampPath = join(wasmDir, ".built-from.json");

// The inputs of the page's core and the wasm as they are now: { inputs, wasm }, or null on
// any doubt (a folder that cannot be read, no wasm, more than one).
function wasmNow() {
  try {
    const entries = [];
    for (const dir of ["crates/inlay-core", "crates/inlay-wasm", "vendor"]) {
      for (const entry of readdirSync(join(root, dir), { withFileTypes: true, recursive: true })) {
        if (!entry.isFile()) continue;
        const full = join(entry.parentPath, entry.name);
        entries.push({ path: full.slice(root.length).replaceAll("\\", "/"), hash: hashOf(full) });
      }
    }
    for (const f of ["Cargo.toml", "Cargo.lock"]) entries.push({ path: f, hash: hashOf(join(root, f)) });
    const built = readdirSync(wasmDir).filter((f) => f.endsWith(".wasm"));
    if (built.length !== 1) return null;
    return { inputs: inputsFingerprint(entries), wasm: hashOf(join(wasmDir, built[0])) };
  } catch {
    return null;
  }
}

function readStamp() {
  try {
    return JSON.parse(readFileSync(stampPath, "utf8"));
  } catch {
    return null;
  }
}

// Says so when the page's core was built before its inputs last changed.
function wasmNote() {
  return staleWasmNote(wasmTime(), inputsTime());
}

// Runs a step's command with stdout and stderr together, in the order they come. Resolves
// with { ok, output } when it ends; the output is not printed here.
function runCommand(step) {
  return new Promise((resolve) => {
    const chunks = [];
    const child = spawn(step.cmd, { cwd: join(root, step.cwd), shell: true, stdio: ["ignore", "pipe", "pipe"] });
    child.stdout.on("data", (c) => chunks.push(c));
    child.stderr.on("data", (c) => chunks.push(c));
    child.on("error", (e) => resolve({ ok: false, output: `${Buffer.concat(chunks).toString("utf8")}${e.message}\n` }));
    child.on("close", (code) => resolve({ ok: code === 0, output: Buffer.concat(chunks).toString("utf8") }));
  });
}

const haveNow = () => ({ node_modules: existsSync(join(root, "web", "node_modules")), wasm: existsSync(join(root, "web", "src", "wasm")) });

async function main() {
  const parsed = parseArgs(process.argv.slice(2));
  if (parsed.error) {
    console.error(parsed.error);
    return 2;
  }
  const wallStart = Date.now();
  const { before, lanes } = lanesFor(parsed.mode);
  const results = [];
  for (const step of before) {
    console.log(`\n=== ${step.name} ===`);
    const start = Date.now();
    const ok = GUARDS[step.guard]();
    results.push({ name: step.name, status: ok ? "passed" : "failed", seconds: (Date.now() - start) / 1000 });
  }
  // The inputs as they were before the wasm build began: what the stamp says it was built from.
  let builtFrom = null;
  const ran = await runLanes(lanes, {
    run: async (step) => {
      if (!step.skipWhenUpToDate) return runCommand(step);
      // No stamp while it builds, or after it failed: an old one must not vouch for a new wasm.
      rmSync(stampPath, { force: true });
      const res = await runCommand(step);
      const after = res.ok ? wasmNow() : null;
      if (builtFrom && after) writeFileSync(stampPath, JSON.stringify({ inputs: builtFrom.inputs, wasm: after.wasm }));
      return res;
    },
    have: haveNow,
    upToDate: () => {
      builtFrom = wasmNow();
      return wasmUpToDate(readStamp(), builtFrom) ? "built from crates/ as it is" : null;
    },
    onStart: (step) => console.log(`start  ${step.name}`),
    onEnd: (step, r) => {
      console.log(`\n=== ${step.name} ===`);
      if (r.output) console.log(r.output.replace(/\n$/, ""));
      const secs = r.status === "skipped" || r.status === "uptodate" ? "" : ` in ${r.seconds.toFixed(1)}s`;
      console.log(`end    ${step.name}: ${r.status === "uptodate" ? "UP TO DATE" : r.status.toUpperCase()}${secs}`);
    },
  });
  results.push(...ran);
  console.log(summary(results, (Date.now() - wallStart) / 1000));
  // In a full run the wasm was just built or is up to date; in a quick one it is whatever is there.
  const note = parsed.mode === "quick" ? wasmNote() : null;
  if (note) console.log(`Note: ${note}`);
  return results.every((r) => r.status === "passed" || r.status === "uptodate") ? 0 : 1;
}

process.exit(await main());
