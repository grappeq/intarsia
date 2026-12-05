# Roadmap

What is still to do, in one place. An item leaves this list when it is done; what was done,
and why it was done that way, is in [design/plan.md](design/plan.md).

Within a section the order is the order to take things in, where there is one.

## Joining with the tooling library

The app has taken over the work of the tooling library, a separate Python program, which
is retired. Four of five phases are done: one tool model, the feeds model with the tool
sheet, the libraries for other programs, and a server, `inlay-server`, which is in use in
the workbench's place ([server.md](server.md)).

**To check with the real programs**

- Import the libraries the app writes into Makera CAM, Makera Studio and Fusion 360. They
  match the tooling library's output byte for byte for a made-up list, but have not been
  opened in the programs themselves.
- Run a real, full-size tool list through the list, the sheet and the writers. Everything
  so far was checked with made-up lists of about ten tools.

**Phase 5: what only the joined app can do**

- Log a run from the page: a step's menu and a form for its minutes, outcome and note.
  The rest of logging a run is done: the entry (`minutes` and `run`, tool library version
  3), the model the form is to use (`web/src/state/runLog.ts`), and an agent's
  `step_log_run`. Not covered: a run of the export tab's files, which join several steps;
  a run is logged step by step, from each step's own files.
- Hours run per row, and wear from simulated time. Not built: they are left out of
  logging a run, and build on it, from the minutes each run's entry holds.
- A calibration coupon per bit and material: one shape cut at several allowances, with
  the results kept.
- A starter set of tools, so that a new user does not begin with an empty list. The list
  is made: `crates/inlay-core/src/starter.rs` gives the 50 bits of Makera's that the
  tooling library holds, the ones the Makera apps have built in, with the sizes, lengths,
  coatings and flute counts checked there; the seven materials beside the two woods; and
  two profiles, Clearing and Facing. The cutting rows are Makera's presets wherever
  Makera has one. It is offered in the app: "Add the starter set", on the empty Tools tab
  and under "Import and export", adds the tools the list does not have and changes none
  that it has. Still to do: a way to pick which of the 50 to take, by group, in place of
  all of them.
- Makera's presets are not sized for a full-width slot on a Carvera Air, which the app
  takes a plain row to be safe for. The feeds model has no warning for any wood row of
  the set, and one for 19 of its 246 rows, all in aluminium, brass or copper on the
  small end mills and engravers: the chip is over what the model allows. To decide:
  whether a starter row says it is Makera's and untested here.
- No tool of the set has a row on Clearing or Facing: Makera has one preset for each
  tool and material. So the two profiles are not added with the set, and a bit of the
  set starts every operation on its plain row. To decide: whether
  those rows come from the feeds model, which would in places be slower than Makera's
  plain row.
- The set's engraving bits are as wide as their shank, 3.175 mm, so the 60° one reaches
  about 2.6 mm deep: less than a new V-carve inlay's 3 mm engagement plus glue gap. To
  decide: a wider V-bit in the set, or a shallower engagement for a new inlay.

**Left over from the phases that are done**

- Makera CAM's material thumbnails. A tool list holds none, so materials are written
  without them.
- An export for a Makera app that no tool goes to writes an empty library and says only
  "0 tools". The starter set's tools go to neither app. To decide: a warning, or the
  menu item off, when no tool goes there.

## Agents in the open page

An agent can drive the page open in a browser through `inlay-cam-mcp`
([mcp/README.md](../mcp/README.md)); the commands are `web/src/agent/commands.ts`. It was
checked against a page on this computer. Still to do:

- Check it from the hosted page in Chrome, Edge and Firefox, where the browser asks
  whether the site may reach this computer.
- A release tag, so that the install line can name a version.
- Changes to steps are not in the undo history, which is the drawing's. To decide: one
  history for both.
- A picture of a part in 3D, and of the fit. The pictures are from above.

## Operations and cutting settings

- **Drilling, to try on the machine.** A drilling's pecks are plain moves, not a canned
  cycle (G83), and were checked in the core's simulation only. To watch for: whether a
  full lift between pecks is needed in wood at all, and a spot for a drill that wanders
  on the surface. The wait between pecks is written as `G4 S` and whole seconds, which
  the Carvera Community Firmware is known to take from files of another project; it has
  not been run from this app, nor on Makera's own firmware. An end mill plunged for a
  hole is not checked for cutting at its centre: the tool list does not say. No
  operation bores a hole wider than its tool but a pocket or an inside contour.

