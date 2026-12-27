import assert from "node:assert/strict";
import { test } from "node:test";
import { docFaults, headFaults, headsReport, numberIds, numberReport, planRows, rewriteDocs, writeReport } from "./doc-heads.mjs";

const ROADMAP = "docs/roadmap.md";
const DONE = "docs/done.md";
const LIMITS = "docs/limits.md";
const PLAN = "docs/design/plan-a.md";

const read = (files) => (path) => {
  assert.ok(path in files, `read of ${path}`);
  return files[path];
};
const faults = (files) => docFaults(Object.keys(files), read(files));
const said = (files) => faults(files).map((f) => `${f.path}:${f.line} ${f.what}`);
const ids = (files) => headFaults(Object.keys(files), read(files)).map((f) => `${f.path}:${f.line} ${f.what}`);
const rewritten = (files) => rewriteDocs(Object.keys(files), read(files));
const applied = (files, changed) => ({ ...files, ...Object.fromEntries(changed.map((c) => [c.path, c.text])) });

const plan = (items, { title = "A plan", date = "2026-12-25" } = {}) => {
  const done = items.filter((l) => l.startsWith("- [x]")).length;
  return [`# ${title}`, "", `Plan of ${date} · ${done} of ${items.length} done`, "", ...items, ""].join("\n");
};
// A roadmap with "Next id", a section that waits (from line 6) and one to build.
const roadmap = ({ next = "W200", waits = [], build = [] } = {}) =>
  ["# Roadmap", "", `What is open. Next id: ${next}.`, "", "## Waits for your word", ...waits, "", "## To build", ...build, ""].join("\n");

test("an id is one item's own, across the plans, the roadmap, done.md and limits.md", () => {
  const files = {
    [PLAN]: plan(["- [ ] W101 In a plan · later"]),
    [ROADMAP]: roadmap({ build: ["- W102 In the roadmap"] }),
    [LIMITS]: "# Limits\n\n- W103 A limit\n",
    [DONE]: "# Done\n\n- [x] W104 Built · 2026-12-25 · bd5444ba\n",
  };
  assert.deepEqual(ids(files), []);
  for (const [path, text] of [
    [ROADMAP, roadmap({ build: ["- W101 Again"] })],
    [LIMITS, "- W101 Again\n"],
    [DONE, "- [x] W101 Again · dropped\n"],
  ]) {
    const found = ids({ ...files, [path]: text });
    assert.equal(found.length, 1, found.join("\n"));
    assert.ok(found[0].startsWith(`${path}:`), found[0]);
    assert.match(found[0], /W101 is already the id of the line at docs\/design\/plan-a\.md:5/);
  }
  assert.match(ids({ ...files, [LIMITS]: "- W0102 Again\n" })[0], /limits\.md:1 W0102 is already the id of the line at docs\/roadmap\.md/);
});

test("only an unindented list line is an item, and none in a code block", () => {
  const files = {
    [PLAN]: plan(["- [ ] W101 In a plan · later"]),
    [ROADMAP]: roadmap({ build: ["- W102 One, after W101", "  - W101 a condition", "W101 in prose", "* W101 starred", "```", "- W101 an example", "```", "- W? New", "- W? New"] }),
    [DONE]: "- W101 not of done.md's form\n",
  };
  assert.deepEqual(ids(files), []);
});

test("a line that waits for the owner may name another item, or be the item itself", () => {
  const files = {
    [PLAN]: plan(["- [ ] W101 In a plan · waits for the owner"]),
    [ROADMAP]: roadmap({ waits: ["- W101 In a plan", "- W102 In a section", "- W103 Only here"], build: ["- W102 In a section"] }),
  };
  assert.deepEqual(ids(files), []);
  // Its own place where no other has the id: two of them are two items.
  const twice = ids({ ...files, [ROADMAP]: roadmap({ waits: ["- W103 Only here", "- W103 Another"] }) });
  assert.equal(twice.length, 1, twice.join("\n"));
  assert.match(twice[0], /roadmap\.md:7 W103 is already the id of the line at docs\/roadmap\.md:6/);
  // The next section is no longer one of references.
  assert.equal(ids({ ...files, [ROADMAP]: roadmap({ build: ["- W101 Again"] }) }).length, 1);
});

