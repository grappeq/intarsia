// One command for every check. `npm run check` (quick), `npm run check -- --full` (what CI
// runs), `npm run check -- --guard` (only the guards: scratch files and file sizes). See check-lib.mjs for the
// parts that are tested.

import { spawn, spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gitPaths, guardReport, isMeasured, lanesFor, measureFile, parseArgs, readExceptions, runLanes, scratchFiles, sizeFindings, sizeReport, staleWasmNote, summary, wasmUpToDate } from "./check-lib.mjs";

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
    const ok = step.guard === "scratch" ? runScratchGuard() : runSizeGuard();
    results.push({ name: step.name, status: ok ? "passed" : "failed", seconds: (Date.now() - start) / 1000 });
  }
  const ran = await runLanes(lanes, {
    run: runCommand,
    have: haveNow,
    upToDate: () => (wasmUpToDate(wasmTime(), inputsTime()) ? "built after crates/ last changed" : null),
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
