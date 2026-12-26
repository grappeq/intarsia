# Roadmap

What is still to do, in one place. An item leaves this list when it is done; what was done,
and why it was done that way, is in [design/plan.md](design/plan.md).

The list is sorted by what an item waits for:

| Section | What it holds |
|---|---|
| [To decide](#to-decide) | Waits for the owner's word |
| [To build](#to-build) | Not built, by area; some of it only if it is wanted |
| [Known limits](#known-limits-left-as-they-are) | Looked at and left |
| [Further out](#further-out) | What version 1 was not to do |

Within a section the order is the order to take things in, where there is one.

## To decide

**Cutting**

- **More than one setup.** Left for later by the owner's decision of 2026-11-29, which
  the owner took back on 2026-12-18 by asking for a plan:
  [design/setups-plan.md](design/setups-plan.md). In a job in brass each setup's check
  was clean, and together they left a web 0.36 mm thick along both ends of a plate. A
  first part of it, built: the turn by hand, with what is left between the sides, what
  still joins, and any quarter turn with the check from the side a cut was made on, and
  with what is left between and what still joins after a cut on an edge. It
  also covers an indexed 4th axis. The plan holds what is built, what the owner decided
  and the points still to decide. What waits for the owner's word:
  - **Finding the origin again (slice 4) was set aside by the owner on 2026-12-20**, and
    left for later again on 2026-12-22, and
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
  - **A thickness against an edge's cut is said by its least**, and the depth told is
    the one that first meets the cut; between two faces it stays the thickest and the
    depth that meets everywhere. Built so in slice 5c, and asked of the owner: keep?
  - **The longer words of slice 5c on the page** ("0.4 mm, to 0.1 mm", "perhaps cut
    through", "beside a break into the cut from an edge") fill existing lines with no
    mockup, and how they fit on the screen was not looked at. Leave them, or a mockup?
  - **The side view under a drawing shown as it lies** does not flip: against a mirrored
    drawing it reads the other way round, and its label marks the true end. Flip it too,
    or leave it?
  - **Slice 6, found while building (2026-12-23)**:
    - The stretch in the jaws not given: refuse? Built: the step is refused in a line that
      names it; never taken as 0.
    - How tight should the bound on the machine's size be? Built: X from the Controller's
      point and Y from the axis, each against the machine's travel.
    - A bit with a shank wider than its edges and no flute or shoulder length typed: keep?
      Built: refused once its shank is over the stretch the jaws hold.
    - Where do a contour's tabs go on a round bar? Built: at the bottom of the square
      round the bar, thin or in air off the middle, with a warning. Move them onto the
      bar? A contour off the middle that cuts through the bar without reaching the bottom
      of the square gets no tabs and no tape advice from its own step. Left as it is for
      now by the owner's word of 2026-12-24, and open.
    - A step on a part's edge shapes at 90 degrees on a round bar: refuse, or leave?
      6h looked: it cuts right. Built: it is built.
    - A part that reaches outside the bar's circle: refuse, or other words? Built: no step
      is said to cut into it there.
    - A step that cuts only air: say more? Built: nothing but the crown note.
    - From how little does a tab count as holding nothing? Built: anything over 0.0001 mm
      counts as holding, so a few hundredths of a mm do.
  - **Slice 6, from 6f to 6i (2026-12-23)**:
    - Each direction a list with a slant cuts from holds about 18 MB, 952 MB at 36, and
      an edit nearly doubles it. Warn sooner, or drop the old stock before making the
      new? Built: warns past 36.
    - One slant drops what is left between, what joins and the tabs held for the whole
      list, the steps above it too. Built so, as the plan has it.
    - At a slant, which of contour, chamfer, thread and a cut right through to build, and
      when? Built: a drilling and a pocket on a part's shapes, and a Facing with no
      shapes.
    - A shape of `a90:` with the bar at 90 degrees: keep refusing it? Built: refused, and
      the face's shapes are named.
    - At a slant a pocket that clears round its part is refused while another part has no
      shapes of that angle, however far off. Built so.
    - A face's stale shapes, as a project saved while stale or edited by hand holds them:
      refuse them as a slant's are, warn, or leave? Built: neither. Two ways were proposed
      on 2026-12-23, neither built: the page finds the shapes anew where the part's file is
      at hand and compares; or the core holds the other shapes to the top outline, which
      pins the part's place (reasoned from the key format, not tried). A refusal of this
      kind would hold those steps until the shapes are written anew; widening 6h's stamp to
      a face's keys would hold every saved project's steps on a part's shapes.
    - A part with nothing over it still gets a 0.5 mm Facing by default.
    - A Facing made before a turn keeps its depth, and may then cut into a part, which is
      warned of. Only a new Facing takes its depth from how the material lies.
    - In a list with a slant, material left is said from more than two cells: up to
      0.24 mm on a 0.12 mm cell goes unsaid. Built so.
    - The least cut into a part said is 0.05 mm, the project's smallest difference; one
      of 0.0495 mm can go unsaid. Built so.
    - The page refuses a bad bar or module size in words of its own, held to the core's
      reading case by case, not word for word. Built so.
    - Axis to bed and back drops the stick-out and the tailstock without a word, and
      round to rectangular leaves the width at the diameter. Built so.
  - **Slice 6, from 6j and the page's views of a bar (2026-12-23)**:
    - "Fuller by N mm": N is 1.5 cells of the picture shown (0.3 to 0.6 mm on test bars),
      and the mockup says 0.2 mm. Built: 1.5 cells.
    - A view from an angle shows the stock as it stands, and a face's view as it was when
      that face was up. Keep both?
    - A step's file card at a slant says the bar's size as it lies, not as it first lay:
      keep?
    - "Turn to" refuses -30 and 360 in a line, and an agent's `task.to` takes any number:
      keep?
    - The crosses on a slant's page, where the check found a place, are not in the mockup:
      the owner's word is wanted.
    - A round bar's size in the turn's panel and a later side's heading reads "long" and
      "across", where the mockup says "tall": keep? Built: "long" and "across".
  - **Slice 6, from the points shut before the lock (2026-12-24)**:
    - A part over another's hole is refused at a slant, and drilled through with no word at
      quarter angles and on the bed: refuse there too? Built: at a slant only.
    - A flat cleared with no ring, close to a part with no shapes of that angle, is refused
      by that part's box, which is larger than the part: keep? Built: refused.
  - **Slice 6, from the owner's answers (2026-12-24)**, points 32 to 37, 39 and 41 to 44 of
    the plan:
    - What each chuck sweeps with its jaws set on the bar is not measured: where the jaws
      are said to be none, it is to be measured and typed before a bar is cut.
    - A tailstock is a wall as a chuck is: no move past the bar's end held on it. Keep?
      Built on the careful side.
    - **Stepped jaws**: built in the core and on the screen (`docs/design/jaws-plan.md`).
      Left out, the jaws are the Carvera Air's, as measured on one machine. Said to be
      none, and with what a chuck sweeps not typed, no step is cut on the axis.
  - **The stepped jaws and the reach, on the screen**:
    - In 3D a rectangular bar's four jaws all stand at half its larger side, as the core
      counts them, so two stand clear of the narrow faces.
    - The wording under the bar's picture and in the bands' box is not in the mockup the
      owner agreed to.
  - **The 4th axis's defaults (2026-12-25)**:
    - The A axis's rate stays at 1800 degrees a minute. The community firmware allows
      about 2380. The owner's machine runs 2.3.1c (2026-12-25); whether that version
      allows as much was not checked.
- **The download of a file marked "Do not run".** A step's card says so where the stock,
  step by step, finds problems, and its download stays open; the Export tab marks the row
  and still saves the file. Refuse it in both? A refusal would hold only where the stock
  has been worked out.
- **Logging a run of a file the stock, step by step, says not to run** is refused, by the
  page and by an agent. The owner may prefer it allowed with a line.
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

- **A Facing that cuts into a part, what is left.** Since 2026-12-26 it warns, on the bed
  and on the 4th axis. Left:
  - On the 4th axis the part's card can say "Side 1 · Cut into, by no step known" of what
    a step cut on another side: the first side sees that cut too. The row of the side it
    was cut on names the step. It is so of any step's cut, not only a Facing's.
  - A rib thinner than a cell of the stock's picture may be cut without a word, as by any
    step: one 0.1 mm wide was, one 0.2 mm wide was said.
- **A part's shapes left stale, what is left.** Fit stock to shapes, and undo or redo
  across a change of the stock's thickness, carry a part's shapes since 2026-12-23. Left:
  - A project saved while stale keeps its shapes, and is neither warned of nor refused;
    the core builds from whatever shapes a project holds, one edited by hand too. Under
    "To decide".
  - A fit drops tabs placed on an edge's shape, and the page says so. Whether the screen
    offers tabs there was not checked.
  - Undo after a turn over is added can leave a step's shapes empty: the step waits and
    cuts nothing wrong (seen by a tester in the page, not run on the code before the
    mend).
  - A step on a shape of an edge, after its part is turned in its place, is told that the
    shape is "not in the part's new STEP file" where no file was replaced. Proposed:
    "1 of its shapes is no longer on the part as it now stands (shape 8): take it out, or
    choose another." The words are the core's (`heights.rs`), with a copy in the page
    (`model/levels.ts`).
  - A slant's shapes are written anew by the page after a move, a fit's too, an undo, or
    a change of thickness or diameter. One a step holds stays lost where the shape found
    is not surely the same (as with the part turned), and they cannot be found anew while
    the part's file is missing.
  - A real drag in the page, agent pairing, a round bar and typed depths across a fit
    were not tried.
- **A step's file card and the stock list, what is left.** Since 2026-12-23 a step's card
  and an agent's `step_build` say what the stock, step by step, finds of the step. Left:
  - Where two steps share a file, the list can find a move that is only in the joined
    file, and a step's card then says not to run a file that may be fine alone. Logging a
    run of such a file is then refused too.
  - Not tried in the page: suppressed steps, a saw-off, a V-carve, steps tied to a 3D
    part, clicking the download.
- **A spring pass**, for contours and chamfers: the last pass run again at a feed of its
  own. Today it is a second step with its stepdown changed so that it cuts nothing new.
- **A depth for the ring round a part.** A pocket on a part's outline with a margin takes
  the ring's depth from the part's open levels: there is no setting for it, and the build
  does not say its floor. To do: a depth, fixed or right through, and the floor in the
  build. After the ring has been cut again on the machine.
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
built, and so is stage 8, the holder (the check of the travel in Z that came with it went on
2026-12-26), stage 6 for the ball end mill alone, and stage 7, finishing to the model with a
ball end mill, for material held on the bed.
In the order proposed:

- **A pocket held to slopes whose build does not end.** The test slot turned 60°, a 6 mm
  bit then a 3.175 mm one, 0.5 mm a pass: stopped after 150 s, and after more than half
  an hour in an earlier run, with gigabytes of memory. One union of nested outlines
  explodes, and the stair makes the nest. Found on 2026-12-13 and not mended; the case
  and its input are in `slopes-union-explodes.md` and `union-that-explodes.json` in the
  sessions' shared notes folder, not in the repository.
  On 2026-12-24 the joining of nested outlines was mended for parts tilted by any angle,
  which had the same look; this case was not run again since.
- **Parts tilted by any angle**, what is left ([design/turn-any-angle-plan.md](design/turn-any-angle-plan.md)):
  - A tilted part is refused with an edge of the material up, and with a bar on the 4th
    axis at 90 or 270 degrees.
  - A "clear only what is left" pocket in a list with several pockets down to a tilted
    part takes 14 to 28 s in the page.
  - A chamfer of an edge that leans by just under the limit of 0.005 degrees can be
    refused as cutting into a wall.
  - `Parts::of` tells a part by its box and place: one tilted the other way with the same
    box passes it. The keys do hold the tilt.
  - `SWEPT_SHORT` in `build/down_to_part.rs` says that arcs leave the rings by up to
    0.005 mm; the fit of arcs allows 0.008.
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
- **Finishing to the model, what is left**, from the session that built it on
  2026-12-26:
  - **With a bar on the 4th axis** the step waits and says why: the owner left it as
    work to follow. Working out the passes does not depend on how the material is held.
    To build are the passes laid for each angle the bar is turned to, and the ball and
    the holder kept clear of the chuck and of what holds the far end.
  - **The time of a finishing file is an estimate**, and is shown as one. How much the
    machine slows on short moves is not measured: the plan's two lines "On the machine"
    under stage 7 are open, and a file of short moves for the air is in the owner's
    `machine-tries/`, not run.
  - **A pocket down to a part whose slopes run to its edge, in stock as thick as the
    part**, says "nothing to cut" on its row and still cuts round the part, and may miss
    the warning that the tool is too short. Read in the code by a builder on 2026-12-26;
    the missing warning was not checked. Older than the finishing step, which is mended
    for such a part.
  - The last mends (material left on a wall told at the end, the words of a part
    finished from both sides, the advice of a smaller ball) were read by the session and
    held by 114 files that came out the same to the byte, with no fresh tester or
    reviewer: both rounds were used.
  - One run of the core's tests stopped without naming a failed test. The runs after it
    passed, and it was not explained.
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

- **A bar on the 4th axis with no height measured, what is left.** Built 2026-12-26
  ([design/axis-height-plan.md](design/axis-height-plan.md)): no height of the axis is
  typed or checked.
  - The owner has not answered the mockup of the 4th axis's settings card and of the line
    before a run about Soft Limits: the wording is theirs to change.
  - That line says the machine "then stops before a height it cannot reach": read in the
    firmware's code, not tried.
  - Soft Limits is on in the owner's Controller (the owner, 2026-12-26). Not tried on the
    machine: that the limit stops a bit too long or too short, the new order of the moves,
    and what stands behind the module at the height of travel. No try in air of the new
    order is needed, by the owner's word of 2026-12-26.
- **A bar's stock is the material between the jaws** (the owner, 2026-12-26). Today the
  bar's panel asks "Material between the chucks", jaw tip to jaw tip, and the drawing's
  panel shows a longer "Length (X)" that counts what the jaws hold as well (150 mm and
  176.8 mm of one bar), so it is unclear where the stock starts. Wanted: one length, the
  material between the jaws, the same in both places, with the stock starting at a jaw's
  tip; what the jaws hold is no longer counted or kept. A mockup first. It takes in the
  clean-up of the three numbers the saved project holds for a bar's length (below, under
  slice 6). Not started; it touches what slice 8b builds on, so it is built after 8b is
  on main.
- **The clearances of a bar shown in 3D** (the owner, 2026-12-26): a layer over the 3D
  view that shows where a part can safely lie and be cut, between what holds the bar and
  what no tool reaches. Switched on and off, in the view and while editing alike. A
  mockup first. Not started.
- **Slice 6, the 4th axis locked at any angle, on main: what is left.**
  Designed 2026-12-22, when the owner made it the priority, in the plan's "Slice 6, as designed", which begins with a brief for
  a builder; the choices of the design are made and are there, and the page's mockup is
  approved and kept as `design/mockups/slice6-axis.html`. The points found while building
  are open: under "To decide" here, and in the plan's "Open, for the owner".
  - 6a to 6j are on main (2026-12-23), and 6k, the last, since 2026-12-25.
  - Built 2026-12-24 on the owner's answers: the swing over 92 mm warns (the refusal of a
    bar or a chuck that would hit the bed, built that day too, is gone since 2026-12-26),
    a step is refused where what is said of a second chuck contradicts itself or
    the machine, or the machine has one and the bar is not said to be held in it, a cut
    right through says it comes out into air, and the core knows a second chuck.
  - Built 2026-12-24 too: the wall (no move brings the tool or the collet over what holds
    the bar), a facing of all of the bar laid between the walls, the collet's and the
    housing's sizes asked before a step is cut, and the way to the back: before each
    change of tool and before the end a file takes the tool straight behind the module, in
    the machine's coordinates. Since 2026-12-26 it goes there at the height of travel and
    is lifted behind the module; before the first tool it is lifted first.
  - **6k, the lock turned** on the owner's word of 2026-12-25: a file cut with the bar held
    still is given out, one that cuts while the bar turns is not. Two files had run on the
    machine as expected (firmware 2.3.1c, Controller 2.3.0; the plan's "What stays locked
    until the tries"). The 39.4 mm for the jaws' tips counts as checked by the second.
    Its done-when, a bar cut from two directions with the two cuts where the stock said,
    is the owner's and is open. Not shown by the tries: a cut at 90 degrees or at a
    slant, a rectangular bar and how its A0 is set, a tailstock, runout.
  - After a build records what a tied step cuts, the views from a face or an angle are
    "not kept" until the list is worked out again: the core's worker keeps only the very
    project it took through. Read in the code, seen in a command test.
  - A step's name shrinks to "F..." beside "9 of 12 min in the air" (seen by a tester in
    the page).
  - The saved project still holds the bar's length as three numbers, which the page works
    out from the one it asks. Making it one in the file is a clean-up nobody sees: not
    started.
  - Not counted, and no check refuses it: the corners of a straight-edged housing
    beyond the disc it is counted as, against the bar's own material
    (`docs/design/jaws-plan.md`). It needs how far the housing reaches to the front
    and to the back.
  - Not tried on the machine: whether the chucks centre a rectangular bar on its
    larger side, as the core counts the jaws. What stands behind a chuck's body is
    not known.
  - Not asked for before the lock was turned:
    - **J6, the spindle shown at the tool's place in 3D**, when the owner says
      (`docs/design/jaws-plan.md`). It needs how far the housing reaches to the front and
      to the back, and a mockup.
  - What the firmware and the Controller do with the axis was read in the community's
    code; the owner's two runs tried only what their files held. Whether the module has a
    home switch is not known.
  - The module's sizes are defaults for the Carvera Air, from the Controller's drawing
    and Makera's limits, not measured, but for the jaws, their tips from X0, the tailstock's
    width, the back, the collet and the housing's reach to each side, which are as measured
    on one machine.
  - Taken by the design's session while mending, for the owner to overrule: the
    tailstock is one cylinder from the bar's free end.
  - **Left by the second chuck and the swing** (2026-12-24):
    - A cut that leaves a round bar's side above its lowest point says nothing of coming
      out into air: that line comes only where a step asked for a spoilboard.
    - The checker in `axis/tests/rapids.rs` that works the places out on its own does not
      know a second chuck.
    - No tied drilling or pocket at a slant was tried beside a second chuck.
    - Nothing asks whether the second chuck's body fits within the module's length:
      `longestBar` bounds the drawn bar only.
    - For a bar that contradicts itself or the machine on a second chuck, the 3D view and
      `noToolGoes` show no second chuck: only the steps say so.
    - Setting `farEnd` to "chuck" can make a project with an old `inFarChuck` that leaves
      nothing between the two unreadable; the page holds the change against the open
      project only.
    - `swingWarning` reaches a step's warnings written out whole.
  - **Left by 6a** (the bar at quarter angles):
    - The lock's guard test can miss contrived spellings, as a test module closed with a
      trailing comment.
    - Refusals say "stock", and those of a file as it is read begin "The file is damaged
      or incomplete:", as elsewhere.
    - In the page, 6i's testers saw the screens at quarter angles since. 6a's own
      refusals were not looked for there.
  - **Left by 6b** (the walk):
    - The upright bar's timing was not rerun after the mends.
    - A bar mostly cut away takes about 1.0 to 1.7 s for the view up and 6 to 7 s for all
      a turn reads at a 0.1 mm cell: passing through air was not tuned.
    - One test does not assert that the limit of 24 corners was reached; the
      sliver-column case is tested at 90 and 270 degrees only.
  - **Left by 6c** (the A word):
    - The Controller's test for an A word is not read to the letter: the plan has only
      "an A word outside a comment". Every file on the axis is taken as one for the axis
      by each of 16 ways to read that, and no file on the bed by any
      (`axis/tests/controllers_a.rs`). Still to read to the letter: `has_4axis` and its
      patterns in the Controller's `CNC.py`.
    - The bound on the machine's size is loose: it does not know where X0 stands in the
      machine.
    - In one test a step's own height within the joined file is proven for the first
      step only.
  - **Left by 6d** (the chuck, the tailstock, the reach):
    - Arcs are checked on chords up to 0.005 mm inside the true arc.
    - The last commit (words and tests) was read by the sessions, by no reviewer.
  - **Left by 6e** (the round bar):
    - In the page, 6i's testers saw a round bar at quarter angles. Its stock was not
      looked over for 6e's own cases, as the underside and the flat left by a pass.
    - A single step's preview shows a flat block on a round bar: more material than
      stands, never less.
    - Older than 6e: where a later cut takes a tab's neck away whole, the tab is said to
      hold what the rest of it does (read, not tested, to be the same on the bed).
    - The underside of an open cell differs between two visits to an angle; no effect was
      found.
  - **Left by 6f** (a list turns to a slant):
    - Times and memory are of the built wasm in node, not measured in a browser tab. The
      memory leaves out the page's own copies and a part's maps, and what the two edges
      passed with no cut add; a bar mostly cut away was not timed in wasm.
    - A list of 37 directions (73 steps) took about 35 s a build in the page, and again
      after an edit.
    - What a tool could reach from a slant is not asked, so it is still said unreached.
    - Not tried: loading a project file, undo over a slant, `seenAtAngle` in the page, the
      view from below.
    - The board's sizes of a whole list's files at a slant were not looked at.
  - **Left by 6g** (the check against the part at a slant):
    - A slant whose steps cut nothing is named as not checked once the bar has left it,
      its map at hand or not: the views keep nothing of it.
    - At a part's edge seen from another direction the depth said can be the part's whole
      height there, not how far the cutter went too deep; so at quarter angles too.
    - The step named may be the wrong one, and a cut sideways into an upright wall is not
      said. A side may read "Cut into, by no step known" where another side names the
      step, and an agent may read "as the part has it" of a side whose opposite turn of
      the same direction has material left.
    - Older: a part with no cell on a side (a 0.02 mm sheet on edge) has its place said on
      the page of the side before, and that side is not named as not checked.
    - Over an edge of the part sharper than about 45 degrees up to 2.5 cells are still
      said left falsely.
    - Time and memory of a part's maps at many slants were not measured.
    - The "Not checked" line was never brought up in the page. Material left was measured
      with a flat end mill only, ridges along the bar.
    - A step at a slant with no map for a part says nothing of that part; the side is
      named on the part.
    - "Material left" at a slant is a plain line even with the outline not cut.
    - The viewer's difference picture at a slant was not judged.
  - **Left by 6h** (a part's shapes of a direction):
    - A different part file under the same placing, its shapes not found again, builds.
    - How far a part may hang out of the bar is a bound: a part that fits may be warned of.
      A round bar is asked only at its widest.
    - "At the part's top" is not said at a slant. The words of a typed depth call one flat
      "Top" on a rectangular bar and "Level A" on a round one.
    - No real STEP part was tried, and no agent command.
    - The second round of mends (`0e2aae4`) and the last round had no tester of their own.
    - `alike` in `project_get` may list a hole of an angle beside one of the top.
  - **Left by 6i** (the page at quarter angles):
    - Against the mockup: the machine's settings are table rows; the whole work-origin
      field is hidden on the axis; with a step unticked the Export card reads "No file"
      with no name or lines before a run; a turn with no cut after it is not listed.
    - A file of more than one side tells an agent no side, lie or size, only its turns.
    - The "too deep" lines of a drill and a groove on a round bar were not looked at.
    - `foundAgain` has no case for the axis: the page and an agent show none of it there.
    - At 90 and 270 degrees the core refuses drawn shapes, a drawn drill too.
    - `stock_set`'s `fitToShapes` overrides a width or height given with it without a
      word, and does not divide its margin by the drawing's scale as the page does (both
      older, on the bed too).
    - Not tried: the live agent link through `mcp/`; threads, chamfers, contours and
      inlays on the axis; a step built at 270; an old project opened from a file; "Log a
      run" on the bed; a collision of the holder alone.
    - Not looked at in the page: the dark theme and the bed's Edit fields after the last
      mend, which had no independent tester.
  - **Left by 6j** (the page and an agent's commands at a slant):
    - A side at a slant has no "To cut" line on the part's card (`model/sideLines.ts` in
      the page skips it). The mockup's slant card shows none either; not settled.
    - A Facing at a slant has no line of what comes off (the core gives no sum), and a
      Facing's depth typed before a slant stays.
    - "No side reaches" counts faces a slant reaches (`turn/unreached.rs` in the core);
      the row says "slants not counted".
    - Scrolled to the bottom of a long panel, a waiting step's grey button has no reason
      beside it.
    - A waiting Chamfer says much the same a second time in amber under "The cut".
    - A double click on the underside's view, and an agent's pick of a whole part, still
      take the face-up outline (older than 6j).
    - A project opened on the bed that holds slant shapes, its part's file missing, then
      given another thickness and put on the axis, keeps them unmarked (read, contrived).
    - No test fits the stock with a step on a slant's shapes.
    - Not tried: the live agent link (commands ran through tests only), a real STEP part,
      a tailstock and a round bar after the mends, suppressing a slant turn in the page
      (no control found), the dark theme after the mends, a "not checked" side at a slant
      in the page, and the agent's "not checked" words.
  - **Left by the page's views of a bar** (after 6j, against the mockup):
    - A view from an angle has no compare colours, difference marks or "Below", and a
      face's view has no difference either: the core gives heights alone from an angle.
    - One step's preview draws a flat block for a round bar and for a slanted one, not
      their true shape: it needs the core.
    - A rectangular bar's side faces are drawn at quarter angles. Plain: a round bar, a
      slant's point, the ends, and in a list of quarter angles a face never cut from.
    - An agent is not told the line that a Facing's depth was filled before a turn. The
      line is a match of numbers, as the project keeps no record of when a depth was
      filled.
    - The 3D pointer reads nothing from "Below" (seen on the axis, not tried on the bed).
    - In a list with a slant, a side at a quarter angle has no line when clean.
    - Not seen in the page: the "Side faces not shown" line, a tooltip as it opens, delete
      and undo of a turn, a leaning face's refusal, a free end, a clean checked side's
      line, the crosses on a round bar. No agent command and no live agent link was tried.
  - **Left by the points shut before the lock** (2026-12-24: rapids by the jaws, another
    part in the way at a slant, a part wholly outside the bar):
    - A rapid: only going below the surface of the stretch in the jaws is refused, as
      for a cut; no distance is kept over it.
    - Another part in the way is asked at a slant only. At quarter angles, and on the
      bed, a part over another's hole is drilled through with no word: for the owner.
    - A flat cleared with no ring, close to a part with no shapes of that angle, is
      refused by that part's box, which is larger than the part: for the owner.
    - A part of several bodies, one of its outlines of the angle taken out of the
      drawing, is not seen there (read, not run).
    - For a step on shapes of two parts, the moves that only the joined file has are not
      held against those two parts.
    - A part in the empty corner beside a round bar still counts as in the way.
    - A shank with no flute or shoulder length typed is taken from the tip beside another
      part, so a step may be refused needlessly, and the line does not say to type one.
      The holder is not asked against another part.
    - A flat cleared under another part's outline is kept off it, and what is left
      uncleared is not said (read, not run).
    - Some parts wholly outside the bar are still only warned of; none inside is refused.
    - The bed's pinned files (`build/tests/turned/bed_files.rs`) had run on Windows only
      when written.
- **Slice 8 in four parts, 8b and 8c next** (the owner, 2026-12-25). Slice 8 is cut into
  four parts, and 8a to 8c are built before slice 7, one after another: 8b and 8c stand
  on 8a, which is built. 8d is under [Further out](#further-out). The split came of a
  small round job of the owner's in brass held against this list: of what its parts hold,
  only flats at fixed angles fit slice 6, and work along the bar's axis is cut upright on
  the bed. Nearly all the rest needs the bar to turn during a cut, and less than the
  carving all round: a profile turned as a lathe turns it, a cut along a helix, a cut
  right through. A ball end mill on a round map leaves no square shoulder and no narrow
  groove. They come before slice 7 because that job has no drawing on a side.
  [design/turning-plan.md](design/turning-plan.md) is the plan of all three: 8b and 8c
  each add their part to it, with the owner's word on its open choices. All of it is
  built behind the lock, which stays shut for a cut while the bar turns until the tries
  of one on the machine: **no such file is given out before them.** The tries are in the
  plan's "Only the machine can answer".
  - **8b, a profile turned.** The part's outline along the axis (cylinders, cones, square
    shoulders, narrow grooves, domed ends) roughed and finished with a flat end mill
    while the bar turns. Parting off is its last cut. To settle in its plan: whether the
    mill stands off the axis in Y, so that its edge cuts and not its middle.
  - **8c, a cut along a helix.** X and A move together, one pass to a groove, and the
    tool's shape is the groove's: grooves by their lead, count and hand from the part.
    An outside thread is the same move with a 60° cutter.
  - **Owed before a step makes a turning file**, left by 8a:
    - The line, in the file's header and at export, that names the firmware a file which
      winds past a turn needs (2.2.0c, for `G92.4 A0 S0`).
    - The part's card, which would say "Cut into, by no step known" of a turned cut: it
      needs a mockup.
    - The call of `between::round_maps::give_round` where the page gives a part's maps,
      and a mark in the data on a turning step whose part lines are not at hand. Until
      then such a step warns "not checked against the part", and an agent's answers can
      still say it took nothing.
    - A file's stick-out and the check of what stands in the bar do not know turning
      cuts (a tester's inference, not tested).
  - **For 8b to mind**: a step that turns passes no angle to `misturned`;
    `build/pocket.rs` lowers Feed and Arc by the start depth, not `FeedTurn`; an arc or a
    helix inside a turning stretch is written as G2 under G93, which only the lint
    refuses; `InFile::zero` gives Y and Z on the axis only with size 0 across and 0 high;
    an agent's answers give a cut at the end of a part that a turning step may have made
    as `cutIntoPerhapsWhileTheBarTurned`.
- **Slice 5c, what is left**, from the session that built it on 2026-12-22. Nothing of
  it was looked at in the page, and its last two commits had the suites only:
  - It says what is left between and what still joins only where the list ends with a
    face up. With an edge up at the end they stay unsaid, in words.
  - Material hangs together by columns side by side: two columns whose stretches lie at
    different heights are taken as joined.
  - A wall thin sideways, between a pocket's wall and a hole from an edge, is not said.
  - An edge's step is not named, only its side.
  - Two parts freed together, or a freed part larger than the waste, may not be warned
    of.
  - A step of a cell or less in an edge's cut is not seen.
  - The "stops short" warning is withheld by whole place: a shallower pocket joined to
    another's break is not told of its own web, though the part says it.
  - The words for a place beside a break show on the page's line only when the thinnest
    place is among the largest listed.
  - The line's hover and a step's "Depth" words say "a depth of Y mm meets it" also
    where it only first meets an edge's cut.
  - Tabs cut standing on an edge have no row on the part's card, only the step's
    warning: a page slice, for the owner to see first.
  - The 3D view's difference picture after an edge cut was not looked at.
  - A V-bit or a ball end mill breaking into an edge's hole is not tested.
  - 30 steps after an edge cut with a part checked took 4.7 to 5.8 s, against 1.46 to
    2.0 s before, by the tester's run.
- **The edge check on the card, what is left**, from the session that built it on
  2026-12-22:
  - While the outline is not cut, a hole drilled short shows only in the grey "Uncut
    over the edge" line: nothing points at the short hole.
  - A drill's point is not set apart in a hole no deeper than the point is long, nor in
    one drilled with a narrower drill: what is left there reads as material left.
  - The drill row's hover gives no place.
  - With the edge up and then spun on the bed, the place is on the edge's page before
    the spin, and the words still say "as it stands".
  - The "not checked" row was not produced in the page, and what an agent reads was
    tested on made-up results, not through a paired page.
  - That the core's places line up with the page's hole shapes is checked for the front
    edge only.
- **The drawing shown as it lies, what is left**, from the session that built it on
  2026-12-22:
  - A list whose turns only spin the material has the switch only with a step open.
  - In a small window with a quarter spin the tall picture runs under the bar and the
    notes at the foot, which cover the origin marker.
  - Not seen in the page: the "Side view cuts here" label as it lies, the right-click
    menu, a suppressed turn, undo and redo, several level letters.
  - Older, and not of that slice: after a pocket is generated and its turn is then
    changed, the stale dashed cut outline is drawn in the wrong place until generated
    again.
- **The mends of 2026-12-22, what is left**:
  - With the camera never moved, the 3D view's first framing ignores the block's height:
    a block stood on an edge runs off the bottom of a short canvas.
  - While a face's view is asked for in "Stock, step by step", the picture flips to the
    view from above for a moment; only the camera is held.
  - After one refit the camera counts as kept, and no longer fits itself to a resized
    pane. A plain turn over refits it too, and drops zoom and pan.
  - "Picking for" offers sides from the core's earlier answer for a moment.
  - `wood_before` after a turn is tested with the front edge up only, and the test that
    compares a whole list's G-code after asking covers a turn over about Y only. With an
    edge up its line was not seen in the page.
  - A line that ends on the material's far edge reads full thickness at its last
    sample, before any turn too.
  - A waiting underside step (its first turn suppressed) still gets a `stepWood` answer.
  - `modelMapsLacking` tries maps that found no room again at every call, though its
    doc says otherwise.
- **Judging underside shapes shape by shape at the end of a list**: not built.
- **Slice 5's page against its mockup**: "Look from" offers above, below and each face
  the list cut from, not six fixed views; there is no warning about standing height
  against the room under the spindle; a suppressed turn's panel shows only "Done"; the
  "From side N" line covers only the underside.
- **Slice 3's page against its mockup**: a face is named "Face 7"; "Side 2 · To cut"
  counts shapes no step holds. Opening an old project with a turn and a part writes
  underside shapes with no undo step.
- **Slice 4, finding the origin again**: the core built early is unreachable and to be
  reworked, then its page. Deferred (see "To decide").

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
  itself, as the plan has them. Those are threads on a peg that stands upright; on a bar
  on the 4th axis an outside thread is a cut along a helix, part 8c under
  [More than one setup](#more-than-one-setup).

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
- **`bar_reach`'s text** does not say that `stickOut` is null where no bit length is typed
  (`web/src/agent/barReach.ts`).

### The screens

- **A part stood on another side, or made another body, while the stock is changed.** An answer
  worked out for the stock as it was is still written then (`web/src/model/rewrite.ts`); scaling,
  turning and a new version of the file drop it.
- **A part off the stock's bottom that a turn puts down on it.** Turned or tilted so that it
  reaches below the bottom, it is put down, and turned back it stays down: its cuts are then
  deeper by the lift it had. Scale refuses such a size; Rotate does not refuse such a turn.
- **Scaling several things at once with a part among them.** Scale takes one part of a 3D model,
  or any number of drawn shapes; several parts, or a part with shapes, only show their size.
- **Settings, Machine scrolls a little sideways at 375 px wide**, from a table outside
  the 4th axis group. To mend.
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

- **The labels of the reach's bands** sit at the drawing's top edge and go out of view
  when zoomed in.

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
- **Page tests on a busy machine.** Beside a release build (2026-12-26) all passed in 59 s,
  the slowest in 10 s of its 30: the tests that load the core, such as
  `web/src/model/slantMarksCore.test.ts`, are the ones that come nearest. With the processor
  full of several sessions' builds they have taken three to four times as long. Not looked
  into: fewer test workers inside a full check.
- **CI's image job on main was red on 2026-12-18** at `8d9e9c0`: it could not download
  binaryen. Not a test, and not looked into.

### Documentation

- [design/plan.md](design/plan.md) has the later work of 2026-11-18 from the commits
  alone, without the reasons, for all but the stock's material and the bits' cards.

## Known limits, left as they are

Looked at, and left for the reason given. None is waiting to be built.

- **Finishing to the model**, as built on 2026-12-26:
  - A slot only just wider than the ball (3.05 mm for a ball of 3 mm) gets no pass down
    into it, by the report of the session's tester. The step says of material left
    where the ball does not get in only when more than three quarters of the ball's
    radius stays (`CORNER` in `build/finish.rs`); less than that is left to the end check.
  - A corner tighter than the ball, and the foot of an upright wall, keep their
    material. The end check names the place where the most is left; the others show by
    their colour in the 3D view.
  - With "Flat floors and upright walls too" ticked the check is slow on deep walls:
    about 14 s for a comb-shaped part of 26 by 40 mm.
  - Where a curve of the part is made of large flat facets, more passes are laid to hold
    the ridge: on a test hill the path grew from 27 m to 44 m.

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
- **The reach's bands on a bar**:
  - The marks of a pocket, a contour and a facing come from a shape's outer box, so a ring
    or a turned shape near a jaw may be marked though its file builds. A drilling is asked
    at its holes.
  - A drilling's hole is asked as cut from the top of the bar: one that starts below it
    may be marked for its cutting edges where its step is cut.
  - Chamfers, threads, inlays, pockets past a part's open edge, a pocket down to the part
    and the bar at 90 and 270 degrees are not marked, and the page says so: the page
    cannot tell what those cut, and an unmarked shape must not read as one that fits.
- **The reach in the bar's picture and in the bands** counts for the step last open, with
  the bit as far out as a file lets it, since a step has no stick-out of its own.
- **The 4th axis's jaws and the machine's settings** (2026-12-25):
  - Nothing in the app catches jaw sizes typed wrong, jaws that stand out further than
    typed, or jaws mounted another way than said (most likely a reversed face said, with
    the jaws really the usual way in). The owner was told this and chose to have no check.
  - A bar outside the jaws' typed travel is warned of, not refused.
  - On the card of where the caliper is held, a typed jaw with steps very close together
    could set the numbers on one another, and in a window so low that the card fits
    neither under nor over its "?" it lies over it.
  - Undo does not cover the machine's settings. "Put back the jaws' steps" returns typed
    jaws only while Settings are open.
  - An old project with a typed sweep, opened in a browser with no stored machine, takes
    the default jaw and the tips at 39.4 mm: the page uses the browser's machine in place
    of a project file's.
- **The 4th axis and the height** (the owner's decisions, built 2026-12-26):
  - A file on the axis is not held against the machine's travel in Z, up or down: the
    machine's own limit alone. The community firmware has it off for the Carvera Air as
    shipped (read, not tried), so a file asks for Soft Limits to be switched on.
  - Nothing asks whether the bar or a chuck's jaws clear the bed as they turn, nor whether
    the bar fits under the spindle. A bar wider than the widest is still warned of.
  - A file on the bed is not held against the machine's travel in Z either: Soft Limits alone
    stops it, not tried on the machine. With the collet's width empty, nothing is checked of
    the grip or of the cutting edges on the bed.
- **A cut while the bar turns** (8a; no step makes one yet):
  - After a turning cut off the axis, or through a short part of a turn, later flat views
    read fuller than the truth, by up to 10 mm (a tool at Y 5, the view at 90 degrees):
    the careful side.
  - A corner that cuts have made reads up to half a cell low between lines, and the
    holder's reach up to half a cell short there. A rectangular bar's own corners are
    exact within 0.007 mm.
  - Rapids shallower than the slack are not said: from 0.02 mm on an uncut face, or
    with a pointed tool the larger of 0.02 mm and a quarter of a cell; the larger of
    0.02 mm and half a cell elsewhere.
  - A hollow part counts to the axis.
  - The length a feed is counted over leaves out the hand of turning where the tool moves
    in Y while the bar turns.
  - A tip exactly on the axis with A alone turning is refused. A tip at or past the axis
    is the problem `to-axis`.
  - A turned cut in a list with quarter angles only, not laid from the axis, says an
    internal error.
  - Each turning cut is taken twice: from the stock and from the round stock's own copy.
  - Who cut (`cut_by`) is not kept for a turning step; it is named by `cut_round` and by
    the summary's `tiedRound` and `drawnRound`.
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
- **Aligning several shapes with one another by a button.** A drag with Move catches on the
  sides and middles of the others, one selection at a time.
- **Layers, further.** The list, colours, moving shapes between layers, and the layers of
  DXF and Inkscape files are built. Not built:
  - A shape that comes between another and its hole lies on top instead of taking the
    hole over, also when drawn or dragged.
  - Layers from the top-level groups of Illustrator and other SVGs.
  - A DXF layer's own colour.
  - An inlay or operation that follows a layer, so that shapes added to it later are cut
    too.

**More than one setup**

- **Slice 7 and part 8d** of [design/setups-plan.md](design/setups-plan.md), in that
  order by the owner's word of 2026-12-25: a drawing on a side, then carving all round.
  They come after slice 6 and parts 8b and 8c, which are under "To build". Both can be
  designed and built behind the lock, and no file that cuts while the bar turns is given
  out before the tries on the machine. All of slice 8's parts lean on what the tries show (an A word in a
  cutting move, the feed while A turns).
  - **8d, carving all round**, as slice 8 had it: a ball end mill on a round map. Last
    of the four parts. On the job in brass that brought the split only the rounded
    corners between flats and a blend from flats to round want it.
- **Left out by all four parts of slice 8**, found on the same job:
  - Work along the bar's axis (a bore, a thread inside) is cut with the part off the
    axis and upright on the bed, in a project of its own. Nothing carries the stock or
    the place from one project to the other, and the middle of a round part is found by
    the operator.
  - The wall left between a cut from outside and a bore or a thread inside is said by no
    check: the two are cut in two projects.

**Inlays**

- **Sequenced work in several colours.** An inlay into an inlay can be put in order and
  looked at: pocket, glue-up, trim, then the second pocket into the plug. Not built: a
  pocket or contour cut into a glued-in plug still takes the stock's material, and
  boundaries shared by two inlay materials.