test("an id at or above Next id fails wherever it stands", () => {
  const files = {
    [PLAN]: plan(["- [ ] W10 In a plan · later"]),
    [ROADMAP]: roadmap({ next: "W10", waits: ["- W10 In a plan", "- W11 Only here"], build: ["- W12 One"] }),
    [LIMITS]: "- W13 A limit\n",
    [DONE]: "- [x] W14 Built · dropped\n",
  };
  const found = ids(files);
  assert.equal(found.filter((f) => /is not below the "Next id: W10"/.test(f)).length, 6, found.join("\n"));
  assert.equal(found.length, 6);
});

test("with no Next id the roadmap, done.md and limits.md are passed over", () => {
  const files = {
    [PLAN]: plan(["- [ ] W101 In a plan · later"]),
    [ROADMAP]: "# Roadmap\n\n- W101 Again\n- W101 And again\n",
    [LIMITS]: "- W101 Again\n",
    [DONE]: "- [x] W101 Again · dropped\n",
  };
  assert.deepEqual(said(files), []);
  assert.deepEqual(rewritten(files), []);
});

const PLANS = {
  "docs/design/b.md": plan(["- [x] W1 Done · dropped", "- [ ] W2 Not now · later, after W3", "- [ ] W3 A cut | along a helix (was 8c) · building, on the mill"], { title: "Turning | the bar" }),
  "docs/design/a.md": plan(["- [ ] W4 Not now · later", "- [ ] W5 Nor this · later"]),
  "docs/design/built/c.md": plan(["- [x] W6 Done · dropped"], { title: "New", date: "2026-12-26" }),
  "docs/design/nohead.md": "# No head\n\nWords.\n",
};
const TABLE = [
  "| Plan | Done | Next |",
  "|---|---|---|",
  "| [New](design/built/c.md) | 1 of 1 | all done |",
  "| [A plan](design/a.md) | 0 of 2 | later: 2 lines |",
  "| [Turning \\| the bar](design/b.md) | 1 of 3 | W3 A cut \\| along a helix, building, on the mill |",
];
const marked = (inner) => ["# Roadmap", "", "Next id: W200.", "", "<!-- plans:begin -->", ...inner, "<!-- plans:end -->", "", "After.", ""].join("\n");

test("the table: a row a plan with a head, newest first then by path, and what comes next", () => {
  const files = { ...PLANS, [ROADMAP]: marked(["old"]) };
  const changed = rewritten(files);
  assert.deepEqual(changed, [{ path: ROADMAP, text: marked(TABLE) }]);
  const after = applied(files, changed);
  assert.deepEqual(said(after), []);
  assert.deepEqual(rewritten(after), []);
});

test("a table that is not what the heads give fails; empty lines around it are passed", () => {
  for (const inner of [[], ["old"], TABLE.slice(0, -1)]) {
    const found = said({ ...PLANS, [ROADMAP]: marked(inner) });
    assert.equal(found.length, 1, found.join("\n"));
    assert.match(found[0], /roadmap\.md:5 .*run `npm run roadmap`/);
  }
  assert.deepEqual(said({ ...PLANS, [ROADMAP]: marked(["", ...TABLE, ""]) }), []);
});

test("no markers: no table is checked or written; a lone marker fails", () => {
  const files = { ...PLANS, [ROADMAP]: "# Roadmap\n\nNext id: W200.\n\n```\n<!-- plans:begin -->\n```\n" };
  assert.deepEqual(said(files), []);
  assert.deepEqual(rewritten(files), []);
  for (const lone of ["<!-- plans:begin -->", "<!-- plans:end -->"]) {
    const found = said({ ...PLANS, [ROADMAP]: `# Roadmap\n\n${lone}\n` });
    assert.equal(found.length, 1, found.join("\n"));
    assert.match(found[0], /roadmap\.md:3 .*one of them is missing/);
  }
});

