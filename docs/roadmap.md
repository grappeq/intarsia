# Roadmap

What is still to do, in one place. An item leaves this list when it is done; what was done,
and why it was done that way, is in [design/plan.md](design/plan.md).

The list is sorted by what an item waits for:

| Section | What it holds |
|---|---|
| [To try](#to-try-on-the-machine-and-in-the-real-programs) | Built, and not yet seen on the machine or in the real programs |
| [To decide](#to-decide) | Waits for the owner's word |
| [To build](#to-build) | Not built, by area; some of it only if it is wanted |
| [Known limits](#known-limits-left-as-they-are) | Looked at and left |
| [Further out](#further-out) | What version 1 was not to do |

Within a section the order is the order to take things in, where there is one.

## To try on the machine and in the real programs

Built and checked in tests and in the simulation only. Most of it is the owner's.

**On the machine**

- **A first part from a STEP file.** Cut it, measure it against the drawing, and hold it
  against the stock as the app works it out. It is what is left of stages 3 and 4 of
  [design/3d-plan.md](design/3d-plan.md); nothing of either has been on the machine.
- **The holder and the Z travel.** Set the holder's numbers under Settings, Machine from
  your own machine, and seat a bit within the range a file gives. Whether the range holds
  on the machine, with the holder 1 mm off the wood, is not seen; nor is a clamp or a
  spoilboard, which the app does not know.
- **Drilling.** The pecks are plain moves, not a canned cycle (G83). To watch for: whether
  a full lift between pecks is needed in wood at all, and a spot for a drill that wanders
  on the surface. The wait between pecks is written as `G4 S` and whole seconds, which the
  Carvera Community Firmware is known to take from files of another project; it has not
  been run from this app, nor on Makera's own firmware.
- **Chamfers in passes.** A chamfer's passes are planned against the row's groove, and wide
  bevels are cut in layers. To watch for: a layered bevel's time, and how a
  corner-rounding bit's shallower last passes cut. Not yet seen in the running app either.
- **The ring round a part, in brass.** An agent saw it shallower at a plate's ends than
  along its sides, which the reading of the code does not bear out. Cut it again on that
  part before the ring's depth, under "To build", is taken up.
- **A helix into a pocket.** With the setup's helix on, an end mill goes down round
  arcs with Z, about two to a turn. To watch for: that the machine runs them at an even
  speed and depth, as the firmware's source says it does, and how chips clear from the
  hole a helix opens in brass.
- **A bevel along part of a rim.** A chamfer tied to the model cuts it along its stretch,
  ramped in, and stops short where the part goes on past an end. To watch for: what is
  left at such an end against what the warning says, and the corner where two meet.
- **A pocket down to the part.** Nothing of it has been cut. To watch for: the stairs it
  leaves on a slope, a floor after it that a later step starts on, and how much time the
  lifts between levels cost. Nor has one held to a part's slopes been cut, nor one set to
  "Only what is left": for that, to watch for a small tool's step after a large tool's
  meeting the wood the stock says is left, and the fins that may stay along walls.
- **A groove cut with a ball end mill.** A contour takes a ball end mill for a
  round-bottomed groove; none has been cut. To watch for: the groove's width against the
  one the panel gives, and the feed, which is raised by up to twice for the thin chip of
  the ball's curve (see "To decide").
- **From and To, and the wood that stands.** A start typed for a shape or a level, a To
  typed short of a floor to leave material on it, and a short end mill let down into wood
  by its reach. Nothing of it has been cut. To watch for: that a pocket cut from a typed
  start meets the wood the simulation says it does, a short bit that is let into an inner
  pocket after the outer is cleared round it, and the "Run this after" line against the
  order the files are run in.
- **A milled thread.** Thread milling was built on 2026-12-13 and no thread has been cut.
  To watch for: whether a screw fits, and "Looser by" against it; very small arcs on the
  Carvera's firmware; and the passes, which are of equal area (0.122, 0.152 and 0.175 mm
  for the M1.4 bit, where the owner's later runs from Fusion used 0.149 for the middle
  one).
- **The thread mills under a loupe.** The flat on a tooth's tip and the neck's width are
  on neither shop's page. Until the tip flat is measured and typed on the tool's sheet,
  nothing is taken back for the cutter's size.
- **The brass job with "Only what is left".** A 1 mm tool over the whole part took 468
  minutes. The small case of it went from 9.99 minutes to 0.83; the job's own time has
  not been measured, as its file is not in the repository. Nor has it been measured with
  a pocket down to the part set to "Only what is left": on the test parts a 3.175 mm
  tool's step after a 6 mm one's took 1.4 to 6.1 minutes where clearing everything took
  12.9 to 46.5.
- **A notch cut on its own.** Since 2026-12-19 a part's level is split where its flat
  floors lie apart, and a notch cut alone runs out through its mouth into what an
  earlier step really cleared: a level cleared from the notch's start and no less deep,
  or a hole a pocket has cut right through. Nothing of it has been cut. To watch for:
  the two corners at a notch's mouth, after a large bit for the hole or the floor and a
  small one for the notches; what the earlier bit left in the hole's corners, which the
  notch's bit is to leave standing; and a mouth that stayed a wall.
- **More than one setup.** Nothing of it has been cut on the machine. First a small
  two-sided part (the turn over, slices 1 to 3), then a cut standing on an edge
  (slice 5). The time of a quarter turn was measured natively only (32 to 144 ms, up to
  553 ms on a slower build), not in the browser. See
  [design/setups-plan.md](design/setups-plan.md).

**In the real programs and the browser**

- **A level's pieces, in the page.** A level whose flat floors lie apart is a level for
  each floor, and one for what of it lies over something deeper (C, C1, C2...). Tried on
  2026-12-19 on a part of the owner's and on a made part with 14 notches, by scripts
  against the page, the browser's pane being hidden: the pieces and their rows, a pocket
  of every piece building the file it built whole, the notches alone running out to a
  hole cut first with no material left and no cut into the part, the open sides staying
  walls with the hole not yet cut, and undo after "Write the shapes anew". Not seen: the
  stock at the notches with the eye, as no picture was taken; a new version of a part's
  file; a part standing on its side; a notch no tool fits; a rapid move's alert over a
  notch, which a test holds.
- **More than one setup, in the page and through an agent.** Not seen in the browser:
  G-code headers, save and load, undo, and dragging a step across a turn; a second turn
  and a part cut loose (tests only); the table of what is left at phone width; a sloped
  face refused, a long press, two turns onto different edges, and dark mode; a part laid
  down again, two edges, and a spin with the check from an edge. How smooth the 3D
  view's swing looks when a turn step's arrows are clicked (the browser was throttled
  when tried); the camera wiring has no test; a project with no 3D part was not tried.
  The agent commands for turns, underside shapes and edges were never driven through MCP
  against a real page.
- **The alert for rapid moves through material, in the page.** Seen in a browser on a
  test part with a From typed for one level, at a usual width: the red block with the
  level, a move's facts and the cause, the red mark on the chip and the Export row, the
  moves in 3D, and "Go to From" scrolling to its row; at a phone's width the red block
  only. Not seen: moves over several levels, the cause "material never cut above the
  part's top", the block in a step's own panel, the red callout for problems of other
  kinds, and the Export row and the 3D view at a phone's width.
- **A step beside a pocket down to the part, in the page.** Since 2026-12-18 a step that
  needs no part builds at once. It was tried against the real core by script, not by hand
  in a browser, and before its last mend: that a facing which takes the material above
  from the list waits for every part rests on one test.
- **`step_update` changing a thread's mill**, through the relay with a real page. Held by
  tests only; a thread on a part's holes and undo after the change have no test.
- **The libraries the app writes**, imported into Makera CAM, Makera Studio and Fusion
  360. They match the old tooling library's output byte for byte for a made-up list, and
  have not been opened in the programs themselves.
- **A real, full-size tool list** through the list, the sheet and the writers. Everything
  so far was checked with made-up lists of about ten tools.
- **The card of a bit, with real tools.** Its profile buttons were looked at with made-up
  profiles only: the lists the app was tried with have no row on a profile.
- **An agent from the hosted page**, in Chrome, Edge and Firefox, where the browser asks
  whether the site may reach this computer. It was checked against a page on this
  computer.
- **A pocket down to the part, on a large real part.** How long its paths take in a
  browser and how much memory they need were not measured; it was looked at on a small
  hand-made part only, and before the holder's check was merged in.
- **A part's slopes, in the page.** The part's row, picking in the drawing and in 3D, a
  pocket's rows, building in rows and rings, "Only what is left", a reload and a phone's
  width were tried by a tester in the browser. Not tried there, and held by tests only:
  the Shift and drag box over slopes, undo and redo through steps on slopes, a 6 mm bit,
  and saving to a file and loading it back. Not timed: finding the slopes of a real part
  with tens of thousands of triangles, and a part with slopes in the 3D view, which is
  worked out twice. Not probed by the tester at all: two parts with slopes in one step,
  and a slot at 0.09 mm a pass with two tools.
- **"Only what is left" for a pocket down to the part, in the page.** The tick on the
  panel and the step's line were not tried in a browser by the session that built them.
- **A thread, in the page.** A thread on a part's hole was added and built in a browser,
  and the panel, the picture and the refusals read. After the last mends only the panel's
  reach warning was looked at again; the dashed circles of the drilled holes in the
  drawing were not.
- **Fields in a row, in the page.** Since 2026-12-14 a row where one field has small
  text under its box keeps the boxes on one line, by a rule in the shared style sheet;
  seen for the thread step's Passes and Looser by at the usual width and at 375 px. Not
  seen: rows that show only once shapes and tools are picked (tabs, per-row fields),
  widths between 375 and 1024 px, and the holes' caption ("All 8 holes are that wide")
  with a real part. A select beside a number box still sits 3 px off. M7×1 is in the
  thread list; its largest bore, 6.153, was not checked against a quoted table.
- **A ball end mill, in the page.** The side view with a ball's round nose, and the last
  mends to its rows (the ridge of a suggested row, a typed ridge setting the stepover, a
  line held to the ball's diameter) were not seen in a browser.
- **The depth table and the side view, in the page.** Grouped rows, levels lettered A, B,
  C, From and To, the warnings with their buttons, and the dragged lines of the side view
  were looked at in tests, not by hand on a real part: how the table reads with a part of
  many levels, dragging on a phone, and one pocket inside another with the wood known and
  not.
- **A bevel along part of a rim, in the page.** It was looked at on one hand-made part
  before its last mends. Picking a stretch in 3D was not tried by hand.
- **A whole step with the holder's numbers set.** Only the rows under Settings, Machine
  were looked at; a file's stick-out range was not seen in the page.
- **A helix in the 3D view**, and its tick in a step's own setup. Seen in tests only.
- **An agent changing the toolpath defaults.** The page asks the user to allow it; the
  answer "Allow" was not tried in a browser, nor the commands through the relay.
- **Undo after deleting a shape that an inlay used**, with the inlay changed since. The
  code keeps the inlay's present settings; it has not been tried in the app.
- **The mark in the list for a step that runs mostly in the air.** Seen in tests, not in
  the browser.

## To decide

**Cutting**

- **More than one setup.** Left for later by the owner's decision of 2026-11-29, which
  the owner took back on 2026-12-18 by asking for a plan:
  [design/setups-plan.md](design/setups-plan.md). In a job in brass each setup's check
  was clean, and together they left a web 0.36 mm thick along both ends of a plate. A
  first part of it, built: the turn by hand, with what is left between the sides, what
  still joins, and any quarter turn with the check from the side a cut was made on. It
  also covers an indexed 4th axis. The plan holds what is built, what the owner decided
  and the points still to decide. What waits for the owner's word:
  - **Finding the origin again (slice 4) was set aside by the owner on 2026-12-20**, and
    slice 5 (any quarter turn by hand) taken up first. Until it is built the origin after
    a turn is the stock's corner at the L-bracket, and an error in the stock's size lies
    whole across the line of the turn, which the page does not say. An early core of it
    is on main and cannot be reached from the page; its reworked mockup (pins in the
    bed's own holes) asks ten questions that wait for the owner. The plan holds where it
    stands, under its slice 4.
  - **A side on an edge that holds cutting steps and is not checked**: a quiet line now,
    or a warning. It matters less since the check from an edge was built.
  - **The reach of a web from a part**: one cell now; the suggestion is to make it mm.
  - **A cut-off thickness below which a web is said.**
  - **Tabs after a turn about X then about Y** stand where side 1's stood; the suggestion
    is to keep it.
  - **A turn that changes nothing** is written as spin left then spin right: the wording.
  - **From the plan's section "Any angle"**: whether one list may mix turns by hand and
    turns of the axis (suggestion: no, settle in slice 6); whether a cell and a half
    fuller at a slant is close enough, with what still joins unsaid there (suggestion:
    yes, once measured); and when to build slice 5c, under "To build".
- **A contour beside a ring one tool wide** is told "a rapid move goes through the
  stock", rightly: the finishing allowance puts the first lap 0.1 mm outside the ring.
  Either the message says why, or the move between laps looks at the stock.
- **A note for a mended outline**, or for a piece left out for being narrower than a
  thousandth of a millimetre. Today nothing is said.

- **A ball end mill's feed, raised for its curve.** The feed per tooth suggested for a
  ball end mill is raised, by at most twice, for the chip the ball's curve thins. It was
  not asked for when the ball end mill was built on 2026-12-13, and waits for the owner's
  yes or no.
- **A picked slope's look.** A slope of a part is drawn hatched; one that is picked is
  solid blue, not hatched. Whether it should stay hatched is the owner's to say.
- **The two guards of a pocket held to slopes** (the stair at the bound and the strict
  start): keep them or take them out. Since 2026-12-13 the simulation reports a rapid
  move only where material reaches more than 0.02 mm into the bit's side, or stands
  under it. Measured without the guards, the side went at most 0.0097 mm into standing
  wood over 9,068 such pockets at 0.5 mm a pass and up, and 0.0026 mm over 626 at
  0.1 mm (a run that stopped at 626 of 728 for lack of memory); an outline's pocket
  touches by up to 0.0112 mm today. On paper more than 0.02 mm is possible without them;
  none was found. They are what makes the file slow past the stair's cap. The session
  that measured would take them out, as a task of its own.
- **The floor with all its notches in one click, with a pocket open.** With no step open
  a second click on a piece picks the floor with all its notches. With a pocket open a
  click on a picked level takes it out, as it did before, so there the notches are added
  one by one, or the whole part by a double click.
- **A note when a notch's mouth stays a wall.** With the floor cut otherwise than its
  notches the tool stays behind the mouth, and only "Not cut as drawn" grows. A short
  note could say why.
- **A least stepdown, or a most to the passes.** A stepdown that is no number above 0 is
  refused since 2026-12-18; a tiny one above 0 still passes. At a millionth of a
  millimetre a contour made 144 million segments in 190 s, and a smaller one would run
  out of memory.

**Tools**

- **The tapered ball-nose bit**, put off by the owner on 2026-12-13. It was built as a
  kind of its own in the tool list, with the tool list's file at version 4, and then
  taken out again; that work is kept on the local branch
  `claude/stage-6-with-tapered-ball`, not on main. Take it up from there, or drop it.
  Version 4 of the tool list's file has since gone to thread milling, so the branch's
  number would have to move.
- **A starter row that says it is Makera's and untested here.** Makera's presets are not
  sized for a full-width slot on a Carvera Air, which the app takes a plain row to be
  safe for. The feeds model warns for 19 of the set's 246 rows, all in aluminium, brass
  or copper on the small end mills and engravers, and for no wood row.
- **Rows on Clearing and Facing for the starter set, from the feeds model.** Makera has
  one preset for each tool and material, so the two profiles are not added with the set
  and a bit of the set starts every operation on its plain row. Rows from the feeds model
  would in places be slower than Makera's plain row.
- **A wider V-bit in the starter set, or a shallower engagement for a new inlay.** The
  set's engraving bits are as wide as their shank, 3.175 mm, so the 60° one reaches about
  2.6 mm deep: less than a new V-carve inlay's 3 mm engagement plus glue gap.
- **"Starts in", a setting on a profile.** Which profile a bit starts on is read from the
  profile's name (`USE_WORDS` in `model.ts`), which a name in another language misses.
  Nothing moves a bit that was chosen before, and the core does not do this: a project
  written by hand or by an agent says its `rowProfiles` itself.
- **An export for a Makera app that no tool goes to** writes an empty library and says
  only "0 tools". The starter set's tools go to neither app. A warning, or the menu item
  off.
- **Whether "Cancel" on a tool's sheet should ask** before it drops changes. It does not.
- **A thread changed by an agent, against the panel.** Since 2026-12-18 `step_update`
  picks the mill by the panel's rule when a thread's width or pitch changes. Two things
  differ still:
  - The panel sets the hole back to the usual drill; the agent keeps a typed hole, and a
    hole that no longer fits is refused or warned of at the build.
  - `step_add` picks by another rule than the panel: where the chosen mill has the new
    thread's pitch and another mill is sold for the new thread exactly, the panel and
    `step_update` keep the chosen one, and `step_add`'s rule would switch.

**The page and the repository**

- **One undo history for the drawing and the steps.** Changes to steps are not in the
  undo history, which is the drawing's.
- **The README's screenshots.** They are taken by a script that drives a browser, which
  is not in the repository, and so is their drawing. Keep both here, so that the pictures
  can be taken again when the screens change.

## To build

### Cutting

- **A spring pass**, for contours and chamfers: the last pass run again at a feed of its
  own. Today it is a second step with its stepdown changed so that it cuts nothing new.
- **A depth for the ring round a part.** A pocket on a part's outline with a margin takes
  the ring's depth from the part's open levels: there is no setting for it, and the build
  does not say its floor. To do: a depth, fixed or right through, and the floor in the
  build. After the ring is cut again, under "To try".
- **Tabs placed on the cut that frees a plug's blank.** A contour and a flat inlay of
  loose inserts take tabs placed by hand and edges kept free. The cut that frees the
  blank of a V-carve plug, or of a flat inlay on a backer, is a rectangle worked out from
  a margin, not a shape, and keeps worked-out tabs only.
- **"Only what is left", for material cut partway.** Material an earlier step cut partway
  is not told from material untouched, so it is cleared over its whole area.
- **Numbers a step changes**, what is left:
  - The cut that frees a plug cannot be changed; it runs the plain row as it is.
  - An inlay's pocket and plug take the same changes, though they may be in two materials.
  - Changes for a bit taken out of a step stay in the file.
  - A changed number is checked against the machine's top speed and the bit's width, and
    not by the feeds model.
- **A chamfer all round a rim ramps in.** One along part of a rim does; one all round
  still plunges straight down. Changing it moves G-code that tests hold by hash.
- **Numbers of a row that the build does not refuse.** A stepdown that is no number above
  0 is refused in words by the build, and before a build by the tool's sheet, by the
  agent's commands and by the project's validation (`validate_tools`), so only a project
  that was not validated got to the panic. Found by reading while that was mended on
  2026-12-18, and not tested or mended; whether the page and the validation refuse these
  first was not checked:
  - A stepover of 0 or less: the pattern in rings runs without end; the pattern side to
    side makes rows without end at 0, and below 0 one row, leaving the rest uncut
    without a word.
  - A feed, plunge or spindle speed of 0 is a build error worded "Internal error: the
    G-code does not read back".
  - The cut that frees a flat inlay's blank drops any error from its profile.
  - The refusal of a stepdown does not say where the number is changed, and refuses a
    thread mill too, which is not cut by its stepdown. None of the page's own refusals of
    such a row has a test for stepdown.
- **Sawing as the machine would see it.** What the saw leaves is one typed height, level;
  a hand saw leaves neither.

Recorded as limits, and not planned:

- **Holes.** An end mill plunged for a hole is not checked for cutting at its centre: the
  tool list does not say. No operation bores a hole wider than its tool but a pocket or
  an inside contour.
- **Inserts packed to save material.** They are not.
- **A finer simulation.** It uses one grid of about 2 million cells. Tiles, and a finer
  pass over a chosen region, were planned and not built.

### 3D machining from a model

The plan is [design/3d-plan.md](design/3d-plan.md), which says what in it is agreed and
what is only proposed; its checklist is where its progress is kept. Stages 0 to 5 are
built, and so is stage 8, holder and Z travel, and stage 6 for the ball end mill alone:
in the simulation, for a contour's round-bottomed groove, with its feeds and stepover.
In the order proposed:

- **A pocket held to slopes whose build does not end.** The test slot turned 60°, a 6 mm
  bit then a 3.175 mm one, 0.5 mm a pass: stopped after 150 s, and after more than half
  an hour in an earlier run, with gigabytes of memory. One union of nested outlines
  explodes, and the stair makes the nest. Found on 2026-12-13 and not mended; the case
  and its input are in `slopes-union-explodes.md` and `union-that-explodes.json` in the
  sessions' shared notes folder, not in the repository.
- **A pocket held to slopes, slow in very many levels.** Past about 66 levels of a
  3.175 mm bit, or 125 of a 6 mm one, counted over all the step's tools, the file is safe
  and slow, as the bit feeds down from higher near the pocket's bound: a fillet at 0.1 mm
  a pass takes 110 minutes where about 47 would do, and a 1 mm bit 2565 against about 95.
  To mend it the levels must end on the same rings at the bound. The run of it with two
  tools in one step passed once and is an ignored test, as it takes a quarter of an hour.
- **A level's pieces, what is left**, from the session that built them on 2026-12-18 and
  changed the rule on 2026-12-19, from a search for narrow necks to the part's own
  floors:
  - Floors that touch only at a corner keep their level whole, with no note.
  - Only a pocket counts as having cleared a shape: a hole right through cut by a
    contour or a drilling does not open the notches' mouths.
  - A pocket on the hole right through alone starts at the notches' depth unless a start
    of 0 is typed, and only then counts as clearing the hole from the top.
  - A project from before can gain pieces when its part's shapes are found again: a top
    face in two places becomes "Top" and "Top-1". Picks of the whole level are carried
    to the pieces.
  - How a step's picks are carried to the pieces may be written twice. The session
    reported it so, in the core (`carried_levels`) and in the page; a reviewer read the
    page (`keysCarried`, `stepsWithLevelsCarried`) as keeping the keys the core returns.
    Not settled.
  - A tester once saw a notch's letter change with how it was taken out (a click on the
    part against the row's ×). Neither the builder nor the session could make it happen
    again; tests now hold the letters.
- **Which parts a step's build wants** is written out in the wasm wrapper's `wanted_for`
  (`crates/inlay-wasm/src/lib.rs`) and must match which steps the core builds through
  the list, by the reading of the reviewer of 2026-12-18. A new kind of step built
  through the list could be missed, as a facing was. Tying them is a change in the core.
  Not looked into: in a tester's fixture a pocket of what is left built the same with
  and without the part.
- **Stage 7**, which can wait or be dropped: the stairs that clearing by levels leaves on
  a slope are finished with a ball end mill, with a finer simulation over a model. A ball
  end mill cuts only a contour's groove today, so the stairs stay.
- **"Leave through holes out"**, if a part asks for it: a tick on a step that takes the
  holes right through out of its area and cuts the rim alone. Without it the step round a
  wide window is cleared across the whole window down to the step's depth, which the
  window's own cut takes anyway.
- **"Copy as a drawn shape"** on a model's shape, if it is missed: an ordinary shape of
  its outline to inlay into. An inlay is for drawn shapes and refuses a model's.
- **Adaptive clearing** as a pattern of a pocket, if it is wanted.
- **Tapered ball-nose bits for deep, steep-walled V inlays.** The bit is put off (see
  "To decide"), and no inlay cuts with one.

### More than one setup

The plan is [design/setups-plan.md](design/setups-plan.md), which holds the detail.

- **Slice 5c: what is left between, what still joins and whether tabs hold after a cut
  on an edge**, read through the block of cubes, at right angles only. The first work is
  the design of how stretches of material in a column are read. Suggested after an edge
  cut has been tried on the machine; when to build it waits for the owner.
- **A page slice for how the check from an edge reads on the card**, which needs a
  mockup and the owner's word first:
  - Uncut stock over a part seen from an edge reads loud ("up to 20 mm in 1 place").
  - 1.47 mm is said at a drilled hole's corner, from the drill's point.
  - The card does not say that an edge's X and Y are on the edge's page.
  - `tied` and `drawn` mix frames across sides.
  - The page's tooltip for a side not checked (`web/src/model/notChecked.ts`) and a
    comment in `web/src/core/types.ts` still give the old reason.
- **The mirrored drawing for the underside** ("B later" in the plan): a slice of its own,
  ready to build.
- **Judging underside shapes shape by shape at the end of a list**: not built.
- **`wood_before` after a turn gives nothing.**
- **Left to mend**: `project_get` still reads shape depths against the first lie's
  thickness; for a moment after a change the page reads the first lie; the 3D camera is
  not refitted on switching to an edge's view outside a turn step.
- **Slice 5's page against its mockup**: "Look from" offers above, below and each face
  the list cut from, not six fixed views; there is no warning about standing height
  against the room under the spindle; a suppressed turn's panel shows only "Done"; the
  "From side N" line covers only the underside.
- **Slice 3's page against its mockup**: a face is named "Face 7"; "Side 2 · To cut"
  counts shapes no step holds. Opening an old project with a turn and a part writes
  underside shapes with no undo step.
- **Slice 4, finding the origin again**: the core built early is unreachable and to be
  reworked, then its page. Deferred (see "To decide").
- **Tests owed**: where the page's core asks for the edges' maps beside the parts' own
  (`want_beside`, as `crates/inlay-wasm` calls it) no test runs that call itself, though
  each half is tested; an edge up on two sides with both
  maps missing is not tested. An MCP test was seen unsteady once and not found again.

### Thread milling

The plan is [design/thread-milling-plan.md](design/thread-milling-plan.md), which lists
what a first version leaves out. Built: a thread in a drilled hole or in a 3D part's
hole, right or left hand, from the tables or typed. Not built:

- **Thread mills with several rows of teeth** are refused. All eight of the owner's have
  one row.
- **The thread that fits a part's hole**, offered in the panel. Today the size is picked
  or typed.
- **`step_update` on a thread whose mill has several rows of teeth** refuses the call
  before the mill is chosen, where the panel would switch. Such a step can only come of
  changing the tool list afterwards, and naming `toolId` in the call gets past it.
- **The Tools tab shows stepover and stepdown for a thread mill**, which mean nothing
  for it. Hiding them changes a table every tool shares.
- External threads, "Add the drilling", and the fit kept on a tool's row: later, each by
  itself, as the plan has them.

### Tools and the log of cuts

The app has taken over the work of the tooling library, a separate Python program, which
is retired; its `tools.yaml` is no longer read or written. What only the joined app can
do, and is not built:

- **Hours run per row, and wear from simulated time.** They build on the minutes each
  logged run's entry holds.
- **A run of the export tab's files**, which join several steps, is not logged. A run is
  logged step by step, from each step's own files.
- **A calibration coupon per bit and material**: one shape cut at several allowances, with
  the results kept.
- **Picking which of the starter set's 50 tools to take**, by group. "Add the starter
  set" adds all the tools the list does not have, and changes none that it has.
- **The server corrects an entry of a row's log.** The page and an agent can; the
  server's route only adds one.
- **A ball end mill, what is left**, from the session that built it:
  - One at a very shallow depth, where it rubs more than it cuts, is not warned of.
  - On the profile for slots its stepover is suggested as its whole diameter.
  - The help card for stepover shows the end mill's text for a ball.
  - A ball end mill in a list from before, with no cutting row or no flute length, now
    counts as cut with and asks for them.
  - The side view draws a V-bit's end as a rectangle.
- **Makera CAM's material thumbnails.** A tool list holds none, so materials are written
  without them.

### Agents in the open page

An agent drives the page open in a browser through `intarsia-mcp`
([mcp/README.md](../mcp/README.md)); the commands are `web/src/agent/commands.ts`.

- **A picture of a part in 3D, and of the fit.** The pictures are from above.
- **A release tag**, so that the install line can name a version.

### The screens

- **A design pass over the Design tab**, which has not had what the Tools and Settings
  tabs got. Known from testing: at 800 px wide the drawing is small beside the panel.
- **The alert for rapid moves, what is left**, from the session that built it on
  2026-12-18:
  - The cause "material never cut above the part's top" has no button: nothing adds a
    Facing in one click. The mockup showed one.
  - The moves are drawn as thin as the others; they differ from moves in the air by a
    brighter red, a point at the deepest place and a ring on the move in hand.
  - A step's chip has a hover title with the count, not a card, and does not name the
    levels. "Show the moves in 3D" is a link beside the mark, as a card holds no button.
  - Where one G-code line reads back as several rapid moves, only the first is kept, as
    before.
  - `.step-mark.error` in `app.css` is no longer used.
  - The helper that scrolls to a From and the red callout for other problems have no
    test.
- **"Notes: Changed since last generated" opened nothing when clicked**, for a tester on
  2026-12-18. Not looked into; it looks older than that day's work.

### The tests

- **Faster tests, what is left.** Since 2026-12-19 CI's tests take about 7 minutes where
  they took 22.5, and the full check here 3 to 5 where it took about 9, on a quiet
  machine. Left by the session that did it:
  - Debug info in test builds is as it was. One clean measurement gave 91 s against
    115 s to build the core's test binary without it; two later ones were spoiled by
    another session's build.
  - Five heavy tests of the core stay whole, as an assertion spans their cases or they
    are one seeded sequence.
  - On CI a shard now builds for longer than it runs, and the core is still built for
    the page by CI, by the pages workflow and by the image on a push to main.
  - A guard that fails on CI skips the other jobs, so their failures are not listed on
    that run.
- **CI's image job on main was red on 2026-12-18** at `8d9e9c0`: it could not download
  binaryen. Not a test, and not looked into.

### Documentation

- [design/plan.md](design/plan.md) has the later work of 2026-11-18 from the commits
  alone, without the reasons, for all but the stock's material and the bits' cards.

## Known limits, left as they are

Looked at, and left for the reason given. None is waiting to be built.

- **A part's place, as the build checks it.** A part handed to a build is turned back
  by its placing's turn, and its own box must then have the size and the place the
  project keeps, each to 0.01 mm, so a part may lie about 0.02 mm off. A box cannot tell
  a half turn, or a round part turned otherwise; the page keeps each part by its turn,
  so it does not hand over the wrong one. A turn that is not a number is answered as a
  part not brought; whether validation stops such a turn first was not checked.
- **How deep a finishing pass goes**, by the owner's decision of 2026-11-30:
  - With a finishing allowance of at most a tenth of the tool's diameter, a light cut is
    taken deep. A pocket's walls are finished in steps as deep as the tool is wide, and a
    contour's or a flat inlay's insert's down the wall's whole height at once, or to the
    tabs' top where there are tabs. With the default allowance of 0.1 mm that is every
    end mill of 1 mm and wider.
  - Above that allowance it goes down by the stepdown of the tool's row, never deeper
    than the tool is wide, and the build says so in a note where that takes more passes.
  - Below the tabs' top a contour's last lap goes down by the stepdown, as roughing does,
    also where that is deeper than the tool is wide: the one place a finishing lap can.
- **A V-carve on an outline that rounding to a thousandth of a millimetre breaks** is,
  since 2026-12-01, mended or refused with its place, and a build is the same every time.
  It was seen on shapes made at random, not on a drawing. Left of it:
  - A hairline cut, at most some 0.06 mm², across a slit or a spike about a thousandth
    wide.
  - Minutes of work on an outline of thousands of long hairs.
  - A middle line with stretches missing, which would leave material uncut, is not seen by
    the check.
  - Whether a very fine cluster is refused can go by its place on the grid.
- **A ramp angle near nothing.** The plain ramp has no most to its legs: a slope of
  a billionth built a path of 12 GB in a test. A helix has a most to its turns.
- **A helix**: a hole about one and a half tools wide or narrower gets none; one or two
  straight moves are made at a helix's foot; it always runs counter-clockwise, whatever
  way the rings after it run.
- **The holder is a cylinder**, and so is a spindle wider than it; no real machine's
  holder is written into the app.
- **A pocket down to the part**, more of it in [design/plan.md](design/plan.md):
  - A start with material above it is reported as a rapid move through the stock, not
    refused.
  - Going back to "Its flat levels" drops the three numbers of "Down to the part"; the
    flat levels' own are kept.
  - A tool is refused beyond 500 levels, and told to take a larger stepdown.
  - A flat end mill leaves its rounding in a corner of the stock.
- **"Only what is left" for a pocket down to the part**:
  - Fins about two cells of the stock wide can stay along walls.
- **A thread's hole, as the stock shows it.** A hole's width is measured on the stock's
  grid, so on a coarse grid a hole slightly too narrow can pass.
- **A part's slopes**:
  - A dome given as flat facets is several slopes, not one.
  - A pocket held to slopes clears over them and as far beside them as its widest end
    mill is wide; wood further off is not cleared by it.
  - The side view leaves slopes out.
  - The box that picks shapes leaves slopes out of a pocket that holds other shapes.
  - A part read before slopes were found says "No slopes yet" until its file is read
    again.
  - Taking the last slope out of a pocket takes "Down to the part" off it, since an
    empty step with it set was refused.
  - With a start typed above 0 the list reports a rapid move on the step, as it does for
    one on the outline.
  - "…too wide to fit inside any of the selected shapes" is said of a pocket on slopes
    too, where it reads oddly.
- **From and To, and a bit's reach**:
  - A drilling takes a start, and its bit's reach is measured from the stock's surface, as
    before: only a pocket and a contour are measured from the wood that stands.
  - Wood within 0.5 mm of a bit counts as beside it, though it does not touch: a contour whose
    waste stands a finishing allowance away from the bit is refused, where the simulation finds
    nothing.
  - A pocket down to the part is measured from the surface too.
  - Where a glue-up above could not be done, the reach is measured from the surface, and the
    pocket's or contour's file may be refused or run on wood that is gone by hand.
  - No one number leaves material over all the floors of a step any more: a finishing
    step on a part types a To for each shape or level, or a group of them. A project that
    had "Leave above the floors" opens with each end typed so; only an outline whose areas
    have no keys (from before version 10) keeps the number, until the part's file is read.
  - Wood glued in that stands above the stock's surface is not counted where the bit goes
    no deeper than its cutting edges are long: its shank may rub there, and nothing says so.
  - A step that is refused still counts as having cleared its levels: one after it starts on
    their floors. Its file is marked "Do not run this" where that is in standing wood, and
    is right once the refused step is mended.
  - Undo is the drawing's alone: a depth typed is taken back by the part's number under its
    row, not by Undo.
  - The side view cuts one line across the middle of the picked row's first shape, and
    shows no more of the part than that.
- **More than one setup**, more of it in [design/setups-plan.md](design/setups-plan.md):
  - After a turn on a material whose size is not a whole number of cells, a file that
    reads the stock moves by a part of a cell (one rest pocket by 0.247 mm): it is the
    file of a whole size, moved by the difference in size. A test holds it to within a
    quarter of a cell of that (`build/tests/turned/shifted.rs`).
  - 1 to 14 edge cells differ at round edges; `leftBetween` and `stillJoined` differ in
    two corner cases.
  - Between views at right angles the stock is rounded to a cell towards more material.
  - A hole into an edge inside the thickness is not seen from above; it is kept in the
    edge's view.
  - Refused in words: a drawn step on an edge (until slice 7), glue-up, sawing and inlay
    on an edge or after a cut on an edge, and locating holes after a quarter turn.
  - The check from an edge: the step named may be the wrong one where another side's cut
    shows; a depth counts a hollow (a pocket from underneath made before the edge comes
    up is said from the edge as deep as the hollow); an edge's check is no second look at
    a face's cut. Material left seen from an edge is said only where more than a cell is
    left: the owner's choice of 2026-12-21.
  - The edge drilling on the test plate reads "Do not run": right, it is a rapid through
    material.
- **A sliver under about 0.04 mm** that a tool clearing down to the part skips may stand
  above a later tool's level.
- **A bevel along part of a rim**:
  - Only a chamfer cuts it; a contour, a pocket and a drilling with depths from the part
    refuse it in words.
  - A band that is no even strip is still named on the part's card and not cut.
  - A sharp edge along part of a rim is no shape, there being nothing to tell it by.
  - How even the strip must be is judged more loosely on very short stretches, where no
    case of it going wrong was found.
- **A step whose plug cannot be carved** gives its pocket's file and shows the plug's
  error, by the owner's decision of 2026-12-01. Holding the pocket back would have
  stopped exports that work today.
- **Numbers kept in two places**, and those left fixed for now with the reason for each,
  are listed in [design/fixed-numbers.md](design/fixed-numbers.md).

## Further out

From the original requirements' list of what version 1 would not do.

**The machine**

- Uploading jobs to the machine over WiFi or USB.
- Output for other controllers: GRBL, LinuxCNC, Mach.
- A Carvera's tool rack: tool numbers T1 to T6 mapped to its slots. Today the first tool
  number can be set, and that is all.

**Drawing**

- **More drawing in the app.** Rectangles, ellipses, polygons and open lines of straight
  stretches can be drawn, and are kept as plain outlines. Not built:
  - A pen for free outlines with curves, and arcs in drawn lines.
  - Editing the points of an outline.
  - Joining, subtracting and intersecting shapes, for which the core's `geom/boolean.rs`
    is there.
  - To decide then: whether a drawn shape keeps what it was drawn as, so that a circle's
    radius or a rectangle's corners can be changed later. It needs a new version of the
    project file.
- **Text**: fonts to outlines.
- **Snapping and aligning one shape to another.** A drawn shape is placed by eye or by
  typed position, like a second drawing.
- **Layers, further.** The list, colours, moving shapes between layers, and the layers of
  DXF and Inkscape files are built. Not built:
  - A shape that comes between another and its hole lies on top instead of taking the
    hole over, also when drawn or dragged.
  - Layers from the top-level groups of Illustrator and other SVGs.
  - A DXF layer's own colour.
  - An inlay or operation that follows a layer, so that shapes added to it later are cut
    too.

**More than one setup**

- **Slices 6 to 8** of [design/setups-plan.md](design/setups-plan.md): the 4th axis
  locked at any angle, a drawing on a side, carving all round. They wait for tries on the
  machine. Slice 6 starts with three measurements named in the plan, and needs a second
  reader of the stock for a slant ("the walk").

**Inlays**

- **Sequenced work in several colours.** An inlay into an inlay can be put in order and
  looked at: pocket, glue-up, trim, then the second pocket into the plug. Not built: a
  pocket or contour cut into a glued-in plug still takes the stock's material, and
  boundaries shared by two inlay materials.
