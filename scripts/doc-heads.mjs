// The guard of the list on top of each plan (its "head": see "A head, exactly" in
// docs/design/docs-structure-proposal.md) and of the links between the docs, and
// `npm run roadmap`, which writes each head's count and the roadmap's table of the plans.
// The roadmap's own rules are in doc-roadmap.mjs. The checks run no command and take the
// files through `read`; only the run as a script, at the end, touches git and the disk.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, posix, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gitPaths } from "./check-lib.mjs";
import { ROADMAP, docItems, fenceFaults, idFaults, nextId, numberItems, tableFaults, tableKept, withTable } from "./doc-roadmap.mjs";

// False while the heads are put on the plans one by one: a file with no head is passed over.
export const EVERY_PLAN_NEEDS_A_HEAD = false;

const OPEN_STATES = ["to decide", "to build", "building", "waits for the owner", "later"];
const COUNT = /^(\d+) of (\d+) done$/;
const BOXED = /^- \[[ x]\] /;

export const isPlan = (path) => path.startsWith("docs/design/") && path.endsWith(".md") && !path.includes("/mockups/");

const linesOf = (text) => text.replace(/^\uFEFF/, "").split(/\r?\n/);
const blank = (line) => line === undefined || line.trim() === "";
// Whether `YYYY-MM-DD` is a day there is.
const isDay = (text) => {
  const day = new Date(`${text}T00:00:00Z`);
  return !Number.isNaN(day.getTime()) && day.toISOString().startsWith(text);
};

// The head of a plan's text, or null when it has none: { at, first, list, stray }, with `at`
// the index of the `Plan of` line, `list` the list's lines as { text, line }, empty when no
// list follows after one empty line, and `stray` the line of a boxed line that stands after
// the list's end, or null. `line` counts from 1.
export function readHead(text) {
  const lines = linesOf(text);
  const title = lines.findIndex((l) => l.startsWith("# "));
  if (title < 0) return null;
  let at = title + 1;
  while (at < lines.length && blank(lines[at])) at++;
  if (!lines[at]?.startsWith("Plan of")) return null;
  const list = [];
  let stray = null;
  if (at + 1 < lines.length && blank(lines[at + 1]) && lines[at + 2]?.startsWith("- ")) {
    let i = at + 2;
    for (; i < lines.length && !blank(lines[i]); i++) list.push({ text: lines[i], line: i + 1 });
    // A boxed line after empty lines is an item cut off from its list, not the plan's prose.
    while (i < lines.length && blank(lines[i])) i++;
    if (i < lines.length && BOXED.test(lines[i])) stray = i + 1;
  }
  return { at, first: lines[at].trimEnd(), list, stray };
}

// What the list holds, or null when there is none or a line of it has no box, so that
// there is nothing to count.
function countOf({ list, stray }) {
  if (stray || !list.length || !list.every((l) => BOXED.test(l.text))) return null;
  return { done: list.filter((l) => l.text.startsWith("- [x] ")).length, all: list.length };
}

// What is wrong with the first line of a head.
function firstLineFaults(head) {
  const faults = [];
  const parts = head.first.split(" · ");
  const date = parts[0].match(/^Plan of (\d{4}-\d{2}-\d{2})$/);
  if (!date || !isDay(date[1])) faults.push('the head\'s first line needs a date after "Plan of", as in "Plan of 2026-12-25"');
  const said = parts.length > 1 ? parts.at(-1).match(COUNT) : null;
  if (!said) faults.push('the head\'s first line must end in " · N of M done"');
  const count = countOf(head);
  if (said && count && (Number(said[1]) !== count.done || Number(said[2]) !== count.all)) {
    faults.push(`the head says ${said[1]} of ${said[2]} done, and its list holds ${count.done} of ${count.all}: run \`npm run roadmap\``);
  }
  return faults;
}

// What is wrong with one line of the list, or null.
function itemFault(text) {
  const item = text.trimEnd().match(/^- \[( |x)\] (?:W\d+|W\?) (.+)$/);
  if (!item) return 'a line of the list is "- [ ] " or "- [x] ", then W and a number or "W?", then what it is, " · " and how it stands';
  const [, box, rest] = item;
  if (box === "x") {
    const end = rest.match(/^.+? · (?:(\d{4}-\d{2}-\d{2}) · (?:[0-9a-fA-F]{7,40}|PR \d+)|dropped)$/);
    if (end && (!end[1] || isDay(end[1]))) return null;
    return 'a ticked line ends in " · date · commit" (or "PR 12" for the commit), or in " · dropped"';
  }
  const parts = rest.split(" · ");
  const state = parts.at(-1);
  if (parts.length > 1 && OPEN_STATES.some((s) => state === s || state.startsWith(`${s},`))) return null;
  return `an open line ends in " · " and one of: ${OPEN_STATES.join(", ")} (more words only after a comma)`;
}

