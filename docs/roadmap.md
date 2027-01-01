# Roadmap

What is open, and where each plan stands. An item that belongs to a plan is a line of that
plan's list. Limits are in [limits.md](limits.md), and what landed with no plan is in
[done.md](done.md). Next id: W257.

## The plans

<!-- plans:begin -->
| Plan | Done | Next |
|---|---|---|
| [A thread on the bar: the plan](design/bar-thread-plan.md) | 8 of 13 | W249 Tries at the machine: passes that fall into one another, the hand, an M6 with a bought nut, waits for the owner |
| [The drawing's 3D view at any angle of the 4th axis](design/slant-3d-plan.md) | 4 of 5 | later: 1 line |
| [A bar's length, and its clearances in 3D](design/bar-length-plan.md) | 7 of 14 | W036 Tests of cuts at the jaws have the bar at 0° only, to build |
| [A bar on the 4th axis with no height measured: the plan](design/axis-height-plan.md) | 4 of 6 | W027 The wording of the 4th axis's settings card and of the Soft Limits line, from their mockup, waits for the owner |
| [The chucks' stepped jaws on the 4th axis](design/jaws-plan.md) | 7 of 13 | W056 Four jaws of a rectangular bar in 3D at half its larger side: two stand clear, to decide |
| [Turning a part by any angle](design/turn-any-angle-plan.md) | 4 of 9 | W106 Cut a tilted part with an edge of the material up, or on the 4th axis at 90 or 270, to build |
| [More than one setup: the plan](design/setups-plan.md) | 6 of 24 | W064 Finding the origin again after a turn, with ten questions on its mockup, waits for the owner |
| [Thread milling: the plan](design/thread-milling-plan.md) | 7 of 16 | W094 The thread that fits a part's hole, offered in the panel, to build |
| [From and To for each shape, and a side view](design/depths-plan.md) | 5 of 5 | all done |
| [3D machining from a model: the plan](design/3d-plan.md) | 9 of 22 | W010 Tries at the machine: a first part from STEP measured, and finishing's short moves, waits for the owner |
<!-- plans:end -->

## Waits for your word

**Cutting**

- W111 **The download of a file marked "Do not run".** A step's card says so where the stock,
  step by step, finds problems, and its download stays open; the Export tab marks the row
  and still saves the file. Refuse it in both? A refusal would hold only where the stock
  has been worked out.
- W112 **Logging a run of a file the stock, step by step, says not to run** is refused, by the
  page and by an agent. The owner may prefer it allowed with a line.
- W113 **A contour beside a ring one tool wide** is told "a rapid move goes through the
  stock", rightly: the finishing allowance puts the first lap 0.1 mm outside the ring.
  Either the message says why, or the move between laps looks at the stock.
- W114 **A note for a mended outline**, or for a piece left out for being narrower than a
  thousandth of a millimetre. Today nothing is said.

- W115 **A ball end mill's feed, raised for its curve.** The feed per tooth suggested for a
  ball end mill is raised, by at most twice, for the chip the ball's curve thins. It was
  not asked for when the ball end mill was built on 2026-12-13, and waits for the owner's
  yes or no.
- W116 **A picked slope's look.** A slope of a part is drawn hatched; one that is picked is
  solid blue, not hatched. Whether it should stay hatched is the owner's to say.
- W117 **The two guards of a pocket held to slopes** [More](roadmap-detail.md#w117)
- W118 **The floor with all its notches in one click, with a pocket open.** With no step open
  a second click on a piece picks the floor with all its notches. With a pocket open a
  click on a picked level takes it out, as it did before, so there the notches are added
  one by one, or the whole part by a double click.
- W119 **A note when a notch's mouth stays a wall.** With the floor cut otherwise than its
  notches the tool stays behind the mouth, and only "Not cut as drawn" grows. A short
  note could say why.
- W120 **A least stepdown, or a most to the passes.** A stepdown that is no number above 0 is
  refused since 2026-12-18; a tiny one above 0 still passes. At a millionth of a
  millimetre a contour made 144 million segments in 190 s, and a smaller one would run
  out of memory.

**Tools**

- W121 **The tapered ball-nose bit** [More](roadmap-detail.md#w121)
- W122 **A starter row that says it is Makera's and untested here.** Makera's presets are not
  sized for a full-width slot on a Carvera Air, which the app takes a plain row to be
  safe for. The feeds model warns for 19 of the set's 246 rows, all in aluminium, brass
  or copper on the small end mills and engravers, and for no wood row.
- W123 **Rows on Clearing and Facing for the starter set, from the feeds model.** Makera has
  one preset for each tool and material, so the two profiles are not added with the set
  and a bit of the set starts every operation on its plain row. Rows from the feeds model
  would in places be slower than Makera's plain row.
- W124 **A wider V-bit in the starter set, or a shallower engagement for a new inlay.** The
  set's engraving bits are as wide as their shank, 3.175 mm, so the 60° one reaches about
  2.6 mm deep: less than a new V-carve inlay's 3 mm engagement plus glue gap.
- W125 **"Starts in", a setting on a profile.** Which profile a bit starts on is read from the
  profile's name (`USE_WORDS` in `model.ts`), which a name in another language misses.
  Nothing moves a bit that was chosen before, and the core does not do this: a project
  written by hand or by an agent says its `rowProfiles` itself.
- W126 **An export for a Makera app that no tool goes to** writes an empty library and says
  only "0 tools". The starter set's tools go to neither app. A warning, or the menu item
  off.
- W127 **Whether "Cancel" on a tool's sheet should ask** before it drops changes. It does not.

**The page and the repository**

- W128 **One undo history for the drawing and the steps.** Changes to steps are not in the
  undo history, which is the drawing's.
- W129 **The README's screenshots.** They are taken by a script that drives a browser, which
  is not in the repository, and so is their drawing. Keep both here, so that the pictures
  can be taken again when the screens change.

**On the machine**

- W130 The six tries on the machine of a cut while the bar turns, owed since the first part of turning was built: each is made with a real file, in air first.

**In the plans**

- W010 Tries at the machine: a first part from STEP measured, and finishing's short moves · see the [3D machining plan](design/3d-plan.md)
- W027 The wording of the 4th axis's settings card and of the Soft Limits line, from their mockup · see the [axis height plan](design/axis-height-plan.md)
- W028 A try at the machine: the Soft Limits stop, the new order, what stands behind the module · see the [axis height plan](design/axis-height-plan.md)
- W056 Four jaws of a rectangular bar in 3D at half its larger side: two stand clear · see the [jaws plan](design/jaws-plan.md)
- W057 The wording under the bar's picture and in the bands' box, not in the agreed mockup · see the [jaws plan](design/jaws-plan.md)
- W060 A try at the machine: whether the chucks centre a rectangular bar on its larger side · see the [jaws plan](design/jaws-plan.md)
- W064 Finding the origin again after a turn, with ten questions on its mockup · see the [setups plan](design/setups-plan.md)
- W071 What is still to find out at the machine, in "To learn on the machine" · see the [setups plan](design/setups-plan.md)
- W072 The points found while building that have no answer yet, in "Open, for the owner" of slice 6 · see the [setups plan](design/setups-plan.md)
- W073 Points of turns and of the check from an edge, 8 under "Left open" · see the [setups plan](design/setups-plan.md)
- W074 The A axis's rate stays at 1800 degrees a minute · see the [setups plan](design/setups-plan.md)
- W075 Points of slice 6 as the roadmap's "To decide" had them, 5 groups under "Left open" · see the [setups plan](design/setups-plan.md)
- W097 Whether an agent keeps the hole and picks the mill as the panel does · see the [thread milling plan](design/thread-milling-plan.md)
- W101 Tries at the machine: the teeth's flat, small arcs, runout, brass and aluminium against the rows, passes, the drill, chips, wood · see the [thread milling plan](design/thread-milling-plan.md)
- W249 Tries at the machine: passes that fall into one another, the hand, an M6 with a bought nut · see the [plan of the thread on the bar](design/bar-thread-plan.md)
- W254 A thread over the far end of a plain rod, left under 4 mm: whether the steps past it warn · see the [plan of the thread on the bar](design/bar-thread-plan.md)

## To build

### Cutting

- W131 **A Facing that cuts into a part, what is left.** [More](roadmap-detail.md#w131)
- W132 **A part's shapes left stale, what is left.** [More](roadmap-detail.md#w132)
- W133 **A step's file card and the stock list, what is left.** [More](roadmap-detail.md#w133)
- W134 **A spring pass**, for contours and chamfers: the last pass run again at a feed of its
  own. Today it is a second step with its stepdown changed so that it cuts nothing new.
- W135 **A depth for the ring round a part.** A pocket on a part's outline with a margin takes
  the ring's depth from the part's open levels: there is no setting for it, and the build
  does not say its floor. To do: a depth, fixed or right through, and the floor in the
  build. After the ring has been cut again on the machine.
- W136 **Tabs placed on the cut that frees a plug's blank.** A contour and a flat inlay of
  loose inserts take tabs placed by hand and edges kept free. The cut that frees the
  blank of a V-carve plug, or of a flat inlay on a backer, is a rectangle worked out from
  a margin, not a shape, and keeps worked-out tabs only.
- W137 **"Only what is left", for material cut partway.** Material an earlier step cut partway
  is not told from material untouched, so it is cleared over its whole area.
- W138 **Numbers a step changes** [More](roadmap-detail.md#w138)
- W139 **A chamfer all round a rim ramps in.** One along part of a rim does; one all round
  still plunges straight down. Changing it moves G-code that tests hold by hash.
- W140 **Numbers of a row that the build does not refuse.** [More](roadmap-detail.md#w140)
- W141 **Sawing as the machine would see it.** What the saw leaves is one typed height, level;
  a hand saw leaves neither.
- W145 A flat, hole or bed step below a file with a problem is checked as if that file had been cut, and nothing says so.
- W146 An agent's `step_build` never says that a part was not checked.
- W147 Bed files say nothing of a bit too long or too short: only the guide says Soft Limits.
- W148 With only the old height typed, there is no stick-out bound on the bed.

### Tools and the log of cuts

The app has taken over the work of the tooling library, a separate Python program, which
is retired; its `tools.yaml` is no longer read or written. What only the joined app can
do, and is not built:

- W149 **Hours run per row, and wear from simulated time.** They build on the minutes each
  logged run's entry holds.
- W150 **A run of the export tab's files**, which join several steps, is not logged. A run is
  logged step by step, from each step's own files.
- W151 **A calibration coupon per bit and material**: one shape cut at several allowances, with
  the results kept.
- W152 **Picking which of the starter set's 50 tools to take**, by group. "Add the starter
  set" adds all the tools the list does not have, and changes none that it has.
- W153 **The server corrects an entry of a row's log.** The page and an agent can; the
  server's route only adds one.
- W154 **A ball end mill, what is left** [More](roadmap-detail.md#w154)
- W155 **Makera CAM's material thumbnails.** A tool list holds none, so materials are written
  without them.

### Agents in the open page

An agent drives the page open in a browser through `intarsia-mcp`
([mcp/README.md](../mcp/README.md)); the commands are `web/src/agent/commands.ts`.

- W156 **A picture of a part in 3D, and of the fit.** The pictures are from above.
- W157 **A release tag**, so that the install line can name a version.
- W158 **`bar_reach`'s text** does not say that `stickOut` is null where no bit length is typed
  (`web/src/agent/barReach.ts`).

### The screens

- W159 **A part stood on another side, or made another body, while the stock is changed.** An answer
  worked out for the stock as it was is still written then (`web/src/model/rewrite.ts`); scaling,
  turning and a new version of the file drop it.
- W160 **A part off the stock's bottom that a turn puts down on it.** Turned or tilted so that it
  reaches below the bottom, it is put down, and turned back it stays down: its cuts are then
  deeper by the lift it had. Scale refuses such a size; Rotate does not refuse such a turn.
- W161 **Scaling several things at once with a part among them.** Scale takes one part of a 3D model,
  or any number of drawn shapes; several parts, or a part with shapes, only show their size.
- W162 **Settings, Machine scrolls a little sideways at 375 px wide**, from a table outside
  the 4th axis group. To mend.
- W163 **A design pass over the Design tab**, which has not had what the Tools and Settings
  tabs got. Known from testing: at 800 px wide the drawing is small beside the panel.
- W164 **The alert for rapid moves, what is left** [More](roadmap-detail.md#w164)
- W165 **"Notes: Changed since last generated" opened nothing when clicked**, for a tester on
  2026-12-18. Not looked into; it looks older than that day's work.

- W166 **The labels of the reach's bands** sit at the drawing's top edge and go out of view
  when zoomed in.
- W167 `chucksView.ts` repeats `reachView.ts`.
- W168 In Edit with a part selected, the selection's line lies over the caption under the Clearances box (not checked on main).

### The tests

- W169 **Faster tests, what is left.** [More](roadmap-detail.md#w169)
- W170 **Page tests on a busy machine.** [More](roadmap-detail.md#w170)
- W171 **CI's image job on main was red on 2026-12-18** at `8d9e9c0`: it could not download
  binaryen. Not a test, and not looked into.
- W172 No test covers the wiring of Show chucks in the two view files.

### Documentation

- W173 [design/plan.md](design/plan.md) has the later work of 2026-11-18 from the commits
  alone, without the reasons, for all but the stock's material and the bits' cards.

## Cutting while the bar turns

Its plan ([design/turning-plan.md](design/turning-plan.md)) is still to get its list, now that the thread on the bar, the last of the cut along a helix, is built. Until then its open items stand here. This part stands in for that list: a session at work on a cut while the bar turns writes what it finds and leaves here, as `- W? ` lines.

- W174 **Slice 8 in four parts: what 8a to 8c left** [More](roadmap-detail.md#w174)
- W175 A flat over the stem of a turned profile warns only below half the part's reach.
- W176 A neck over the part is said twice.
- W177 A neck covering under 1 mm of a domed tip is silent.
- W178 A thin web between thick sides and a slanted hole through a turned bar are not noticed.
- W179 There is no "Put it on the axis" button.
- W180 Numbers out of range jump back silently.
- W181 `web/src/agent/commands.ts` is near its size limit.
- W182 Thicker and longer bars were not timed.
- W183 A faint real thread of material past the part's end.
- W222 A step on picked faces can take long to build in the page: one flat 3 s, 12 faces of a rounded hexagon 27 s, one flat at the foot of a step 62 s.
- W223 Round the bar with two mills, what the sweeps do not come to on a curved face goes to the last mill alone: beside a wall the larger one can cut nothing. With 6 and 3 mm one such face took 6.9 min, with the 6 alone 2.9. The step's note says so.
- W224 At a low feed a lathe profile over the whole bar goes faster through the material than its row says: the turn onto the axis by up to 8%, short moves on slopes by up to 76%, and short turns with the mill standing by up to 37%, where the build reckons that nothing is cut. Measured at 60 and 120 mm/min and not at 300 or 1000; between 120 and 300 nothing was measured. By the code, handing `turn_to` the real time of the two motions together, as `sweep` does, would mend the first and very likely the second. It would not mend the third.
- W225 With more left for the finish than its row's depth, the finish of a lathe profile over the whole bar can still take more than that at once beside a step of the part of 0.1 mm or less, and the build warns of it. Measured in the file with 1.5 to 2 mm left: 0.50 to 0.80 mm at a row of 0.3, 0.63 at 0.2, 0.21 at 0.1. The cause is not found.
- W226 A lathe profile over the whole bar still takes a little more at once than its row says on two shapes, with the default allowance and no warning. A cone from 12 mm thick to a point over 10 mm, with a mill of 6 at a row of 0.3: 0.36, and 0.39 to 0.44 with a ridge on slopes of 0.1 to 0.2, where a pass now stops earlier than it did and a later one takes what it left. A neck 1.2 to 2 mm thick with a mill of 10: up to 0.38 at a row of 0.3, 0.59 at 0.5, 0.18 at 0.1; at least part of it is the roughing, whose depths do not count its own ridges.
- W227 The check of how deep the finish over the whole bar goes reckons what stands too high at some places, and steps down where the row would have held: 10 of 39 parts got 0.6 to 2.8 minutes more. And a high wall with more left on it than a tenth of the mill is stepped down with about 6 turns a depth where one might do: a wall of 6.2 mm with a mill of 1 at a row of 0.1 takes 66 minutes of them.
- W228 Very wide or very shallow grooves that go a little slower round the bar than along it are not offered, and nothing says so: left by the owner, 2026-12-28.
- W229 A steep groove with upright walls may be offered in pieces: left by the owner, 2026-12-28.
- W230 A part 0.05 mm or more off the axis may have its grooves broken up, or none offered.
- W240 The part's card says that a stem still holds its far end, and not how thick: the core's result does not carry it.
- W241 A turning step built by itself does not know that a step above that does not turn the bar cut it right through. The list withholds that file.
- W242 With two parts on a bar, a new far part off of the outer one goes below that of the nearer one, and is refused until it is moved up.

## Further out

From the original requirements' list of what version 1 would not do.

**The machine**

- W184 Uploading jobs to the machine over WiFi or USB.
- W185 Output for other controllers: GRBL, LinuxCNC, Mach.
- W186 A Carvera's tool rack: tool numbers T1 to T6 mapped to its slots. Today the first tool
  number can be set, and that is all.

**Drawing**

- W187 **More drawing in the app.** [More](roadmap-detail.md#w187)
- W188 **Text**: fonts to outlines.
- W189 **Aligning several shapes with one another by a button.** A drag with Move catches on the
  sides and middles of the others, one selection at a time.
- W190 **Layers, further.** [More](roadmap-detail.md#w190)

**Inlays**

- W191 **Sequenced work in several colours.** An inlay into an inlay can be put in order and
  looked at: pocket, glue-up, trim, then the second pocket into the plug. Not built: a
  pocket or contour cut into a glued-in plug still takes the stock's material, and
  boundaries shared by two inlay materials.
