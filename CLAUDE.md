# Working on Intarsia

Intarsia makes CNC toolpaths in the browser. The owner cuts real material with the files
it writes: a wrong cut is the costly kind of bug.

## Where things live

| Folder | What it is |
|---|---|
| `crates/inlay-core` | Geometry, toolpaths, simulation, G-code. The core |
| `crates/inlay-wasm` | The core as the page calls it |
| `crates/inlay-server` | The server that serves the page and keeps a tool list |
| `web/` | The page (React, vite). `src/state` holds the model and store, `src/components` the screen, `src/agent` the commands an agent drives the page with |
| `mcp/` | The MCP server that passes an agent's calls to the page |
| `vendor/` | Other crates, changed, used through `[patch.crates-io]` |
| `tools/step-trial` | Makes the test STEP parts |
| `docs/` | `roadmap.md` (what is open), `guide.md`, `formats.md`, `design/` (the plans) |

Some files are too long to read whole. Search them, then read the part needed:
`crates/inlay-core/src/project.rs`, `timeline.rs`,
`web/src/app.css`, `web/src/agent/commands.ts`, `docs/design/plan.md`,
`docs/design/3d-plan.md`.

The build of a step's file is in `crates/inlay-core/src/build/`, a file per concern
(`pocket.rs`, `contour.rs`, `drill.rs`, ...), with its tests in `build/tests/` under the
same name. The code files stay under 1,600 lines; the largest test files are near 2,400.

## Where new code goes

- **A new kind of step, or a new concern, gets a file of its own**, with its tests in a
  file beside it: in the core under `build/` and `build/tests/`, elsewhere next to what
  it belongs with. Do not add it to the nearest long file because its siblings are there:
  that is how `build.rs` came to 33,779 lines in a month, a little in each of 150 commits.
- **No file's code, and no file's tests, pass 2,500 lines.** The file-size guard of
  `npm run check` fails on it. The six files that were over when the guard came are
  listed in `scripts/size-exceptions.json` with their sizes, and fail once they have
  grown by more than a twentieth: add to one of them only what cannot live elsewhere,
  and put the rest in a new file. The numbers in that list only go down: lower one when
  its file has shrunk, and never raise one or add a file to make the guard pass. That
  is the owner's to allow.
- **A builder does not split a file as part of another slice.** If a slice would take a
  file past the limit, or can only go into a listed file, it puts the new work in a new
  file where it can, and otherwise stops and reports: a split is a slice of its own,
  moved as it is, with nothing else changed in it.

## Commands

| What | Where | Command | Takes about |
|---|---|---|---|
| Everything quick: the guard, the page's and the MCP tests | root | `npm run check` | 15 s |
| Everything CI runs, side by side, with one summary | root | `npm run check -- --full` | 3.5 minutes, 5 after a change in `crates/` |
| No scratch files in the tree, no file grown too long, no page path leaving `web/` | root | `npm run check -- --guard` | 1 s |
| Core tests | root | `cargo test --workspace` | 5 minutes: 2 to build, 3 to run |
| Page tests | `web/` | `npm test` | 10 s |
| MCP tests and the check's own | root | `npm test` | 4 s |
| Types and build of the page | `web/` | `npm run build` | 5 s |
| The core for the page | `web/` | `npm run wasm` | 1 minute |

- Before handing work over, `npm run check` for a change to the page or the MCP server,
  `npm run check -- --full` for a change in `crates/`. Run the full check in the
  background.
- The full check runs the core's tests, the page's steps and the MCP tests at the same
  time, and prints each step's output whole when that step ends. It builds the core for
  the page only when `crates/inlay-core`, `crates/inlay-wasm`, `vendor/` or a root Cargo
  file differs from what it last built the core from, and says UP TO DATE otherwise. A
  core built by hand with `npm run wasm` is built again by the next full check. It is
  the one command that may run beside its own cargo: start no other cargo while it runs.
- The times are for a quiet machine. With another session building they double.
- CI takes 8 minutes. It runs the same tests another way: the core's in six shards with
  `cargo nextest`, each test in a process of its own. A test must not lean on another
  test having run before it in the same process. A test that asserts how long something
  took is named in `.config/nextest.toml`, so that CI runs it with nothing beside it.