// The item lines of the plans' heads, by path, then line: { path, line, id }.
function headItems(paths, read) {
  const items = [];
  for (const path of paths.filter(isPlan).sort()) {
    for (const { text, line } of readHead(read(path))?.list ?? []) {
      // The line's own id, the one after the box: an id named further on is no second use.
      const own = text.match(/^- \[[ x]\] W(\d+|\?)(?= |$)/);
      if (own) items.push({ path, line, id: own[1] });
    }
  }
  return items;
}

// Every item line there is. Without a "Next id" the roadmap is not of the form yet, and
// only the plans' heads are read.
function allItems(paths, read) {
  const heads = headItems(paths, read);
  return nextId(paths, read) === null ? heads : [...heads, ...docItems(paths, read)];
}

// Every fault in the plans' heads and in the ids: [{ path, line, what }].
export function headFaults(paths, read, { needHeads = EVERY_PLAN_NEEDS_A_HEAD } = {}) {
  const faults = [];
  for (const path of paths.filter(isPlan)) {
    const add = (line, what) => faults.push({ path, line, what });
    const head = readHead(read(path));
    if (!head) {
      if (needHeads) add(1, 'the plan has no head: the first line after its title begins with "Plan of"');
      continue;
    }
    for (const what of firstLineFaults(head)) add(head.at + 1, what);
    if (!head.list.length) add(head.at + 1, "no list of items follows the head's first line after one empty line");
    if (head.stray) add(head.stray, "a line of the list stands after an empty line: the list ends at its first empty line");
    for (const { text, line } of head.list) {
      const what = itemFault(text);
      if (what) add(line, what);
    }
  }
  const next = nextId(paths, read);
  if (next !== null) faults.push(...fenceFaults(paths, read));
  return [...faults, ...idFaults(allItems(paths, read), next)];
}

// The day of a head's first line, or null.
const dayOf = (head) => {
  const date = head.first.split(" · ")[0].match(/^Plan of (\d{4}-\d{2}-\d{2})$/);
  return date && isDay(date[1]) ? date[1] : null;
};

