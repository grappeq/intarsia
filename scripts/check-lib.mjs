// The pure parts of scripts/check.mjs: argument parsing, the scratch-file guard's name
// matching and the summary's text. Nothing here runs a command or reads the disk.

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

// The steps of each mode, in order. `run` names the command: cwd is relative to the repo root.
export function stepsFor(mode) {
  const guard = { name: "scratch-file guard", guard: true };
  const mcp = { name: "MCP tests", cmd: "npm test", cwd: "." };
  const webTests = { name: "page tests", cmd: "npm test", cwd: "web", needs: ["node_modules", "wasm"] };
  if (mode === "guard") return [guard];
  if (mode === "quick") return [guard, mcp, webTests];
  return [
    guard,
    { name: "cargo test", cmd: "cargo test --workspace", cwd: "." },
    { name: "wasm build", cmd: "npm run wasm", cwd: "web", needs: ["node_modules"] },
    webTests,
    { name: "page build", cmd: "npm run build", cwd: "web", needs: ["node_modules", "wasm"] },
    mcp,
  ];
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

// The one summary at the end. `results`: [{ name, status: "passed" | "failed" | "skipped", seconds, note? }].
export function summary(results) {
  const width = Math.max(...results.map((r) => r.name.length));
  const lines = results.map((r) => {
    const secs = r.status === "skipped" ? "" : `${r.seconds.toFixed(1)}s`;
    const note = r.note ? `  ${r.note}` : "";
    return `  ${r.name.padEnd(width)}  ${r.status.toUpperCase().padEnd(7)} ${secs.padStart(7)}${note}`;
  });
  const bad = results.filter((r) => r.status !== "passed");
  const verdict = bad.length ? `FAILED: ${bad.map((r) => r.name).join(", ")}` : "All passed.";
  return ["", "Summary", ...lines, verdict].join("\n");
}
