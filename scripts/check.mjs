// One command for every check. `npm run check` (quick), `npm run check -- --full` (what CI
// runs), `npm run check -- --guard` (only the scratch-file guard). See check-lib.mjs for the
// parts that are tested.

import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, statSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gitPaths, guardReport, missingFor, parseArgs, scratchFiles, staleWasmNote, stepsFor, summary } from "./check-lib.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

function runGuard() {
  // Tracked, plus untracked and not ignored. A tracked file that is deleted and not yet
  // staged is still listed, so only what is on the disk counts.
  const out = spawnSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (out.status !== 0) {
    console.log(`git ls-files failed: ${out.stderr || out.error}`);
    return false;
  }
  const found = scratchFiles(gitPaths(out.stdout).filter((p) => existsSync(join(root, p))));
  console.log(guardReport(found));
  return found.length === 0;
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
    const ok = step.guard ? runGuard() : runCommand(step);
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
