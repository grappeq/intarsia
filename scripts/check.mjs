// One command for every check. `npm run check` (quick), `npm run check -- --full` (what CI
// runs), `npm run check -- --guard` (only the guards: scratch files and file sizes). See check-lib.mjs for the
// parts that are tested.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gitPaths, guardReport, isMeasured, measureFile, missingFor, parseArgs, readExceptions, scratchFiles, sizeFindings, sizeReport, staleWasmNote, stepsFor, summary } from "./check-lib.mjs";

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

// Says so when the page's core was built before the code in crates/ last changed.
function wasmNote() {
  try {
    const wasm = join(root, "web", "src", "wasm");
    const built = readdirSync(wasm).filter((f) => f.endsWith(".wasm")).map((f) => statSync(join(wasm, f)).mtimeMs);
    const sources = ["inlay-core", "inlay-wasm"].map((c) => newestIn(join(root, "crates", c, "src"))).filter((t) => t != null);
    return staleWasmNote(built.length ? Math.max(...built) : null, sources.length ? Math.max(...sources) : null);
  } catch {
    return null;
  }
}

function runCommand(step) {
  const res = spawnSync(step.cmd, { cwd: join(root, step.cwd), stdio: "inherit", shell: true });
  return res.status === 0;
}

function main() {
  const parsed = parseArgs(process.argv.slice(2));
  if (parsed.error) {
    console.error(parsed.error);
    return 2;
  }
  const have = { node_modules: existsSync(join(root, "web", "node_modules")), wasm: existsSync(join(root, "web", "src", "wasm")) };
  const results = [];
  for (const step of stepsFor(parsed.mode)) {
    console.log(`\n=== ${step.name} ===`);
    const lacks = missingFor(step, have);
    if (lacks.length) {
      lacks.forEach((l) => console.log(l));
      results.push({ name: step.name, status: "skipped", seconds: 0, note: lacks.join("; ") });
      continue;
    }
    const start = Date.now();
    const ok = step.guard === "scratch" ? runScratchGuard() : step.guard === "size" ? runSizeGuard() : runCommand(step);
    results.push({ name: step.name, status: ok ? "passed" : "failed", seconds: (Date.now() - start) / 1000 });
    // A wasm build makes the page's tests possible.
    if (step.name === "wasm build" && ok) have.wasm = existsSync(join(root, "web", "src", "wasm"));
  }
  console.log(summary(results));
  // In a full run the wasm was just built; in a quick one it is whatever is there.
  const note = parsed.mode === "quick" ? wasmNote() : null;
  if (note) console.log(`Note: ${note}`);
  return results.every((r) => r.status === "passed") ? 0 : 1;
}

process.exit(main());
