# The docs: a proposal for how they are kept

Written 2026-12-27 from main at `cb7bd93a`. It answers the owner's words: "it's difficult
to keep track of all the work that has been done or is yet to be done. The plans are very
long and there is many of them."

**Agreed by the owner on 2026-12-27, "as picked": 1A 2A 3A 4A 5A**, with what stands under
"Decided unless the owner objects". Three whole structures are shown on the real files;
the first, **A**, is the one taken. The move is made in the steps of
[The way there](#7-the-way-there); where each stands is in git.

## A head, exactly

What the check reads. A plan has a head when the first line after its title that is not
empty begins with `Plan of`.

```
# Cutting while the bar turns

Plan of 2026-12-25 · belongs to W064, more than one setup · 2 of 4 done

- [x] W101 An A in a cutting move (was 8a) · 2026-12-25 · bd5444ba
- [x] W107 A second way to hold the far end · dropped
- [ ] W103 A cut along a helix (was 8c) · building
- [ ] W? What the page does not yet say of a turned neck · to build
```

- **The first line**: `Plan of` and the date, then parts divided by ` · `. The last part is
  `N of M done`. `belongs to W…` is there only where the plan is a part of another item.
- **The list** follows after one empty line and ends at the next empty line. Each line is
  one item, on one line of the file: the box, the id, what it is, ` · `, then how it stands.
- **An id** is `W` and a number, or `W?` until the session that merges gives the number.
- **An open line** has `[ ]` and one of: `to decide`, `to build`, `building`,
  `waits for the owner`, `later`. Words may follow after a comma: `to build, after W066`.
- **A closed line** has `[x]` and either the date, ` · `, and the commit or `PR 12`, or the
  one word `dropped`.
- **The count**: M is every line of the list, N the closed ones. `npm run roadmap` writes it.

## The roadmap, exactly

What the check and the two scripts read, once `roadmap.md` says `Next id: W…` in its first
10 lines.

```
# Roadmap

What is open, and where each plan stands. Next id: W143.

## The plans
<!-- plans:begin -->
| Plan | Done | Next |
|---|---|---|
| [Cutting while the bar turns](design/turning-plan.md) | 2 of 4 | W103 A cut along a helix, building |
<!-- plans:end -->

## Waits for your word
- W064 Finding the origin again after a turn · see the setups plan
- W071 The mockup of the 4th axis's settings card

## To build, with no plan
- W012 A spring pass for contours and chamfers
  only where the wall is thin
- W? A depth for the ring round a part
```

- **An item** is a list line with no indent that begins `- W012 ` or `- W? `. Indented
  lines under it belong to it. `limits.md` has its items the same way. In `done.md` an item
  is a closed line of a head: `- [x] W012 What it was · 2026-12-27 · bd5444ba`.
- **A line under "Waits for your word"** may name an item that stands elsewhere, in a plan
  or in another section. Where no other line has its id, this line is the item itself.
  A line there that names a plan's item is written with that item's number, after the
  numbers are given; a `W?` there is an item of its own.
- **One id, one item**: the check fails on an id that two items have, in the plans' heads
  and the three files together, and on an id at or above "Next id".
- **The plans' table** stands between the two marker lines, one row a plan that has a head,
  the newest first. "Next" is the first open line that is not `later`; else
  `later: 2 lines`, or `all done`. A link in that line is written as its text alone.
  `npm run roadmap` writes it, and the check fails when it
  is not what the heads say.
- **Numbers**: `npm run roadmap:number` gives each `W?` item the next number, in the plans
  first, then `roadmap.md`, `limits.md` and `done.md`, and raises "Next id". Where an id is
  at or above "Next id", the numbers start above the highest. A `W?` further on in a line's
  words stays.
- A line in a code block is an example and is not read. A block opens on a line that is the
  fence and at most one word; one never closed is a fault, and what follows it is read.

## What was found

The docs are 19 files and about 20,000 lines; 12 of them are plans, 12,900 lines.

| Fact | Where |
|---|---|
| The roadmap is 1,101 lines for 118 items. Half are under 4 lines; one is 211 lines, one 119 | `roadmap.md` 426-636, 21-139 |
| The roadmap is to hold only what is open. It tells of built work in 14 passages | e.g. 429-449, 650-651 |
| Two roadmap items say "Not started" and are on main (pull requests 11 and 12) | `roadmap.md` 413-425 |
| Four plans say in their first lines that they are not built, and are | `thread-milling-plan.md` 5, `bar-length-plan.md` 16, `turning-plan.md` 9, `setups-plan.md` 14 |
| No item has an id. 113 of 118 open with a bold title, which is reworded as it changes | `roadmap.md` |
| "Slice 3" is three things: a slice of the setups plan, stage 3 of the 3D plan, milestone 3 of `plan.md`. "5c" and "5.3" are in different plans | |
| Slices 8a to 8d are named in the setups plan, designed in the turning plan, and their state is in the roadmap. The last three parts of 8b are marked built nowhere but in git | `setups-plan.md` 446-450 |
| `plan.md` is not a plan. 70 % of it is the record of what was built, in order of time. 3,712 of its 4,247 lines stand under the heading "Decided: core language" | `plan.md` 536 |
| One plan has a check-list: the 3D plan, 177 boxes, 161 ticked. It is the last 374 lines of the file, not the first | `3d-plan.md` 2386 |
| One plan has a table with a State column, and it is right | `jaws-plan.md` 56-65 |
| Of 164 merges, both sides had changed the roadmap in 24, `plan.md` in 10, the setups plan in 10, the 3D plan in 8 | `git log --merges` |
| Of 122 commits to the roadmap, 72 came with code: building sessions write it, as well as the session that merges | |
| Code comments name plan files by path on 30 lines (26 in `crates/`, 4 in `web/`), and some quote a section's title | e.g. `axis/mod.rs` 3 |

The owner's three ideas, held against this:

- **A check-list at the top of each plan, each line with an id that never changes.** It
  holds. The two plans that are right today are the two that have a list with states.
  The 3D plan shows the one fault to avoid: at the end of the file nobody meets it.
- **Ids on the roadmap's items.** It holds, and is needed more than in the plans: a title
  is the only handle today, and titles change.
- **Plan file names begin with the date.** It holds for order and for a name that never
  changes. It does not say whether a plan is still alive: the 3D plan is of 2026-11-29 and
  has 16 lines open. So the proposal adds a folder for plans that are wholly built.

## The three structures

### A. A head on each plan, a short roadmap (the pick)

A piece of work is written down once. If it belongs to a plan it is a line in that plan's
head. If it belongs to none it is a line in the roadmap. The roadmap's first screen is a
table of the plans with their progress, written by a script from the heads.

```
docs/
  roadmap.md                              the board, about 150 lines
  done.md                                 what landed with no plan, a line each, newest first
  limits.md                               known limits, left as they are (the roadmap's 852-1042)
  guide.md  formats.md  agent-brief.md  4th-axis-sizes.md  api.md  server.md     as they are
  design/
    2026-11-29-3d-from-a-model.md         open: 16 lines of its list
    2026-12-13-thread-milling.md          open: what the roadmap lists as left of it
    2026-12-18-more-than-one-setup.md     open: finding the origin, drawing on a side
    2026-12-22-4th-axis-locked.md         cut out of the setups plan (its "Slice 6, as designed")
    2026-12-24-turn-any-angle.md          open: what the roadmap lists as left of it
    2026-12-25-axis-height.md             open: the try at the machine
    2026-12-25-cutting-while-the-bar-turns.md
    2026-12-25-jaws.md                    open: the spindle shown in 3D
    mockups/
    built/
      2026-11-14-requirements.md
      2026-11-14-how-it-was-built-1.md    plan.md, cut in three at its own headings
      2026-11-14-how-it-was-built-2.md
      2026-11-14-how-it-was-built-3.md
      2026-11-17-fixed-numbers.md
      2026-12-12-depths-from-and-to.md
      2026-12-20-any-angle-stock-and-check.md   cut out of the setups plan
      2026-12-26-bar-length.md
```

Which folder a plan lands in is decided by its head: one open line keeps it in `design/`.

The head of a real plan, the turning plan (the W numbers are examples):

```
# Cutting while the bar turns

Plan of 2026-12-25 · belongs to W064, more than one setup · 2 of 6 done

- [x] W101 An A in a cutting move, and a round stock in the simulation (was 8a) · 2026-12-25 · bd5444ba
- [x] W102 A profile turned with a flat end mill, and parting off (was 8b) · 2026-12-26 · cf1a4963
- [ ] W103 A cut along a helix (was 8c) · building
- [ ] W104 Carving all round (was 8d) · to build, after W066
- [ ] W105 The tries of a turning file on the machine · waits for the owner
- [ ] W106 The simulation of a turned part takes 9 to 14 s in the page · to build

State is said here and nowhere below. Below is the design, as it was decided and as built.
```

The roadmap's first screen:

```
# Roadmap

What is open, and where each plan stands. Next id: W143.

## Waits for your word
- W064 Finding the origin again after a turn: ten questions on its mockup · see the setups plan
- W071 The mockup of the 4th axis's settings card
- W105 The tries of a turning file on the machine

## The plans                                  (written by `npm run roadmap`, not by hand)
| Plan | Done | Next |
|---|---|---|
| 2026-12-25 Cutting while the bar turns | 2 of 6 | W103 a cut along a helix, building |
| 2026-12-22 The 4th axis locked at an angle | 11 of 14 | W088 what 6k left |
| 2026-12-18 More than one setup | 5 of 8 | W064 waits for your word |
| 2026-11-29 3D from a model | 8 of 9 stages | 16 lines open |
| 2026-12-25 The jaws | 7 of 8 | W097 the spindle shown in 3D, on your word |
| ... three more with a line or two open | | |
| Built, 6 plans | all | design/built/ |

## To build, with no plan
### Cutting
- W012 A spring pass for contours and chamfers
- W015 A depth for the ring round a part
### Agents in the open page
- W120 A release tag, so that the install line can name a version
```

- **Cost.** The roadmap is rewritten once, by hand with a reviewer, from 1,101 lines to
  about 150; what is longer than three lines of an item moves into its plan as it is.
  Every plan gets a head. Two scripts are written. 30 lines of code comments change.
- **What it does not do.** Two sessions that tick lines next to each other in one head
  still conflict. That is rare: a plan is nearly always one session's at a time.

### B. One small file for each piece of work, the roadmap made by a script

```
docs/
  roadmap.md                    made by `npm run roadmap`; nobody edits it
  work/
    W012-spring-pass.md
    W103-cut-along-a-helix.md
    W104-carving-all-round.md
    ...                         about 120 files to begin with, each 5 to 40 lines
  design/                       the plans as they are, with no state in them at all
```

One file, `work/W103-cut-along-a-helix.md`:

```
---
state: building
plan: design/turning-plan.md#8c
after: W102
landed:
---
X and A move together, one pass to a groove, and the tool's shape is the groove's.
An outside thread is the same move with a 60° cutter.
```

The roadmap's first screen is the same table and lists as in A, all of it written by the
script.

- **For it.** No two sessions ever write the same file, so the roadmap's merge conflicts
  end (24 of 164 merges today). Each session keeps its own item true.
- **Cost.** About 120 new files. A plan no longer shows its own progress: one reads the
  roadmap for that. The roadmap cannot be mended by hand. Two sessions that each make a
  new file can still take the same number.

### C. The board is GitHub's issues; the docs hold designs only

```
GitHub issues                   one issue a piece of work: #16, #17, ...
                                labels: to decide, to build, limit; closed = done
docs/
  roadmap.md                    ten lines: where the board is, and how it is kept
  design/                       the plans, with a link to their issues at the top
```

- **For it.** GitHub gives out the numbers, so two sessions cannot take the same one. A
  pull request that says "Closes #31" shuts its item when it is merged. Done and open are
  one list with a switch, and it reads well on a phone.
- **Cost.** The board is not in the repository: a session reads it over the network with
  `gh`, a worktree at an old commit does not carry the state of that day, and
  `npm run check` cannot hold it against the plans. A pick of the batch reads 118 issues
  in place of one file. Anything written there is on GitHub's servers, outside the rule
  that keeps the owner's own files out of committed text.

### The pick: A

- It is the owner's own three ideas, and the files show that they work: the two plans
  with a list are the two that are right.
- Progress is read in the plan itself and in one table. B takes it out of the plans, C
  out of the repository.
- It keeps what works today: one file a session reads whole to pick a batch.
- B's gain, no conflicts on the roadmap, is had in A by a rule: only the session that
  merges writes `roadmap.md`.

## What the pick says, question by question

### 1. Where one looks

`docs/roadmap.md`, first screen: what waits for the owner, then one row a plan with its
count. A tap on a plan shows its head: every piece of it, ticked or not, with the date
and the commit or pull request. What had no plan and is done is in `docs/done.md`.

### 2. A plan file

- **Name**: the date it was begun, then what it is about: `2026-12-25-jaws.md`. Never
  renamed. When its last line is ticked it moves to `design/built/`.
- **Head**: the title, one line (date, what it belongs to, the count), then the list. A
  line is: box, id, what it is in plain words, the old slice name while people still say
  it, then either a state (`to decide`, `to build`, `building`, `waits for the owner`,
  `dropped`) or, when ticked, the date and the commit or pull request. At most about 20
  lines: a plan with more pieces lists its stages, and keeps the fine list below.
- **State is said in the head and nowhere else.** The prose below does not say "built"
  or "not yet": that is what went stale in four plans.
- **Stays after it is built**: what was decided and why, the design, how it differs as
  built, what was measured, the limits.
- **Leaves**: open questions and "what is left" become lines of the head.

### 3. The roadmap beside the plans

- One line an item, with at most three lines of conditions under it. What needs more has
  a plan, or gets a short one.
- An item that belongs to a plan is not repeated in the roadmap. The plans table stands
  for it. The one exception is "Waits for your word", which names such items by id.
- A plan points up with "belongs to W064"; the roadmap points down with the table's link.
- Known limits are not work. They move to `docs/limits.md` as they are, and keep their
  conditions and dates.

### 4. The ids

- **Form**: `W` and a running number, `W103`. One series for everything. Not the plan's
  letter in it, since an item can move to another plan and the id must not change.
- **The old slice names** (6k, 8c, 3.5a, J6) stay where they are written, in code
  comments and in the plans' prose, and stand in the head's line as "was 8c". No new ones
  are made.
- **Who gives one out**: only the session that merges into main, at two moments. When a
  batch is picked, it numbers the lines of a new plan's head before the sessions start,
  as it gives out the project file's version numbers today. When a branch is merged, it
  numbers what the session found and wrote as `W?`.
- **Two sessions side by side** cannot take the same number, because neither takes one.
  A building session writes `W?`.
- **Never changed, never used again**: `roadmap.md` holds "Next id". The check fails on
  an id written as a line in two places, and on an id at or above "Next id". An item
  that is dropped keeps its line and its id, marked `dropped`.

### 5. The long files

| File | Lines | What happens |
|---|---|---|
| `plan.md` | 4,247 | It is the record of what was built, not a plan. Renamed so, moved to `built/`, cut in three at its own headings in order of time, with nothing reworded. Nothing new is added to it: how a thing was built goes into that thing's plan, as the newer plans already do |
| `setups-plan.md` | 3,009 | Cut in three at its own headings: the plan itself (about 660 lines), "Any angle: the stock and the check" (764), "Slice 6, as designed" (1,581). The headings that code comments quote stay as they are |
| `3d-plan.md` | 2,776 | Stays one file. A head of its nine stages and its 16 open lines goes on top; the long check-list stays below as the fine list |
| `turning-plan.md` | 1,235 | Gets a head. Not cut now: one session is writing in it. When the cut along a helix is on main it may be cut in three, one file a part |

Not proposed: rewriting any of them shorter. Shortening is where conditions and dates
are lost, and a reviewer would have to hold 12,900 lines against their summaries.

### 6. How it is kept true

- **A building session** writes only in its plan: it ticks its line with the date and
  the commit, and adds what it found as `W?` lines. It then runs `npm run roadmap`, which
  writes the list's count and the roadmap's table: the check fails without it. By hand it
  writes neither `roadmap.md` nor `done.md`. An item with no plan it names in its report.
- **The session that merges**, for each branch: numbers the `W?` lines, moves a done
  item with no plan from the roadmap to `done.md`, runs `npm run roadmap`, and moves a
  plan whose every line is ticked to `built/`.
- **The check**, a new guard in `scripts/` beside the three there, in `npm run check`:
  - every plan in `design/` has a head, and every line of it an id or `W?`;
  - no id is a line in two places, and none is at or above "Next id";
  - the roadmap's plans table says what the heads say;
  - a plan with every line ticked is in `built/`, and one with an open line is not;
  - every path to a doc named in a doc or a code comment leads to a file.
- **`CLAUDE.md`** would say, in place of today's lines on `docs/`: where the board is,
  that state is said only in a head, that a builder writes its plan's head and not the
  roadmap, and that ids are given out by the session that merges.
- **The `roadmap-batch` skill**: "Version numbers" becomes "Numbers a session may claim"
  and holds ids too. Stage 5 is no longer a rewrite of the roadmap by hand: it is the
  four steps above and the reviewer.

### 7. The way there

Each step is one commit to review. Steps 1 and 2 can be done while slice 8c is built.
The rest waits until it is on main and no branch is open.

| | Step | By script | Conflicts for sessions at work |
|---|---|---|---|
| 1 | The check and `npm run roadmap`, with tests, not yet in force | written by hand | none: new files |
| 2 | Heads on the six small plans, with their stale first lines mended | no | none: nobody is in them |
| 3 | Head on the turning plan and the setups plan | no | waits for 8c |
| 4 | The roadmap rewritten: one line an item, ids given, limits to `limits.md`, long items into their plans. One reviewer holds the old file against the new | a script lists the 118 titles; the rest by hand | every open branch that changed the roadmap: so between batches |
| 5 | The files renamed with their dates, `built/` made, the paths mended in docs and code comments | all of it | git follows a renamed file in a merge; between batches all the same |
| 6 | `plan.md` and the setups plan cut at their headings, links mended | all of it | a branch that wrote in the part cut out is merged by hand: between batches |
| 7 | `CLAUDE.md`, the skill and the builders' definitions say the new way; the check in force | no | none |

`docs/guide.md` and `docs/formats.md` are not touched by any step. They conflict most of
all (51 and 30 of 164 merges), for another reason: every feature writes in them. That is
not part of this proposal.

## Questions for the owner

1. **The structure.** A: a head on each plan and a short roadmap (pick). B: one small
   file a piece of work. C: GitHub's issues.
2. **The ids.** A: one running number, `W103`, old slice names kept as "was 8c" (pick).
   B: the plan's letters and a number, `TURN-3`. C: keep the slice names as ids, and
   number only what has none.
3. **Plans that are wholly built.** A: moved to `design/built/` (pick). B: stay where
   they are, and only the head says so.
4. **The long files.** A: cut at their own headings, nothing reworded (pick). B: left
   whole, with a head. C: rewritten shorter.
5. **What is done and had no plan.** A: kept as a line in `docs/done.md` (pick). B: taken
   out as today, and git holds it.

Decided unless the owner objects:

- File names begin with the date the plan was begun.
- The head is a list, not a table: a table runs off a phone's screen.
- Known limits get a file of their own.
- Only the session that merges writes the roadmap and gives out ids.
- Nothing is rewritten shorter, and nothing moves while a session writes in it.

## What was not read

- The long files were not read whole by anyone: their headings were listed and parts
  were read. The shares of built and open in them are estimates.
- `docs/guide.md` and `docs/formats.md` were searched for work they track and for links
  to the plans, and not read through.
- Whether each of the roadmap's 118 items is still open was checked for five; two of
  the five were built.
- The hand-over notes outside the repository were not read: they are not docs of the
  repo.