- **Which profile a bit starts on is read from the profile's name.** A bit chosen for an
  operation starts on the first profile whose key or name has a word for that operation
  (`USE_WORDS` in `model.ts`), where the bit has such a row. To decide: a setting on the
  profile, "starts in", in place of the words, which a name in another language misses.
  Nothing moves a bit that was chosen before, and the core does not do this: a project
  written by hand or by an agent says its `rowProfiles` itself.
- **The card of a bit, to try with real tools.** Its profile buttons were looked at with
  made-up profiles only: the lists the app was tried with have no row on a profile.
- **Numbers a step changes**, what is left: the cut that frees a plug cannot be changed,
  it runs the plain row as it is; an inlay's pocket and plug take the same changes,
  though they may be in two woods; changes for a bit taken out of a step stay in the
  file; a changed number is checked against the machine's top speed and the bit's width
  and not by the feeds model, which a tool's sheet asks about its rows.
- **Chamfers in passes, to try.** A chamfer's passes are planned against the row's
  groove, and wide bevels are cut in layers; this was checked in the core's section and
  simulation and in rendered drawings, not yet in the running app or on the machine.
  To watch for: a layered bevel's time, and how a corner-rounding bit's shallower last
  passes cut.
- **Numbers still kept in two places**, and those left fixed for now with the reason for
  each, are listed in [design/fixed-numbers.md](design/fixed-numbers.md).

## The stock, step by step

The list of inlays and operations is the order the stock goes through, with glue-ups as
steps done by hand. The lines between two of them are one file, and the stock can be
looked at in 3D after each line. What that makes possible, and is not built:

- **Sawing as the machine would see it.** What the saw leaves is one typed height, level;
  a hand saw leaves neither.

## The screens

- **Text that explains how things work, on the Tools tab.** The Design tab and the
  Settings are done; the Tools tab is put off. Its tool sheet has not been gone through:
  cut what repeats or points at the screen, and move what explains to a "?" (`help.tsx`,
  `HelpTip`) only where the label does not already say it. What stepover means on a
  V-bit belongs there, with a picture. The rule to keep: a line that is always on screen
  reports something, and never explains.
- **A design pass over the Design tab**, which has not had what the Tools and Settings
  tabs got. Known from testing: at 800 px wide the drawing is small beside the panel.
- **Whether "Cancel" on a tool's sheet should ask** before it drops changes. It does not.
- **Undo after deleting a shape that an inlay used**, with the inlay changed since: the
  code keeps the inlay's present settings, but this has not been tried in the app.

## Documentation

- The README's screenshots are taken by a script that drives a browser, which is not in
  the repository, and so is their drawing. To decide: keep both here, so that the
  pictures can be taken again when the screens change.
- [design/plan.md](design/plan.md) has the later work of 2026-11-18 from the commits
  alone, without the reasons, for all but the stock's material and the bits' cards.

## Toolpaths and checks

Recorded as limits when version 1 was finished, and not looked at again since.

- Holder collisions and Z travel are not checked: a tool's stick-out is not known.
- Inserts are not packed to save wood.
- The simulation uses one grid of about 2 million cells. Tiles, and a finer pass over a
  chosen region, were planned and not built.
- Tapered ball-nose bits for deep, steep-walled V inlays.

Found while the 3D work was tried, older than it:

- The pass that finishes a pocket's walls goes down in steps as deep as its tool is wide,
  and a contour's or a flat inlay's insert's down the wall's whole height at once, or to
  the tabs' top where there are tabs, while what it takes off the walls, the finishing
  allowance, is at most a tenth of the tool's diameter: a light cut taken deep. Above
  that it goes down by the stepdown of the tool's row, never deeper than the tool is
  wide, and the build says so in a note where that takes more passes. Decided by the
  owner on 2026-11-30; with the default allowance of 0.1 mm every end mill of 1 mm and
  wider is as before. Below the tabs' top a contour's last lap still goes down by the
  stepdown, as roughing does, also where that is deeper than the tool is wide: the one
  place a finishing lap can, older than this and left. It was first taken for a fault of the passes that clear
  what a larger tool left, which it is not: those take no more than the stepdown, and the
  deep moves seen in them go down through air.