// A line's words as the table takes them: a link is its text alone, since its path is
// from the plan's folder. What stands between backticks stays.
const unlinked = (text) =>
  text.replace(/((`+)[\s\S]*?\2)|!?\[((?:[^[\]]|\[[^\]]*\])*)\]\(\s*(?:<[^>]*>|(?:[^()\s]|\([^()\s]*\))+)(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)/g, (_, code, ticks, words) => code ?? words);

// What the table says comes next for a plan with this list.
function nextOf(list) {
  const open = list
    .filter((l) => l.text.startsWith("- [ ] "))
    .map((l) => {
      const parts = l.text.trimEnd().slice("- [ ] ".length).split(" · ");
      const state = parts.pop();
      return { text: unlinked(parts.join(" · ")).replace(/\s*\(was [^()]*\)$/, ""), state };
    });
  const first = open.find((l) => !l.state.startsWith("later"));
  if (first) return `${first.text}, ${first.state}`;
  if (open.length) return `later: ${open.length} ${open.length === 1 ? "line" : "lines"}`;
  return "all done";
}

// The rows of the roadmap's table, newest plan first, then by path, or null while a head
// cannot be read, so that no row is written from half a list.
export function planRows(paths, read) {
  const rows = [];
  for (const path of paths.filter(isPlan)) {
    const text = read(path);
    const head = readHead(text);
    if (!head) continue;
    const count = countOf(head);
    const date = dayOf(head);
    if (!count || !date || head.list.some((l) => itemFault(l.text))) return null;
    const title = linesOf(text).find((l) => l.startsWith("# ")).slice(2).trim();
    rows.push({ path, title, date, ...count, next: nextOf(head.list) });
  }
  const order = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
  return rows.sort((a, b) => order(b.date, a.date) || order(a.path, b.path));
}

// The link targets of a markdown text, with their lines. What stands in a code block or
// between backticks is an example, not a link.
function linkTargets(text) {
  const found = [];
  let fence = null;
  linesOf(text).forEach((raw, i) => {
    const mark = raw.match(/^\s*(`{3,}|~{3,})(.*)$/);
    if (fence) {
      if (mark && mark[1].startsWith(fence) && !mark[2].trim()) fence = null;
      return;
    }
    if (mark) {
      fence = mark[1];
      return;
    }
    const line = raw.replace(/(`+)[\s\S]*?\1/g, "code");
    for (const m of line.matchAll(/\]\(\s*(<[^>]*>|(?:[^()\s]|\([^()\s]*\))+)(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)/g)) found.push({ target: m[1], line: i + 1 });
    const definition = line.match(/^ {0,3}\[[^\]^]+\]:\s+(<[^>]*>|\S+)/);
    if (definition) found.push({ target: definition[1], line: i + 1 });
  });
  return found;
}

const decoded = (path) => {
  try {
    return decodeURIComponent(path);
  } catch {
    return path;
  }
};

// The links of docs/**/*.md that are relative paths to nothing: [{ path, line, what }].
export function linkFaults(paths, read) {
  const files = new Set(paths);
  const folders = new Set(["."]);
  for (const path of paths) for (let dir = posix.dirname(path); !folders.has(dir); dir = posix.dirname(dir)) folders.add(dir);
  const faults = [];
  for (const path of paths.filter((p) => p.startsWith("docs/") && p.endsWith(".md"))) {
    for (const { target, line } of linkTargets(read(path))) {
      const bare = target.replace(/^<|>$/g, "");
      // A scheme (http:, mailto:) or a path from the root is not a relative path.
      if (/^([a-z][a-z0-9+.-]*:|\/)/i.test(bare)) continue;
      const file = decoded(bare.replace(/[?#].*$/, ""));
      if (!file) continue;
      const to = posix.join(posix.dirname(path), file).replace(/\/$/, "");
      if (!files.has(to) && !folders.has(to)) faults.push({ path, line, what: `the link to ${bare} leads to no file` });
    }
  }
  return faults;
}

export function docFaults(paths, read, options) {
  return [...headFaults(paths, read, options), ...tableFaults(paths, read, planRows(paths, read)), ...linkFaults(paths, read)];
}

export function headsReport(faults) {
  if (!faults.length) return "The plans' heads, the roadmap and the docs' links are in order.";
  return [`Faults in the docs (${faults.length}):`, ...faults.map((f) => `  ${f.path}:${f.line}  ${f.what}`)].join("\n");
}

// The plans whose head says another count than its list holds, each with its whole text as
// it is to be: [{ path, text }]. Nothing but the two numbers differs.
export function rewriteCounts(paths, read) {
  const changed = [];
  for (const path of paths.filter(isPlan)) {
    const text = read(path);
    const head = readHead(text);
    const count = head && countOf(head);
    if (!count) continue;
    const lines = text.split("\n");
    const line = lines[head.at].replace(/( · )\d+ of \d+ done(\s*)$/, (_, dot, end) => `${dot}${count.done} of ${count.all} done${end}`);
    if (line === lines[head.at]) continue;
    lines[head.at] = line;
    changed.push({ path, text: lines.join("\n") });
  }
  return changed;
}

// What `npm run roadmap` writes: the heads' counts and the roadmap's table, as
// [{ path, text }] with each file's whole text.
export function rewriteDocs(paths, read) {
  const changed = rewriteCounts(paths, read);
  const table = paths.includes(ROADMAP) ? withTable(read(ROADMAP), planRows(paths, read)) : null;
  return table === null ? changed : [...changed, { path: ROADMAP, text: table }];
}

// Every `W?` of an item gets its number: see numberItems.
export function numberIds(paths, read) {
  return numberItems(paths, read, [...headItems(paths, read), ...docItems(paths, read)]);
}

// What `--number` says of what numberIds gave.
export function numberReport({ changed, given }) {
  if (given.length) return given.map(({ path, line, id }) => `${id} given: ${path}:${line}`);
  // With no number given, the roadmap changes only when "Next id" was too low.
  const raised = changed.find((c) => c.path === ROADMAP);
  const to = raised ? ` "Next id" is raised to W${String(nextId([ROADMAP], () => raised.text)).padStart(3, "0")}.` : "";
  return [`No item waits for a number.${to}`];
}

// What the script says of the files rewriteDocs `changed`, and of a table it could not write.
export function writeReport(paths, read, changed) {
  const lines = changed.map((c) => `${c.path === ROADMAP ? "Table" : "Count"} written: ${c.path}`);
  const kept = paths.includes(ROADMAP) ? tableKept(read(ROADMAP), planRows(paths, read)) : null;
  if (kept) lines.push(`The table is not written: ${kept}.`);
  else if (!changed.length) lines.push("Every count and the roadmap's table are as the heads have them.");
  return lines;
}

// `node scripts/doc-heads.mjs --write` is `npm run roadmap`, and `--number` is
// `npm run roadmap:number`, which writes the counts and the table too.
function main(argv) {
  if (argv.length !== 1 || !["--write", "--number"].includes(argv[0])) {
    console.log("Use: node scripts/doc-heads.mjs --write (npm run roadmap) or --number (npm run roadmap:number). The check of the docs is part of npm run check.");
    return 2;
  }
  const root = join(dirname(fileURLToPath(import.meta.url)), "..");
  const out = spawnSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  if (out.status !== 0) {
    console.log(`git ls-files failed: ${out.stderr || out.error}`);
    return 1;
  }
  const paths = gitPaths(out.stdout).filter((p) => existsSync(join(root, p)));
  const read = (path) => readFileSync(join(root, path), "utf8");
  const write = ({ path, text }) => writeFileSync(join(root, path), text);
  if (argv[0] === "--number") {
    const numbered = numberIds(paths, read);
    if (!numbered) {
      console.log(`${ROADMAP} has no "Next id: W<number>" line in its first 10 lines: nothing is changed.`);
      return 1;
    }
    numbered.changed.forEach(write);
    for (const line of numberReport(numbered)) console.log(line);
  }
  const changed = rewriteDocs(paths, read);
  changed.forEach(write);
  for (const line of writeReport(paths, read, changed)) console.log(line);
  return 0;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) process.exitCode = main(process.argv.slice(2));
