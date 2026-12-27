import assert from "node:assert/strict";
import { test } from "node:test";
import { EVERY_PLAN_NEEDS_A_HEAD, headFaults, headsReport, linkFaults, rewriteCounts } from "./doc-heads.mjs";

const PLAN = "docs/design/plan-a.md";

// The example of "A head, exactly".
const ITEMS = [
  "- [x] W101 An A in a cutting move (was 8a) · 2026-12-25 · bd5444ba",
  "- [x] W107 A second way to hold the far end · dropped",
  "- [ ] W103 A cut along a helix (was 8c) · building",
  "- [ ] W? What the page does not yet say of a turned neck · to build",
];
const FIRST = "Plan of 2026-12-25 · belongs to W064, more than one setup · 2 of 4 done";
const plan = ({ first = FIRST, items = ITEMS, gap = [""] } = {}) => ["# Cutting while the bar turns", "", first, ...gap, ...items, "", "The design.", ""].join("\n");

const read = (files) => (path) => {
  assert.ok(path in files, `read of ${path}`);
  return files[path];
};
const faultsOf = (files, options) => headFaults(Object.keys(files), read(files), options);
const said = (files) => faultsOf(files).map((f) => `${f.line} ${f.what}`);
const oneFault = (text, line, re) => {
  const found = faultsOf({ [PLAN]: text });
  assert.equal(found.length, 1, headsReport(found));
  assert.equal(found[0].path, PLAN);
  assert.equal(found[0].line, line, found[0].what);
  assert.match(found[0].what, re);
};
// The example with its third line, line 7 of the file, replaced.
const withOpen = (line) => plan({ items: [ITEMS[0], ITEMS[1], line, ITEMS[3]] });
// The example with its first line, line 5 of the file, replaced.
const withClosed = (line) => plan({ items: [line, ITEMS[1], ITEMS[2], ITEMS[3]] });

test("the example head passes, with Windows line ends and a BOM too", () => {
  assert.deepEqual(said({ [PLAN]: plan() }), []);
  assert.deepEqual(said({ [PLAN]: "\uFEFF" + plan().replaceAll("\n", "\r\n") }), []);
});

test("every state of an open line, and every end of a closed one, passes", () => {
  for (const state of ["to decide", "to build", "building", "waits for the owner", "later", "to build, after W066"]) {
    assert.deepEqual(said({ [PLAN]: withOpen(`- [ ] W103 A cut · ${state}`) }), [], state);
  }
  for (const end of ["2026-12-25 · bd5444b", `2026-12-25 · ${"a1".repeat(20)}`, "2026-12-25 · PR 12", "dropped"]) {
    assert.deepEqual(said({ [PLAN]: withClosed(`- [x] W101 An A · in two parts · ${end}`) }), [], end);
  }
});

test("a file with no head is passed over, or fails once every plan needs one", () => {
  assert.equal(EVERY_PLAN_NEEDS_A_HEAD, false);
  const files = { [PLAN]: "# A plan\n\nWritten 2026-12-25.\n\nPlan of nothing, further on.\n" };
  assert.deepEqual(faultsOf(files), []);
  assert.deepEqual(faultsOf(files, { needHeads: false }), []);
  const found = faultsOf(files, { needHeads: true });
  assert.deepEqual(found.map((f) => [f.path, f.line]), [[PLAN, 1]]);
  assert.match(found[0].what, /no head/);
  assert.deepEqual(faultsOf({ [PLAN]: plan() }, { needHeads: true }), []);
});

test("only the plans are read: not the mockups, nor docs outside design/", () => {
  const bad = plan({ first: "Plan of nothing" });
  assert.deepEqual(said({ "docs/design/mockups/a.md": bad, "docs/guide.md": bad }), []);
  assert.ok(said({ "docs/design/built/a.md": bad }).length);
});