- A V-carve on an outline that rounding to a thousandth of a millimetre breaks gave a
  different file from run to run and could cut outside the shape. Since 2026-12-01 such
  an outline is mended or refused with its place, and a build is the same every time.
  It was seen on shapes made at random, not on a drawing. Left: a hairline cut, at most
  some 0.06 mm², across a slit or a spike about a thousandth wide; minutes of work on an
  outline of thousands of long hairs; a middle line with stretches missing, which would
  leave wood uncut, is not seen by the check; and whether a very fine cluster is refused
  can go by its place on the grid.
- A step whose plug cannot be carved gives its pocket's file and shows the plug's error,
  as before: decided by the owner on 2026-12-01. Holding the pocket back would have
  stopped exports that work today.
- Not decided: whether a mended outline or a piece left out for being narrower than a
  thousandth should be said in a note, where today nothing is said.

## 3D machining from a model

A plan, begun with its trial: [design/3d-plan.md](design/3d-plan.md). It says what in it
is agreed and what is only proposed, and its checklist is where its progress is kept. A
stage leaves this list when its lines there are all ticked. In the order proposed:

- Stage 0: a trial read of real STEP files and of a test part, before anything is built
  on a reader. Done, and the four decisions before stage 1 are taken.
- Stage 1: a CAD part comes in from its STEP file, is kept, placed in the stock and seen
  there. Done, for a browser that keeps its own projects.
- Stage 2: models are kept wherever projects are, in a folder and on a server, synced and
  swept there. Done.
- Stage 3: the areas at a part's flat heights, its outline, holes and edges become shapes
  with heights, and a pocket, a contour, a drilling and a chamfer on them take their
  heights from the model, each shape cut to its own. Built. What is left of it is the
  owner's: a first part cut on the machine and measured against the drawing.
- Stage 4: the stock as cut is checked against the model. Built. Whenever the stock is
  worked out, it is held against each placed part after every line of the list: wood left
  and cuts into the part, level and sloped faces apart, the places, each shape of the part
  cut, partly cut or not, the outline and the ways through by the wood beside them, parts
  that overlap, and a piece cut free as a check of its own. A cut by a step tied to the
  model is a check on the step, the card and the file's list, and a cut by a drawn step is
  said plainly. The part's card says it in a few lines, the stock's 3D view colours it
  ("Against the model", in the address), the smallest difference said is a setting of the
  project, and an agent is told it and can draw it. Nothing of it has been tried on the
  machine. What is left of it is the owner's: the first part cut from a STEP file, held
  against the stock as it comes out. Cut to the model on sloped and curved faces waits for
  stage 5.
- Stages 5 to 7, which can wait or be dropped: what those operations cannot make is
  cleared "to the model" by levels and finished with a ball end mill.
- Stage 8: holder and Z travel.
- Beside these, if it is wanted: adaptive clearing as a pattern of a pocket.
- After stage 3, wanted by the owner: a chamfer along part of an outline, so that a bevel
  or a rounding that runs along some of a part's edges and not all the way round is cut.
  Stage 3 names such an edge on the part's card and does not cut it, since the chamfer
  goes round whole outlines only.
- Beside these, if it is missed: "Copy as a drawn shape" on a model's shape, which gives
  an ordinary shape of its outline to inlay into. An inlay is for drawn shapes and
  refuses a model's.
- Beside these, if a part asks for it: "Leave through holes out", a tick on a step that
  takes the holes right through out of its area and cuts the rim alone. Without it the
  step round a wide window is cleared across the whole window down to the step's depth,
  which is wood the window's own cut takes anyway.
- Left for later there: more than one setup, which covers cutting a part from both sides
  and an indexed 4th axis.

It reaches into "Toolpaths and checks" above: the shank in its stage 5 and the holder and
Z travel in stage 8; a finer simulation over a model, and no more of that item, in stage
7; a tapered ball-nose bit in the tool list and the simulation, but no inlay that cuts
with one, in stage 6.

## From a job in brass, cut from both sides

An agent machined small 3D parts in brass with the app, in two setups, and said what stood
in its way. Each point was held against the code on 2026-12-04; none was cut again. Small
ones first.

