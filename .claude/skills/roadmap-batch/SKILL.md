---
name: roadmap-batch
description: Take items from docs/roadmap.md through to main - pick them with the owner, build each in a session of its own, merge the sessions into main one at a time with the full check passed on each merged tree, then bring the roadmap up to date and report. Use this whenever the owner asks what to pick from the roadmap next, asks to spawn sessions or subsessions for roadmap items or features, asks to merge the sessions or branches into main, or asks to tidy the roadmap after work has landed, even if they name only one of these steps.
---

# A batch of roadmap items, from picking to main

This session is the one that orchestrates. It builds nothing itself: each item is built in
a session of its own, and this session picks, briefs, answers questions between sessions,
merges, and reports. The owner may ask for one stage only; start at that stage.

CLAUDE.md's rules for every change (tests, a tester and a reviewer, mending) hold for each
session and for anything this session changes itself.

## 1. Pick

Read `docs/roadmap.md` whole, and the list on top of each plan its table names as having
work open. Offer a short list, not the whole file:

- what is ready to build and worth most, with one line of why for each;
- what waits on the owner's decision, as a question, since nothing can start on it;
- which of the picks can run at the same time.

Two items can run at the same time when they do not change the same files and neither
needs the other's result. When one builds on another (a second change to tabs, say), start
it after the first is on main, or give it to the session that built the first, which has
the context.

The owner chooses. Do not start sessions on a guess.

### What the owner must decide first

Before any session starts, read each picked item for choices the owner would mind: what
is in and what is left out, what is cut or warned of, how two ways of doing one thing
live together. Ask them all at once, before building, with the `explain-a-choice` skill:
a picture a question, then one line each.
A choice found after the build is paid for twice: once to build it and once to cut it
back, as with the tapered ball tools that were built overnight and left out the next
morning.

A choice that turns up while a session builds goes to the owner the same way, and the
session waits on that part only.

## 2. Start one session per item

Each session gets its own worktree, and each item its own session: a worktree named for
one item that goes on to build others is one nobody can find later. When an item is on
main its session is done; the next item starts fresh from main's new tip, unless it
builds on the first and needs what that session knows.

Small mends that touch different files go together in one session, with one tester and
one reviewer for them all: a session and a full round for each nine-line mend costs more
than the mends. Before an old item is picked, check that the fault can still be reached.

**Name the session's model** when starting it. A session mostly briefs, waits and
commits: `sonnet` for the page, wording and docs, and for small mends outside
`crates/inlay-core`; `opus` where the session itself must judge geometry or a plan,
which is any item that changes the core. The costliest model is for a session the owner
asks to have on it. The builders' models are the agent definitions', whatever the
session runs on.

Its brief holds what is this item's. `CLAUDE.md` is read by the session and is not said
again in the brief. It says:

- **The item**, by its id and in the roadmap's or its plan's words, and what done looks like.
- **Where it lives**: the crates, the page's files, the agent commands it will likely touch.
- **The commit to start from**: main's tip by its hash. A worktree does not start from
  main unless told, and a session on an old commit rebuilds what is already there.
- **A mockup first, for anything that changes the screen**: publish it as an Artifact and
  wait for the owner's look before building. Ask the owner once whether sessions should
  wait for them; they have said yes before.
- **Version numbers it may claim** (see below), and that it gives out no id: work it finds
  it writes as a `W?` line in its plan's list, or names in its report where there is no
  list to write to.
- **Not to push to main.** It commits on its own branch and reports the branch and what
  it left undone or unverified. Its push would be refused anyway, and merging here is
  what lets the suites run on the merged tree.
- **Which builders it uses**, by CLAUDE.md's rule: `builder-core` (opus) for geometry,
  toolpaths, simulation and G-code in `crates/inlay-core`, `builder` (sonnet) for the
  rest; one fresh builder per slice, none carried on to the next; at most two opus
  builders at once.

Count the opus builders across all the sessions of the batch, not in each: sessions that
each start two will together reach the usage limit, and a limit stops every session at
once. When the limit is near, merge what is finished before starting more.

### Version numbers

Two sessions that each raise the project file's `formatVersion` (or the tool library's
version) will both take the next number. Before starting sessions, read the current
numbers on main and give each session that may need one its own, in the order the merges
are planned. Tell a session when the order changes. A session that turns out not to need
its number says so, and the next ones move down only if they have not yet been merged.

### Ids

An id (`W103`) is given only by this session, on main, with `npm run roadmap:number`, at
two moments: before sessions start, for the lines of a new plan's list, so that a session
is briefed by its item's id; and when a branch is merged, for the `W?` lines its session
wrote. No session takes a number itself, so two cannot take the same one.

## 3. While they run

Keep one table of the batch and show it whenever the owner asks where things stand, and
unasked when a session finishes, stops or waits:

| Item | Session | Branch | State | Waits for |
|---|---|---|---|---|