test("the table is written with the file's line ends and BOM, and with a count written too", () => {
  const files = {
    [PLAN]: plan(["- [x] W1 Done · dropped"]).replace("1 of 1", "0 of 1"),
    [ROADMAP]: "\uFEFF" + marked([]).replaceAll("\n", "\r\n"),
  };
  const changed = rewritten(files);
  assert.deepEqual(changed.map((c) => c.path), [PLAN, ROADMAP]);
  const table = ["| Plan | Done | Next |", "|---|---|---|", "| [A plan](design/plan-a.md) | 1 of 1 | all done |"];
  assert.equal(changed[1].text, "\uFEFF" + marked(table).replaceAll("\n", "\r\n"));
  assert.deepEqual(rewritten(applied(files, changed)), []);
});

test("while a head cannot be read the table is neither checked nor written", () => {
  const files = { [PLAN]: plan(["- [ ] W1 No state"]), [ROADMAP]: marked(["old"]) };
  assert.equal(planRows(Object.keys(files), read(files)), null);
  assert.deepEqual(said(files).map((f) => f.split(" ")[0]), [`${PLAN}:5`]);
  assert.deepEqual(rewritten(files), []);
});

test("numbering: the plans by path, the roadmap, limits.md, done.md; a W? in words stays", () => {
  const files = {
    "docs/design/b.md": plan(["- [ ] W? Second, like W? · to build"]),
    "docs/design/a.md": plan(["- [x] W? First · dropped", "- [ ] W5 Kept · later"]),
    [DONE]: "- [x] W? Sixth · dropped\n",
    [LIMITS]: "- W? Fifth\n",
    [ROADMAP]: roadmap({ next: "`W7`", waits: ["- W? Third, see W?"], build: ["- W? Fourth", "  - W? a condition", "```", "- W? an example", "```"] }).replaceAll("\n", "\r\n"),
  };
  const numbered = numberIds(Object.keys(files), read(files));
  assert.deepEqual(numbered.given.map((g) => [g.path, g.id]), [
    ["docs/design/a.md", "W007"],
    ["docs/design/b.md", "W008"],
    [ROADMAP, "W009"],
    [ROADMAP, "W010"],
    [LIMITS, "W011"],
    [DONE, "W012"],
  ]);
  const after = applied(files, numbered.changed);
  assert.match(after["docs/design/a.md"], /- \[x\] W007 First · dropped/);
  assert.match(after["docs/design/b.md"], /- \[ \] W008 Second, like W\? · to build/);
  assert.equal(after[LIMITS], "- W011 Fifth\n");
  assert.equal(after[DONE], "- [x] W012 Sixth · dropped\n");
  assert.equal(
    after[ROADMAP],
    files[ROADMAP].replace("`W7`", "`W013`").replace("- W? Third", "- W009 Third").replace("- W? Fourth", "- W010 Fourth"),
  );
  assert.deepEqual(headFaults(Object.keys(after), read(after)), [], headsReport(faults(after)));
  const again = numberIds(Object.keys(after), read(after));
  assert.deepEqual(again, { changed: [], given: [] });
});

test("numbering with no Next id changes nothing and says so by null", () => {
  const files = { [PLAN]: plan(["- [ ] W? New · later"]), [ROADMAP]: "# Roadmap\n\n- W? New\n" };
  assert.equal(numberIds(Object.keys(files), read(files)), null);
});