test("the first line: a date, the count at its end, and the count of the list", () => {
  oneFault(plan({ first: "Plan of the bar · 2 of 4 done" }), 3, /needs a date/);
  oneFault(plan({ first: "Plan of 25.12.2026 · 2 of 4 done" }), 3, /needs a date/);
  oneFault(plan({ first: "Plan of 2026-12-25" }), 3, /N of M done/);
  oneFault(plan({ first: "Plan of 2026-12-25 · 2 of 4 done · belongs to W064" }), 3, /N of M done/);
  oneFault(plan({ first: "Plan of 2026-12-25 · 1 of 4 done" }), 3, /says 1 of 4 done, and its list holds 2 of 4/);
  oneFault(plan({ first: "Plan of 2026-12-25 · 2 of 5 done" }), 3, /says 2 of 5 done/);
});

test("the list follows after one empty line", () => {
  for (const gap of [[], ["", ""], ["", "Some words.", ""]]) {
    oneFault(plan({ gap }), 3, /no list/);
  }
  oneFault(plan({ items: [] }), 3, /no list/);
});

test("a line of the list that is not of its form", () => {
  for (const line of ["- W103 A cut · building", "- [X] W103 A cut · building", "- [ ] 103 A cut · building", "- [ ] W103 · building", "- [ ] W103 A cut", "  of the line above"]) {
    const found = faultsOf({ [PLAN]: withOpen(line) });
    assert.ok(found.some((f) => f.line === 7), line);
  }
});

test("an open line's state, and a closed line's end", () => {
  for (const state of ["built", "to be built", "laterally", "building now", "2026-12-25 · bd5444ba", "dropped"]) {
    oneFault(withOpen(`- [ ] W103 A cut · ${state}`), 7, /an open line ends in/);
  }
  for (const end of ["building", "2026-12-25", "bd5444ba", "2026-12-25 · bd5444", `2026-12-25 · ${"a".repeat(41)}`, "2026-12-25 · zzzzzzz", "2026-12-25 · PR", "25.12 · bd5444ba", "dropped, no need"]) {
    oneFault(withClosed(`- [x] W101 An A · ${end}`), 5, /a ticked line ends in/);
  }
});

test("an id is one line's own, in one file and across files; W? may repeat", () => {
  oneFault(withOpen("- [ ] W101 Another · building"), 7, /W101 is already the id of the line at docs\/design\/plan-a\.md:5/);
  // Leading zeros make no other number.
  oneFault(withOpen("- [ ] W0101 Another · building"), 7, /already the id/);
  const other = "docs/design/plan-b.md";
  const second = plan({ first: "Plan of 2026-12-26 · 0 of 2 done", items: ["- [ ] W103 Again · later", "- [ ] W? Found · later"] });
  const found = faultsOf({ [PLAN]: plan(), [other]: second });
  assert.deepEqual(found.map((f) => [f.path, f.line]), [[other, 5]]);
  assert.match(found[0].what, /plan-a\.md:7/);
  // Named in a line's text, or in the first line, is not a second use.
  assert.deepEqual(said({ [PLAN]: withOpen("- [ ] W103 After W101, part of W064 · to build, after W107") }), []);
});

test("an id at or above the roadmap's Next id fails; with none said, passed over", () => {
  const roadmap = (text) => ({ [PLAN]: plan(), "docs/roadmap.md": text });
  const found = faultsOf(roadmap("# Roadmap\n\nWhat is open. Next id: W107.\n"));
  assert.deepEqual(found.map((f) => f.line), [6]);
  assert.match(found[0].what, /W107 is not below the "Next id: W107"/);
  assert.equal(faultsOf(roadmap("Next id: W103\n")).length, 2);
  assert.deepEqual(faultsOf(roadmap("Next id: W108\n")), []);
  assert.deepEqual(faultsOf(roadmap("# Roadmap\n")), []);
  assert.deepEqual(faultsOf(roadmap("\n".repeat(10) + "Next id: W1\n")), []);
});

