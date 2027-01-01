# The roadmap's longer items

The whole words of an item whose line in [roadmap.md](roadmap.md) ends in "More".

<a id="w117"></a>

### W117 The two guards of a pocket held to slopes

- **The two guards of a pocket held to slopes** (the stair at the bound and the strict
  start): keep them or take them out. Since 2026-12-13 the simulation reports a rapid
  move only where material reaches more than 0.02 mm into the bit's side, or stands
  under it. Measured without the guards, the side went at most 0.0097 mm into standing
  wood over 9,068 such pockets at 0.5 mm a pass and up, and 0.0026 mm over 626 at
  0.1 mm (a run that stopped at 626 of 728 for lack of memory); an outline's pocket
  touches by up to 0.0112 mm today. On paper more than 0.02 mm is possible without them;
  none was found. They are what makes the file slow past the stair's cap. The session
  that measured would take them out, as a task of its own.

<a id="w121"></a>

### W121 The tapered ball-nose bit

- **The tapered ball-nose bit**, put off by the owner on 2026-12-13. It was built as a
  kind of its own in the tool list, with the tool list's file at version 4, and then
  taken out again; that work is kept on the local branch
  `claude/stage-6-with-tapered-ball`, not on main. Take it up from there, or drop it.
  Version 4 of the tool list's file has since gone to thread milling, so the branch's
  number would have to move.

<a id="w131"></a>

### W131 A Facing that cuts into a part, what is left

- **A Facing that cuts into a part, what is left.** Since 2026-12-26 it warns, on the bed
  and on the 4th axis. Left:
  - On the 4th axis the part's card can say "Side 1 · Cut into, by no step known" of what
    a step cut on another side: the first side sees that cut too. The row of the side it
    was cut on names the step. It is so of any step's cut, not only a Facing's.
  - A rib thinner than a cell of the stock's picture may be cut without a word, as by any
    step: one 0.1 mm wide was, one 0.2 mm wide was said.

<a id="w132"></a>

### W132 A part's shapes left stale, what is left

- **A part's shapes left stale, what is left.** Fit stock to shapes, and undo or redo
  across a change of the stock's thickness, carry a part's shapes since 2026-12-23. Left:
  - A project saved while stale keeps its shapes, and is neither warned of nor refused;
    the core builds from whatever shapes a project holds, one edited by hand too. In the
    setups plan, under "Left open".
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

<a id="w133"></a>

### W133 A step's file card and the stock list, what is left

- **A step's file card and the stock list, what is left.** Since 2026-12-23 a step's card
  and an agent's `step_build` say what the stock, step by step, finds of the step. Left:
  - Where two steps share a file, the list can find a move that is only in the joined
    file, and a step's card then says not to run a file that may be fine alone. Logging a
    run of such a file is then refused too.
  - Not tried in the page: suppressed steps, a saw-off, a V-carve, steps tied to a 3D
    part, clicking the download.

<a id="w138"></a>

### W138 Numbers a step changes

- **Numbers a step changes**, what is left:
  - The cut that frees a plug cannot be changed; it runs the plain row as it is.
  - An inlay's pocket and plug take the same changes, though they may be in two materials.
  - Changes for a bit taken out of a step stay in the file.
  - A changed number is checked against the machine's top speed and the bit's width, and
    not by the feeds model.

<a id="w140"></a>

### W140 Numbers of a row that the build does not refuse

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

<a id="w154"></a>

### W154 A ball end mill, what is left

- **A ball end mill, what is left**, from the session that built it:
  - One at a very shallow depth, where it rubs more than it cuts, is not warned of.
  - On the profile for slots its stepover is suggested as its whole diameter.
  - The help card for stepover shows the end mill's text for a ball.
  - A ball end mill in a list from before, with no cutting row or no flute length, now
    counts as cut with and asks for them.
  - The side view draws a V-bit's end as a rectangle.

<a id="w164"></a>

### W164 The alert for rapid moves, what is left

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