test("a line that only starts with inline code opens no fence", () => {
  for (const line of ["```npm test``` runs it", "~~~a~~~ is struck", "``` two words` here"]) {
    const files = { [ROADMAP]: roadmap({ build: ["- W101 One", line, "- W101 Again"] }) };
    assert.deepEqual(ids(files).map((f) => f.split(" ")[0]), [`${ROADMAP}:10`], line);
  }
  // A marker with an info word, or none, still opens one.
  for (const open of ["```", "```js", "  ~~~ text "]) {
    assert.deepEqual(ids({ [ROADMAP]: roadmap({ build: ["- W101 One", open, "- W101 an example", open.trim().slice(0, 3)] }) }), [], open);
  }
});

test("a fence never closed is a fault at its line, and the lines after it are read", () => {
  const files = { [ROADMAP]: roadmap({ build: ["- W101 One"] }), [LIMITS]: "# Limits\n\n```\n- W101 Again\n~~~\n- W101 an example\n~~~\n" };
  const found = ids(files);
  assert.equal(found.length, 2, found.join("\n"));
  assert.match(found[0], /limits\.md:3 .*never closed/);
  assert.match(found[1], /limits\.md:4 W101 is already the id/);
});

test("a link in an open line stands in the table as its text", () => {
  const item = "- [ ] W1 See [turning-plan.md](turning-plan.md), [`a[0]`](<a b.md> \"t\") and `[x](y)` · to build";
  const files = {
    [PLAN]: plan([item]),
    "docs/design/turning-plan.md": "",
    "docs/design/a b.md": "",
    [ROADMAP]: marked([]),
  };
  const after = applied(files, rewritten(files));
  assert.ok(after[ROADMAP].includes("| W1 See turning-plan.md, `a[0]` and `[x](y)`, to build |"), after[ROADMAP]);
  assert.deepEqual(said(after), []);
});

test("numbering starts above an id at or above Next id, and Next id ends above every id", () => {
  const files = { [ROADMAP]: roadmap({ next: "W7", build: ["- W50 Far", "- W? New"] }) };
  const numbered = numberIds(Object.keys(files), read(files));
  assert.deepEqual(numbered.given.map((g) => g.id), ["W051"]);
  const after = applied(files, numbered.changed);
  assert.match(after[ROADMAP], /Next id: W052\./);
  assert.deepEqual(ids(after), []);
  assert.deepEqual(numberReport(numbered), [`W051 given: ${ROADMAP}:9`]);
  // At "Next id" itself too.
  const at = { [ROADMAP]: roadmap({ next: "W7", build: ["- W7 Here"] }) };
  assert.match(applied(at, numberIds(Object.keys(at), read(at)).changed)[ROADMAP], /Next id: W008\./);
});

test("numbering says when Next id was raised and no number given", () => {
  const report = (build) => {
    const files = { [ROADMAP]: roadmap({ next: "W7", build }) };
    return numberReport(numberIds(Object.keys(files), read(files)));
  };
  assert.deepEqual(report(["- W50 Far"]), ['No item waits for a number. "Next id" is raised to W051.']);
  assert.deepEqual(report(["- W5 Near"]), ["No item waits for a number."]);
});

test("the script says what kept the table from being written", () => {
  const report = (files) => writeReport(Object.keys(files), read(files), rewritten(files)).join("\n");
  const faulty = { [PLAN]: plan(["- [ ] W1 No state"]), [ROADMAP]: marked(["old"]) };
  assert.match(report(faulty), /^The table is not written: a plan's head cannot be read/);
  assert.doesNotMatch(report(faulty), /as the heads have/);
  const lone = { ...PLANS, [ROADMAP]: "# Roadmap\n\n<!-- plans:begin -->\n" };
  assert.match(report(lone), /^The table is not written: .*one of them is missing/);
  assert.doesNotMatch(report(lone), /as the heads have/);
  assert.equal(report({ ...PLANS, [ROADMAP]: marked(TABLE) }), "Every count and the roadmap's table are as the heads have them.");
  assert.match(report({ ...PLANS, [ROADMAP]: marked(["old"]) }), /^Table written: docs\/roadmap\.md$/);
});
