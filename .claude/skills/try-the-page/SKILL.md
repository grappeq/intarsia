---
name: try-the-page
description: Open the Intarsia page in the built-in browser with the current core and try a change by hand - rebuild the wasm, start the dev server, bring in a test STEP part, add tools. Use this whenever a change to the screen, or one the user would meet in the page, is to be looked at, tested or shown, whenever a tester is asked to try a change as a user would, and whenever the dev server will not start or the page shows the old behaviour, even if the request only says "check it in the browser" or "have a look".
---

# Trying the page by hand

The suites have no browser. Bugs between the core and the page (a control that does
nothing, a column not shown, three tabs placed and five cut) pass every suite and are
found only here. Work the page as a user would: clicks, typing, and reading what it shows.

## 1. Make the page current

In `web/`:

1. `npm ci` if `web/node_modules/occt-wasm` is missing. A fresh worktree lacks it.
2. `npm run wasm`, half a minute to a minute. Always after a change in `crates/`, and in
   a fresh worktree, which has no `web/src/wasm`. A page on an old core shows the old
   behaviour, and that reads as "the change does not work".

## 2. Start the dev server

`preview_start` with the name `web`, from `.claude/launch.json`. Never start it with a
shell command.

The server wants port 5173. When another server holds it, the launcher (`autoPort` in
`launch.json`) picks a free port and hands it to the server as `PORT`, which
`web/vite.config.ts` reads (a whole number from 1024 to 65535; `strictPort` keeps the
server on that port or fails). So several worktrees can each have a server:

- Use the address `preview_start` returns, never 5173 by assumption.
- The server exits at startup, or the page is not the one you expect: `preview_list` tells
  whether a server is one this session started. If it is, use it.
- A server another session started serves **that worktree's code, not yours**, whatever
  its port. Do not test against it, do not copy files into that worktree, and do not stop
  a program this session did not start. If you cannot get a server of your own, say
  plainly in your report that the page was not opened and why.

## 3. Bring in what the test needs

- **Tools.** The browser's profile starts with none: the Tools tab, then "Add the
  starter set".
- **A 3D part.** Use one of the project's own making, never the owner's files:
  1. In `tools/step-trial/`: `npm install --ignore-scripts`, then `node make-part.mjs`.
     It writes `test-part.step`, `test-part-inch.step` and `two-bodies.step` (git-ignored).
  2. Copy the file to `web/trial-data/` (git-ignored, served by the dev server).
  3. In the page, fetch it and drop it on the app, as a user's drop would arrive:

     ```js
     const blob = await (await fetch("/trial-data/test-part.step")).blob();
     const data = new DataTransfer();
     data.items.add(new File([blob], "test-part.step"));
     document.querySelector(".app").dispatchEvent(
       new DragEvent("drop", { dataTransfer: data, bubbles: true, cancelable: true }),
     );
     ```

     The page then says what came in ("test-part.step: a part 80 by 60 by 12 mm"). The
     first drop of a STEP file after the dev server starts can reload the page once,
     while the server makes the reader ready, and the drop is lost: do it again.

- **A project.** Draw one in the page, or load one of the fixtures the tests use.

## 4. Try it

- Do the headline case in the owner's words first, then the cases that might break it.
- Read the page as text (`read_page`, `get_page_text`) for what it says; take a
  screenshot for how it looks. Find an element before clicking it: a guessed selector
  that matches nothing is the usual error here.
- The pane's tools are named `mcp__Claude_Browser__*`. A screenshot is the `computer`
  tool with action `screenshot`, and a drag is its `left_click_drag`: there is no tool of
  either name by itself.
- A screenshot or a script times out while the pane is hidden: show the pane first.
- Check the console for errors after each step that builds or imports.
- Time what a user waits for. A build that takes many seconds in the page is a finding,
  whatever the suites say.

## Rules

- **The pairing dialog is the owner's.** If the page asks "Let an AI agent work in this
  app?", do not click Allow, and do not replace or silence a dialog of the page. Work
  the page by hand instead; the `inlay-cam` agent tools are for when the owner has
  paired the page themself.
- **One at the browser at a time.** Do not try the page while a builder is saving files
  in the same tree: every save reloads the page and loses what was brought in. Two
  testers do not share the pane.
- **Leave nothing behind.** `web/trial-data/` and the made STEP files are git-ignored;
  anything else you write goes in the scratchpad. Stop the server you started when the
  session is done with it.

## Report

Say what was opened and done, what was seen (with a screenshot for a change to how the
screen looks), and what was not tried. "Not opened in the browser" is said in so many
words, never left out.