<a id="w169"></a>

### W169 Faster tests, what is left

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

<a id="w170"></a>

### W170 Page tests on a busy machine

- **Page tests on a busy machine.** Beside a release build (2026-12-26) all passed in 59 s,
  the slowest in 10 s of its 30: the tests that load the core, such as
  `web/src/model/slantMarksCore.test.ts`, are the ones that come nearest. With the processor
  full of several sessions' builds they have taken three to four times as long. Not looked
  into: fewer test workers inside a full check.

<a id="w174"></a>

### W174 Slice 8 in four parts: what 8a to 8c left

- **Slice 8 in four parts: what 8a to 8c left** (the owner, 2026-12-25). Slice 8 is cut into
  four parts, and 8a to 8c are built before slice 7, one after another: 8b and 8c stand
  on 8a, which is built. 8d is under [Further out](design/setups-plan.md#left-open-as-the-roadmap-had-it-on-2026-12-27). The split came of a
  small round job of the owner's in brass held against this list: of what its parts hold,
  only flats at fixed angles fit slice 6, and work along the bar's axis is cut upright on
  the bed. Nearly all the rest needs the bar to turn during a cut, and less than the
  carving all round: a profile turned as a lathe turns it, a cut along a helix, a cut
  right through. A ball end mill on a round map leaves no square shoulder and no narrow
  groove. They come before slice 7 because that job has no drawing on a side.
  [design/turning-plan.md](design/turning-plan.md) is the plan of 8a and 8b, and the
  grooves of 8c have [design/grooves-plan.md](design/grooves-plan.md), each with the
  owner's word on its open choices. Their files are
  given out, on the owner's word of 2026-12-27, before a cut while the bar turns was tried
  on the machine. The tries are in the plan's "Only the machine can answer", and are made
  with a real file, in air first.
  - **8b, a profile turned and parted off, is built**, and its files are given out.
    What is left and what is open:
    - The simulation of the test part in the page takes about 9 s for a profile and 13 to
      14 s for a list of three steps: [design/turning-plan.md](design/turning-plan.md) has
      the times.
    - A hole or a pocket at a slant that goes through a bar already turned thinner is not
      said, where material stays beside it: `in_the_bar` asks the bar uncut.
    - Nothing was tried on the machine. The tries are the plan's "Only the machine can
      answer: 8b".
  - **8c, a cut along a helix: the grooves are built** (2026-12-29), picked on the part
    in 3D and cut with ball, V and flat mills, with their plan in
    [design/grooves-plan.md](design/grooves-plan.md). What they leave is W228 to W230 and,
    in the limits, W231. Nothing was tried on the machine.
  - **The thread on the bar is built** (2027-01-01): an outside thread as the same move, X and
    A together, with a 60° cutter, by its numbers or as drawn. What it leaves is in the list of
    [its plan](design/bar-thread-plan.md). Nothing was tried on the machine.

<a id="w187"></a>

### W187 More drawing in the app

- **More drawing in the app.** Rectangles, ellipses, polygons and open lines of straight
  stretches can be drawn, and are kept as plain outlines. Not built:
  - A pen for free outlines with curves, and arcs in drawn lines.
  - Editing the points of an outline.
  - Joining, subtracting and intersecting shapes, for which the core's `geom/boolean.rs`
    is there.
  - To decide then: whether a drawn shape keeps what it was drawn as, so that a circle's
    radius or a rectangle's corners can be changed later. It needs a new version of the
    project file.

<a id="w190"></a>

### W190 Layers, further

- **Layers, further.** The list, colours, moving shapes between layers, and the layers of
  DXF and Inkscape files are built. Not built:
  - A shape that comes between another and its hole lies on top instead of taking the
    hole over, also when drawn or dragged.
  - Layers from the top-level groups of Illustrator and other SVGs.
  - A DXF layer's own colour.
  - An inlay or operation that follows a layer, so that shapes added to it later are cut
    too.