- A fresh worktree has no `web/node_modules` and no `web/src/wasm`: run `npm ci` and
  `npm run wasm` in `web/` before the page's tests or the page itself.
- After any change in `crates/`, run `npm run wasm` again before the page's tests or a
  look in the browser. The page otherwise runs the old core.
- To look at the page, use the `try-the-page` skill.

## Habits that save time here

- Change files with the Edit and Write tools. A script fed to bash or python through a
  quoted heredoc fails here on its quotes. For a change in many places, write the script
  to the scratchpad with Write, then run it.
- No `sleep` to wait for a build or a test: run the command in the background and wait
  for its notice.
- Run one `cargo` at a time in a tree: a second waits on the build folder's lock.
- A test of the core that loops over cases which do not depend on one another, and takes
  more than about 30 s, is written as a test a case: the tests run side by side, and one
  long test holds up the whole run. `build/tests/down_to_part/down_to_the_part/cases.rs`
  shows a way.
- A test of the page has 30 s, set once in `web/vite.config.ts`: do not set a limit in a
  test.
- Scratch files, probes and throwaway tests go in the scratchpad, never in the tree.
  `git status` shows only the change itself when the work is handed over.

## Rules of the owner

- What a user or an agent reads says **material**, not wood, where any stock is meant.
- No wall of text on the screen: lists and summaries hold short facts, and longer notes
  go to the detail of the thing they belong to.
- For anything that changes the screen, a mockup first, published as an Artifact, and
  the owner's word before building.
- The owner's own STEP files are for testing only. Neither they, nor anything made from
  them, nor their names or paths go into a committed file. The STEP reader (`occt-wasm`)
  is fetched by `npm`, not committed.
- A commit message is plain sentences that say what is now true, with no attribution
  lines. Do not push to main unless the owner asked for it.

## Agents and their models

Definitions are in `.claude/agents/`: `builder-core`, `builder`, `tester`, `reviewer`.
Name the agent type and the brief holds only what is this task's: for a builder the
slice, what done looks like, the commit to start from and the files it may touch; for a
tester or a reviewer the goal and the diff. This part is for the session that starts
agents.

- **Geometry, toolpaths, simulation and G-code in `crates/inlay-core`**: `builder-core`
  (opus). A fault there makes a wrong cut.
- **The page's layout and wording, docs, agent command plumbing, renames**: `builder`
  (sonnet).
- **Tester and reviewer**: sonnet.
- **Searching and fetching** (Explore, web fetch): always name `sonnet` or `haiku`. With
  no model named they run on the session's model.
- **One slice, one fresh builder**, briefed from the plan and the commit to start from.
  Do not carry a builder on to the next slice, and do not resume one whose context has
  passed about 300,000 tokens: start a fresh one with what it needs to know.
- **At most two opus builders at once**, counted across every session at work on the
  repo, so that a usage limit does not stop everything.
- A builder cannot ask a question while it runs: it stops and reports the open choice,
  and the session answers by starting it again or a fresh one.
- An agent in a worktree of its own starts from main, not from the session's commit:
  give it the commit's hash and have it check `git log -1` before it starts.

## Every change

1. **Tests.** Cover what was built or mended with tests, in the suite of the part changed:
   - `web/`: `npm test` (vitest, no DOM: keep what is to be tested free of the window)
   - `crates/`: `cargo test`
   - `mcp/`: `npm test` at the root
2. **Independent testing and review.** When the work is done and its tests pass, start a
   `tester` and a `reviewer` at the same time:
   - **The tester** runs the suites, tries the change as a user would, and looks for the
     cases that break it.
   - **The reviewer** reads the diff for bugs, for what it breaks elsewhere, and for
     what is not tested.

   Give each the goal and the diff, not your own conclusions about it. For a change of
   wording, styles or documentation only, one reviewer is enough.
3. **Mend what they find**, with a test for each bug, and tell the user what was found and
   what was left as it is, and why.