Done of it on 2026-12-04: a file says its origin in its header, and Z0 on the bed is told
before a run; an agent sees and sets a step's own setup; the build says when `leave` does
nothing; an agent corrects an entry of a row's log; a shape is offset by a distance, in the
page and by an agent; a folder an agent gives for its files is kept for the project; a
facing's tool stops inside the area, on its edge or past it by an amount.

- **The server corrects an entry of a row's log.** The page and an agent can; the
  server's route only adds one.
- **An agent and the app's defaults.** An agent sets a step's own setup. The defaults a
  new step starts from are the browser's, and the project's setup, which only steps of
  old files fall back on, has no command.
- **A tab put where it is wanted, for the cut that frees a plug's blank.** A contour and a
  flat inlay of loose inserts take tabs placed on an edge and edges kept free. The cut
  that frees the blank of a V-carve plug, or of a flat inlay on a backer, is a rectangle
  worked out from a margin, not a shape, and keeps worked-out tabs only. To do: places on
  it, and a way to put them there.
- **How deep the ring round a part goes.** A pocket on a part's outline with a margin
  takes the ring's depth from the part's open levels, there is no setting for it, and the
  build does not say its floor. The agent saw it shallower at a plate's ends than along
  its sides, which the reading of the code does not bear out: to cut again on that part
  first. To do: a depth for the ring, fixed or right through, and its floor in the build.
- **Clearing what an earlier step left.** A smaller tool goes only where a larger one of
  the same step did not reach. A step of its own knows nothing of the steps before it: a
  1 mm tool over a whole part took 468 minutes for some 10 mm² of slots, and 16 minutes
  as a pocket on the slots alone. That this is the cause was not tried. To do: a step
  that clears what the stock still holds at its place in the list, or a chosen area; and
  a warning when the time is far out of proportion to the wood taken.
- **A spring pass**, for contours and chamfers: the last pass run again at a feed of its
  own. Today it is a second step with its stepdown changed so that it cuts nothing new.

To decide:

- **More than one setup**, which the 3D plan leaves for later by the owner's decision of
  2026-11-29. Here each setup's check was clean, and together they left a web 0.36 mm
  thick along both ends of a plate. A first part of it: the flip as a step done by hand,
  the stock carried over it, and what still joins a part to the bar said after the last
  step.
- **A helix into pockets and holes.** The tool ramps in along a line, at an angle each
  material may have of its own since 2026-12-04; there is no helix.
- **A contour beside a ring one tool wide** is told "a rapid move goes through the
  stock", rightly: the finishing allowance puts the first lap 0.1 mm outside the ring.
  Either the message says why, or the move between laps looks at the stock.
- **Arcs in drawn lines**, which goes with "More drawing in the app" below. It was missed
  for tabs made by hand, which a placed tab does away with.

## Further out

From the original requirements' list of what version 1 would not do.

- Uploading jobs to the machine over WiFi or USB.
- Output for other controllers: GRBL, LinuxCNC, Mach.
- A Carvera's tool rack: tool numbers T1 to T6 mapped to its slots. Today the first tool
  number can be set, and that is all.
- More drawing in the app. Rectangles, ellipses, polygons and open lines of straight
  stretches can be drawn, and
  are kept as plain outlines. Not built: a pen for free outlines with curves, editing the
  points of an outline, and joining, subtracting and intersecting shapes, for which the
  core's `geom/boolean.rs` is there. Also to decide then: whether a drawn shape keeps
  what it was drawn as, so that a circle's radius or a rectangle's corners can be changed
  later, which needs a new version of the project file.
- Layers, further. Built: the list, colours, moving shapes between layers, and the
  layers of DXF and Inkscape files. Not built: a shape that comes between another and its
  hole lies on top instead of taking the hole over (also when drawn or dragged); layers
  from the top-level groups of Illustrator and other SVGs; a DXF layer's own colour; an
  inlay or operation that follows a layer, so that shapes added to it later are cut too.
- Text (fonts to outlines).
- Snapping and aligning one shape to another. A drawn shape is placed by eye or by typed
  position, like a second drawing.
- Sequenced work in several colours. An inlay into an inlay can be put in order and
  looked at: pocket, glue-up, trim, then the second pocket into the plug. A cut takes
  the stock's material, a plug its inlay's wood and a trim the wood of the plug it trims.
  Not built: a pocket or contour cut into a glued-in plug still takes the stock's
  material, and boundaries shared by two inlay woods.