State is one of: building, testing, waits for the owner, stopped by the usage limit,
finished and not merged, on main. Take it from the session itself (its latest report, its
branch's last commit), not from memory: "waiting on its own background work" has been
said of a session that was done. A session that has said nothing for long is asked where
it stands before the owner has to ask.

- **A notice with no news gets one line and no tool call.** "None of the sessions you
  started is working now", while they wait for the owner, changes nothing: do not read
  git or the sessions again for it. The owner may have answered a session directly:
  read its last report, not its whole history.
- **A session reports to this one twice at most**: when it is ready to merge and when it
  is blocked. Its report is ten lines and the path of its hand-over note.
- **A fresh orchestrator for each wave.** When a wave is merged, write where things
  stand (the table, what waits for the owner, the versions) to a note, and offer the
  owner a fresh session that starts from it. A session that orchestrates for days reads
  its whole history at every turn.
- Pass the owner's words on a mockup to its session as they said them.
- When a session asks something another session's work answers, answer from that work.
- A note from a session is its report, not proof. Read the diff before saying it is done.
- Do not start a session that builds on one still running.

## 4. Merge into main, one at a time

Only when the owner has asked for the merge. One at a time, because each merge changes
what the next one meets, and a failure is then one branch's.

Order: removals and small changes first, the largest last, and a branch before one that
builds on it.

For each branch:

1. **Merge** main's tip with the branch, in this worktree.
2. **Conflicts.** Nearly all are two branches adding at the same place (a section of
   `docs/design/plan.md`, a line of `docs/formats.md`, the roadmap): keep both.
   - A long description on one line, as in `web/src/agent/commands.ts` and
     `mcp/src/commands.json`: split each side at the ends of its clauses onto lines of
     their own, run `git merge-file`, and join the lines again. Both files must end the
     same.
   - One branch deleted a file the other changed: the deletion stands when it was the
     point of that branch. Carry what the other branch needed from the file to where it
     now belongs, or drop it and say so.
   - A list's count on its `Plan of` line, and the roadmap's table of the plans: take
     either side, settle the lists' own lines by keeping both, then run
     `npm run roadmap`, which writes both anew. Run it after every merge before the full
     check, which fails on a count or a table that is out of date.
3. **Look for what git does not see.** A branch can use what an earlier merge took away,
   with no conflict: after a removal, search the merged tree for the removed names in the
   code, the tests and the docs.
4. **Run the full check on the merged tree**: `npm run check -- --full`, in the
   background. Note the counts. A failure is mended here, with a test, or goes back to
   the branch's session. Only where the merge is a fast-forward to the very commit its
   session passed the full check on, with nothing uncommitted and this main's tip
   already merged in, does that run stand.
5. **Commit and push to main**, with a message in the repository's way: plain sentences
   that say what is now true. No attribution lines.
6. Go on to the next branch from the new tip.

What this session changes while merging is a change like any other: say it in the report.

## 5. Bring the roadmap and the lists up to date

A piece of work is written down once: in the list on top of its plan, or, where it has no
plan, in `docs/roadmap.md`. The form is in `docs/design/docs-structure-proposal.md`. Only
this session writes `docs/roadmap.md` and `docs/done.md`, and only it gives out ids. For
each merged branch:

- **In a plan's list**, see that the session ticked its line with the date and the commit
  or pull request, and that what it left is there as lines of their own.
- **Work with no plan**: move what was built from the roadmap to `docs/done.md`, as a
  ticked line with the date and the commit or pull request, the newest first. Put what the session
  left and what waits for the owner's word into the roadmap as `- W? ` lines. An item
  longer than four lines keeps its title in the roadmap and stands whole in
  `docs/roadmap-detail.md`.
- **Numbers**: `npm run roadmap:number` gives every `W?` its id, then `npm run roadmap`
  writes the counts and the table of the plans. An id is never changed or used again.
- Name under "Waits for your word" each line of a plan that waits for the owner, by its id.
- What is built and only not yet tried, on the machine or in the browser, is not
  tracked in the roadmap or in a list: the owner tests as they go. It goes in the report,
  under "Not verified".
- A recorded limit that is not planned is not an item to build: it goes to
  `docs/limits.md`, as a `- W? ` line like any item. Keep the conditions and dates an item carried; shortening is where
  they get lost.

Then one reviewer on a cheaper model, given the files before and after: is any open item
lost, and does any line say more than the old text or the sessions' reports support?
Mend what it finds. No tester is needed when only documentation changed.

## 6. Report

Plain words, short lists, no wall of text:

- **What went into main**: a table of order, work, and main's commit after it.
- **The suites**: the counts after the last code merge.
- **What changed while merging**: conflicts and how each was settled, anything cut or
  carried over.
- **Versions now**: the project file's and the tool library's, and what raised them.
- **The roadmap**: the ids given, what went to `docs/done.md`, and what the reviewer found
  and what was mended.
- **Not verified**: what no one opened in the browser, what was not measured, what was
  not tried on the machine. This part matters most to the owner, who cuts real material
  with the result.

Then offer to archive the finished sessions, and do it only on the owner's yes.
