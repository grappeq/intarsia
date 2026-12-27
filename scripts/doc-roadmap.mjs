// The roadmap's part of the docs' guard and script (see "The roadmap, exactly" in
// docs/design/docs-structure-proposal.md): the ids of the items in roadmap.md, done.md and
// limits.md, the table of the plans, and the numbering of `W?`. The plans' heads are read in
// doc-heads.mjs, which hands their lines and rows in. Nothing here touches git or the disk.

export const ROADMAP = "docs/roadmap.md";
const DONE = "docs/done.md";
const LIMITS = "docs/limits.md";

const BEGIN = "<!-- plans:begin -->";
const END = "<!-- plans:end -->";
const NEXT_ID = /(Next id:[\s*`]*W)(\d+)/i;

// An item of its own in each of the three files; the group is its number, or "?".
const ITEM = {
  [ROADMAP]: /^- W(\d+|\?) /,
  [DONE]: /^- \[[ x]\] W(\d+|\?) /,
  [LIMITS]: /^- W(\d+|\?) /,
};

const linesOf = (text) => text.replace(/^\uFEFF/, "").split(/\r?\n/);
const written = (number) => `W${String(number).padStart(3, "0")}`;

// The text's lines, with those of its code blocks (examples) emptied.
function proseOf(text) {
  let fence = null;
  return linesOf(text).map((line) => {
    const mark = line.match(/^\s*(`{3,}|~{3,})(.*)$/);
    if (fence) {
      if (mark && mark[1].startsWith(fence) && !mark[2].trim()) fence = null;
      return "";
    }
    if (!mark) return line;
    fence = mark[1];
    return "";
  });
}

// The number of `Next id: W<number>` in the roadmap's first 10 lines, or null.
export function nextId(paths, read) {
  if (!paths.includes(ROADMAP)) return null;
  const said = linesOf(read(ROADMAP)).slice(0, 10).join("\n").match(NEXT_ID);
  return said ? Number(said[2]) : null;
}

// The item lines of the roadmap, then limits.md, then done.md: { path, line, id, waits },
// with `id` the number's digits or "?", and `waits` for a numbered line under "Waits for
// your word", which may only name an item that stands elsewhere.
export function docItems(paths, read) {
  const items = [];
  for (const path of [ROADMAP, LIMITS, DONE].filter((p) => paths.includes(p))) {
    let waiting = false;
    proseOf(read(path)).forEach((text, i) => {
      if (text.startsWith("## ")) waiting = path === ROADMAP && /^## Waits for your word\b/.test(text);
      const item = text.match(ITEM[path]);
      if (item) items.push({ path, line: i + 1, id: item[1], waits: waiting && item[1] !== "?" });
    });
  }
  return items;
}

// The faults of the ids of `items` (those of the plans' heads first): an id that is two
// lines' own, and one at or above `next`, when that is said.
export function idFaults(items, next) {
  const faults = [];
  const seen = new Map(); // an id's number -> where it is owned
  // A line under "Waits for your word" comes last: it owns an id only where no other line does.
  const named = new Set();
  for (const { path, line, id, waits } of [...items.filter((i) => !i.waits), ...items.filter((i) => i.waits)]) {
    if (id === "?") continue;
    const number = Number(id);
    const add = (what) => faults.push({ path, line, what });
    if (next !== null && number >= next) add(`W${id} is not below the "Next id: W${next}" of ${ROADMAP}`);
    if (waits && seen.has(number) && !named.has(number)) continue;
    if (seen.has(number)) add(`W${id} is already the id of the line at ${seen.get(number)}`);
    else {
      seen.set(number, `${path}:${line}`);
      if (waits) named.add(number);
    }
  }
  return faults;
}

const cell = (text) => text.replaceAll("|", "\\|");

// The table's lines for `rows` of { path, title, done, all, next }, in their order.
export function tableLines(rows) {
  return [
    "| Plan | Done | Next |",
    "|---|---|---|",
    ...rows.map((r) => `| [${cell(r.title)}](${cell(r.path.replace(/^docs\//, ""))}) | ${r.done} of ${r.all} | ${cell(r.next)} |`),
  ];
}

// Where the markers stand: { begin, end } as line indexes, null when there is neither, or
// { lone } with the index of a marker that has no partner.
function markers(text) {
  const lines = proseOf(text).map((l) => l.trim());
  const begin = lines.indexOf(BEGIN);
  const end = lines.indexOf(END, begin + 1);
  if (begin >= 0 && end >= 0) return { begin, end };
  const lone = begin >= 0 ? begin : lines.indexOf(END);
  return lone < 0 ? null : { lone };
}

// Whether what stands between the markers is the table, empty lines around it aside.
const holds = (text, { begin, end }, rows) => linesOf(text).slice(begin + 1, end).map((l) => l.trimEnd()).join("\n").trim() === tableLines(rows).join("\n");

// The faults of the roadmap's table. `rows` is null while a head cannot be read, which is a
// fault of its own, so that there is nothing to hold the table against.
export function tableFaults(paths, read, rows) {
  if (!paths.includes(ROADMAP)) return [];
  const text = read(ROADMAP);
  const at = markers(text);
  if (!at) return [];
  if ("lone" in at) return [{ path: ROADMAP, line: at.lone + 1, what: `the plans' table stands between the lines "${BEGIN}" and "${END}": one of them is missing` }];
  if (!rows || holds(text, at, rows)) return [];
  return [{ path: ROADMAP, line: at.begin + 1, what: "the plans' table is not what the heads give: run `npm run roadmap`" }];
}

// The roadmap's text with the table as the heads give it, or null when nothing is to change.
export function withTable(text, rows) {
  const at = markers(text);
  if (!rows || !at || "lone" in at || holds(text, at, rows)) return null;
  const lines = text.split("\n");
  const cr = lines[at.begin].endsWith("\r") ? "\r" : "";
  lines.splice(at.begin + 1, at.end - at.begin - 1, ...tableLines(rows).map((l) => l + cr));
  return lines.join("\n");
}

// Each item's `W?` gets a number, in the order of `items`, and "Next id" goes to the first
// free number: { changed: [{ path, text }], given: [{ path, line, id }] }, or null when the
// roadmap says no "Next id".
export function numberItems(paths, read, items) {
  let next = nextId(paths, read);
  if (next === null) return null;
  const used = new Set(items.filter((i) => i.id !== "?").map((i) => Number(i.id)));
  const free = () => {
    while (used.has(next)) next++;
    return next;
  };
  const texts = new Map();
  const textOf = (path) => texts.get(path) ?? read(path);
  const given = [];
  for (const { path, line, id } of items) {
    if (id !== "?") continue;
    const number = free();
    used.add(number);
    const lines = textOf(path).split("\n");
    // The line's own id is its first "W?": one further on in its words stays.
    lines[line - 1] = lines[line - 1].replace("W?", written(number));
    texts.set(path, lines.join("\n"));
    given.push({ path, line, id: written(number) });
  }
  const said = nextId(paths, read);
  if (free() !== said) texts.set(ROADMAP, textOf(ROADMAP).replace(NEXT_ID, (_, before) => before + written(next).slice(1)));
  return { changed: [...texts].map(([path, text]) => ({ path, text })), given };
}