test("links: a relative path to no file fails, with its line", () => {
  const files = {
    "docs/design/a.md": [
      "[here](b.md) [up](../guide.md#part) ![shot](mockups/x.png \"A picture\") [dir](mockups/) [root](../../README.md)",
      "[web](https://example.com/no) [plain](http://example.com) [mail](mailto:a@example.com) [anchor](#part)",
      "[gone](gone.md) and [code](../../crates/no.rs#L3)",
      "`[in code](no.md)`",
      "```",
      "[in a block](no.md)",
      "```",
      "[ref]: ./missing.md",
      "[spaced](<two%20words.md>)",
    ].join("\n"),
    "docs/design/b.md": "",
    "docs/design/two words.md": "",
    "docs/design/mockups/x.png": "",
    "docs/guide.md": "[from docs](design/b.md) [wrong](b.md)",
    "README.md": "[not a doc](no.md)",
  };
  const found = linkFaults(Object.keys(files), read(files));
  assert.deepEqual(found.map((f) => `${f.path}:${f.line} ${f.what}`), [
    "docs/design/a.md:3 the link to gone.md leads to no file",
    "docs/design/a.md:3 the link to ../../crates/no.rs#L3 leads to no file",
    "docs/design/a.md:8 the link to ./missing.md leads to no file",
    "docs/guide.md:1 the link to b.md leads to no file",
  ]);
  assert.match(headsReport(found), /\(4\)[\s\S]*docs\/guide\.md:1 {2}the link to b\.md/);
});

test("the roadmap script writes the counts and nothing else, and a second time nothing", () => {
  const files = {
    [PLAN]: plan({ first: "Plan of 2026-12-25 · belongs to W064 · 0 of 9 done" }).replaceAll("\n", "\r\n"),
    "docs/design/right.md": plan(),
    "docs/design/none.md": "# A plan\n\nWords, 1 of 2 done\n",
    // A list with a line of no box cannot be counted, and a line with no count has none to write.
    "docs/design/broken.md": plan({ first: "Plan of 2026-12-25 · 0 of 9 done", items: [ITEMS[0], "  wrapped"] }),
    "docs/design/uncounted.md": plan({ first: "Plan of 2026-12-25" }),
  };
  const changed = rewriteCounts(Object.keys(files), read(files));
  assert.deepEqual(changed, [{ path: PLAN, text: files[PLAN].replace("0 of 9 done", "2 of 4 done") }]);
  files[PLAN] = changed[0].text;
  assert.deepEqual(rewriteCounts(Object.keys(files), read(files)), []);
});

test("a boxed line after an empty line is a fault, and its count is not written", () => {
  const text = ["# A plan", "", "Plan of 2026-12-25 · 1 of 1 done", "", "- [x] W1 One · dropped", "", "- [ ] W2 Two · to build", "", "Prose.", ""].join("\n");
  const found = faultsOf({ [PLAN]: text });
  assert.deepEqual(found.map((f) => f.line), [7], headsReport(found));
  assert.match(found[0].what, /after an empty line/);
  assert.deepEqual(rewriteCounts([PLAN], read({ [PLAN]: text.replace("1 of 1", "0 of 9") })), []);
});

test("a day there is not, in the head or on a ticked line, is a fault", () => {
  assert.equal(faultsOf({ [PLAN]: plan() }).length, 0);
  assert.equal(faultsOf({ [PLAN]: plan({ first: FIRST.replace("2026-12-25", "2026-13-45") }) }).length, 1);
  assert.equal(faultsOf({ [PLAN]: plan({ items: ITEMS.map((l) => l.replace("2026-12-25", "2026-02-30")) }) }).length, 1);
});

test("the roadmap's next id is read in bold, in backticks and in any case", () => {
  for (const line of ["Next id: W103", "**Next id:** W103", "Next id: `W103`", "next id: W103"]) {
    const found = faultsOf({ [PLAN]: plan(), "docs/roadmap.md": `# Roadmap\n\n${line}\n` });
    assert.deepEqual(found.map((f) => f.line), [6, 7], line);
  }
});
