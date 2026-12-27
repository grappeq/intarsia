# More than one setup: the plan

Plan of 2026-12-18 · 6 of 24 done

- [x] W061 The material turned over by hand, and the stock carried over the turn (was slice 1) · 2026-12-19 · 261201d2
- [x] W062 What is left between the sides, and what still joins a part (was slice 2) · 2026-12-19 · 0eef9a1a
- [x] W063 The part's other side as shapes to cut (was slice 3) · 2026-12-20 · af5fc2f7
- [ ] W064 Finding the origin again after a turn, with ten questions on its mockup (was slice 4) · waits for the owner
- [x] W065 Any quarter turn by hand, and the check of a cut made from an edge (was slice 5, with 5b and 5c) · 2026-12-22 · 810d805a
- [x] W066 The bar on the 4th axis, turned to any angle, the chuck and tailstock kept clear (was 6a to 6j) · 2026-12-23 · 2ff67cbc
- [x] W067 Files of a bar cut while it is held still are given out (was 6k) · 2026-12-25 · 9c83b9dd
- [ ] W068 Drawing on a side other than the first (was slice 7) · to build, after 8c
- [ ] W069 Cutting while the bar turns, in its own plan, [turning-plan.md](turning-plan.md), with carving all round to come last (was slice 8) · building
- [ ] W071 What is still to find out at the machine, in "To learn on the machine" · waits for the owner
- [ ] W072 The points found while building that have no answer yet, in "Open, for the owner" of slice 6 · to decide
- [ ] W073 Points of turns and of the check from an edge, 8 under "Left open" · to decide
- [ ] W074 The A axis's rate stays at 1800 degrees a minute · to decide
- [ ] W075 Points of slice 6 as the roadmap's "To decide" had them, 5 groups under "Left open" · to decide
- [ ] W076 Slice 6, the 4th axis locked at any angle, on main: what is left · to build
- [ ] W077 Slice 5c, what is left · to build
- [ ] W078 The edge check on the card, what is left · to build
- [ ] W079 The drawing shown as it lies, what is left · to build
- [ ] W080 The mends of 2026-12-22, what is left · to build
- [ ] W081 Judging underside shapes shape by shape at the end of a list · to build
- [ ] W082 Slice 5's page against its mockup · to build
- [ ] W083 Slice 3's page against its mockup · to build
- [ ] W084 Part 8d, carving all round · later
- [ ] W085 Left out by all four parts of slice 8 · later

A part is often cut from more than one side: a plate turned over by hand, a bar turned by the
4th axis. Today a project is one setup, and the way round is one project per side, each
checked alone. In a job in brass each side's check was clean, and together they left a web
0.36 mm thick along both ends of a plate. This plan makes a turn of the material a step in
the list, carries the stock over it, and says what is left between the sides.

More than one setup was left out by the owner's decision of 2026-11-29
([3d-plan.md](3d-plan.md#later-more-than-one-setup), and the roadmap). The owner asked for
this plan on 2026-12-18, which takes that back.

The research behind this plan was shown to the owner on 2026-12-18 as a page
of its own; what it found is kept below, with its sources.

## What is agreed, and what is only proposed

Decided by the owner on 2026-12-18:

1. A plate turned over by hand comes first. The 4th axis follows.
2. The machine is a Carvera Air with its 4th axis module, on the community firmware.
3. The origin is found again, from the most exact to the least: with the probe on locator
   holes, on dowel pins in holes of 4.1 mm, against the L-bracket.
4. By hand the material is mostly turned over; other quarter turns are wanted too, and
   perhaps any angle. On the 4th axis a turn is chosen by a face of the part, at any angle.
5. Z0 stays as the stock has it set. Levelling is out of scope.
6. On the 4th axis one file turns the material by itself. A step can still be exported
   alone, as now.
7. The fuller 4th axis that is wanted later is carving a shape all round with four axes at
   once: on chosen faces of a part, or on the whole part with material left for the
   tailstock.

Proposed and not yet agreed: everything else here. Five things most of all:

- **The approach**: a turn as a step in the list, not setups as boxes that hold steps.
- **Finding the origin on the machine is the operator's.** The app makes what it is found
  on and says where the origin is. It writes no probing into a cutting file. The owner
  asked whether this was the idea, was told so, and then asked for the plan.
- **The stock as a map for each direction it was cut from.**
- **A drawn shape keeps its place in the material** and is cut from whichever side is up
  ([below](#the-drawing-after-a-turn)). This is other than what the owner was first told,
  that a drawn step after a turn would be refused.
- **By hand, quarter turns only.** Another angle by hand needs a fixture the app cannot see.

## What it leaves out

- Levelling, and probing written into a file.
- A piece glued in before a turn and cut into from another side: said as a problem, not
  worked out.
- An inlay made over a turn: its pocket, its plug and its glue-up stand on one side.
- Undercuts. A tool still cuts straight down, from whichever side is up.
- Wrapped work, where a flat drawing is rolled round a cylinder. Not asked for.
- Carving all round ([slice 8](#the-slices)) is named here and planned when its time comes.

## What was found first

### The app as it stands

| Part | Today | A turn asks |
|---|---|---|
| Stock and origin | `BaseStock`: a thickness, a material, one `WorkOrigin` for every file. The size is the drawing's page. Z0 on the top, or on the bed. | Where the origin is after a turn, taken on the material as it then lies. |
| A part's place | `PlacedModel`: one of six sides `up`, a `turn`, `at`, `lift`. `Up::stand` turns and never mirrors. | Nothing new in the file: another side is the same place seen with the turn added. |
| What only a tool from below reaches | Named and not given (`Features::unreached`, `holes.rs`); `Lifted` says "its underside is not cut in this setup". | Shapes of the other side. |
| Simulation | `HeightMap`: one height for each cell from above, 2,000,000 cells at most, about 8 MB. A cut only lowers a cell. | A map for each direction. What is under a cut is another side's cut, not a flat bottom. |
| The list | `Workpiece` holds one map, taken through the steps in order. `Glue` and `Saw` are steps by hand; the steps between two of them are one file. The last 24 stocks are kept whole. | A turn is one more step by hand. A side not being cut is kept once, not 24 times. |
| Check against the part | `ModelMap`: the part from above on the stock's grid, with `through` and `bottom`. Nothing of the underside. | The part from each side cut, and the material left between two sides. |
| What still joins | `Wall`, `cut_loose`, the pieces cut free: seen from above. | The same with every side counted, and how thick what joins is. |
| Tabs | A thickness up from the end of the cut they stand in (`ops/profile.rs`). | A tab stands only where no side has cut it away. |
| Files | `post/carvera.rs`: `G54` once, no A. `gcode.rs` reads X, Y, Z, I, J, F, S and T and refuses any other letter, A among them. A place is three numbers (`toolpath::P3`). | By hand: nothing but a line in the header. 4th axis: an A word between sides. |
| Project file | Version 20, with 19 steps of migration. | Version 21: one new kind of step. |

The branch `claude/cam-3d-4th-axis-be46e6` is the 3D work of November 2026 and is in main.
Its notes on setups are in [3d-plan.md](3d-plan.md#later-more-than-one-setup). It holds
nothing more.

### What other programs do

- **Fusion 360.** A setup is a box with a work origin, a stock and its operations. The
  stock of a setup can come "from preceding setup": only from the one directly before, and
  only for the same single component. Users report "cannot verify stock" when two setups
  chose different bodies, and an origin on a stock corner that the first side cut away.
- **Vectric.** A job is single or double sided. The job says which way the material is
  turned and the program mirrors the drawing for it. One XY origin for both sides; Z from
  the same face, from the bed, or for each side. No stock is carried. Users report Z0 on
  the same face for both sides, and a blank that was not square.
- **MeshCAM.** A job type with a top and a bottom file. It turns about X only, so that one
  edge is shared. The thickness alone ties the sides in Z.
- **Carbide Create, Estlcam.** No such thing: two files and dowels, by hand.
- **DeskProto.** Wizards: two sides turned by hand; two or more sides turned by the axis,
  each cut as a plain 3-axis side; and rotary machining, which cuts while it turns. A frame
  with four bridges holds the part.
- **Kiri:Moto**, in the browser: "index" is an operation in the list, between the cuts.
  No stock is carried. Users report the axis unwinding by hundreds of degrees.
- **FreeCAD.** One job per side and no simulation across jobs.

No hobby program found carries the stock from one side to the next. Three things go wrong
in all of them: the turn done the wrong way, the origin not found again, and a thickness
other than the program thought.

### The machine

Read in the community firmware's pages and source and the Controller's source on
2026-12-18. None of it is tried.

- **The module**: material up to 92 mm across and 200 mm long, a harmonic drive, at most
  2400° a minute, a four-jaw chuck and a tailstock. Its place is numbers in the machine's
  settings (`coordinate.rotation_offset_x`, `_y`, `_z`), mended with `M469.4` to `M469.6`.
- **A** is in degrees, about an axis along X, and moves together with X, Y and Z.
- **On a cutting move `F` is the speed at the surface**, in mm a minute, from firmware
  2.1.0c. The radius is taken from the work origin: Y0 and Z0 have to lie on the axis. On a
  rapid, A turns as fast as it may.
- **`G93`** is there, with an F on every line.
- **A does not wrap at 360.** `G92.4 A0 S0` brings it back into one turn.
- **Work origins** `G54` to `G59.3`.
- **The Controller** takes any file with an A word as a 4th-axis job: levelling off, the
  origin forced to the module's, Z probed at a fixed place on the module.
- **Probing**, for the operator: a bore `M461`, a block `M462`, an inside corner `M463`,
  an outside corner `M464`, an edge's angle `M465`.
- The firmware has no check of the tool against the chuck, the material or the tailstock.

**The owner's module**, found from the owner's machine on 2026-12-24:

- It has a second chuck on the tailstock side, so that a bar is held at both ends.
- The second chuck is the same model as the first, its housing 1 to 2 mm smaller.
- On both chucks the jaws stand out past the 50 mm body, radially and towards the middle
  of the bar.

### What machining asks for

- **A stop on one edge** moves the second side by all of an error in the stock's size, an
  origin in the middle by half, and pins mirrored about the line of the turn by none. Along
  the line of the turn nothing is mirrored. This is geometry worked out here; the reports
  read fit it.
- **Z from the bed on both sides** takes the stock's thickness out of it. The owner sets Z
  on the top (decision 5), so the app says what then rests on the thickness.
- **Holding**: tabs, a skin of about 0.8 mm, a frame with bridges. Cutting the outline
  through on the first side leaves less to line up.
- **On a turning axis**: the tool is above the circle the material's corners sweep before
  any turn; no rapid crosses material that has turned since its height was worked out; no
  cut near the chuck or the tailstock unseen. A tailstock once the material hangs out more
  than about three times its width (a lathe's rule).

## The approach

**A turn is a step in the list.** It stands between two steps as a glue-up does. What is
below it is cut with the material as it then lies. The list shows each stretch under a
heading: the side, how it lies, where the origin is.

Three others were weighed:

- **Setups as boxes**, as Fusion has them. The same simulation, and every step of every
  old project moved under a setup, with every command that names a step. Left out: the cost
  is in the file and the commands, and buys only that a step cannot be dragged to another
  side.
- **Sides worked out from the part**, as DeskProto's wizards do. Left out: the owner
  decided on 2026-11-29 that steps are made by the user. One thing is taken from it: a
  table of what no side reaches.
- **A solid stock and four numbers in every move, from the start.** Left out as a start:
  it replaces the simulation that guards every file written today, and gives a plate turned
  by hand nothing. Slice 8 takes what it needs of it.

Three things are done from the first slice so that the later ones stay open:

- A turn is kept as an axis and an angle, never as "turned over: yes".
- The stock is a list of maps, not a top and a bottom.
- A part is placed once in the material. Each side is that place seen from elsewhere.

## The turn

A step by hand with no file, as `Glue` and `Saw` are. From slice 6 it is also one the
machine does: that one is not by hand (`is_by_hand`) and does not end a file
(`file_numbers`).

- **By hand**: about X or about Y, by 180°. From slice 5 also by 90° and 270°, and about Z,
  which only spins the material on the bed; and one turn step may hold several such moves,
  kept as the change of lie they come to and said as its fewest moves ("Slice 5, as
  designed").
- **On the 4th axis**: to an angle, any. It is counted from how the bar first lay.
- **Chosen by a face** (decision 4): the user picks the face to be up, and the app offers
  the turn that brings it there. By hand that is the one turn about X or Y that does it; on
  the 4th axis the angle that brings the face's own direction to straight up. A face that
  no turn about the axis brings up is refused, with the nearest angle said.
- **How it lies** is worked out by taking the turns in order from the first lie. The step
  itself holds only what the operator does.
- **The frame after a turn** is the machine's: X to the right, Y to the back, Z0 on the
  face now up, measured from the lower left corner of the material as it lies. Turned over
  about Y, a place `x, y, z` of a stock `w` wide and `t` thick lies at `w - x, y, -t - z`.
- **A step dragged across a turn** changes sides. A step tied to a part then holds shapes
  of another side and says so, as it does for shapes that are gone.

## The stock

One height map for each direction the material was cut from: a **view**. Each is a
`HeightMap` in the frame of its own lie, with the grid, the box and the thickness of the
material as it lies there. Stood on an edge, the thickness is what the width was: every
check that reads one thickness today (a cut below the bottom, the stick-out) reads the
thickness as it lies. Each view has its own `owner` and `cut_by`.

- **What is left is what lies under every view.**
- **A cut from a locked direction can only lower that direction's map.** So the views hold
  the stock exactly, for any number of locked angles, and the simulation of a file is the
  one there is, on the view that is up.
- **At a turn** the view of the new direction is set to the top of the material as seen
  from there. This changes nothing of what is left, and lets everything that reads the map
  (rapid moves, the holder, the stick-out, a pocket of what is left, a typed start) read
  what really stands.
- **Two opposite sides** (slices 1 to 4): the other view, mirrored, is the underside. A
  cell is open where the top has come down to it. One subtraction for each cell.
- **Other angles** (from slice 5): the top seen from a new direction, and the cells that
  hold nothing, are found by going down each column and asking every other view. Some
  seconds at each turn is the guess; it is timed in slice 5 before more is built on it.
- **Memory**: 8 MB for each view at the finest grid. A view that is not up does not change
  between two turns, and is kept once for all the stocks of that stretch.
- **The pieces cut free**, and what a cut right through says, take a cell as open by every
  view, not by the one that is up.

Cuts only take away, and a glue-up adds. So the views hold the stock by themselves only
between glue-ups, and these rules stand beside them:

- **A glue-up and a sawing off** work on the view that is up, as today. The piece glued in
  stays with that view (`bodies`).
- **A turn with material standing above the face that goes down** is a problem said: it
  would not lie flat. A plug's backer is sawn off, or faced off, before the turn.
- **A cut from another side that reaches a piece glued in** is a problem said, and not
  worked out, in the first version.
- **A glue-up where a view other than the one up and its opposite has cut** is refused,
  until slice 5 says what it means.

Slice 8a built the **round view**, one depth for each place along and round the axis
([the turning plan](turning-plan.md#the-round-stock)). It holds a cut made while the axis
turns, the tool upright, on the axis or beside it. It is held by tests, not tried.

## The part's other sides

- A part is placed once (`PlacedModel`). Its shapes for a side are found by adding the
  turns up to there to its place and running what runs today (`features`, `holes`,
  `levels`). A turn over and a quarter turn give another of the six sides `up` has. An
  angle on the 4th axis is none of the six: from slice 6 a place is stood by a turn of any
  angle about X, not by `Up` alone.
- **The depths of a step tied to the part** come from the part as the side sees it: a
  shape's top and floor are heights below the face now up. The same code, on the place
  with the turns added.
- **Shapes belong to a side.** Their keys carry it, so a step tied to the part holds shapes
  of the side it stands on.
- **What only a tool from below could cut** is today named. Once a turn brings it up it is
  a shape of that side.
- **What no side reaches**: after the last step, each face of the part that no side in the
  list sees from above is named, with its area. A table, in the part's detail.

## The drawing after a turn

- **The drawing stays the page of the first lie.** A drawn shape keeps its place in the
  material.
- **A step on drawn shapes after a turn over** cuts them at that place from the side now
  up. The shapes are mirrored into the frame after the turn and the step is built from
  them, so that the cut runs the way it would on any shape; the finished file is never
  mirrored, which would turn a climb cut into a conventional one. The drawing is not
  changed. So a hole drawn once can be drilled
  from the front and counterbored from the back, and locator and pin holes need no second
  drawing.
- **Seen from the back, writing reads mirrored.** The drawing can be shown as seen from
  the side now up, and a shape meant to be read from the back is mirrored by the user, with
  the mirror there is.
- **The flat drawing can be shown as it lies.** For a side with a flat face up and another
  lie than the first, a switch "Shown" ("As drawn", "As it lies"), kept in the browser, puts
  everything on the drawing where it lies on the machine seen from above; a click does what
  it does as drawn. Edit and an agent's picture of the drawing stay as drawn.
- **Other sides have pages of their own** (an edge, a face of a bar), from slice 5. A
  part's shapes lie on them. Drawing on them, or bringing a drawing onto one, is slice 7:
  the owner's case is an engraving on one side of a bar.

## The check

- **Against the part, from each side**: a `ModelMap` for each view, each held against the
  stock as that side sees it. Cut into the part and material left are said for each side.
  What of this holds from an edge and at any angle is reasoned in
  [Any angle](#any-angle-the-stock-and-the-check).
- **Left between two sides**: where the part is open right through and the stock is not,
  the thickness of what stands between, the places counted, the thickest said. This is the
  web of 0.36 mm.
- **What still joins a part**, after the last step: the tabs, and every other place where
  material runs from the part to the rest, with its thickness.
- **A tab** is held against the stock: where another side has cut into it, it says how
  much is left.
- **Cell for cell.** Every side is cut on one sheet of cells, so a cell seen from the other
  face is the same cell, whatever the material's size. The check reads each cell as it
  stands and guesses nothing from the cells beside it: a ledge or a lip one cell wide is
  said as thick as it is.
- **What no simulation sees** is said in the file: with Z0 on the top, the header of every
  file after a turn says that its depths count on the material being as thick as the
  project says.

## Finding the origin again

The app makes the reference and names it. The operator finds it. Proposed, as said at the
top.

- **Locator holes**: a step that cuts them on the first side, right through or deep enough
  to probe from the next. The origin of the files after a turn can be the centre of one.
  The header names the hole, its size and where the second one lies, so that the operator
  can set the angle by it.
- **Pins**: holes of 4.1 mm by default, mirrored about the line of the turn. The same
  holes for the board under the material are a second file of the step, as a plug's file
  is today (`PartFile`), cut with the same origin before the material is laid on.
- **The L-bracket**: the stock's own corner, as today. The side's heading says in a line
  what an error in the stock's size then does: all of it across the line of the turn.
- A probing file of its own, apart from the cutting files, is not planned. It could follow
  once the way by hand has been tried.

## The files

- **By hand**: a turn ends a file, as any step by hand does. Nothing changes in the files
  before it.
- **The header** of a file after a turn says the side, the turn in words ("turned over
  about Y: the left edge is now on the right"), and the origin.
- **The origin** (`base.origin`) is taken on the material as it lies: "left" is the left
  as it lies now.
- **On the 4th axis** (slice 6): one file. Between two sides it lifts above the circle the
  corners sweep, and turns with a rapid that holds A alone. A step exported alone starts
  with its own lift and turn.
- **On the 4th axis Y0 and Z0 are on the axis**, whatever the stock's origin says: the
  firmware takes the radius from there. The stock's Z origin (decision 5) is for material
  on the bed. The owner is told so when the material is put on the module.
- **The reader** (`gcode.rs`) refuses an A today. From slice 6 it takes an A word on a
  line of its own and makes the view of that angle the one that is up: new work, with the
  lint beside it. An A on a cutting line was refused until
  slice 8a, which takes one under `G93` ([the turning plan](turning-plan.md#the-reader)).

## The project file (version 22)

- A new kind of step, `turn`. Proposed: `{ "type": "turn", "about": "y", "angle": 180 }`
  by hand, and from slice 6 `{ "type": "turn", "to": 90 }` on the 4th axis. What a slice
  has not built yet is refused on reading.
- A project of version 20 has no turn and reads as it is. Its steps and files do not
  change, which the files' hashes hold.
- Where a part's shapes of another side are kept, and how a shape says its side, is
  settled in slice 3 and written in `formats.md` there. Slice 3 took version 23: a shape
  seen from the face first underneath has `bottom:` before its key. A version 22 file
  reads as it is.
- Slice 4 (version 22) adds locating holes, `{ "type": "locate", "with": "probe"|"pins",
  "diameter", "depth", "boardDepth", "toolId" }`, and to a turn the origin of the files
  after it, `"origin": { "hole": 2, "second": 3 }`, shapes named by their ids. A version 21
  file reads as it is. An unknown `with`, a depth with pins, a size not above 0 and an
  origin of another form are refused on reading, in words.
- Slice 5 (version 24, built in the core) lets a turn by hand be about `z`, and by 90 or 270
  degrees as well as 180, and gives a part's shapes of an edge `front:`, `back:`, `left:` or
  `right:` before their key, on the edge's page. A version 23 file reads as it is. A turn
  with a field it does not have is refused on reading, in words that name it.
- Slice 6 (version 25, planned, not taken) adds how the material is held (on the module),
  the bar's shape, and to the machine the module's sizes, with defaults for the Carvera
  Air: the fields are in [Slice 6, as designed](#slice-6-as-designed).

## The page

For anything that changes the screen, a mockup first and the owner's word. To be shown:

- the list with a turn in it and a heading for each side;
- the turn's own panel: about which line, or which face up, with a picture of the turn;
- the 3D view of the stock from the side now up and from below;
- what is left between the sides and what still joins, after the last step;
- the drawing as seen from the side now up.

No wall of text: a heading holds the side, the lie and the origin; the rest is in the
turn's detail.

## For agents

- `step_add` and `step_update` take the turn. `step_settings` names it.
- `project_get` says for each step which side it is cut from.
- `timeline_build` and `stock_render` say, beside what they say today, what is left
  between sides and what still joins each part; `stock_render` takes the side to look from.
- `gcode_export` says the side and the turn of each file.

## The slices

Each is of use by itself. One slice, one fresh builder; the core's slices go to
`builder-core`.

1. **The turn over, and the stock carried.** The step, about X or Y by 180°. Two views. A
   cut that meets the other side's cut is open. Drawn shapes cut from the side now up. The
   header of each file. The list's heading and the 3D view from both sides, after their
   mockup. *Done when* a plate pocketed from both sides to depths that fall 0.36 mm short
   shows that web in the stock, and one that meets shows it open; and every file of a
   project with no turn is the file it was.
2. **What is left between, and what still joins.** The check against the part from both
   sides, the web said with its thickness, tabs held against the stock, what joins each
   part after the last step. *Done when* the roadmap's case in brass, made again as a test
   part of the project's own, is said in the list.
3. **The part's other side as shapes.** Shapes of the side now up for steps tied to the
   part, holes from below among them. What no side reaches. *Done when* a part with a
   recess underneath is cut from both sides in one project, with steps tied to the part on
   each.
4. **Finding the origin again.** Locator holes and pin holes as steps, the origin on a
   locator hole, the line that says what the stock's size does. *Done when* the files
   after a turn are measured from a locator hole's centre and say so, and the pins' file
   for the board puts its holes where the turned material's holes come to lie.

   **Set aside by the owner on 2026-12-20, with slice 5 taken up first.** Until it is
   built the origin after a turn is found as before it, from the stock's own corner at
   the L-bracket: an error in the stock's measured size then lies whole across the line
   of the turn, and the page does not yet say so. Where it stands:
   - An early core is on main (`locate/`, version 22), built on what is proposed above.
     The page cannot reach it. It differs from the reworked mockup, and is reworked or
     taken out when the slice is taken up.
   - Its mockup was reworked on the owner's word, away from what is proposed above: pins
     in the bed's own holes, kept with the machine; a step of pin holes with nothing
     drawn, four holes placed by the app from two of the bed's pins; side 1 cut at the
     L-bracket; after a turn the material lies on two of the holes and the origin is half
     way between the other two, probed. The board and its file, holes for the probe as a
     kind of their own, and an origin on one hole's centre are gone from it.
   - Ten questions of that mockup are not answered: the bed (whether the app carries it
     or the owner types it, with which of its holes take a pin); who places the holes; a bore
     with a narrower hole through, now or later; where side 1 is cut; four holes or two;
     the origin on side 2; what an origin in the middle counts at the bracket; the
     material kept round a hole; whether the board stays as a second choice; a single
     hole to probe for small material.
   - That version is a core slice first, then the page: the bed in the machine's profile,
     the pins step, where the stock lies on the bed for each side (the turn then mirrors
     about the pins, not about the stock's middle), the two new origins, the bore with
     two tools.
   - Whether the bed's hole places may be in a committed file depends on where they are
     from: the maker's published drawing may, the owner's own measuring is kept with the
     machine in the settings.
5. **Any quarter turn by hand.** The material stood on an edge or spun on the bed. The
   stock seen from a side, timed. A page for each side, for a part's shapes. *Done when*
   a hole cut into a plate's edge, with the plate stood on it, shows in the stock seen
   from above once it is laid down again, and the time of a turn is written here.
6. **The 4th axis, locked.** The bar on the axis, a turn to any angle chosen by a face,
   done by the machine in one file. The chuck and the tailstock as places no tool goes.
   Starts with the tries [below](#to-learn-on-the-machine); no file with an A was given out
   before them. How the stock is held and read at an angle is reasoned in
   [Any angle](#any-angle-the-stock-and-the-check). Designed, with its sub-slices 6a to
   6k and the tries made ready, in [Slice 6, as designed](#slice-6-as-designed). Taken up
   before slice 4 by the owner's word of 2026-12-22.
7. **A drawing on a side.** A page of a side other than the first can be drawn on, or a
   drawing brought onto it, and its shapes cut by any step that takes drawn shapes. *Done
   when* a line of writing is engraved on one side of a bar turned by the 4th axis.
8. **Carving all round with four axes.** A plan of its own when its time comes. It needs a
   fourth number in a move (the move list, the post, the reader, the simulation), the round
   view, and the part as a round map for the tool to follow, as stage 6 of the 3D plan
   follows it from above with a ball end mill. Chosen faces bound where the tool goes;
   material for the tailstock is a stretch at the bar's end no path enters. The firmware's
   `F` as the speed at the surface suits it.

   **Decided by the owner on 2026-12-25: four parts in its place.** A small round job of
   the owner's in brass, held against this plan, wants the bar to turn during a cut for
   nearly all it holds, and wants less than the round map: 8a, A in a cutting move and a
   round stock in the simulation; 8b, a profile turned with a flat end mill, with parting
   off; 8c, a cut along a helix, for grooves and for an outside thread; 8d, the carving
   all round described above, last. The order is 8a, 8b, 8c, then slice 7, then 8d. Each
   of 8a to 8c gets a plan of its own beside this one, and all four are built behind the
   lock: no file that cuts while the bar turns is given out before tries of one. The
   roadmap holds the parts,
   and what none of them covers.

## Slice 5, as designed

Settled on 2026-12-20 before building. Where this part and the parts above differ, this
one holds for slice 5.

### The turn

- **One turn step holds a whole change of lie** (the owner, 2026-12-20, on the slice's
  mockup): any of the 24 lies, by moves. A move is about `"x"`, `"y"` or `"z"` by 90, 180
  or 270, right-handed about the machine's axis as the material lies when it is made:
  about X by 90 the edge at the back comes up, by 270 the edge at the front; about Y by 90
  the edge on the left comes up, by 270 the one on the right; about Z by 90 the material
  is spun counter-clockwise seen from above, so the edge on the right goes to the back.
- **In the file** (still version 24): a turn of one move as before,
  `{ "type": "turn", "about": "y", "angle": 180 }`; of more,
  `{ "type": "turn", "moves": [{ "about": "x", "angle": 270 }, { "about": "z", "angle": 90 }] }`,
  done in order. The core keeps the change they come to and writes its **fewest moves**:
  never more than two. Where two ways are as short, always the same one: first the tip or
  roll that brings up the face that ends up (for the face underneath, the turn over about
  Y), then the spin. Moves that come to no change are still a turn: a new side, a new file,
  "the material lies as it lay".
- **In words**, a line a move, the faces named as the material first lay: tip it away /
  toward you (about X), roll it left / right (about Y), turn it over front to back / left
  to right, spin it a quarter left / right, spin it half round. "Tip it away: the front
  edge comes up." Then where it ends up: "Up: the front edge. At the front: the face first
  underneath." The page, the file's header and an agent read the same words.
- **The header** after a turn keeps its line for the four lies the turns over and the half
  spin reach. Any other: the side, where it ends up, and the moves of the turn that began
  the side, numbered. The file's name says the side alone.
- **Refused on reading, in words**: any other angle, any other axis, `moves` beside
  `about` or `angle`, an empty `moves`, a field a turn or a move does not have, the 4th
  axis's `to`, and an `origin` (a locator hole) on a turn that is not one turn over about
  X or Y.
- **Bring this face up**: from a direction in the material (a part's face's normal), the
  nearest face, how far off, and the one move that brings it up. Ties go to the first of
  top, bottom, front, right, back, left. A sloped face is the page's to refuse.
- **A side** is counted by the turns, as before: a spin about Z begins a new side and a
  new file, though the same face is up.
- **How it lies** is one of 24 lies. In words: the four lies of before keep their words to
  the letter; any other says the face up and the face at the front.

### One sheet in three directions

The cells of every view are faces of one block of cubes, `cell` mm each way, fixed in the
material: `cells_along` of the width, the depth and the thickness, counted from the left
edge, the front edge and the face first up as the material first lay. A view's grid
starts at 0 along an axis of its lie that runs from that end, and at the block's offset
(`length - n * cell`, within half a cell) along one that runs towards it: the rule
`sheet.rs` has for X and Y, with the thickness as a third axis. So at any size:

- a cell of a view is a column of whole cubes, and a cube is the same piece of material
  in every view, exactly;
- two views of one face or of opposite faces meet cell for cell, as before, a spin about
  Z among them (rows become columns);
- a view at right angles to another reads it cube by cube. Heights within a view stay
  exact; what one view takes from a view at right angles is rounded to a cube, always
  towards more material: up to one cell more than stands, never less.

The cell's size is that of the largest face a lie of the list brings up, so that no view
holds more cells than a stock does today. With no quarter turn onto an edge, or with a
plate thinner than it is wide and deep, it is the cell it was.

### The stock at a turn

- Each view keeps its own map, in the frame of the lie it was cut in. What is left is
  what lies under every view: nothing is lost at a turn.
- **The view that comes up** is its own map as last cut (a fresh face if never up),
  then lowered, column by column, to the first cube that holds material by every other
  view: the cube's upper face, or the view's own height where that is lower. A column
  with no cube left is open, right through. Where no view at right angles has cut, no
  cell changes: a list of turns over gives the stock it gave.
- **The underside** is found the same way from below: the opposite view where there is
  one, raised to the lowest cube that holds material.
- **A hole into an edge that does not break out of the face up** is not seen from above:
  a view is a height for each cell. The stock holds it in the edge's view, which is given
  out to be drawn. A cut from above that goes down into such a hole is simulated as
  cutting material: more than there is, never less.
- **Each stock handed out** says its own grid and thickness, since they change with the
  lie.

### What is built on which lie

| | Face first up or underneath, spun or not | An edge up |
|---|---|---|
| Drawn shapes | cut at their place in the material | refused: an edge has no page to draw on until slice 7 |
| A part's shapes | built, from the part as that side sees it | built, for a part turned by quarter turns in its place; another angle is refused in words |
| Cut below the bottom, stick-out, heights | read the thickness as it lies | the same |
| Check against the part | made | made from the edge the cut was made on, since slice 5b, against the part's map for that edge. Where that map is not at hand it is not made, said in words and as a fact (`notCheckedOn`, a side's `notChecked`) to the end of the list |
| Left between two sides, what still joins | said; after a cut on an edge, a thickness with an end that cut made is said to a cell (slice 5c) | not said, in words and as a fact (`endsOnEdge`) |
| Glue-up, sawing off, inlay steps | built, unless an edge has been cut before: then refused | refused |
| Locating holes, a file measured from a locator hole | after turns over only, as before | refused |

- A step is built from the project as it lies: the page as wide and deep, and the
  material as thick, as the lie has them, so that every builder and every check reads
  the thickness as it lies with no change of its own.
- **A part's shapes of an edge** lie on that edge's page: the material seen from above
  once the one quarter turn about X or Y that brings the edge up is done from the first
  lie. Their keys carry the edge before the key, as `bottom:` does: `front:`, `back:`,
  `left:`, `right:`. A step holds shapes of one face and is refused where that face is
  not up.
- **What no side reaches** counts the faces the list really brings up, edges among them.
- **A piece glued in before the material is stood on an edge** is taken from the edge as
  the stock's own material, and said as a problem on the turn.

### The time of a turn

Measured on 2026-12-20, native, release, at the finest grid (about 1,850,000 cells on the
largest face), a turn onto the front edge and the turn back
(`views/tests/edge_time.rs`):

| | Cold, onto / back | After cuts, onto / back | The views hold |
|---|---|---|---|
| Plate 300 x 200 x 20, pockets from above, holes from the edge | 32 / 32 ms | 42 / 59 ms | 26 MB |
| Bar 92 x 92 x 200, the same | 44 / 39 ms | 144 / 61 ms | 28 MB |

Far below the seconds guessed: a column is walked only past cubes a view at right angles
has taken.

## Any angle: the stock and the check

Reasoned on 2026-12-21 from this plan and from the code as slice 5's core left it. It
answers one question: from slice 6 a turn is to any angle about X, so how is the stock
held then, and how is it checked against the part, so that what is built next for quarter
turns is not built twice. **Nothing here is built, timed or tried**, but for the lines
that say "as built" or "measured", and "Measured" near its end. What is the owner's to
choose is at its end.

### What holds the stock today

- **The views hold it, and nothing else.** Each view is a height map with its own cuts in
  it (`views/mod.rs`).
- **The cubes are not kept.** `views/cubes.rs` makes them from the views at each turn,
  reads them, and lets them go. They are the way one view reads another at right angles.
- **At a turn the view that comes up is lowered** by what the cubes say. It only goes
  down, and never below what stands.
- So the stock at any angle has its answer in "The stock" above: a cut from a locked
  direction only lowers that direction's map. What a slant lacks is the **reader**: how
  the view that comes up finds the top of the material from the other views.
- **A view that reads nothing from the others is still never less than stands**: the
  uncut material seen from there, with its own cuts. It is only fuller than need be. The
  reader sets how close the stock is said, not whether a cut is safe.
- **Towards more material is the safe way for a cut, and the unsafe way for what holds a
  part.** A web or a tab read fuller than it is is said to hold when it may not. So what
  still joins is said only where the stock is read cell for cell, or with the rounding
  said beside it.

### One question for every view

**Does this small box of material lie wholly above your surface?** Yes: the box holds
none. No: it may hold some. A box holds material unless some view says yes.

- **A flat view at any angle** answers from its height map: the lowest corner of the box
  as the view sees it, against the highest of the view's cells the box stands over.
- **The cubes** are these answers for the boxes that are cubes of the block, among views
  at right angles. There a box stands over one cell, so the answer is exact.
- **The round view** of slice 8a answers the same question: a depth along and round the
  axis, the box held against it.
- **The view that comes up** is found as now: down each of its columns, box by box, every
  other view asked of each box, to the first box of which none says yes. Every view is
  asked of every box: lowering by one view after another would say more material than
  stands by more than the rounding.

### The ways weighed

The numbers are for the bar of "The time of a turn", 92 x 92 x 200 mm at the finest
grid: a cell of about 0.1 mm, 2,000 cells along X, 920 across and 920 down.

| Way | Less than stands, ever | More than stands, at most | Memory | A turn | Of slice 5's code |
|---|---|---|---|---|---|
| Views at any angle, each on its own grid, read by walking columns; no cubes | No | About a cell and a half at a slant. At right angles a cell, but only if that case is written apart | 8 MB a view, with its two bytes a cell beside | The guess was: at right angles slower than measured, unless written apart. Since timed: see [Measured](#measured) | The cubes and their tests go |
| **The cubes for right angles, the walk beside them for a slant** | No | A cell at right angles (as built). About a cell and a half at a slant | The same | 32 to 144 ms at right angles (measured). At a slant the guess was tenths of a second to seconds; [measured](#measured), native, with up to six directions cut: 0.05 to 0.5 s on a bar lying along the axis, to 1 s on one standing across it | All of it stays |
| One block kept for both: a bit for each cube, written by every cut | No | Two to three cells at a slant: rounded once into the block and once out of it | 212 MB for the bar, 26 MB for the plate | Every cut is written twice, or the block is made anew at each turn | The cubes are written anew, their tests with them |
| The round view under everything | No | No limit: see below | About 33 MB for the bar | Every locked cut is brought into it at each turn | The reader goes. A locked cut is still simulated on a flat view |

- **A cell and a half** was a guess, since [measured](#measured): it holds against one
  other direction, and not where the cuts of two only just meet. The guess was a cell
  times the sine and the cosine of the angle between two views, added, 1.41 at 45°, in
  cells as that list has them. It is how far what is said to stand reaches past what does,
  across a surface. It is not a height down a column: at a wall a height map jumps from
  top to floor in one cell, at any angle.
- **The round view cannot be what slice 6 stands on.** It holds one depth along each line
  out from the axis. A pocket whose wall stands off that line has material, then air,
  then material along it, and the round view can keep only the outermost: a hole drilled
  beside the axis is not in it at all. It is right for slice 8, where the tool points at
  the axis, and then it is one more view that answers the question above.
- **Memory grows with each direction cut**: a bar cut from six directions holds six
  views, about 60 MB beside the undersides. That was the guess; [measured](#measured),
  52 MB at the cell a slant has, 75 MB at 0.1 mm.
- **The cell at a slant** is sized by the widest the material is seen: a square bar seen
  at 45° is 1.41 times as wide, so its cell is about 1.19 times the cell it has at right
  angles, in every view of that list.

**Recommended: the second row.** The views stay what holds the stock. The cubes stay for
a list whose views all stand at right angles to one another: every list turned by hand,
and a bar turned to 0°, 90°, 180° and 270°. The walk is new code beside them, used once a
view stands at a slant, and built in slice 6 after it is timed. In a list with views at
0°, 90° and 30°, the cubes still answer for the two at right angles, and the view at 30°
is asked beside them of each box.

### On the axis the material is turned about X only

- **Every view has the same cells along X**, from the same start. A turn about X neither
  reverses X nor swaps it with another axis. So a row along X is the same slab of
  material in every view.
- **Reading across views falls into one flat problem a slab**: the bar's cross-section,
  each view one row of heights at its own angle. No slab depends on another.
- What follows:
  - Along X nothing is rounded, at any angle. Only the cross-section is.
  - The walk can be held by a test against a cross-section drawn fine, a slab at a time,
    as the cubes are held against a brute-force block.
  - Two views half a turn apart can meet cell for cell, as two sides do now, if the grid
    across is laid the same way from both.
  - 0°, 90°, 180° and 270° are four of the 24 lies: the cubes serve them as built.
  - No view looks along X: the chuck and the tailstock stand there.
  - The round view has the same slabs.
  - The part seen from an angle is its triangles turned about X.
- **It does not hold by hand**: a turn about Y or Z reverses X or swaps it. By hand stays
  at quarter turns, on the cubes.
- **It holds only while a list does not mix** turns on the axis with turns by hand
  about Y or Z. A quarter turn by hand about X would keep it, but a bar in the chuck is
  not turned by hand.

### The check against the part

**"Did this cut go into the part" can be asked in the direction of the cut, at any
angle.** Why:

- A tool cuts straight down, and the view it cuts in holds that cut to its grid. What
  the view took from other views at a turn is rounded up, so the view never stands lower
  than the material.
- The part seen from the same direction is its top over each cell. Where the view stands
  below it, material is gone from where the part is.
- So a cut said is a true cut, and a cut that goes into the part is said by the view it
  was made in, within what the check sees from above today: not less than the smallest
  difference said, and not at a wall that falls between two cells (`against::difference`).
  No second view is asked, and no rule of right angles is in it.
- Cuts from two directions that each keep to the part as their own direction sees it
  cannot take of the part together: each takes only what lies above the part's top in
  its own columns.

Where it says less than that, or other than hoped:

| Case | What happens |
|---|---|
| Another view later takes the material above a cut | Nothing is lost: the first cut stays in its own view, the later one is in its own |
| Which step is named | Where another view's cut shows in the view up, the view stands up to a cell fuller. A step that passes there is told it took of the part what the other step took. The cut is true, and is said from the other direction too; the step named may be the wrong one |
| How deep | Counted down from the part's top in that direction. Where the part is hollow under that top, the depth said counts the hollow |
| A cut from above that goes sideways into an upright wall of the part | Not seen from above today: a wall between two cells gives nothing. Seen from the side that wall is a floor, but the side's view holds the cut from above only to a cell, rounded up. So it is still not said: an edge's check is no second look at a face's cut |
| Material left, seen from another direction than it was cut from | Up to a cell more than is left, a cell and a half at a slant |
| A glue-up | The part is the same from any direction, so the cut into it is said as before. But a glue-up after another direction has cut adds material which that direction's view holds as air: less than stands. Today a glue-up is built after turns over, the piece staying with its view, and refused with an edge up or once an edge has been cut (`turn/unbuilt.rs`). At any angle it stays refused once a view other than the one up and its opposite has cut |
| A part of several bodies | The map holds the highest of the part over each cell, whichever body. A body behind another is hidden, as an undercut is. Nothing wrong is said |

**What is left, what still joins and what is left between sides need the views
together.**

- They read the top less the underside of one view (`between/stands.rs`): two opposite
  directions. A hole from a third direction that lies between them is in neither.
- They need what stands in each column as stretches of material, from every view, and
  whether those hang together.
- At right angles the cubes can give that, to a cube.
- Between two opposite faces a thickness is exact, cell for cell. Between a face and an
  edge it is known to a cell, whatever holds the stock: a view knows how deep it cut,
  and where its walls stand only to a cell.
- The rounding is towards more material: a web is said up to a cell thicker than it is,
  and one thinner than a cell may be none.

**Whether the check's code takes a direction that is none of the six faces:**

| Code | Today | For any direction |
|---|---|---|
| `against::check_part`, `cut_since`, `places`, `judge`, `thinned` | A stock's map and a part's map on one grid. No direction in them | Nothing |
| `ModelMap::of_placed` | A map from triangles as they lie in the stock: any direction. Private; `ModelMap::new` reaches it through a placing, one of six sides up | Opened to triangles turned by any rotation |
| `turn/place.rs` (`triangles_as_lying`) | Turns a part's triangles into one of the 24 lies | The same with a rotation of any numbers; the 24 give the bits they gave |
| `ModelMap::seen` with `views::Flip` | The part's map read cell for cell: the face first up or underneath, spun or not | Stays for those. An edge or an angle gets a map made from triangles |
| `between/mod.rs` (`seen`, `Kept`) | Leaves out every stretch with an edge up | Holds a map for each direction cut |
| `between/end.rs` | Reads the stock from the face first up and the one underneath | Reads it from each direction cut |
| `asked.rs` (`Asked`) | Floors asked are kept by face; an edge's are dropped | Kept by direction |
| Where a place is said | In the drawing's frame, which has no place on an edge | On the page of the side it was cut on |

### What can be built now

**Slice 5b: the check from the side a cut was made on.** A core slice, for
`builder-core`.

- The part as a lie with an edge up sees it: a map made from its triangles as that lie
  has them. The turn is taken as a rotation of any numbers, not as one of the 24.
- With an edge up each step is checked against the part, and the end of the list says
  what each edge's cuts took.
- The line "What was cut standing on an edge is not checked against the part" goes for
  the cut into the part. What is left between the sides and what still joins stay
  unsaid after an edge cut, in the words they have.
- Floors asked on an edge are kept, so that a bevel typed wider there is asked for and
  not said as a cut.
- A place on an edge is said on that edge's page.
- New work goes into files of its own. `timeline.rs` is on the list of long files and
  takes only what cannot live elsewhere.

*Done when*:

1. A hole cut 0.3 mm too deep into a plate's edge, the plate stood on that edge, is said
   as a cut into the part, on that step and at the end. One cut to its depth says
   nothing.
2. The same holds once the plate is laid down again, and the side is no longer named as
   not checked.
3. **At 30°**: a part's triangles turned by 30° about X, its map made from them, a
   height map cut by the simulation 0.3 mm into the part's slanted face in one place and
   down to it in another: the check says the one and not the other. This holds the
   part's map and its comparison with the stock at an angle that is no quarter turn, and
   no more: not the grid of a view at a slant, nor the thickness as it lies, nor a list
   at 30°. No list turns there before slice 6.
4. A list with no cut on an edge says what it said, and every file is the file it was.

**Slice 5b is built** (2026-12-21, core and wasm; nothing of the page changed). Each
done-test above is a test in the core (`build/tests/turned/edge_check.rs`,
`through_a_list.rs`, `between/tests/edge_maps.rs`). What it came to, and where it differs:

- **Who makes the map for an edge**: the list has no triangles when it checks. The page's
  call that makes a part's map (`modelMap`, which carries the project) makes beside it a
  map for each lie with an edge up that a step of the list cuts on, kept under a key of
  its own; `modelMapsLacking` names a part while one of them is missing. The page's calls
  are as they were (`between/edge_maps.rs`, `inlay-wasm`'s `edge_maps.rs`).
- **Where a map for an edge is not at hand** (not given, no room, another grid), that side
  is not checked and is named so, in the words and facts slice 5 had. Never silent.
- **A part's own map comes first**: an edge's map gives way to an own map that would not
  fit beside it within the bound of the maps kept.
- **The turn of the triangles** takes a rotation of any numbers (`triangles_turned`); the
  24 lies give the bits they gave. A part turned in its place by other than quarter turns
  has its map for an edge as any other; its shapes there stay refused.
- **The end of the list reads each edge as it stood when it was last up**
  (`Workpiece::as_last_up`), so that a later cut from another face is said on its own side
  only. Read with every later view, a pocket from underneath 0.5 mm into the part was said
  as a 12 mm cut on the edge's side: found by the tester, mended.
- **Material left from an edge** is said, and coloured in the picture, only where more
  than a cell is left: one function, `least_said_on_edge`. Giving it no bound says none of
  it from an edge. The owner's choice of 2026-12-21: "Keep it so".
- **A place on an edge** is said on that edge's page, also where the edge is up and spun.

The limits kept, each said in `between/edge_maps.rs`:

- The step named may be the wrong one where another side's cut shows in the view up.
- The depth is counted along the edge's direction, and counts a hollow under the part's
  top. A cut from a face 0.5 mm into the part, made **before** the edge comes up, is said
  from the edge too, as about 12 mm deep where the pocket is 12 mm long that way (held by
  a test as the limit it is).
- An edge's check is no second look at a face's cut: a cut from above sideways into an
  upright wall is still not said.
- A glue-up, a sawing off and an inlay's steps stay refused with an edge up and once an
  edge has been cut.

Mended after the merge: an edge up on two sides, the later one without its map, has its
end read against the earlier side's map, and the side without is still named as not
checked; the words an agent reads (`mcp/src/mcp.js`, `timeline_build`,
`web/src/agent/notChecked.ts`, `between.ts`) say that an edge's cuts are checked and that
their places are on the edge's page.

What the page says of an edge's check (the owner's choices of 2026-12-22):

- While the outline is not cut, uncut stock over an edge is a quiet row, "Uncut over the
  edge".
- What a drill's point leaves in a flat-floored hole is a quiet row of its own on an
  edge's side. It is not set apart for a hole no deeper than the point is long, or wider
  than the drill.
- A place on an edge is followed by "on the front edge as it stands", in the card's hovers
  and in the step's warning.
- The row for a side not checked says that the part from that edge was not at hand.
- An agent is given the side of each place's step and `atIsOn`.

**Slice 5c: what stands, in three directions.** What is left between, what still joins
and the tabs held, once an edge has been cut, through the cubes.

- It stands at right angles only. It is not built twice: by hand a turn is a quarter
  turn for good, and a bar at 0°, 90°, 180° and 270° reads the same cubes.
- A thickness between a face and an edge is said with its cell: "0.4 mm, to 0.1 mm".
  It errs towards thicker, the unsafe way for what holds a part: what joins by less than
  a cell is said as perhaps cut through.
- How the stretches of material in a column are read from the cubes is not designed
  here: `between/stands.rs` holds a top and an underside only. It is this slice's first
  work.
- *Done when* a plate with a pocket from above and a hole from an edge that leave 0.4 mm
  between them says that web, and a hole that breaks into the pocket says it open.

**Slice 5c, as designed** (2026-12-22, before building; the owner chose the wording
"0.4 mm, to 0.1 mm" and "perhaps cut through" as planned).

*What a column holds.* With a face up, a column of the view up is a top and an
underside, as before, and beside them **what the views at right angles leave of it**:
the runs of its cubes that hold material by every view along the two other axes
(`Cubes::holds`, the view's own axis left out). A run is kept as the heights of its
first cube's upper face and its last cube's lower face, as the material lies.

- **Made at the turn**, where the cubes are made already, and kept with the views
  aside, once for every stock of the stretch: no view at right angles changes while a
  face is up. Only a column of which such a view took a cube has runs; every other
  column has none and is read as it was, to the bit. A list with no cut on an edge
  makes none.
- **The stretches of material in a column**, at any step of the stretch, are its runs
  cut down to what lies between its top and its underside as they are then. A column
  with no runs kept is one stretch, top to underside. A column with no stretch is open.
- **Each end of a stretch is exact or to a cell.** Exact where it is the column's own
  top or underside: a cut from the face up or underneath, or that face uncut. To a
  cell where it is the end of a run: there a view at right angles took the next cube.
  A top that the turn lowered to a run's end, and no cut from above has lowered since,
  is to a cell.
- **Which edge took the cube past an end** is read from the cubes: the first or the
  last of the block along that view's axis. The side said for it is the last side with
  that edge up that a step cut on. The step is not named.

*What reads the stretches* (`between/stands.rs`, in the place of its top less its
underside):

| | Reads | Says |
|---|---|---|
| Open | no stretch | as before |
| Thickness of a column, for what still joins and for a tab | the stretches added up: the material in the column | with its cell where an end of any is to a cell |
| Left between | each stretch whose two ends are both cuts (below the face up, above the face underneath, or a run's end), off every part and every tab; of a column, the thinnest such | its least, with its cell where an end is to a cell; the two sides, an edge's among them |
| The step told it stops short | only a step from the face up or underneath that cut last there, and not beside a break into the edge's cut | "Stops 0.4 mm, to 0.1 mm, short of the cut from side 2", and the depth that meets the run's end |
| A tab | thinner than as cut by the column's thickness; cut into from an edge where a run's end lies in its column and no step from a face is found | the edge's side, no step |
| Perhaps cut through | a thickness said to a cell that is no more than a cell | a fact on the joint, the tab and the place; in words on the step that made the tab |

- **How far a thickness is said to**: one cell for each end to a cell that it is read
  from. A stretch between a pocket's floor and a hole from an edge is said to a cell;
  one between two holes from edges, or a column's stretches added up over a hole, to
  two or more. It is perhaps cut through where it is no more than what it is said to.
  Found in building part A: an end to a cell can lie half a cell either way, since a
  hole's wall is where the simulation's cells put it, so "never less than stands"
  holds along a view's depth only.
- **A place with an edge's cut at an end is said by its least** (`thinnest`), over a
  round hole's axis: `saidTo`, `at`, the two sides and the last cut are of the cell it
  stands at. Every step that is the later at some of its cells is told
  by the least there, with the depth that first meets the edge's cut. `thickest` is given
  beside it as a fact, with where it stands and what it is said to (`thickestAt`,
  `thickestSaidTo`): over a round hole it is the hole's wall falling away. A place
  between two faces is said by its thickest, as before.
- **Broken into**: where a face's cut has reached the edge's in a column beside the place,
  all that stands beside the break is said on the part as any place is, by its least, with
  the fact that it stands beside an opening (`brokenIntoBeside`, `between/broken.rs`): a
  web, and a round hole's own wall falling away from the break. The step is not told it
  stops short of such a place (no warning, no `shortOf`, no `lastCut`): there its cut has met
  the edge's, and what stands beside is said on the part. A place against an edge's cut
  with no break beside it is told as before.
  The reason: a rule that guesses which material is only a hole's wall was built three
  times, and each time hid a web that stands (over the narrower section of a stepped hole,
  past a drill's cone, over the level end of a roof that slopes first). So nothing that
  stands between two cuts is left out. What it costs: beside a round hole broken into the
  least is the first cube of its wall, a cell, and a web that hangs together with that
  wall has no figure of its own; and the step of a shallower pocket beside the break is not
  told either.
- **A step short of both kinds**, a web between two faces and one against an edge's cut, is
  warned of both; `shortOf` holds the one whose depth that meets is the greater.
- **A part with both kinds** gives its thickest over all its places, with `at`, `between`,
  `lastCut` and `thickestSaidTo` of where that stands; and beside it `thinnest`, the least
  against an edge's cut, with its `saidTo` and `thinnestAt`.
  `perhapsCutThrough` is of any of its places, and of a place
  where any of its cells is no thicker than that cell is said to.
- **A part the cuts from an edge free** is warned of on the last step that cut on an edge,
  where nothing joins it at the end and no step was found to cut it loose
  (`between/freed.rs`): the simulation sees no step reach through. It is freed where the
  board, with what those cuts alone opened put back, still held it; so a part that is all
  there is of the material is not.
- **Tabs cut standing on an edge** are also said not to be held on the step that made them.
- **What still joins** gives the thickest and the thinnest each its own `saidTo`
  (`thickestSaidTo`): perhaps cut through is judged by the thickest's.
- **A view keeps its own heights** beside what a turn lowered it to (part A), so that
  another face's cut running out over an edge is not read as that edge's cut.
- **Said again after an edge cut**, with a face up at the end: what is left between,
  what still joins, the tabs held, and the places in the 3D view's difference.
  `betweenUnsaid` no longer says `cutOnEdge`, and its line is gone.
- **With an edge up at the end** it all stays unsaid, as `endsOnEdge` and in its
  words: the part as the edge underneath sees it is not at hand.

The limits kept:

- Material hangs together by columns side by side, as before this slice: two columns
  whose stretches lie at different heights are still taken as joined.
- A wall thin sideways, between a pocket's wall and a hole from an edge beside it, is
  not said: nor was a wall between two pockets from above.
- An edge's step is not named: only its side.
- A glue-up, a sawing off and an inlay's steps stay refused once an edge has been cut.

**Slice 5c is built** (2026-12-22, core, wasm, the agent's words; of the page only the text
of existing lines). Its done-tests are in the core (`build/tests/turned/edge_web.rs`,
`edge_round.rs`, `edge_break.rs`, `edge_kinds.rs`, `edge_tabs.rs`,
`between/tests/edge_webs.rs`, `edge_breaks.rs`, `stretches*.rs`, `views/tests/runs*.rs`).
Left for a page slice, for the owner to see first: the `notSaid` line of tabs cut on an edge
has no row on the card (it is a step's warning); the 3D view's difference picture after an
edge cut was not looked at.

**What waits for slice 6**: a lie at an angle beside the 24; the bar's shape, and the
fresh view of a bar seen at a slant; the walk, timed first; the cell sized by the widest
view; the views kept by direction; the stock given to the page by angle. At a slant,
what is left between and what still joins are not said, in words, until they are asked
for.

### What of slice 5 would change

Nothing built in slice 5 is thrown away. What changes is added to, or keyed otherwise.

| What | The change | When, and what it costs |
|---|---|---|
| `views/cubes.rs`, the block of `sheet.rs`, `views::Flip` | None. They stay as the case of right angles | |
| The views kept by `Face` (`View.face`) | Kept by direction: a face, or an angle | Slice 6. The key of a view, read in `views/mod.rs` and `views/cubes.rs` (`axis_of`, `Side.face`, `seen_from`) |
| `Lie`, one of 24 | A lie at an angle about X beside it. The 24 stay exact | Slice 6 |
| The turn in the file | A turn to an angle, `to`, is refused on reading in version 24 | Slice 6, a new version |
| The cell's size | By the widest view, not the largest face | Slice 6 |
| The check's sides: `Kept`, `SideCheck.face`, `Asked`, the two faces `between/end.rs` reads | In 5b they take the four edges, which `Face` names already. By direction, a face or an angle, in slice 6 | Twice, each time a small change. Only the part's map is made free of the six faces in 5b |
| What the page is given: `face`, `notCheckedOn`, `betweenUnsaid` | The same names. After 5b `notCheckedOn` is empty where it named an edge; after 5c `betweenUnsaid` says only `endsOnEdge` | Nothing now. An angle is given beside `face` in slice 6 |

### For the owner

1. **Build slice 5b now?** Recommended: yes. It closes the gap that an edge's cuts are
   not checked, and its test at 30° holds it at any angle.
2. **Material left, seen from an edge.** Read as it stands it would be said along every
   wall another side cut, since that side's cut shows up to a cell fuller. Two ways:
   say it only where more than a cell is left, or say none of it from an edge.
   Recommended: the first. **Chosen by the owner on 2026-12-21: the first**, as slice 5b
   built it.
3. **Slice 5c now, or when it is missed?** Recommended: after 5b, as a slice of its own.
   What is left between sides is what this plan began with, and by hand it is never
   built twice.
4. **May one list mix turns by hand with turns on the axis?** Recommended: no, in slice
   6. Then every view of a bar shares its cells along X. Nothing measured bears on
   it either way: no list that mixes them was timed. The walk as measured asks a whole
   row along X at once, which only holds while the cells are shared, so its times are
   times of a list that does not mix. **Decided by the owner on 2026-12-22: no.**
5. **At a slant, is a stock said up to a cell and a half fuller close enough?** And may
   what still joins go unsaid there in slice 6? Recommended: yes to both, with the
   numbers below measured first. **Measured since, and a question is left.** Against one
   other direction the numbers support it: 99 of 100 places within 1.4 cells, the furthest
   1.7, which is 0.2 mm on the bar. But where the cuts of two directions overlap by less
   than about a cell and a half, a thin skin is said that is not there. That supports
   leaving what still joins unsaid. Is the stock close enough with such skins in it, or is
   the list to say, at a slant, that a thin skin may be gone? **Decided by the owner on
   2026-12-22**: a cell and a half is close enough; the walk gets a rule for where two
   cuts meet, so that the skins are not said; what is left between and what still joins
   stay unsaid at a slant. The rule is in [Slice 6, as designed](#slice-6-as-designed).

### To measure, first thing in slice 6

- The time of a turn to 30° on the bar after cuts, against the 144 ms of a quarter turn.
  It settles whether the walk goes down each column asking every view, or whether a
  slab's cross-section is first drawn on squares and read from those.
- How far the stock read at a slant stands past a cross-section drawn fine.
- The memory of a bar cut from six directions.

### Measured

On 2026-12-22, by the ignored tests of `views/tests/slant_measure.rs`, with the two
readers written as prototypes beside it (`slant_measure/reader.rs`). No list calls them.
Native, release, one thread, on a Ryzen 9 5900X. Not timed as the page runs it.

**The bar.** `edge_time.rs` stands its bar upright: 92 along X, and the turn goes round a
section of 92 x 200. A bar on the axis lies with its 200 along X, as "The ways weighed"
has it. Both are measured. The cuts are those of `edge_time.rs`: pockets from the first
direction, holes from the second, and so on in turn.

**The cell.** The lying bar has 0.1 mm at right angles and 0.12 at a slant, by the rule of
the widest view (at 30° as at 45°, since the cell is rounded up to a hundredth). The
upright one has 0.1 at both.

**The time of a turn to 30°**, best / median / worst of 9 runs, ms. "All" is all that a
turn reads today: the view up, the underside, and each other view for the drawing.

| Cut from | The walk: the view up | The walk: all | The squares: the view up | The squares: all |
|---|---|---|---|---|
| **Lying, cell 0.12.** A quarter turn as built: 66 / 66 / 67 onto the edge | | | | |
| 0° | 28 / 28 / 29 | 49 / 49 / 50 | 107 / 108 / 119 | 293 / 298 / 305 |
| 0°, 270° | 30 / 30 / 34 | 59 / 60 / 62 | 123 / 124 / 133 | 406 / 409 / 418 |
| 0°, 270°, 45° | 61 / 62 / 64 | 120 / 120 / 124 | 204 / 208 / 224 | 611 / 620 / 634 |
| The four quarter turns | 40 / 41 / 44 | 125 / 126 / 129 | 163 / 165 / 172 | 670 / 680 / 749 |
| Those, 45° and 120° | 116 / 119 / 131 | 319 / 320 / 328 | 507 / 528 / 632 | 1293 / 1323 / 2886 |
| **Lying, cell 0.1.** A quarter turn as built: 95 / 102 / 109 | | | | |
| 0° | 46 / 47 / 50 | 77 / 81 / 89 | 166 / 167 / 205 | 497 / 502 / 507 |
| 0°, 270° | 48 / 48 / 49 | 91 / 92 / 94 | 188 / 189 / 198 | 619 / 625 / 649 |
| 0°, 270°, 45° | 101 / 102 / 105 | 190 / 191 / 195 | 315 / 318 / 325 | 931 / 940 / 952 |
| The four quarter turns | 63 / 63 / 67 | 193 / 194 / 196 | 241 / 243 / 247 | 1007 / 1014 / 1021 |
| Those, 45° and 120° | 189 / 190 / 193 | 512 / 516 / 522 | 794 / 797 / 808 | 1962 / 1975 / 1995 |
| **Upright, cell 0.1.** A quarter turn as built, the 144 ms: 119 / 120 / 126 | | | | |
| 0° | 52 / 54 / 58 | 97 / 98 / 101 | 159 / 159 / 163 | 432 / 438 / 472 |
| 0°, 270° | 56 / 56 / 83 | 114 / 118 / 128 | 184 / 187 / 192 | 607 / 651 / 1066 |
| 0°, 270°, 45° | 237 / 285 / 357 | 466 / 488 / 498 | 250 / 253 / 264 | 826 / 838 / 917 |
| The four quarter turns | 108 / 109 / 112 | 271 / 273 / 281 | 244 / 248 / 261 | 1036 / 1050 / 1068 |
| Those, 45° and 120° | 399 / 402 / 416 | 1030 / 1037 / 1051 | 1698 / 1721 / 2052 | 2814 / 4103 / 5851 |

- **The machine was not quiet throughout.** The lying bar's numbers are of one pass
  with little else running until near its end; a later pass gave the same where nothing
  was building. Builds of other sessions came and went over the upright one: each number
  is of the pass, of four, with the lowest median. In the
  other passes the same case took up to twice as long, in a few three times. The 144 ms of
  2026-12-20 came out at 119 to 126 over 14 runs of `edge_time.rs` on the quiet machine,
  and at 176 in one run of it with other sessions building.
- **Run a second time the same day**, whole, by the session that ordered it: the lying
  bar at 0.1 and the upright one came out within a twentieth of the table (but the last
  cell, 4430 for 4103), the lying bar at 0.12 up to twice as long in a stretch where
  another build ran. The distances and the memory below came out the same to the digit.
- **The quarter turn as built is timed after one direction's cuts**, as `edge_time.rs`
  times it, and does all a turn does. The rows beside it are after up to six directions,
  and the readers only read: they open no cells, thin no view for drawing and move none.
  The nearest like for like is the walk for that same quarter turn, the view up alone:
  45 ms lying at 0.1, 26 at 0.12, 85 upright, median.
- **The walk** goes down each column of the view that comes up, a row along X at a time.
  **The squares** are one drawing a cross-section, a bit a square, laid as the bar lies.
  Laid as the view that comes up they took longer in every case, lying and upright: for
  the view up, 1.2 to 1.6 times as long as laid as the bar.
- **Both are prototypes, written once and not tuned.** The squares draw and read every
  section anew, though with these cuts most sections along X are the same as the one
  before: a reader that kept a section unchanged was not tried, and might close some of
  the gap.
- The time grows with the boxes asked in a column more than with the views: from 8 with
  one direction cut to 21 with six on the lying bar at 0.12, from 18 to 86 on the upright
  one. A box took about 2 to 4 ns. A bar with most of it cut away is not measured: by
  that number, 300 boxes a column would be 2 to 3 s at 0.1 mm for the view up alone, and
  more for all a turn reads.

**How far what is said reaches past what stands.** From points along the top the reader
says, 16 to a cell, the distance across the section to the nearest material, in cells.
What stands is each view's own cuts, cell for cell, nothing rounded between views, drawn
on squares 16 times finer: so what the simulation itself rounds is not in it, and a
distance may be said up to about 0.05 too far. 100 random sections of 60 x 48 cells a case,
pockets with flat and sloped floors. Only where the height is read from another view:

| Cut from, read at | The walk: middle / 95 of 100 / 99 of 100 / furthest | Squares laid as the bar |
|---|---|---|
| 0°, read at 30° | 0.70 / 1.20 / 1.34 / 1.68 | 0.70 / 1.25 / 1.54 / 1.95 |
| 0°, read at 45° | 0.75 / 1.24 / 1.37 / 1.52 | 0.62 / 1.15 / 1.55 / 2.08 |
| 0°, read at 60° | 0.70 / 1.17 / 1.29 / 1.51 | 0.50 / 1.02 / 1.51 / 2.11 |
| 0°, read at 90° | 0.00 / 0.06 / 0.62 / 1.00 | The same |
| 0°, 30° and 330°, read at 0° | 0.70 / 1.18 / 1.33 / 1.72 | The same |
| 0°, 45° and 315°, read at 0° | 0.75 / 1.19 / 1.37 / 2.10 | The same |
| 0°, 60° and 300°, read at 0° | 0.68 / 1.16 / 1.29 / 3.68 | The same |
| 0° and 90°, read at 30° | 0.70 / 1.20 / 1.34 / 4.59 | 0.59 / 1.23 / 1.54 / 2.17 |
| 0° and 90°, read at 45° | 0.75 / 1.24 / 1.37 / 7.51 | 0.62 / 1.19 / 1.64 / 2.17 |
| 0° and 90°, read at 60° | 0.70 / 1.18 / 1.31 / 7.97 | 0.59 / 1.20 / 1.54 / 2.07 |
| 0°, 90° and 270°, read at 0° | 0.00 / 0.06 / 0.62 / 1.00 | The same |

- **"The same"** is where the view read lies as the bar does, so the squares are the
  walk's own boxes: it says nothing of squares at a slant.
- **Squares laid as the view that comes up** are not in the table. They came out as the
  walk does: 99 of 100 within 1.30 to 1.38, the furthest 1.5 to 1.6 against one
  direction, and 7.7 to 8.0 with 0° and 90° cut, the skins below among them.
- **Never less than stands**: 0 of 52 to 66 million points a case, for either reader.
  Two quick tests hold it in the normal suite. What lies within two ten-thousandths of a
  mm of a surface counts as none.
- **The far ones are skins that are not there.** Where the cuts of two directions overlap
  by less than a box is wide between them, neither says the box is gone, and it is said to
  stand with no material near it. Up to 1.5 points in 1,000 lie past 2 cells. Such a skin
  is thinner than about a cell and a half (reasoned, not measured); its top may be any
  distance from real material, and the search stopped at 8 cells.
- **They come at right angles too**, where a height is the view's own and so not in the
  table: up to 5 cells with 0°, 90° and 270° cut. As reasoned, that is where 90° and 270°
  meet within a box. `cubes.rs` has a rule for it: a column where two opposite views meet
  holds nothing. The walk of the prototype has none, and slice 6 is to give it one.

**The memory of six directions**, the lying bar cut from 0°, 270°, 45°, 180°, 90° and
120°:

| | Cell 0.12 | Cell 0.1 |
|---|---|---|
| Six views: heights | 35 MB | 50 MB |
| With whose material each cell is | 43 MB | 62 MB |
| With who cut into a part, once one is checked | 52 MB | 75 MB |
| The underside of the view up, one a stock | 7 MB | 10 MB |
| At a turn, beside them: the view that comes up and its underside | 17 MB | 25 MB |
| The walk's own | 0.03 MB | 0.03 MB |
| The squares' own, laid as the view that comes up | 0.7 MB | 0.9 MB |

- The buffers are counted, for the slants as for the rest; a stock of the list itself,
  cut from the four quarter turns, holds 31 MB in its views at 0.12 and 44 at 0.1.
- Not counted: the views thinned for drawing, and the view up of each stock the list keeps.

**What it settles**: as the two were written, the numbers are for the walk. Neither was
tuned, so it is the walk first, not the squares ruled out.

- On the lying bar the walk is 3 to 7 times quicker than the squares. On the upright one
  it is 1.7 to 5.5 times quicker for all a turn reads; for the view up alone 2 to 4
  times, but for one case, 0°, 270° and 45° cut, where the squares were the quicker (253
  against 285 ms).
- It needs next to no memory.
- 99 of 100 places lie within 1.4 cells. Squares laid as the bar round twice, and need 1.5
  to 1.6; laid as the view that comes up they need what the walk does.
- One thing the squares did better: laid as the bar, along the cuts from 0° and 90°, they
  said none of the skins between those. Laid as the view that comes up they said them.
- The squares' one gain, many views read from one drawing, did not pay for the drawing
  with six directions cut.
- The cubes stay for right angles, but not for speed: for the quarter turn itself the
  walk took 45 ms for the view up on the lying bar at 0.1, beside 102 for the whole turn
  as built, which does more. They stay since
  they are built, are held by tests, and know where two opposite views meet.

**The core's walk with its rules, measured the same day** (2026-12-22, sub-slice 6b).
The walk is in the core (`views/walk.rs`, its rules in `views/walk/rules.rs`), still
called by no list. Everything above is of the prototypes and stands as it was taken. The
same tests, bars, cuts, sections and seed; native, release, one thread, the same machine.

**The time of a turn to 30°**, best / median / worst of 9 runs, ms, beside the prototype's
numbers from above:

| Cut from | The core's walk: the view up | The prototype's | The core's walk: all | The prototype's |
|---|---|---|---|---|
| **Lying, cell 0.12.** A quarter turn as built: 92 / 93 / 97 onto the edge | | | | |
| 0° | 33 / 34 / 35 | 28 / 28 / 29 | 61 / 65 / 77 | 49 / 49 / 50 |
| 0°, 270° | 35 / 36 / 37 | 30 / 30 / 34 | 86 / 87 / 101 | 59 / 60 / 62 |
| 0°, 270°, 45° | 70 / 79 / 88 | 61 / 62 / 64 | 165 / 169 / 183 | 120 / 120 / 124 |
| The four quarter turns | 49 / 50 / 55 | 40 / 41 / 44 | 173 / 181 / 193 | 125 / 126 / 129 |
| Those, 45° and 120° | 136 / 137 / 155 | 116 / 119 / 131 | 445 / 460 / 474 | 319 / 320 / 328 |
| **Lying, cell 0.1.** A quarter turn as built: 180 / 218 / 234 onto the edge | | | | |
| 0° | 52 / 55 / 113 | 46 / 47 / 50 | 107 / 125 / 173 | 77 / 81 / 89 |
| 0°, 270° | 60 / 62 / 68 | 48 / 48 / 49 | 125 / 132 / 170 | 91 / 92 / 94 |
| 0°, 270°, 45° | 117 / 157 / 172 | 101 / 102 / 105 | 249 / 252 / 274 | 190 / 191 / 195 |
| The four quarter turns | 75 / 76 / 79 | 63 / 63 / 67 | 260 / 268 / 294 | 193 / 194 / 196 |
| Those, 45° and 120° | 219 / 219 / 271 | 189 / 190 / 193 | 677 / 686 / 705 | 512 / 516 / 522 |
| **Upright, cell 0.1.** A quarter turn as built: 169 / 171 / 294 onto the edge | | | | |
| 0° | 56 / 57 / 59 | 52 / 54 / 58 | 106 / 108 / 113 | 97 / 98 / 101 |
| 0°, 270° | 59 / 61 / 74 | 56 / 56 / 83 | 135 / 138 / 149 | 114 / 118 / 128 |
| 0°, 270°, 45° | 226 / 232 / 240 | 237 / 285 / 357 | 470 / 482 / 492 | 466 / 488 / 498 |
| The four quarter turns | 115 / 118 / 130 | 108 / 109 / 112 | 324 / 329 / 338 | 271 / 273 / 281 |
| Those, 45° and 120° | 417 / 426 / 454 | 399 / 402 / 416 | 1162 / 1183 / 1188 | 1030 / 1037 / 1051 |

- **The view up alone takes 0.8 to 1.5 times what the prototype took**, by the medians,
  and all a turn reads 1.0 to 1.5 times. The 1.5 of the view up is one case, 0°, 270° and
  45° cut at 0.1, whose best run is 1.2 times the prototype's best; the others are within
  1.3. So rule 2 asks all the views, and the way back to two at a time is not needed.
- **The machine was not quiet**: another session built on it. Each number is of the pass,
  of four at different moments, with the lowest median. In the other passes the same case
  took mostly up to 2.5 times as long, and up to 3.7 times.
- The view up for the quarter turn itself takes 30 ms lying at 0.12, 50 at 0.1 and 83
  upright, median.
- What keeps the rules cheap: nine points of the box are asked first, and one that no view
  holds as cut settles that it stands; and a column cut to the same heights as the one
  before it takes that one's answer. How many boxes come past both is not counted.

**A bar with most of it cut away**: the lying bar carved from the four quarter turns to
about two thirds of the way to the axis, in waves both ways, so that no two columns are
the same. Best / median / worst of 5 runs, of the best of four passes:

| Cell | Boxes a column | The view up | All a turn reads |
|---|---|---|---|
| 0.12 | 360 | 966 / 983 / 1003 ms | 4.6 / 6.0 / 13.1 s |
| 0.1 | 432 | 1672 / 1690 / 1812 ms | 6.6 / 6.8 / 10.2 s |

- That is 1.6 ns a box, so most of it is the going down through the air and not the rules
  (reasoned from the count, not timed apart). With the
  other session building, the medians of the other passes were 1.8 to 4.4 s for the view
  up and 6.7 to 24 s for all.
- So a turn of such a bar takes seconds. Nothing was done about it: a walk that passes
  several boxes of air at once was not tried.

**How far what is said reaches past what stands**, in cells, middle / 95 of 100 / 99 of
100 / furthest, where the height is read from another view and where it is the view's own:

| Cut from, read at | Read from another view | The view's own |
|---|---|---|
| 0°, read at 30° | 0.64 / 1.13 / 1.26 / 1.37 | 0.31 / 0.76 / 0.85 / 1.15 |
| 0°, read at 45° | 0.71 / 1.19 / 1.33 / 1.41 | 0.35 / 0.71 / 0.71 / 1.02 |
| 0°, read at 60° | 0.66 / 1.15 / 1.27 / 1.37 | 0.31 / 0.75 / 0.85 / 1.32 |
| 0°, read at 90° | 0.00 / 0.06 / 0.62 / 1.00 | 0.06 / 0.06 / 0.06 / 0.94 |
| 0°, 30° and 330°, read at 0° | 0.64 / 1.12 / 1.25 / 1.39 | 0.06 / 0.06 / 0.73 / 1.34 |
| 0°, 45° and 315°, read at 0° | 0.71 / 1.19 / 1.33 / 1.41 | 0.06 / 0.06 / 0.75 / 1.41 |
| 0°, 60° and 300°, read at 0° | 0.67 / 1.15 / 1.26 / 1.37 | 0.06 / 0.06 / 0.59 / 1.34 |
| 0° and 90°, read at 30° | 0.66 / 1.13 / 1.26 / 1.37 | 0.31 / 0.75 / 0.85 / 1.27 |
| 0° and 90°, read at 45° | 0.73 / 1.19 / 1.33 / 1.42 | 0.35 / 0.71 / 0.71 / 1.02 |
| 0° and 90°, read at 60° | 0.66 / 1.15 / 1.27 / 1.41 | 0.31 / 0.78 / 0.85 / 1.32 |
| 0°, 90° and 270°, read at 0° | 0.00 / 0.06 / 0.62 / 1.00 | 0.06 / 0.06 / 0.06 / 1.00 |

- **99 of 100 places lie within 1.33 cells and the furthest within 1.42**, a box seen
  across, in every case and for both kinds of height. No skin is left. The prototype, run
  again beside it, had them up to 7.97 where read, and up to 8.18 where a view's own.
- **Never less than stands**: 0 of 52 to 66 million points a case.
- **The 5 cells found above with 0°, 90° and 270° cut were no skin.** They are one column,
  16 of 81,632 places, over a wall that does stand between the cut from 270° and a pocket
  from 0°, 0.0033 mm thick: less than the points the section is drawn on lie apart, so the
  drawing did not have it. The measurement now looks closer, up to 1024 points a cell,
  wherever it finds nothing within two cells, and says at how many places a wall too thin
  to be drawn was found: 16 in that case, none in the others. The walk says the wall
  stands, as it is to. So these sections had no skin between 90° and 270° at all: that
  one is held by a test of its own, `a_skin_between_two_opposite_cuts_is_gone`.
- **In the normal suite** `what_is_said_reaches_no_further_than_a_box_seen_across` holds
  1.4, 2 and never less for every row, read and own, on 40 sections drawn 8 times finer.

**A list with a slant in the built wasm** (2026-12-23, sub-slice 6f). The release build the
page loads (`web/src/wasm`), run in node 24 and not in a browser, each list in a process of
its own, through the call the page makes (`stockTimeline`). The memory is the wasm's own
(`memory.buffer.byteLength`) after the list was taken through once from nothing; it only ever
grows. The lying bar, 200 by 92 by 92, on a cell of 0.12 mm, no part in it; each direction
a turn and a facing of the whole bar.

| Directions cut | The wasm holds | Taking the list through from nothing |
|---|---|---|
| 6 | 283 MB | 5.5 s |
| 12 | 525 MB | 12.9 s |
| 24 | 743 MB | 28 s |
| 36 | 952 MB | 42 s |
| 48 | 1228 MB | 88 s |
| 72 | 1752 MB | 280 s |

- From 12 on each direction takes about 18 MB: its view, and the view up of the stocks kept,
  of which the list keeps the last 24. The page starts at 1.4 MB.
- **An edit holds nearly twice that**: the page keeps the timeline it shows until the next is
  made. With the first facing of 36 deepened, so that all is cut again, the wasm holds
  1858 MB, and 1869 after two more edits.
- On a bar 65 square, on a cell of 0.1 mm, 12, 24 and 36 directions hold 519, 730 and 924 MB.
- The memory is the same at every run. The times are of one run each, and the machine was
  not quiet from 48 on: 36 directions took 42 s in two runs and 105 to 112 s in three.
- **The warning begins past 36** from this memory: an edit at 36 holds just under half of the 4 GB
  a wasm can have, and by the same growth one at some 70 would come near all of it (reasoned
  from the table; where it gives out was not run). At 36 three quarters of a minute pass
  before the list is first shown.
- Not counted: the page's own copies of the pictures, and the maps of a part.

**A turn to 30° added to the lying bar cut from 0°, 270°, 180° and 90°**, best / median /
worst of 9 runs, the whole call (reading the project, every step's check of what is kept, the
turn, its pictures). The list turned to 45° before its first cut, so that it had the slant's
cells already:

| | ms |
|---|---|
| The call with nothing added | 73 / 84 / 115 |
| With the turn to 30° added | 278 / 302 / 372 |
| With a turn back to 90° added after it | 162 / 184 / 209 |
| The turn to 30° as the list's first slant: the cells laid anew (0.1 to 0.12 mm), all cut again | 1350 / 1443 / 1621 |
| The stock looked at from 77° (`seenAtAngle`), the stock at hand | 85 / 93 / 136 |

- So the turn itself takes about 0.2 s there, beside the 0.15 s it takes native.

**Native, a turn as the list makes it** (the view up gone aside, the one that comes up, its
underside, the cells open, the thinning; `views/tests/slant_measure.rs`), after the four quarter
angles cut, best / median / worst, ms:

| Cell | To 30° | The walk alone, all read | Back |
|---|---|---|---|
| 0.12 mm | 133 / 148 / 172 | 167 / 169 / 199 | 52 / 57 / 71 |
| 0.1 mm | 209 / 218 / 267 | 251 / 260 / 289 | 79 / 82 / 85 |

**The lying bar with most of it cut away**, carved from the four quarter angles as above, the same
turn as the list makes it, native, 5 runs: 2456 / 2477 / 2545 ms at 0.12 mm, 4268 / 4343 / 4349 ms at 0.1.
In the wasm that is not measured.

**How much is falsely left over a part seen from another direction than it was cut from**
(2026-12-23, sub-slice 6g; `between/tests/slant_steep.rs`). Blocks and bosses, askew in the bar
or not, their walls 2 to 7 mm high, each cut exactly to its surface from one direction and
seen from another: from 0 or 90 to a slant, from a slant to 0, from slant to slant. The most
found of 36 to 180 parts, mm / cells, by how steep the part's walls are as they are seen:

| Cell, bar | 30° | 45° | 60° | 75° | 85° | Upright |
|---|---|---|---|---|---|---|
| 0.05, flat | 0.088 / 1.76 | 0.086 / 1.72 | 0.079 / 1.58 | 0.066 / 1.31 | 0.070 / 1.41 | 0.069 / 1.38 |
| 0.05, round | 0.086 / 1.71 | 0.087 / 1.74 | 0.078 / 1.55 | 0.065 / 1.30 | 0.069 / 1.37 | 0.070 / 1.39 |
| 0.09, round | 0.157 / 1.74 | 0.152 / 1.69 | 0.142 / 1.58 | 0.116 / 1.29 | 0.113 / 1.25 | 0.120 / 1.34 |
| 0.1, flat | 0.173 / 1.73 | 0.164 / 1.64 | 0.137 / 1.37 | 0.131 / 1.31 | 0.136 / 1.36 | 0.142 / 1.42 |
| 0.12, flat | 0.207 / 1.72 | 0.201 / 1.67 | 0.172 / 1.43 | 0.153 / 1.27 | 0.159 / 1.33 | 0.161 / 1.34 |
| 0.2, flat | 0.341 / 1.70 | 0.317 / 1.58 | 0.310 / 1.55 | 0.258 / 1.29 | 0.244 / 1.22 | 0.273 / 1.37 |

- **It goes with the cell, and not with the steepness or the height of a wall.** A box of the
  walk is a cell high, and a cell cut elsewhere sticks out up to 0.71 of a cell past the
  surface (reasoned). What that comes to up a steep wall is taken off again: material left is
  counted from the highest of the part's nine cells.
- The most of 2,500 parts thrown at random, on a cell of 0.05, was 1.82 cells: a search made
  once and not kept in the tree.
- **Over a sharp edge, seen from straight above it, more can stand**: 1.9 cells at the most
  where its faces meet at 45°, 2.5 where they meet at 30°. There it is falsely said.
- **Truly left and hidden**: 0.1 mm over a floor is not said on cells of 0.1 and wider, 0.3 and
  0.5 are at every cell. A skin of 0.1 beside a wall 60° steep is not said from 0.1 on,
  one of 0.2 not on a cell of 0.2; one of 0.3 is at every cell.
- Not in it: what a tool leaves by its own shape. A block cut by a step's own moves, seen 60°,
  75° and 85° steep, says nothing left.

### Not settled by reading

- **Who makes a part's map for an edge**: settled in slice 5b, see "Slice 5b is built"
  above. The page's one call makes them.
- **A part turned in its place by other than quarter turns**, seen from an edge: its map
  is made since slice 5b. Its shapes are still refused (`turn/place.rs`,
  `Unlaid::Turned`), since no placing holds it; whether they can follow is not read.
- **A round bar, and a bar held off the axis**: what the fresh view and the underside
  are then. For a round bar, settled in "Slice 6, as designed": the highest and the
  lowest the bar reaches over each cell. A bar held off the axis is not asked for (the
  owner, 2026-12-22).
- **Every number said of a slant**: the time native, the reach past what stands and the
  memory are answered in "Measured", and so are a bar with most of it cut away and the
  skins that are not there (the dated part "The core's walk with its rules"). A turn as the
  list makes it, and the time and the memory in the built wasm, are in "A list with a slant in
  the built wasm". Still open: the same in a browser's tab, with the page's own copies.

## Slice 6, as designed

Designed on 2026-12-22, before building, from the code as it is on main at `6e5a297` and
from "Measured". Where this part and the parts above differ, this one holds for slice 6.
**6a to 6j are built and on main (6a and 6b since 2026-12-22, 6c to 6j since
2026-12-23). The lock was turned on 2026-12-25 (6k), after two files had run on the
machine; the cutting one scratched at 0 and 180 degrees, and the scratch at A90 that
6t planned has not been run**: the
sizes marked as measured in `docs/4th-axis-sizes.md` were measured on the owner's
machine, those of the probe on 2026-12-24. What is
reasoned and not measured says so. **The
owner gave their word on the page's mockup on 2026-12-22**, after four comments that
were taken into it: the page is built from it as it stands, in 6i and 6j, once the core
those lean on is there. The choices of the design are made: they are in "Decided by the
owner" and "Open, for the owner", and gathered in the brief that follows. The points found
while building are open, listed at the end of "Open, for the owner".

### For a builder: what holds, in short

Read this, then your sub-slice under "The sub-slices", then the parts it names. This
part grew over a day, so where an older sentence and a line here differ, the line here
holds: build by it and say in the report which sentence was stale.

**The machine and the bar**

- The machine is a Carvera Air with its 4th-axis module, on the community firmware and
  Controller. What those do is in "What the firmware and the Controller do, as read":
  read in their code; two files run on 2026-12-25 tried only what they held.
- A project is held on the bed or on the axis (`base.held`). One list never mixes turns
  by hand with turns on the axis.
- The bar lies along X, centred on the axis, rectangular or round, its low end in the
  chuck. The core keeps how much is in the jaws (`base.inChuck`); the page asks how far
  the bar sticks out of them.
- The owner's module has a second chuck on the tailstock side ("The machine"). What the
  module has at the far end is the machine's `machine.axis.farEnd`: a tailstock (as a
  file that says none reads), a second chuck, or nothing. `base.tailstock` keeps its
  name and means that the bar's far end is held by what the machine has there.
- With a second chuck, `base.inFarChuck` says how much of the bar its jaws hold, from
  the far end. It has no default, 0 is allowed, and no step that cuts is built while it
  is not said. With the bar said to be held and nothing at the far end, a step is refused.
- The second chuck, the wall and the back raise no version of the project file: the new
  fields are optional, and absent means what it meant. (The file is at version 26 by
  another line of work, the tilted part.)
- `machine.axis` has defaults for the Air's module: the jaws' face 44 mm past X0, the
  chuck sweeping 50 mm, the tailstock 70 mm across, a bar up to 200 mm long sweeping
  92 mm,
  2 mm kept off the chuck and the tailstock, A at 1800 degrees a minute, plus at 90
  bringing the back face up. None was measured when this was designed. One had
  no default, `axisBelowTop`: how far the axis lies below the flat bottom of the
  collet, where the tool comes out, with Z fully up. Without it a step on the axis is
  refused in a line that names it. Since version 29 of the project file the jaws' face is
  39.4, the tailstock 47, and the jaws, `backY` and the collet on the axis have defaults
  too, all as measured on one machine (`docs/formats.md`).
  **No longer so since 2026-12-26** (`axis-height-plan.md`): there is no `axisBelowTop`, and
  steps are built without it.
- `chuckDiameter` is what the chuck sweeps as it turns with its jaws set on the bar: a
  cylinder that wide from the jaws' tips outward. Its default 50 is the body alone and
  does not cover jaws that stand out past it. `farChuckDiameter` is the second chuck's;
  not typed, it is taken as the first's.

**Where the numbers of a file are counted from**

- Y0 and Z0 are on the axis. X0 is the Controller's own point by the headstock. An X of
  a file is the place along the bar, plus the jaws' face from X0, less the stretch in
  the jaws.
- A turn is `G0 A` and a number of three places, alone on its line, within one turn of
  0. A step says its own angle before it cuts; the first of a file is always written,
  and the first after every change of tool. An A is written only after the file itself
  has gone to the height of travel.
- The height of travel is a safe height above the circle the bar sweeps, the same at
  every angle. What stands at the ends does not raise it, since no move goes over it
  ("The wall"). It is never lowered for an angle. **No longer so since 2026-12-26**
  (`axis-height-plan.md`): a bar it does not fit over was refused; no height is now held
  against the travel in Z on the axis.
  The safe height is the step's setup's, 5 mm by default (the owner, 2026-12-24).
- No A on a cut, no `G54` in a file on the axis, no `G92.4`, no line past 128
  characters. Every file on the axis that is given, joined or exported has an A; a step
  that cuts nothing has no file to run.
- One file holds every side and every tool. A change of tool is by hand and the file
  waits. A file is named by the steps it holds, and says a side only where all of them
  are cut from one.
- Before a run the file's header and the page say, in this order: tick the Z probe;
  switch on Soft Limits (since 2026-12-26); the origin for the 4th axis with 0 and 0
  typed; levelling cleared; A0 set; then the two lines of the spindle at the back
  (`axis/words.rs`). A file that does not begin at the first cut says to leave A0 where
  it was.
- **The lock**: since 6k (2026-12-25) only the text of a file that cuts while the bar
  turns was held back, and since 2026-12-27 none is.

**The stock and the list**

- An angle is counted from how the bar first lay, right-handed about X: at 90 the back
  face is up. 0, 90, 180 and 270 are four of the 24 lies; any other is a slant.
- A list of quarter angles alone is read by the cubes, as slice 5 reads. A list with
  any slant is laid from the axis and read by the walk throughout; it says nothing of
  what is left between, of what joins, or of whether tabs hold, at its quarter angles
  either, and says material left only where more than two cells of it stand, a number 6g
  has measured. It is checked against the part at its quarter angles and at each slant a
  step cut on whose map is at hand. A slant is named as not checked where the map is not at
  hand, or where its steps cut nothing and the list goes on to another angle.
- At a slant a facing of all of the bar is built, and since 6h a drilling and a pocket
  tied to a part, on the part's shapes of that very angle (`a30:`). Steps on drawn shapes,
  on a face's shapes, on another angle's, and every other kind of step on a part's shapes
  are refused there in words.
- A side is a stretch of steps cut from one direction. A turn to the angle the bar is
  at is allowed and begins none.
- No bound on the directions a list cuts from: past 36 it warns and still builds.
- A round bar's fresh view is the arch of the bar; drawn shapes on it are cut from the
  crown down.
- A tool, collet or housing that would hit the chuck or the tailstock, or pass nearer
  than the 2 mm kept, is an error of its step and no file is given. It says what would be hit,
  how near the tool passes and how much is kept, never that "a move is near". The
  tailstock is taken as one cylinder, as wide as its body, from the bar's free end
  outward: its point has no size of its own.
- The second chuck and the stretch in its jaws are held as the first are, by every check
  of a cut, a rapid, the collet and the housing, in the same words with "the second
  chuck's jaws". No move of a file goes over what stands at either end. With the far end
  free, a tailstock is not in the way, and beside a second chuck no step that cuts is
  built: where that chuck stands is then not known.
- A rapid is held as a cut is: one that would take the tool, its neck or its shank
  below the surface of the stretch in the jaws is an error of its step. No kind of step
  makes one (`axis/tests/rapids.rs`): a rapid across is at the height of travel, and a
  lower one goes straight up or down to where the same step cuts.
- At a slant a drilling or a pocket that could go into another part, by that part's
  outline of the angle or else its box, is refused and names the part
  (`turn/in_the_way.rs`). A part wholly outside the bar is refused at every slant
  (`turn/wholly_out.rs`); one that may only reach out is warned of.
- Tabs are built on the axis as on any step; in a list with a slant the step's detail
  says they are not checked.
- A bar longer than the module takes, 200 mm by default, is refused.
- The 92 mm limit (`widestBar`, a setting) is held against the circle the bar sweeps, a
  round bar's diameter or a rectangular bar's diagonal, and only warns. Over it the
  project is read and built, and each cutting step, a joined file once, and
  `materialHeld.swingWarning` say the swing, the limit and that the owner goes on at
  their own measure.
- A bar too tall to pass under the spindle was refused, and so was a bar that would hit
  the bed as it turns, where `holderAboveBed` and `axisBelowTop` are both typed (the axis stands
  their difference over the bed); only touching refuses, with no margin. The bed check is
  the owner's to confirm (open point 32).
  **No longer so since 2026-12-26** (`axis-height-plan.md`): neither is asked, and
  neither bar is refused. The setting `holderAboveBed` itself is gone since then.
- A cut right through the bar says, in the place of the spoilboard line, "This cut comes
  out into air under the bar: what it frees is loose once it is through." The tape advice
  stays. It is said only where a step asked for a spoilboard.
- Version 25 of the project file is taken once, by 6a.
- An app of version 25 older than the second chuck would ignore its fields and take it
  for a tailstock. Such an app has the lock shut and gives out no file of the axis.

**The code since this was designed**

- 6a to 6j are on main (2026-12-23), the project file at version 25. A file
  or a line named here is checked against main before it is leaned on.
- The axis's own code is in the core's `axis/`; beside it `views/bar.rs` (the bar's
  shape; the circle swept is reckoned there alone, `Shape::swept`, and read through
  `axis/swept.rs`), `views/round.rs`, `sim/places.rs`, `stick_out/on_axis.rs`,
  `build/frames.rs` and `timeline/in_a_run.rs`; in `inlay-wasm`, `gate.rs` (the lock)
  and `axis.rs` (what the page is given of the bar and the module).
- Whether a step writes moves is `Task::cuts`; `Task::turns_on_axis` is a turn to an
  angle.
- The walk (`views/walk.rs`) reads every list with a slant (`views/by_angle.rs`). It
  makes none of slice 5c's runs
  (`views/runs.rs`, `views/own.rs`) and calls neither.

**The page**

- Built from the mockup the owner approved on 2026-12-22, kept as
  [mockups/slice6-axis.html](mockups/slice6-axis.html): open it in a browser. Its pick
  on each screen is the owner's.

**At the machine**

- A file that cuts while the bar turns is not given out before tries of such a cut; a
  file cut with the bar held still is, since 2026-12-25. The two try files are a piece of work of their own (6t), written by a session
  and read by a reviewer line by line; the owner runs each first with no bar in the
  chuck.

### Decided by the owner on 2026-12-22

1. **One list does not mix turns by hand with turns on the axis.**
2. **At a slant a stock said up to about a cell and a half fuller is close enough.** The
   walk gets a rule for where the cuts of two directions meet, as `views/cubes.rs` has for
   opposite views, so that the thin skins "Measured" found are not said. At a slant, what
   is left between and what still joins stay unsaid, in words.
3. **The walk first, the cubes kept for right angles**, as "Measured" settles.
4. **The material on the axis is a rectangular bar centred on the axis, or a round bar**,
   both from the start. A bar held off the axis is not asked for.
5. **X0 is the Controller's own point by the headstock**, with 0 and 0 typed in its
   origin dialog. Decided later that day, after the firmware and the Controller were
   read. The machine is a Carvera Air on the community firmware and Controller.
6. **Where the bar lies is said by one number a user can measure**: how far it sticks
   out of the jaws. Said on the mockup: a distance from X0 typed in the stock's settings
   was not to be understood, and the length must be seen to start inside the chuck.
7. **The module's sizes have defaults for the Carvera Air**: the chuck 50 mm across and
   from 4 to 44 mm past X0, the tailstock 70 mm across, a bar up to 200 mm long and 92
   across, 3 mm over the bar between cuts (replaced on 2026-12-24 by the setup's safe
   height, 5 mm by default), A at 1800 degrees a minute. They are the
   Controller's drawing and Makera's own limits, not measured. How far the axis lies
   below the top of Z has no default. What the jaws really sweep is taken as the chuck's
   50 mm until measured. The owner measures both later, and may hold some of the others
   against a 3D probe.
8. **What the page says of the chuck and the tailstock is what would happen**: the
   tool would hit them, or pass too near, with how near and how much is kept. Not that
   "a move is near", which the owner could not read.

Also of that day: slice 6 comes before slice 4, and no file with an A is given out before
the tries on the machine.

### Decided by the owner on 2026-12-24

Where a line here differs from an older one, this one holds.

1. **The safe height on the axis is the setup's**, 5 mm by default, as built. It replaces
   the 3 mm of decision 7 of 2026-12-22.
2. **The 92 mm limit is the swing, and only warns.** Makera publishes "92mm (Diameter) x
   200mm (Length)" as the Air's 4th-axis work area, and not what the diameter bounds. It
   is held against the circle the bar sweeps. The limit stays a number of the machine's
   settings, and the length's limit is refused as before. A bar too tall for the spindle
   is refused, and so is one that would hit the bed; the latter is built on the careful
   side and is the owner's to confirm (open point 32).
   **No longer so since 2026-12-26** (`axis-height-plan.md`): neither is refused.
3. **`axisBelowTop` is measured to the flat bottom of what grips the tool**, where
   the tool comes out, with Z fully up. What this plan called the holder's nose was a term
   the owner did not know, so every line a user or an agent reads says the spot in plain
   words. The word is now "collet", and "the housing" for the spindle's body; the file's
   field names stay. Some lines of the core still say "nut" (`AXIS_BELOW_TOP`, the two
   lines of a lift too high) or "holder" (the line of the missing diameter, the stick-out's
   lines). The owner also chose a small picture by the field: a mockup is with the owner,
   and the picture is not built.
   **No longer so since 2026-12-26** (`axis-height-plan.md`): the number and its field are gone.
4. **Tabs on a round bar are left as they are for now.** The point stays open.
5. **A cut right through the bar says** "This cut comes out into air under the bar: what it
   frees is loose once it is through." in the place of the spoilboard line, among the lines
   before a run. The tape advice stays.
6. **The second chuck** of the owner's module is taken into slice 6 ("The machine", "The
   chuck and the tailstock"). The page's settings for it and the bar's field wait on the
   owner's word on their mockup; the 3D view and the views of a bar are to draw it as the
   first chuck is drawn. The owner's first word on the mockup: with two chucks the bar's
   place should be asked as one number, the material's free length between the two chucks'
   jaws, the drawing being that stretch (open point 35).

### How the material is held, and the bar

- **Held on the bed, or on the axis**: a fact of the stock (`base.held`), on the bed
  where it is not said. Every project written so far is on the bed and is read, built and
  written as it was.
- **On the axis the bar lies along X.** Its length is the page's width, as now. A
  **rectangular** bar is as deep as the page and as thick as `base.thickness`; a **round**
  bar has one diameter, kept as the thickness, and its page is as deep as the diameter:
  the page is what is seen of the bar from above as it first lies.
- **The axis runs through the middle of the bar's section**, at any angle. A bar that is
  not centred is not modelled: what the chuck really does is the fifth try's to say.
- **As it first lay** is the bar at A0. For a rectangular bar the operator brings the
  face first up level before A is set to 0; for a round bar A0 is wherever the chuck
  stands when the operator sets A to 0, which is done for a round bar too: the machine
  keeps an older A0. How A0 is set at the machine is the operator's, and the tries look at it. From
  the reading: the Controller has both ways ready, "A = 0" and a probing that brings a
  face level, so the app writes none.
- **Held along X**: a stretch at one end is in the chuck's jaws (`base.inChuck`, mm of
  the bar), and the other end is free or on the tailstock (`base.tailstock`). Since 2026-12-24 the far end may be held by a second chuck too ("For a builder"). From the
  reading: the chuck is at the bar's low end in X. **The bar's length starts at its end
  inside the jaws**, and the page asks for what a rule measures at the machine: how far
  the bar sticks out of the jaws. `base.inChuck` is the length less that. Where the
  jaws' face stands from X0 is the machine's (`machine.axis`), with a default for the
  module, so the bar's place from X0 is worked out and never typed. The stock's picture
  shows the length, the stretch in the jaws and the stretch that sticks out; the header
  says how far the bar is to stick out.
- **What is refused on the axis, in words**, in slice 6: a turn by hand (decision 1); a
  glue-up, a sawing off and an inlay's steps; locating holes and pin holes; a file
  measured from a locator hole. On the bed a turn to an angle is refused the same way.

### The lie at an angle

- **A turn on the axis says where the bar is turned to**, in degrees from how it first
  lay, not by how much: `{ "type": "turn", "to": 30 }`. Right-handed about X, as slice 5
  has a move about X: at 90 the face first at the back is up, at 180 the face first
  underneath, at 270 the face first at the front. Kept to a thousandth of a degree and
  within 0 up to 360: 360 is 0, and -90 is read as 270.
- **0, 90, 180 and 270 are four of the 24 lies**, to the bit: `Lie::FIRST` and the three
  it comes to by moves about X. Everything slice 5 built serves them as it is.
- **Any other angle is a slant**: a new kind beside `Lie`, an angle about X. `Lie` stays
  nine whole numbers and exact. Where code takes either, it takes a **lying**: one of the
  24, or a slant. A lying gives its rotation as nine numbers, which `turn/place.rs`
  (`triangles_turned`) takes already.
- **Which way the machine's A turns** is not the file's matter: the project's angle is
  the material's. The post writes the A that brings it there, by a sign kept with the
  machine, which the third try settles.
- **A side** is counted by the turns that move the bar: each begins one. "Side 3, at
  30°." A turn to the angle the bar lies at already is allowed and begins none (decided
  2026-12-22): by hand a turn of no change begins a side, on the axis it does not.
- **In words**: at the four quarter angles the words slice 5 has for those lies; at a
  slant "turned to 30°", and of what is up the two faces nearest, "between the face
  first up and the back face". A round bar has no faces to name: "turned to 30°" alone.
- **The size as it lies** at a slant: as long as it was; as wide and as tall as the bar
  is seen from there. A rectangular bar `d` deep and `t` thick at an angle `a` is
  `d·|cos a| + t·|sin a|` wide and `d·|sin a| + t·|cos a|` tall; a round bar is its
  diameter both ways at every angle. **The thickness as it lies is that height**, from
  the highest the bar reaches to the lowest, so that every builder and check that reads
  one thickness (a cut below the bottom, the stick-out, a depth typed) reads it with no
  change of its own, as slice 5 has it for an edge.

Where it meets the code: `turn/lie.rs` (`Turn`, `TurnInFile`, the refusal of `to` in
`try_from`), a new file for the slant and the lying beside it, `turn/mod.rs` (`lies`,
`as_it_lies`, `FileSide`, `step_sides`, `StepSide`), `turn/moves.rs` (`ends`),
`turn/unbuilt.rs` (the refusals), `views::size_of`.

### The bar's fresh view, and its underside

This settles what "Not settled by reading" left open for a round bar.

- **The fresh view of a direction is the highest the bar's shape reaches over each
  cell**, counted down from the highest it reaches anywhere, which is height 0 of that
  view. A rectangular bar at a quarter angle: flat, 0 everywhere, as now. At a slant: a
  roof, with a corner of the bar as its ridge. A round bar: an arch, the same at every
  angle.
- **The highest over the cell, not the height at its middle**: so the fresh view is
  never lower than the bar. Built in 6b as the prototype had it: `roof` and `fresh` of
  `views/walk.rs`.
- **The underside where the opposite direction was never cut is that direction's fresh
  view, seen from below**: the lowest the bar reaches over each cell. Today it is `-t`
  flat (`views/mod.rs`, `under`), which stays for a rectangular bar at quarter angles, to
  the bit.
- **A round bar has its underside from the first stock**, before any turn: the list
  keeps one for a stock with no turn above it, where today there is none.
- **No cell lies beside the bar.** The grid across is as wide as the bar is seen, rounded
  to the nearest whole cell on the one sheet and up in a list with a slant; the outermost
  cells hold what the bar reaches over them. At the rim top and underside come close and
  do not meet, since each is taken at its widest over the cell: a fresh bar has no open
  cell. Reasoned; it is the first done-test of the round bar.
- **Cut is counted from the fresh bar, not from 0 and `-t`.** What is left between the
  sides takes a cell as cut from above where its top is below 0, and from underneath
  where its underside is above `-t` (`between/web.rs`, `places`; `between/stands.rs`). A
  fresh arch meets both everywhere. On a round bar they are held against the fresh view
  and the fresh underside of that cell, so that a fresh bar says nothing left between
  and no tab thinned. Found by the reviewer.
- **What a step meets on a roof or an arch**: a pass at a depth typed from height 0 cuts
  air until it meets the material, and the simulation, the rapid moves, the holder and
  the stick-out read the map as it stands. A step that takes its start from the stock
  (`heights.rs`) starts where the material is. Nothing is said less than stands.
- **A drawn shape on a round bar** is cut at its depth below the crown, height 0: a
  pocket 4 mm deep drawn 10 mm off the middle of a bar of 40 mm cuts 2.7 mm of air
  first where it lies, and 1.3 mm of material. The step's detail says the
  depth is from the crown.

Where it meets the code: a new file for the bar's shape (the roof, the arch, the size
seen, the circle swept); `views/mod.rs` (`Workpiece::turn`: the fresh map where a
direction was never up, and `under`); `timeline.rs` only where the first stock is made.
Slice 5c's branch changes `views/mod.rs` and `views/cubes.rs` there (`own.rs`, `runs.rs`):
the bar's work starts from main with 5c merged.

### The views, kept by direction

- **A view is kept by the direction it was cut from**: one of the six faces, or a slant.
  Today by `Face` (`View.face`, and `axis_of`, `Side.face`, `seen_from` beside it). On
  the axis 0 is the face first up, 90 the back, 180 the one underneath, 270 the front.
- **One view for a direction**: a turn back to 30° finds the view cut at 30°, as side 3
  finds side 1's cuts now. Two directions are the same where their angles are, to the
  thousandth.
- **A view at a slant that no step cut on is not kept**: it is made anew if the bar
  comes there again. So a turn passed through costs no memory. Of an edge passed with
  no cut, two at most, the cells that stood lower than the bar uncut are kept
  (`Passed` in `views/by_angle.rs`), so that the end can hold it against the part.
- **No bound on the directions cut in one list** (decided 2026-12-22). Six hold 52 MB at
  the slant's cell and 75 MB at 0.1 mm ("Measured"), the views alone. In the built wasm a
  list holds about 18 MB more with each direction, the stocks kept at its steps with it,
  and 0.95 GB at 36 (measured 2026-12-23): "Measured", "A list with a slant in the built
  wasm". Past 36 directions cut the list warns, in one line on the step that cuts from the
  37th, and still builds (`axis/directions.rs`).
- **A turn to the angle the bar is at begins no side** (decided 2026-12-22): it is
  allowed, stays in the list as a step that says the bar is there already, and the steps
  after it are on the side they were on. A side is a stretch of steps cut from one
  direction with no turn that moves the bar between them.

### One list, one way of laying the cells

- **A list whose directions all stand at quarter angles** lies on the one sheet
  (`sheet.rs`) and is read by the cubes, as built, and by slice 5c's runs: what is left
  between, what still joins and the tabs held are said as 5c says them. A rectangular bar
  cut at 0°, 90°, 180° and 270° gives the stock the same list gives by hand, cell for cell.
- **A list with a slant in it is laid from the axis, all of it**: every view's cells
  across are counted from the middle of the bar, the same way in every view, so that two
  views half a turn apart meet cell for cell at any angle. Along X every view has the
  same cells from the same start, as "On the axis the material is turned about X only"
  has it. Such a list is read by the walk at every turn, its quarter angles too.
- **Adding the first slant to a list lays its cells anew**, and its stock is worked out
  again from the first step. A list is never read by both readers: the two round
  differently, and one stock is not to hold both.
- **The cell is sized by the widest the bar is seen** in any direction of the list, so
  that no view holds more cells than a stock does today: `Grid::of_lies` (`against.rs`)
  takes the size each lying sees, where it takes each lie's face. The lying bar of
  "Measured" has 0.1 mm at quarter angles and 0.12 at a slant.
- **The rows are laid out from the middle and rounded up**, so the first begins off the
  bar's lower corner by up to a cell; the one sheet has them from the corner. A part's map
  is made on the same rows (`between/laying.rs`), as each lying has them, and its key says
  where they begin. `Grid::of` still answers as for the one sheet.

Where it meets the code: `against.rs` (`Grid::of_lies`, `Grid::as_lying`, `Grid::of`),
`sheet.rs` (untouched: the laying from the axis is new, beside it), `views/mod.rs`.

### The walk, and where two cuts meet

The walk is in the core (`views/walk.rs`) as the reader of a list with a slant, built in
6b from the prototype's; since 6f every turn of such a list calls it. Down each column of the view that comes up, a row
along X at a time, box by box: every other view is asked whether the box lies wholly
above its surface, to the first box of which none says so. The view's own height stands
where that is lower. The underside is found the same way from below.

It has three rules the prototype had not (`views/walk/rules.rs`). Each only ever takes
away what some view itself holds as cut, so the stock is still never said less than
stands.

1. **Two opposite views are asked together.** Half a turn apart they meet cell for cell,
   so over each row the pair leaves one stretch of material between a top and an
   underside. A box is gone where, over every row of the pair it stands over, it lies
   wholly above the top, or wholly below the underside, or the row is open
   (`sim::THROUGH`). This is the rule of `cubes.rs`, at any angle. It takes away the
   skins "Measured" found where 90° and 270° meet.
2. **What one view leaves of a box is asked of the others.** Where no view says the
   whole box is gone but one says a part of it is, that part is cut off along the view's
   rows, and what is left of the box is asked of each other view in turn, each cutting
   off its part, until nothing is left or no view takes more. Nothing left: the box is
   gone. What is left is cut exactly, as a shape with corners, and not rounded to a box:
   rounded, the stock is still never said less, but skins can stay. This takes away the skins where the cuts of two directions that are not
   opposite, 0° and 90°, overlap by less than a box.
3. **It is asked only of the box the walk would stop at.** A box some view says is gone
   whole is passed as now.

- **As built, rules 1 and 2 are one.** What is left of the box is cut exactly along each
  view's rows, so asking two opposite views one after the other is asking them together,
  and each view needs asking only once, in any order. Each surface is taken half of
  `sim::THROUGH` lower than it is, so that a row two opposite views have opened, by that
  measure, leaves nothing. The box is first cut to the bar's own section and to its own
  column's height.
- **What it came to**: a box stands only where it holds a point no view holds as cut, but
  for that half of `THROUGH`. What is said reaches past what stands by a box seen across,
  1.42 cells at the furthest and 1.33 at 99 of 100 places, with no skins: measured, in
  "Measured", "The core's walk with its rules".
- **What it costs**: the view up alone takes 0.8 to 1.5 times what the prototype took, so
  rule 2 asks every view and is not kept to two at a time.
- **A bar with most of it cut away** takes 1.0 s at 0.12 mm and 1.7 s at 0.1 for the view
  up alone, at 360 and 432 boxes a column, and 6 to 7 s for all a turn reads.
- **Never less than stands** is held by the two quick tests of the prototype, moved to the
  walk (`views/tests/walk.rs`), by the walk against a cross-section drawn fine, a slab at
  a time, and by points just under the surfaces, read from every side and from below.

Where it meets the code: `views/walk.rs` for the walk and `views/walk/rules.rs` for its
rules, held by `views/tests/walk.rs`; `views/tests/slant_measure/reader.rs` keeps the
squares for measuring only. `views/cubes.rs` is not touched.

### The turn in the project file (version 25)

Version 25 is planned for this and is taken once, by the first sub-slice. The later ones
add no version: what is not built yet is refused on reading, in words, as version 24
refuses `to`.

| Where | Field | What |
|---|---|---|
| `base` | `"held": "axis"` | On the axis. Left out on the bed |
| `base` | `"bar": "round"` | A round bar. Left out for a rectangular one. Refused on the bed |
| `base` | `"inChuck": 15` | mm of the bar in the jaws |
| `base` | `"tailstock": true` | The free end is on the tailstock |
| a step | `{ "type": "turn", "to": 30 }` | A turn on the axis, to an angle |
| `machine` | `"axis": { ... }` | The module: see below. Left out where the machine has none |

- **`machine.axis`**: how far the jaws' face stands from X0; how wide the chuck and its
  jaws sweep; how wide the tailstock's body is; the largest bar, long and across; how
  much is kept off the chuck and the tailstock; the sign of A; how fast A turns, for the
  time of a file; and how far the axis lies below the top of Z. All but the last have
  defaults for the Carvera Air's module (decision 7, and the brief), none of them
  measured, and a machine with no `axis` written has those. The last has none: a step on
  the axis is refused until it is typed. The chuck is at the bar's low end in X, which
  is no setting.
- **Refused on reading, in words**: `to` on the bed; `about`, `angle` or `moves` on the
  axis; `to` beside any of them; an angle that is no number; a round bar whose page is
  not as deep as its diameter; `bar`, `inChuck` or `tailstock` on the bed; a stretch in
  the chuck as long as the bar.
- **A version 24 file reads as it is**, and every file of it is the file it was: the
  hashes hold it.

Where it meets the code: `project.rs` (`PROJECT_FORMAT_VERSION`, `MIGRATIONS`,
`BaseStock`, `Machine`, `Task::is_by_hand`), `turn/lie.rs`, `docs/formats.md`.
`project.rs` is long: the new fields' reading and checking go into a file of their own.

### What the firmware and the Controller do, as read

Read on 2026-12-22 in the community firmware (commit `22de9d9`) and the community
Controller (commit `88734e3`), by two readers, then held against the code once more by a
reviewer, whose findings are mended here. The session itself looked at the Z probe, the
origin's sum, the A word, the feed, the config's values and the line's length; the change
of tool, `G28` and the homing of A are the readers' and the reviewer's word. **Read, not
tried**: the tries stay, and now have something to hold the machine against. The values are those of the repositories' own config files; the machine
holds its own, which a calibration changes.

- **Z0 is on the axis, set from the module, not from the bar.** With a file for the 4th
  axis the Controller's Z probe is the firmware's `M495 ... O0`
  (`ATCHandler.cpp`, `fill_zprobe_abs_scripts`): the tool goes to a spot on the module
  itself, 3 mm (7 on a module with a home switch) before the point the config names,
  touches down, and the firmware says that this surface is Z
  `coordinate.rotation_offset_z` (23 mm, "relative to chuck center"). The bar is never
  touched. A change of tool with its length measured keeps Z0 there. The touch is made
  with the machine's probe, not with a cutter.
- **Only where the operator asks for it.** The Z probe is off until ticked in the
  Controller. Unticked, Z0 stays what the last job left: the bed or a top of material.
- **Y0 on the axis and X0 by the headstock** are set by the Controller's origin dialog
  and only when the operator confirms it (`main.py`, `set_work_origin`): machine X and Y
  of the first anchor plus `rotation_offset_x` and `_y`, plus the two offsets in the
  dialog, "from Headstock". With an A in the file the dialog's offsets are counted from
  no other point; setting the origin by a probing stays beside it.
- **The dialog opens with the origin as it is, not with 0 and 0** (`OriginPopup.on_open`):
  its two fields hold where the work origin now lies from that point. Confirmed as it
  opens after a flat job, X0 and Y0 stay where that job had them. **The operator types 0
  and 0.** Found by the reviewer.
- **Where that point is on the module differs by module.** The Controller draws the
  chuck from 4 to 44 mm past it, the bar toward +X, on an Air and on a Carvera module
  with a home switch. On a Carvera module without one, with the firmware's own value, its
  drawing has the chuck from 7.5 mm before the point to 32.5 past it. So X0 is by the
  headstock, the chuck is at the bar's low end, and how far the chuck reaches past X0 is
  measured on the owner's module, not taken from here. Found by the reviewer.
- **The origin and the Z probe are written into the work coordinates then in use**, and
  a file's `G54` then changes to the first set. With another set in use at the machine,
  what was just set is not what the file cuts by. The first is in use after power on.
- **A file is for the 4th axis when it has an A word** outside a comment
  (`CNC.py`, `has_4axis`), and by nothing else. Without one the Controller runs it as a
  flat job: origin at an anchor, Z probed on the material, levelling offered. How it
  reads a comment and an A word was not taken down to the letter: the core's files pass
  each of 16 ways to read it (`axis/tests/controllers_a.rs`), and the second try reads
  the patterns themselves.
- **With an A**: levelling is switched off in the Controller and the work coordinates'
  rotation is cleared. Nothing was found that clears a levelling grid already in the
  machine, and the firmware does not refuse one.
- **`G0 A30` alone** turns to 30° of the work coordinates at up to
  `delta_max_rate`, 1800° a minute in both config files, not the 2400 read before. A is
  in degrees, is not scaled by `G20`, does not wrap, and has no soft limit.
- **The feed of a cut with no A is the feed typed**: the firmware's reckoning of speed at
  the surface (`Robot.cpp`) is entered only for an axis that moves, and never on a `G0`.
  On a cut with A it takes the radius from Y and Z of the work coordinates, so it too
  needs Y0 and Z0 on the axis; with X, Y or Z beside the A it sets the speed by the
  turning alone, and the other axes' limits are not looked at again. Slice 8a met
  it with `G93` ([the turning plan](turning-plan.md#the-feed-while-a-turns)); slice 6 writes
  no A on a cut.
- **Which way A turns** the firmware does not say. The Controller's preview takes plus as
  right-handed about +X ("looking at rotary jaws is CCW"), which is the way this plan
  counts: at 90 the back face is up. A drawing's word, so the try stays.
- **A0**: at power on A is 0 wherever the chuck stands. A module with a home switch homes
  A; the first Carvera module has none. The work coordinates hold an offset of A, kept
  through a power off: the Controller's "A = 0" sets it, and its probing `M465.1` brings
  a rectangular bar's face level and keeps the offset. A file's `G0 A0` goes to the A0
  of the work coordinates, the kept offset in it, so A0 is set for a round bar too.
- **A change of tool** (`M6`) never turns A and has no branch for the module. The spindle
  goes to machine Z -3, the top, then across to the tools in one slanting move, and comes
  back across at the top to where it was in X and Y. Among the tools and the tool setter
  it goes lower, to machine Z -20 and -50. Nothing checks the module or the bar. Not
  looked at by the session; the first try is for it.
- **`G28`** at a file's end: Z to the top, then X and Y in one move to the clearance
  place. A is left where it is. Not looked at by the session; the second try watches it.
- **Before the first cut**: with the Z probe, the firmware leaves the tool at the
  machine's clearance place, gone to by the top, then Y, then X ("avoid the position of
  the chuck"), and the file's first move starts from there. Without the Z probe it takes
  the tool, at the top, in one slanting move to the least X and Y of the file's cutting
  moves, as written, no A applied. **Where those are past the machine's size the
  Controller sends nothing at all, the Z probe neither.**
- **A line longer than 128 characters is dropped** by the firmware, with a warning. The
  lint holds 128 already (`post/carvera.rs`).
- **The Controller's preview** turns the path about X through Y0 Z0. Under `G20` it
  scales A as well, wrongly; files here are in mm. A job stopped and started again at a
  line is taken there by the Controller with A set again; a job paused and gone on with
  is taken back by the firmware in one slanting move, A as it was left.
- **Sizes the Controller draws**, not measured: chuck 50 across and 40 long, tailstock 70
  by 30, at the end of a base 330 long (300 on the Air).

**The owner's machine is a Carvera Air** (said on 2026-12-22). For it the code holds:

- **X0 and Y0**, with 0 and 0 typed, at machine X -249.5 and Y -120.5: the first anchor
  at -291 and -203, the module's offsets 41.5 and 82.5 (`config2.default`). Z of the
  touched surface 23. The Controller draws the chuck from 4 to 44 mm past X0 and a base
  300 long. Values of the repository; the machine's own are read at the second try.
- **A change of tool is by hand** (`ATCHandler.cpp`, on an Air `fill_change_scripts`
  and then `fill_cali_scripts`, as read at firmware 2.3.1c on 2026-12-25): Z to the top, across to the place
  of change (machine X -33, Y -7), a stop for the operator to take the tool out and put
  the next in, then across to the tool setter, the tool measured, and Z to the top. On
  an Air every crossing is at the top of Z. A is not turned. So one file still holds
  every side and every tool: it stops at each change and waits.
- **The Z probe on the module is made with the probe**, which on an Air is put in by
  hand as a tool is: a run begins with the probe in, the touch on the module, then the
  change to the first cutter.
- **Whether its module has a home switch** is a flag the machine reports
  (`model = ...`), not read from here. It sets whether the touch is 3 or 7 mm before the
  point, and whether A is homed. Read off the machine at the second try.
- **A turns 888.9 steps a degree** at up to 1800° a minute.

What it changes here is written into the parts below, each marked "from the reading".

**What Makera's own CAM writes for the 4th axis**, seen on 2026-12-22 in files it wrote
for this machine, read by a reader on sonnet and at their start and end by the session.
All of them turn while they cut; none cuts at a locked angle, so they show the machine's
habits, not slice 6's own case.

- **Z0 on the axis and Y0 on it**: every Z is a distance from the axis and every cut is
  at Y0. As this plan has it.
- **X runs from 0 to the bar's length**: X0 is at an end of the bar, not at the
  headstock, so with such a file the place along the module is set at the Controller.
  This plan's X0 is the other way (decision 5), which the owner kept after seeing both.
- **No `G54`**, and no height of its own after a change of tool: the first moves after
  `M6` are across, then down at a feed. It leans on a change leaving Z at the top.
- **A is set to 0 where it stands after every change of tool** (`G92.4 A0 R0`) and
  winds up through hundreds of turns between. Slice 6 writes angles within one turn and
  no `G92.4`; slice 8a writes `G92.4 A0 S0` after a cut wound past a turn
  ([the turning plan](turning-plan.md#winding)).
- **Between cuts the tool is lifted to a height set for the path**, about 3 mm over the
  bar by default, and crosses there at a feed, not a rapid.
- **Before the spindle stops or a tool is changed the tool goes aside in Y**, to the
  bar's radius and 5 mm, after lifting. A habit to weigh for the Air, where the hand
  comes in at a change.
- **The end** is coolant off, spindle off, `G28`, `M02`.
- **Its machine's definition** gives the Air's 4th axis a bar up to 200 long and 92
  across. It holds no size of the chuck or the tailstock, and its files none either.

### A turn the machine makes, and the A word

- **A turn on the axis is not by hand and ends no file**: `Task::is_by_hand` says so by
  the turn it holds; `file_numbers` (`timeline.rs`) needed one line for it. One
  file holds every side.
- **It is still no step that cuts.** Today the list turns the stock only where it takes
  a step by hand (`timeline.rs`, `Pass::by_hand`), and takes every other step as one of a
  run that cuts. A turn on the axis stands inside a run: the run turns the stock where it
  comes to one, and what asks whether a step cuts (`between/end.rs`, `between/edge_maps.rs`,
  `turn/unbuilt.rs` `edge_cut`) is asked "does it write moves", not "is it by hand". Found
  by the reviewer.
- **Each step of a file is in the frame of its own lying.** Today the steps of a file
  are joined with one offset and one thickness, those of the file's first step
  (`build/output.rs`, `join`), since a file never held two sides. On the axis each step's
  moves are brought to the file's frame, Y0 and Z0 on the axis, by its own lying, before
  they are joined; the travel between two steps is at the one height of travel; and the
  list simulates each step of the file on the view of its own lying. Left as it is, the
  second side of a bar 40 by 20 would be cut 10 mm off. Found by the reviewer.
- **Every step on the axis says its own angle.** The step's moves begin, after its tool
  is in and before the tool comes down, with one new move: turn to an angle
  (`Move::Turn`, `toolpath.rs`). The turn step itself writes nothing. So a step exported
  alone starts with its own turn, and a step moved, suppressed or left out of an export
  cannot take the turn with it.
- **The post** (`post/carvera.rs`) writes it as a line of its own, `G0 A30.000`, and
  leaves out one that says the angle the file last said. The first of a file is always
  written, A0 too, and so is the first after every change of tool: that a change never
  turns A is read, not tried.
- **The tool is above the circle the bar sweeps whenever it is not cutting.** On the
  axis the height the tool travels at is the safe height above that circle, the same at
  every angle, not above the face that is up. So a turn is always made at a height the
  tool is at already, and no rapid crosses material that has turned. The circle is half
  the section's diagonal for a rectangular bar and the radius for a round one. **The
  height of travel is the safe height above that circle** (since 2026-12-24; before, above
  the chuck and the tailstock too, over which no move goes now). It costs travel in the air
  at the angles where the bar lies flat.
- **An A is written only after the file has itself said the height of travel**: after
  each change of tool the file first goes to that height by a line of its own, then
  turns, then moves across, then comes down. The height a change of tool leaves the tool
  at is not trusted for it (`gcode.rs` takes it as `TOOL_CHANGE_Z`, a guess). Whether
  the tool may go to the height of travel from where a change leaves it, and where `G28`
  at the file's end takes the spindle with the module on, are looked at in the first two tries.
- **Y0 and Z0 are on the axis** in every file on the axis, whatever the stock's origin
  says: the file's zero (on the axis `InFile::zero`, `axis/in_file.rs`) lies half
  the width seen across, and half the height seen down, from where the builders count.
  **X0 is the Controller's own point by the headstock**, from the reading: what its
  origin for the 4th axis gives with 0 and 0 typed. The stock's origin along X is not
  offered on the axis, and every X of a file is the place along the bar, plus where the
  jaws' face stands from X0, less the stretch in the jaws. So the chuck stands at a
  place the file knows, and what the operator
  types at the Controller is the same for every bar: 0 and 0. Decided by the owner on
  2026-12-22, over X0 at the bar's end with the distance typed in the Controller. The lines a file says before it is run of Z0 on the bed and of
  the automatic probe (`build/mod.rs`, `origin_before`, `origin_probe_before`, and their
  like in `build/output.rs`) are not said on the axis: the axis has its own. Since
  2026-12-26 the list also asks for Soft Limits to be switched on.
- **What the file says before it is run, on the axis**, from the reading, as short
  lines of the header and of the page's export: **tick the Controller's Z probe**, which
  touches the module and puts Z0 on the axis; set its origin for the 4th axis with **0
  and 0 typed**, since the dialog opens with the last job's; clear any levelling kept in
  the machine; set A0. A file run with the Z probe
  unticked cuts at whatever height the last job left, and nothing in the file can tell:
  this line is the only guard of it, so it is the first.
- **Every file on the axis has an A word**, its first turn, A0 too: without one the
  Controller runs the file as a flat job and probes Z on the bar. A step that cuts
  nothing has a file with none, which is none to run. Where its text would be handed out
  it is refused by `axis::not_to_run`, which `inlay-wasm`'s `gate.rs` alone calls;
  joining and export have their own check in `build/output.rs`. The lint on the axis
  names a missing A too, but such a file is not put to it. A comment on the axis never
  holds what could be read as one outside its brackets.
- **No `G54` is written in a file on the axis.** The Controller writes the origin and
  the Z probe into the work coordinates in use, so the file cuts by those, whichever
  they are. A `G54` in the file would change to the first set, which may hold another
  job's. Makera's own CAM writes none for the 4th axis. A file on the bed keeps its
  `G54` as it is (`post/carvera.rs`).
- **A file on the axis has a cut inside the machine's size**, as any file that cuts has,
  since the Controller otherwise sends no Z probe. Held where the file is written
  (`axis/past_machine.rs`), not by the lint, and loosely: X from the Controller's point
  and Y from the axis are each held against the machine's travel.
- **A never winds up**: every A written lies within one turn of 0, and the machine goes
  there straight. From 350° to 10° it turns back 340°, about 11 s at the 1800° a minute
  the firmware's config holds. `G92.4` is not written but after a cut while the bar turns
  ([slice 8a](turning-plan.md#winding)).
- **No A on a cutting line** of a step at a locked angle (a cut that turns the bar has one:
  [slice 8a](turning-plan.md#the-post)). `F` on a line without A is mm a minute as always: read
  in the firmware, where the speed at the surface is reckoned only for a move of A. The third
  try still looks at it.
- **No line is longer than 128 characters**, comments of the header too: the firmware
  drops a longer one. The lint holds it already, for every file.
- **The reader** (`gcode.rs`) takes `A` on a `G0` line that holds nothing else, and
  gives the angle with the place among the segments where it falls. Refused: an A beside
  X, Y or Z on a `G0`; on an arc; on a cut, but as [slice 8a](turning-plan.md#the-reader)
  takes it; with the tool below the height of travel, which the reader is told, or
  where the file has not said that height since the last change of tool; and any A where
  the reader is told none. A file on the bed is read as it
  was, an A refused.
- **The lint on the axis** (`post/carvera.rs`, `lint_on_axis`, not the bed's `lint`)
  holds the same: an A only as `G0 A` and a number of three places, alone on its line, or
  on a cut that `G93` times ([slice 8a](turning-plan.md#the-post)). It
  runs on a file on the axis that puts a tool in (`M6`); one that puts none in is put to
  the bed's `lint`.
- **The simulation** needs nothing new: a step turns before it cuts, so its segments are
  all cut on the view that is up. The list holds the angle a step's file says against
  the lying the step stands on; where they differ no stock is given and the step says an
  internal error.
- **The time of a file** counts each turn by how far it goes at the speed A turns at.
- **The header** says, after the origin: that the file is for the 4th axis, that Y0 and
  Z0 are on the axis, where A0 is ("A0: the bar as it first lay, the face first up
  level"), the bar and how much of it is in the chuck, and each side with its angle.
  The file's name is made as any file's is, by the steps it holds; it says a side where
  every step in it is cut from one side, and none where it holds steps of several
  (`Bar-01-stock.cnc`, `Bar-03-side-2-pocket.cnc`). Decided 2026-12-22.
- **A file of some steps turns the bar itself**: each step says its own angle, so a
  step run alone brings its side up. It meets the earlier cuts only if A0 is where it
  was, the bar not taken out and A0 not set again: the lines before a run say so for a
  file that does not begin at the list's first step.
- **A place stays three numbers** (`toolpath::P3`). The move with a fourth, `Move::FeedTurn`,
  came with [slice 8a](turning-plan.md#a-move-with-an-a).

### The chuck and the tailstock: places no tool goes

- **Two cylinders about the axis**, in the bar's own frame, the same at every angle:
  the chuck from the bar's end at the chuck out past it and in as far as the bar is in
  the jaws, as wide as the jaws sweep; the tailstock from the bar's other end outward,
  as wide as its body: its point is not modelled apart, which errs to the safe side.
  With no tailstock there is none at that end.
- **A second chuck** (the owner's module, 2026-12-24) is a cylinder as wide as
  `farChuckDiameter` from its jaws' tips, `base.inFarChuck` in from the bar's far end,
  outward. The stretch in its jaws is material no step may cut. Every check below that
  keeps the tool's edges, neck, shank, collet and housing off the first chuck holds for
  it, in the same words with "the second chuck's jaws".
- **What a chuck sweeps is measured** with the jaws set on the bar: they stand out past
  the 50 mm body, radially and towards the middle of the bar. The default 50 does not
  cover them, and neither chuck is measured yet (open point 36).
- **Checked on every move, rapids too.** The tool itself, tip to collet, is kept a
  clearance off both: a move that comes nearer is an error of its step, in words that
  say the tool, its collet or the housing would hit the chuck's jaws or the tailstock, or
  pass too near. No file is given,
  as for a move past the machine's travel (`build/mod.rs`).
- **The collet and the housing** (`sim/holder.rs`, `Holder`: the machine's holder and
  spindle) stand where the bit's
  stick-out puts them, which the app does not set: it says the least a bit must stick
  out (`stick_out.rs`). The chuck and the tailstock count there as the material does: the
  least stick-out said is enough to keep the housing off them too. Where no stick-out a
  tool allows is enough, that is the step's error.
- **Nothing on the axis is built with `axisBelowTop` missing**, which has no default: the
  step says so in one line (`axis/refused.rs`). `backY` and the collet's width and height
  have the Carvera Air's, as measured on one machine (`axis/over_the_bit.rs`).
  **No longer so since 2026-12-26** (`axis-height-plan.md`): steps are built without it.
- **The housing's two sides** (`stick_out/housing_side.rs`): `spindleLeft` towards the
  first chuck, `spindleRight` towards the far end, seen from the front. One not typed is
  half of `spindleDiameter`, and where that is not typed the Carvera Air's housing as
  measured on one machine, 35 and 45. A side no wider than the collet counts as none, and
  the narrow shaft above the collet is taken as no wider than the collet.
- **The stretch in the chuck is material no step may cut**: a cut there is the same
  error. The 3D view shows it under the jaws.
- **Reach**: the checks that read how high the holder stands over the bed
  (`stick_out.rs`, `holder_above_bed`, `travel_z`) take the top of the material as the
  axis's height and half the height the bar is seen at, where they take the thickness.
  The travel in Z is held against the height the tool travels at, over the circle
  swept.
  From the reading: Z0 does not come from the axis's height over the bed, so that
  height is wanted for the reach alone. What the reach needs is how far the axis lies
  below the top of Z's travel, which the fourth try reads off the machine after a Z
  probe on the module.
  **No longer so since 2026-12-26** (`axis-height-plan.md`): no height of the file is held
  against the travel in Z on the axis.
  The settings `travelZ` and `holderAboveBed` are gone since 2026-12-26.
- **A change of tool goes across at the top of Z**, in a slanting line, with whatever
  tool is in (from the reading, not looked at by the session, and the first try's to
  show). Since 2026-12-24 the file takes the tool back behind the module first ("The
  wall"). What bounds a bit put in is the circle the bar sweeps alone: it passes over it
  by what is kept, 3 mm under the top of Z, where the file lifts it to.
  **No longer so since 2026-12-26** (`axis-height-plan.md`): a tool crosses over the bar at
  the height of travel.
- **The firmware checks none of this** ("The machine"), so the check is the only guard.
  The sizes it reads are the owner's measuring, kept with the machine in the settings,
  not in a committed file.

Where it meets the code: a new file beside `sim/holder.rs` for the two cylinders;
`build/mod.rs` only for the call; `stick_out.rs`.

### The wall: no tool over what holds the bar

The owner's rule of 2026-12-24: "never pass over a chuck's jaws". On the machine the top
of Z is about level with a jaw's top, so height is no protection. Until then a tool more
than the 2 mm kept above a chuck's sweep crossed over it, and the height of travel was
laid over the chucks.

**The rule.** What holds the bar at an end is a wall along the bar. On no move of a
file, cut or rapid, at any height, is the tool or the collet it comes out of within a
wall.

- **Where a wall stands.** The first chuck's: from where its jaws' tips lie
  (`inChuck` along the bar) outward, without end. At the far end, where the bar is held
  there: from the second chuck's jaws' tips (the bar's length less `inFarChuck`), or
  from the bar's end on a tailstock, outward without end. A free far end has no wall.
- **What is kept beside it.** The module's `clearance`, 2 mm, as round the chucks.
- **What counts, each with its own width.** The tool at its widest (edges, neck or
  shank) and the collet. Each is an upright cylinder about the tool's middle: its nearest
  side is kept `clearance` off the wall, at any height. So the nearest a tool's middle
  comes to a jaw's tip is half the wider of them plus the 2 mm.
- **The spindle's housing does not count at the wall** (the owner, 2026-12-24: the collet
  stays behind the wall, the whole housing need not). It is kept off a chuck or a
  tailstock by height, and only where it is over one: the bit's least stick-out is enough
  for it, or the step gives no file. A stricter rule, the housing above the widest of what
  holds the bar everywhere along it, was put to the owner and rejected as too strict.
- **A tailstock is a wall too.** Built on the careful side; the rule was said of jaws
  (point 39).
- **What it adds.** The checks of the chucks as cylinders, of the stretches in the jaws,
  and of the collet and the housing by height stay. The height of travel clears the bar
  alone ("the moves a file does not steer" below).
- **A facing of all of the bar** (no shapes) is laid between the walls, at every angle:
  along the bar the tool's middle ends as far off each wall as the wall's bound says, and
  past a free far end it goes as far as it did. The step warns in one line, as
  `The facing stops 2 mm short of the chuck's jaws: no move goes over them.` A free
  stretch too short for a pass gives no file and says how long it is and how long it must
  be (`axis/free_stretch.rs`).

**What is refused that was given**: a pocket that overruns the bar's end over the jaws; a
cut or a rapid that begins, ends or passes over a chuck or the stretch in its jaws,
however high; a cut nearer a jaw's tip than half the collet and the 2 mm, though the tool
itself was clear. Files on the bed are byte for byte what they were.

**The words** name the step's tool and the wall, in one line, as 6d's do:
`"T" would pass over the chuck's jaws: no move goes there, at any height.` and, for the
collet, `The collet of "T" would pass over the second chuck's jaws: ...`, with how far the
tool's middle must stay from the jaws' tips. Of the housing, by height:
`The housing over "T" would hit the chuck's jaws` or
`... would pass nearer than the 2 mm kept off ...`, with how far the bit must stick out.

**The moves a file does not steer.** A change of tool, the Controller's start of a job,
`G28`, a park and homing take the spindle where the firmware says, as read in its source
and seen at the tries: the tool is lifted, then most go in one slant in X and Y, and from
over the bar such a slant can cross the stretch over a chuck. A straight move reaches no
wall if both its ends are beside the free stretch, or both are behind the module.

Decided by the owner on 2026-12-24, for every file on the axis: **the tool up, then
straight back behind the module, then along the back.**

- **Where "back" is** is one number of the machine, `machine.axis.backY`: the machine's
  own Y behind the module, as the Controller shows it. Not typed it is -21, as
  measured on one Carvera Air.
- **Before each change of tool and at a file's end** the post writes the tool up to the
  top of Z (in the machine's own coordinates, where the firmware itself lifts to), then
  Y alone to `backY`, X as it was: beside the free stretch all the way, so over no wall.
  Only then the change of tool, or at the end the machine's `G28`, which from there runs
  along the back. `G28` is never written from over the bar. The two lines are
  `G53 G0 Z-3.000` and `G53 G0 Y<backY>`, before each `M6`, the first too, and before the
  closing `G28`. **No longer so since 2026-12-26** (`axis-height-plan.md`): a tool that
  has moved goes to `Y<backY>` first, at the height of travel, then to `Z-3.000`.
- **After a change** the machine brings the tool back to where the file left it, at the
  back and at the top of Z. The bar is turned there; then the tool goes along the back in
  X alone, out in Y alone and then down.
- **The height of travel clears the bar alone**: a safe height over the circle the bar
  sweeps. No move of a file is over a chuck or a tailstock, so they no longer raise it.
  The bound on a tool put in is likewise against the bar alone: with Z fully up it
  passes over the bar as it turns by what is kept, 3 mm under the top of Z.
  **No longer so since 2026-12-26** (`axis-height-plan.md`): the tool goes back at the
  height of travel and is lifted behind the module;
  after a change it goes down to that height at the back, then out. Before the first tool the old
  order holds.
- **What no file can steer is said before a run**, with the lines of the Z probe: have
  the spindle at the back before the run starts and before the machine is homed or
  reset, since the start of a job and a homing go in a slant from wherever it stands.
  The start of a job with the Z probe ticked touches the headstock's flat top by the
  firmware's own design: left as it is. The two lines of it among those before a run
  are `SPINDLE_AT_BACK` and `STRAIGHT_BACK` (`axis/words.rs`).

#### Stepped jaws

Built in the core, with the housing's two sides: `jaws-plan.md` has the rules, what is
built and what is to come.

### What is built on which lying

| | 0° and 180° | 90° and 270°, a rectangular bar | A slant, and a round bar off 0° and 180° |
|---|---|---|---|
| Drawn shapes | cut at their place in the material | refused until slice 7, as an edge is | refused until slice 7 |
| A part's shapes | built | built, as an edge's are | built for the direction, from the part as it sees it |
| Check against the part | made | made, as slice 5b has it | made, from the direction of the cut |
| Left between, what still joins, tabs held | said, as slices 2 and 5c have them, in a list of quarter angles alone | said as 5c has them, in such a list | not said |
| Glue-up, sawing off, inlay steps, locating holes | refused on the axis | refused | refused |

- **In a list with a slant among its directions, what is left between, what still joins
  and the tabs held are not said at all**, at its quarter angles either, in words and as
  a fact. Such a list is read by the walk, which makes none of slice 5c's runs
  (`views/runs.rs`): a column would be read as solid from its top to its
  underside, and a hole from 90° between two faces missed. Found by the reviewer. As
  built (6f): the fact is `Unsaid::HasSlant` (`hasSlant`), the words are in
  `between/slant.rs`, and each step with tabs in such a list has a warning of one line.
- **A round bar at 90° or 270°** has no edge's page: its shapes there are those of a
  direction, as at a slant, though its stock is read by the cubes.
- **A part's shapes of a direction** lie on that direction's page: the bar seen from
  above once it is turned there, as wide as it is seen. Their keys carry the angle
  before the key, as `front:` carries an edge: `a30:`, `a22.5:`. A step holds shapes of
  one direction and is refused where the bar does not lie there. They are found by
  running what runs today (`features`, `holes`, `levels`) on the part stood by the
  rotation of the lying: `features` takes a `PlacedModel`, one of six sides up, so a
  place stood by any rotation about X is new work (`turn/place.rs`, where
  `Unlaid::Turned` refuses it today).
- **Bring this face up**: from a direction in the material (a part's face's normal),
  the angle that brings it straight up. A face whose direction leans along X is brought
  up by no turn: refused, with the angle that brings it nearest and how far off level it
  then stays. `turn/nearest.rs` answers this for the bed; the axis's answer is a file
  beside it.

### The check against the part, by direction

"Any angle" reasons it; slice 5b built the part of it that an edge needs. What slice 6
adds:

- **At the quarter angles of a list with a slant the check is made** (built in 6f): cuts
  into the part as in any list, material left only where more than two cells stand
  (`edge_maps::least_said_with_a_slant`). An edge whose steps found the
  material already gone is checked as any edge is, on how it stood when it was last up. A
  part's shape is judged from the smallest difference, not from the two cells: a skin that
  thin still holds an outline or closes a way through, and nothing else in such a list says
  so. So the end may say nothing left where a shape reads partly cut.
- **At a slant a step cut on it is made too** (built in 6g), where the part's map for that
  slant is at hand. The side is named as not checked where it is not (not given, refused, no
  room, on another grid), and also where its steps cut nothing and the bar has left it: the
  views keep nothing of such a direction. A list that ends there is read as the bar stands.
  That is a careful choice of 6g's, for the owner to know. The words: "What was
  cut with the bar at a slant is not checked against the part where the part or the bar as
  seen from there was not at hand: side 3."
- **A part's map for each direction a step cuts on**, made from its triangles turned
  about the axis (`triangles_turned`, as built), on the grid of that direction's view.
  Slice 5b's way of making and keeping them stays: the page's one call, a key for each,
  a part's own map first, a side with no map named as not checked
  (`between/edge_maps.rs`, `inlay-wasm`'s `edge_maps.rs`).
- **Kept by direction**: the maps (`between/mod.rs`, `Seen`, `SeenMap`), the sides
  (`SideCheck.face`, with the angle beside it), the floors asked (`asked.rs`, `Asked`,
  `of_face`), and what the end of the list reads (`between/end.rs`), where they are kept
  by `Lie` and `Face`.
- **The end reads each direction as it stood when it was last up**
  (`Workpiece::as_last_up`), as 5b has it for an edge.
- **Material left, seen from a direction at a slant**, is said only where more than two
  cells of it stand: `least_said_on_edge` has one cell for an edge. **Two is measured**
  (6g, "Measured"): over a part cut exactly to its surface less than two cells stand
  falsely, at every cell tried. A wall's steepness adds nothing, since material left is counted
  from the highest of the part's nine cells, a cell further up the wall.
  - Still said falsely: over an edge whose faces meet at less than about 45°, up to 2.5
    cells at 30°.
  - Hidden: up to two cells truly left, 0.24 mm on a cell of 0.12.
- **A place is said on the page of the direction it was cut from.** Of a slant that is the
  page of the bar as it lies at that angle: X from its left end, Y from the front of the bar
  as seen there.
- **The limits 5b kept hold at a slant**: the step named may be the wrong one; the depth
  counts a hollow under the part's top; a cut sideways into an upright wall is not said.
- **Not said, as a fact** (`between/mod.rs`, `Unsaid`): the list has a slant among its
  directions. In words, one short line on the part.

### What the page and an agent are given

- **The page** is given, beside what it has: for each step its angle and the size as it
  lies (`StepSide`); the stock seen from a direction by its angle (`seen.rs`,
  `seen_from`, which takes a face); the bar's shape, the circle swept, and the two
  places no tool goes as sizes to draw; the underside of a round bar from the first
  stock.
- **`project_get`**: how the material is held, the bar, what is in the chuck; for each
  step its angle beside `side`; a shape's direction.
- **`step_add` and `step_update`**: a turn `to` an angle, or to a face of a part, with
  the refusal in words where no turn brings it up. `step_settings` names it.
- **`timeline_build`**: each side's angle; why what is left between is not said; a step
  that would hit the chuck or the tailstock, or pass too near, as its error.
- **`stock_render`**: the direction to look from, a face or an angle.
- **`gcode_export`**: one file for the sides, with the turns in it as a list of angles;
  a file that is not given out has its line in its place (below).
- **The machine's settings**, as an agent reads and sets them: the module's sizes.

Where it meets the code: `inlay-wasm` (`sides.rs`, `seen.rs`, `views.rs`, `edge_maps.rs`),
`web/src/core/types.ts`, `web/src/agent/` (`turn.ts`, `check.ts`, `notChecked.ts`, and
`commands.ts`, which is long), `mcp/src/commands.json`.

### What stays locked until the tries

**A file that cuts while the bar turns is not given out.** A lathe profile and parting off
make such files. The core writes and reads them since [slice 8a](turning-plan.md). A file
cut with the bar held still, at a quarter angle or at a slant, is given out as the bed's
are.

**The lock was turned on 2026-12-25**, on the owner's word, after two files ran on the
machine as expected, with firmware 2.3.1c and Controller 2.3.0:

- A change of tool, A to 90 degrees and back, and the way to the back.
- A file the core made for a round bar 20 mm across in two chucks, with marks 0.2 mm deep
  at 0 and 180 degrees. All three measurements were as expected.

**Lifted for a cut while the bar turns too on 2026-12-27**, on the owner's word, before such
a cut was tried on the machine.

How it was held:

- The text of a file decides: an A anywhere but in a plain turn (`G0 A` and a number), a
  `G93` or a `G92.4` shuts it. A constant in a file of its own (`axis/lock.rs`) says
  whether such files are given out, held by a test that fails when it is changed without
  the test. The line is: "Not given out: a cut while the bar turns has not been tried on
  this machine."
- Apart from the lock, a file on the axis that turns no A is none to run and is not given
  out either: "None of its steps finds anything to cut: there is no file to run."
- **Every way a file's text leaves the core is behind it**, not the export alone: a
  step's preview and the list's files carry their text to the page (`Built.gcode`). Each
  of those calls of `inlay-wasm` gives the text empty with the reason beside it. A test
  names every such call and holds each one.

### The sub-slices

One slice, one fresh builder. `builder-core` (opus) for all of the core; `builder`
(sonnet) for the page and the agent's commands. Each starts from main with slice 5c
merged. None splits a long file; `project.rs`, `timeline.rs` and `commands.ts` take only
what cannot live elsewhere.

6a to 6j are built and on main: 6a and 6b since 2026-12-22, 6c to 6j since 2026-12-23.

| | What | Builder | Starts after |
|---|---|---|---|
| 6a | The bar on the axis at quarter angles: held, the turn `to`, version 25, the lock. On main 2026-12-22 | builder-core | 5c merged |
| 6b | The walk as a reader, with its three rules, measured. On main 2026-12-22 | builder-core | 5c merged; beside 6a |
| 6c | The A word: the move, the post, the reader, the lint, the height of travel, the header. On main 2026-12-23 | builder-core | 6a |
| 6d | The chuck and the tailstock, and the reach. On main 2026-12-23 | builder-core | 6a; beside 6c |
| 6e | The round bar at quarter angles. On main 2026-12-23 | builder-core | 6a; beside 6c or 6d |
| 6f | A list turns to a slant: the lying, the cells laid from the axis, the stock. Built 2026-12-23 | builder-core | 6a, 6b, 6e |
| 6g | The check against the part by direction. Built 2026-12-23 | builder-core | 6f |
| 6h | A part's shapes of a direction, and the face brought up. Built 2026-12-23 | builder-core | 6f; beside 6g, which it shares no file with |
| 6i | The page and the agent's commands at quarter angles. Built 2026-12-23 | builder | 6a, 6c, 6d, 6e; the owner's word on the mockup is given |
| 6j | The page and the agent's commands at a slant. Built 2026-12-23 | builder | 6g, 6h, 6i |
| 6t | The two try files, written out and read line by line | builder-core | 6c; the owner's scrap bar's size |
| 6k | The lock turned | builder-core | the tries, and all above |

At most two `builder-core` at once, counted over every session: 6a with 6b; then two of
6c, 6d, 6e; then 6f; then 6g with 6h. 6a to 6j can be built and merged before the tries.
6k cannot.

- **Each core sub-slice hands to the page what the page will need of it**, through
  `inlay-wasm`, since 6i and 6j touch nothing in `crates/`: 6a how the material is held
  and each step's angle (`sides.rs`), 6d the two places no tool goes as sizes to draw, 6e
  the bar's shape, the circle swept and the underside from the first stock, 6f the stock
  seen from an angle.
- **6c, 6d and 6e meet in `build/mod.rs` and `timeline.rs`**, in different functions. Two
  of them may be built side by side, and they are merged one at a time, the second onto
  the first.

**6a. The bar on the axis at quarter angles.** Built, on main 2026-12-22. `base.held`,
`base.bar` (read, a round one refused as not built yet), `inChuck`, `tailstock`,
`machine.axis` with its defaults for the Air's module, the turn `to` of 0, 90, 180 or 270
(another angle refused as not built yet), version 25, the refusals of the axis, the lock.
A turn to the angle the bar is at begins no side. A turn on the axis is one of the four
lies about X; the stock is slice 5's. The run turns the stock at a turn inside it, a turn
on the axis is no step that cuts, and each step of a file is joined and simulated in the
frame of its own lying. It writes no A yet: until 6c a project on the axis builds its
steps and gives no file, by the lock.
*Done when*: a rectangular bar pocketed at 0°, 90°, 180° and 270° gives, cell for cell,
the stock of the same list turned by hand about X by 90 three times, on a bar that is
not square, so that a step joined in another side's frame would show; a turn on the axis
is counted as a cut by nothing that says where a list was cut; a turn to 90 with the
bar at 90 leaves the steps after it on the side of those before it; a project on the
axis with no `machine.axis` written has the Air's defaults; one list with a turn by
hand and a turn `to` is refused on reading and by the step, in words; every call that
gives a file's text to the page gives none for a project on the axis, with the lock's
line, each named in a test; a step on the axis with a size of the machine missing is
refused in a line that names it; a version 24 file reads as it is and
each of its files is the file it was.
*May touch*: `project.rs` (the version, the migration, `is_by_hand`, the fields' hooks),
new files for the fields and the lock, `turn/lie.rs`, `turn/mod.rs`, `turn/unbuilt.rs`,
`timeline.rs` where a run is taken through, `build/output.rs` (`join`), `between/end.rs`,
`between/edge_maps.rs` and `between/edge_cuts.rs` for what counts as a cut, `inlay-wasm` wherever a file's text
or a step's side is handed out, `docs/formats.md`.
*Leaves alone*: `views/`, `sim/`, `post/`, `gcode.rs`, `web/`, `mcp/`.
*Built, it also took*: `between/tabs.rs`, `between/web.rs`, `heights.rs`, `build/mod.rs`,
`stick_out.rs`, a line each in `turn/moves.rs` and `locate/mod.rs`, and two new files,
`build/frames.rs` and `timeline/in_a_run.rs`.

**6b. The walk as a reader.** Built, on main 2026-12-22. The prototype's walk into
`views/`, with the three rules, called by no list.
*Done when*: the measurement of "Measured" run on it says, for every row of its table of
distances, 99 of 100 places within 1.4 cells and the furthest within 2, the rows with 0°
and 90° cut among them; the same where the height is the view's own, which that table
leaves out and where "Measured" found skins up to 5 cells with 0°, 90° and 270° cut
(measured since: no skins, but a real wall 0.0033 mm thick that the measurement's drawing
did not have): the
furthest within 2 there too, which is what holds the rule for opposite views; never less
than stands in all of them;
the times of the table of times, measured anew, are written here, with a bar with most of
it cut away; if the view up alone takes more than twice what "Measured" has, the builder
stops and reports.
*May touch*: new files in `views/`, `views/tests/`, `.config/nextest.toml` for a test
that times, this plan's "Measured".
*Leaves alone*: `views/mod.rs`, `views/cubes.rs`, `sheet.rs`, everything outside `views/`.
*Built*: `views/mod.rs` took the `mod` line all the same.

**6c. The A word.** Built, on main 2026-12-23. `Move::Turn`, the post's line and what it
leaves out, the reader and its refusals, the lint (an A in every file on the axis, no
`G54` there), the height of travel over the widest of the circle swept, the chuck and the
tailstock, Y0 and Z0 on the axis and X0 at the headstock,
the longest tool clear at the top of Z (built in 6d), the lines before a run with the Z
probe first, the file's name, the time of a turn, the header. Still behind the lock: the
text is built, read back and simulated inside the core, and not given out.
*Done when*: the file of a bar cut at 0° and 90°, read inside the core by a test, has
`G0 A0.000` before its first cut and `G0 A90.000` between the sides, each alone on its
line, after a line that takes the tool to the height of travel and with no change of
tool between the two; on a bar that is not square, each side's cuts lie in the file where
that side's simulation has them, counted from the axis; a cut 10 mm out from the jaws'
face lies at an X of the jaws' face from X0 and 10; a step built alone begins with its
own, and its lines before a run say that A0 must be where it was; the file of two tools
says its angle again after the change; no file on the axis holds `G54`, and one built
with no A is refused by the lint (as built, `axis::not_to_run` refuses it: see "A turn the
machine makes"); the file of steps all cut from side 2 says that side
in its name, and the file of the whole list says none; on a bar 20 by 20 with the tailstock on, the height of travel is above the tailstock's
radius and not the bar's circle alone; the lines before a run are the four of the
brief in their order, and the header says how far the bar sticks out of the jaws; with
the machine's sign of A the other way the file says `G0 A-90.000` for the same side;
the reader gives the angles back and refuses an A beside X, on a cut, and below the
height of travel; a file on the bed with an A is refused as it was; every file of a project on the
bed is the file it was.
*May touch*: `toolpath.rs`, `post/carvera.rs`, `gcode.rs`, `build/mod.rs`,
`build/output.rs` and `build/context.rs` for the move, the height and the lines before a
run, `turn/mod.rs` (`FileSide`), `timeline.rs`
only for the angle held against the lying.
*Leaves alone*: `views/`, `against.rs`, `between/`, `web/`, `mcp/`.
*Built, it also took*: `build/frames.rs`, `timeline/in_a_run.rs`, `axis/`, a line in
`build/reach.rs`, a few in `build/facing.rs` and `build/inlay_flat.rs`, and `inlay-wasm`'s
gate.

**6d. The chuck and the tailstock, and the reach.** Built, on main 2026-12-23. Their sizes
and the 2 mm kept off them are `machine.axis`'s, by its defaults where none is typed. The
error said that the tool, or its holder, would hit the chuck's jaws or the tailstock; what
it says now, and what bounds a tool change, is in "The chuck and the tailstock" and "The
wall".
*Done when*: a list whose longest tool, at the top of Z, would not clear the chuck, the
tailstock or the circle swept is refused at the step that asks for the change; a bar
201 mm long is refused in words on the Air's defaults (6a built this; a bar that sweeps
over 92 mm is warned of since 2026-12-24); a machine with no
holder's size builds no step on the axis and says which size is missing; a pocket that reaches into the stretch in the chuck and a rapid that passes
over the chuck lower than its radius and the clearance are each an error of their step,
in words; a cut beside the tailstock asks for a stick-out that keeps the holder off it,
and is an error where the tool allows none; each at 0° and 180° by a drawn step and at
90° and 270° by a step on a part's shapes of that edge; the same pocket 1 mm clear of
each is built; with no tailstock a cut to the bar's free end is
built; a bar too tall for the travel in Z over its swept circle is refused in words (no
longer so since 2026-12-26, `axis-height-plan.md`).
*May touch*: a new file beside `sim/holder.rs`, `build/mod.rs` for the call,
`stick_out.rs`.
*Leaves alone*: `views/`, `post/`, `gcode.rs`, `web/`.
*Built, it also took*: `axis/`, `build/output.rs`, `stick_out/`, `sim/mod.rs`, a line in
`timeline/in_a_run.rs`, `inlay-wasm`'s `axis.rs` and `docs/formats.md`.
*Since, 2026-12-24*: the stretch in the jaws is asked of rapids as of cuts, and tests
over every kind of step, alone and joined, at quarter angles and at slants, hold that no
file has a rapid by the chuck, the tailstock or the stretch in the jaws
(`axis/tests/rapids*.rs`). A thread, an engraving and a large part's pocket on the axis
are cut where they should be or refused in words (`threaded.rs`, `engraved.rs`,
`large_part.rs`), and the files of projects on the bed are as they were before slice 6
(`build/tests/turned/bed_files.rs`, and every file the core's suite writes, compared
once against `572d173`).

**6e. The round bar at quarter angles.** Built, on main 2026-12-23. The bar's shape as a
file of its own, the fresh view and the underside from it, the first stock. 6a's refusal
of a round bar goes.
*Done when*: a pocket drawn 10 mm off the middle of a round bar 40 mm across, 4 mm deep,
cuts 1.3 mm into the bar at its shallow side, and the step's detail says its depth is
counted from the crown; a fresh round bar has no open cell and no cell above 0; a pass 1 mm below
the crown along the bar leaves a flat as wide as the circle gives, each edge to a cell; a
hole drilled across at 0° and one cut at 90° meet and are open where they cross, the one
at 90° by moves given to the simulation, since no drawn step is cut there (as built, a
step on a part's edge shapes is built at 90° on a round bar); a fresh round bar says
nothing left between its sides, and one pocketed from 0° and from 180° to within 0.4 mm
says that web; a rectangular bar's stocks are the stocks they were, to the bit.
*May touch*: a new file for the bar's shape, 6a's file of the fields and its refusal of
a round bar, `views/mod.rs` (the fresh map and `under`),
`timeline.rs` where the first stock is made, `between/web.rs` and `between/stands.rs` for
what counts as cut, `inlay-wasm`'s `views.rs`.
*Leaves alone*: `views/cubes.rs`, `sheet.rs`, `post/`, `web/`.
*Built, it also took*: `between/shot.rs`, `tabs.rs`, `freed.rs`, `broken.rs`, a line or a
few each in `build/pocket.rs`, `drill.rs`, `facing.rs`, `chamfer.rs`, `thread.rs` and
`contour.rs`, new files in `axis/` (the crown, a round bar's tabs), `inlay-wasm`'s
`axis.rs` and `seen.rs`, and `docs/formats.md`.

**6f. A list turns to a slant.** Built, 2026-12-23, in three parts. The slant and the lying, the views kept by direction,
the cells laid from the axis and sized by the widest view, the walk of 6b at every turn
of such a list, the fresh view and the underside at a slant, the warning past many directions,
the stock given by angle. Steps on drawn shapes and on a part's shapes are refused at a
slant until 6h: a slant can be cut in tests through the simulation, and by a step that
takes neither: as built, a facing with no shapes is the only one. The check against the
part, which 6g was to bring to such a list, is made at its quarter angles since the third part.
*Done when*: a hole cut at 30° into a rectangular bar shows in the stock at 0°, and one
at 0° shows at 30°, each within two cells of where it is; the bar turned to 30° and back
with no cut is the bar it was, to the bit; a step with tabs in a list with a slant is
built, and its detail says the tabs are not checked; a list cut from 37 directions builds and
warns in one line, and how much memory a list of 12, 24 and 36 directions holds in the
page is written here (525, 743 and 952 MB in the built wasm); a list at 0°, 90° and 30° never says less than
a cross-section drawn fine holds; a list of quarter angles alone gives the stocks it gave
before this sub-slice, to the bit; the time of a turn to 30° in the page, on the lying
bar after four directions cut, is written here (278 / 302 / 372 ms in the built wasm for the
whole call, of which 73 / 84 / 115 with no turn added; both in "Measured").
*May touch*: new files in `turn/` and `views/`, `turn/lie.rs` (the refusal of a slant
goes), `turn/mod.rs` (`lies`, `step_sides`), `views/mod.rs`, `views/cubes.rs` only for
what a view is kept by (`Side.face`, `axis_of`), `against.rs` (`Grid`), `timeline.rs` at
the turn, `between/` only where it takes a `Lie` and to say nothing in a list with a
slant, `inlay-wasm` (`sides.rs`, `seen.rs`).
*Leaves alone*: `sheet.rs`, what the cubes read and how, `post/`, `gcode.rs`, `web/`.
*Built, its third part also took*: `axis/directions.rs`, `between/laying.rs`, `between/slant.rs`,
`timeline/from_angle.rs`, `inlay-wasm`'s `from_angle.rs`, `lib.rs` and the gate's test, the key of
a part's map in `against.rs`, and `docs/formats.md`.

**6g. The check against the part by direction.** Built, 2026-12-23, in two parts: the maps for
each slant and the check on the step and at the end; then the number of cells, measured. The
point "through a step tied to the part" was left to 6h, merged second, and is held since
(`axis/tests/slant_tied_checked.rs`).
*Done when*: a hole cut 0.3 mm too deep into a part's face that stands at 30° to the bar,
with the bar turned to bring it up, is said as a cut into the part on that step and at
the end, and one cut to its depth says nothing, the cuts made by a step that takes
neither drawn shapes nor a part's, or by moves given to the simulation, as slice 5b's
test at 30° was; once 6h is in as well, the same through a step tied to the part, by
whichever of the two is merged second; how much material is said left beside a steep
wall seen at a slant is measured, and the number of cells it is said from is written
here (1.8 cells at the most stand falsely, said from more than 2; in "Measured"); the same
at a quarter angle says what it said; a part cut at a slant says in one line that what is left between is not worked out,
and gives the fact; a side whose map is not at hand is named as not checked.
*Its limits, found after*: at a part's edge as it is seen from a slant the depth said can be the
whole height of the part there, not how far the cutter went too deep; an edge in a list of
quarter angles says it so as well. The least cut said into a face that lies level there is the
smallest difference of the project, 0.05 mm by default, whatever the cell and the slant, as the
file cuts it: its heights are written to a thousandth, so 0.05 asked at a slant can be cut 0.0495
and go unsaid, and 0.0505 is always said.
*May touch*: `between/` (`mod.rs`, `end.rs`, `edge_maps.rs`), `asked.rs`, `against.rs`
(`ModelMap`), `inlay-wasm`'s `edge_maps.rs`.
*Leaves alone*: `views/`, `post/`, `gcode.rs`, `web/`.
*Built, it also took*: `between/slant.rs`, `laying.rs`, `shot.rs` and `asked.rs`, new
`between/slant_maps.rs` and `slant_end.rs`, `inlay-wasm`'s `edge_maps/slant.rs` and
`from_angle/tests.rs`, and `docs/formats.md`. `against.rs` was not touched. The measurement is
`between/tests/slant_steep.rs`. The page's words too, by the orchestrator's word (`3cf00d2`):
`web/src/model/`, `web/src/agent/` and `mcp/src/commands.json`. What a tester and a reviewer
found took the documents of `between/`, `between/asked.rs` (what is asked is kept by a function
of its own) and `between/tests/slant_least.rs`, `slant_list.rs` and `slant_silhouette.rs`.

**6h. A part's shapes of a direction, and the face brought up.** Built, 2026-12-23.
*As built*:
- The angle that brings a direction straight up is `turn/brought_up.rs`; a lean that shows
  at a thousandth of a degree is refused, with the nearest angle and how far off level.
- A part's shapes of an angle are found by `turn/direction.rs` on the part stood there
  (`turn/stood.rs`), on the page of `Lying::size`. At 0, 90, 180 and 270 they are what
  the face there gives but for the key, on a round bar too.
- A key's direction is `shapes::face_of`, which gives `SeenFrom`, a face or an angle. An
  angle's key is never read as the face first up.
- At a slant a **drilling** and a **pocket** tied to the part are built
  (`turn/at_slant.rs`). A contour, a chamfer, a thread, a pocket down to the part, a step
  not tied to the part and a cut right through the bar are refused there in words, as is
  one that would leave the bar through its underside, a pocket's ring of waste included
  (`build/in_the_bar.rs`).
- A slant's key ends with how the part stood when the shape was found. A step is refused
  where the part or the bar has changed since, from 0.05 mm (`turn/kept_place.rs`).
- A part turned in its place by other than quarter turns has no shapes at 90° and 270°.
- A shape of `a90:` and the like with the bar at that quarter angle is refused, with the
  face's shapes named: the face's own are cut there.
- An edge's shapes on a round bar at 90° (open point 10) were given the checks a
  direction's get and cut where and as deep as the part has them
  (`axis/tests/round_edge.rs`). Nothing of that step was changed; the question stays the
  owner's.
- Since, 2026-12-24: a drilling or a pocket whose file could go into another part is
  refused and names it (`turn/in_the_way.rs`): the file's moves, the tool with its neck
  and shank, are held against where the other part may be (`turn/room.rs`), its live
  outline of the angle or, with none, its box. A part wholly outside the bar, by its box
  and its outline's flat areas, is refused at every slant (`turn/wholly_out.rs`), in a
  round bar by its circle. Neither is asked at a quarter angle or on the bed.
- Beside its *May touch* it took `matching.rs`, `turn/page.rs`, `turn/slant.rs`,
  `build/mod.rs`, `axis/slanted.rs`, the gate's list of calls in `inlay-wasm`,
  `docs/formats.md`, and in `web/` and `mcp/` the reading of a key and the words of a
  slant.

*Done when*: a part with a flat at 30° to the bar's faces and a hole square to that flat
is placed in a bar; the flat's direction asks for 30°, and a face that leans along X is
refused with the nearest angle; with the bar there, a step tied to the part holds the
hole as a shape of `a30:` and drills it to its depth; the same step with the bar at 0° is
refused in words.
*May touch*: `turn/place.rs`, `turn/shapes.rs`, `turn/unbuilt.rs` and `turn/mod.rs` where
6f's refusal of a part's shapes at a slant goes, a new file beside `turn/nearest.rs`,
`build/tied.rs`, `inlay-wasm`'s `nearest.rs` and `pages.rs`.
*Leaves alone*: `views/`, `between/`, `post/`, `gcode.rs`.

**6i and 6j. The page and the agent's commands.** Both are built and on main
(2026-12-23). The owner's word on the mockup was
given on 2026-12-22 ("Slice 6 mockup, the bar on the 4th axis", an Artifact of the
owner's, kept here as [mockups/slice6-axis.html](mockups/slice6-axis.html)): built as
it stands, its pick on each screen taken as the owner's. The stock's settings ask how
far the bar sticks out of the jaws and draw the length from inside the chuck; the
export says the four lines before a run; the machine's settings come filled for the
Air's module and say of each value that it is not measured. *Done when*, beside what
follows: a tester finds each of those three in the page. 6i: the stock's settings on the axis, the turn's
panel at quarter angles, the list's headings, the bar with the chuck and the tailstock in
the 3D view, the module in the machine's settings, the export's refusal, and the
commands of an agent for all of it. 6j: an angle typed or taken from a face, the slant's
words, what is not said at a slant, the stock looked at from an angle.
*Done when*: each is tried in the page by a tester on a test part of the project's own,
and an agent builds the same list by its commands.
*May touch*: `web/`, `mcp/`, `docs/guide.md`. *Leaves alone*: `crates/`.

**6t. The two try files.** After 6c, by a `builder-core`, with the owner's scrap bar's
size and how far it sticks out asked first. Each is written out whole, not made by the
post, and read line by line by a reviewer against "What the firmware and the Controller
do, as read". They go to the owner and into no committed file.
*As it went*: the scratch file run on 2026-12-25 was made by the core's own build, from a
project put together outside the tree, nothing of its G-code by hand. It scratched at 0
and 180 degrees, since a drawn shape is not cut at 90 and no part was used.
*Done when*: the reviewer has passed both, each line with what it does beside it, and
the owner has them with the checklist.

**6k. The lock turned.** What the tries found goes into the machine's settings and their
defaults, the post and the header are mended by it, and the function says yes. Turned on
2026-12-25 for files cut with the bar held still ("What stays locked until the tries");
its done-when is the owner's and is open.
*Done when*: the owner has cut a bar from two directions with a file the app gave out,
and the two cuts lie where the stock said.

### The tries on the machine, made ready

The five of "To learn on the machine", **in the order to do them: the change of tool
first**, since the others load or lower a tool with the module on. Until it is done no
tool is changed with the module mounted: the tool for the other tries is put in before
the module is. Each can be done with
the Controller's own jogging and a line typed at its console, or with a short file. **No
file is written here.** Where lines of G-code are meant, what they would have to do is
said; the two files are written and checked as 6t, as the owner decided.

**First, before any try with a bar**: set the jaws on the bar and measure across them with a
caliper, against the readings the "?" beside "How the jaws hold it" shows. Since the stepped
jaws and the defaults of 2026-12-25 the jaws are counted from their steps, and no step
checks them. What sweeps round on each chuck is measured and typed only where the
jaws are said to be none: the 50 mm is the body alone.

| | At the machine | Look at | What it changes here |
|---|---|---|---|
| 1. A tool change with the module on | The module mounted, no bar in it, the spindle well clear. Ask for a change between two tools from the console, a hand on the stop. On the Air the change is by hand: the machine goes to its place of change and waits | The way the spindle goes to the place of change and to the tool setter: over the module or past it, and how near. Whether the collet can be reached with the module on. Where it stands, and how high, when the change is done | The owner knows a tool is changed by hand with the module on. What is left: whether the longest tool clears the module on the way, which bounds the longest tool of a list, and where the spindle stands after a change, which sets whether the file may go to the height of travel from there |
| 2. The Controller and a file with an A | Mount the module, with no bar for the run and a scrap bar in it for the looks after. Note the work origin shown. Load a file that cuts nothing: the tool high, the spindle off, one turn of A to 90 and back, nothing else. Start it | Before it moves: is levelling switched off, is the work origin changed and to what, is Z probed and where. At its end: where `G28` takes the spindle, and whether that way is clear of the module. After it: jog to X0 Y0 and look where the tool stands along the bar and across it. With a round bar of known diameter, lower the tool to the bar and read Z | Whether the reading holds: X0 at the Controller's own point with 0 and 0 typed, Y0 and Z0 on the axis. If any does not, stop: the offset of every file changes. How far the jaws' tips stand from X0, for the machine's settings. If levelling stays on, the header and the page warn of it |
| 3. Which way A turns | A felt pen's mark, or a shallow scratch, on the top of a scrap bar at A0. Turn to A90 from the console | Whether the mark went to the back or to the front. Whether a cut typed without an A after the turn runs at the feed typed | The sign of A in the machine's settings. If the feed is not the feed typed, the post says the feed another way on the axis |
| 4. How far the axis lies below the flat bottom of the collet, with Z fully up | After a Z probe on the module, raise Z to its end and read it, with the tool that is in and how far it sticks out of the collet noted: the two together are the number to type | The room above the axis for that tool | `axisBelowTop`, which has no default. The largest bar and the longest tool the reach check lets through: a bar the height of travel does not fit over was refused. Not tried; since 2026-12-26 the number is not needed and no bar is refused for that |
| 5. Runout | A ground rod or a drill's shank in the chuck, a dial gauge on it near the chuck and near the free end, then with the tailstock on. Turn A through a full turn | The gauge's swing at each place | A number the app says, not a change of design: how far two sides may be off where they meet. Past about 0.1 mm the page says to turn the bar round before cutting faces on it, or to use the tailstock |

- **What the reading says each will show**, to hold the machine against, not in place
  of the try. 1: the spindle crosses at the top of Z in a slanting line and A stays; what
  is left to see is whether the longest tool clears the module there. 2: levelling off,
  the origin by the headstock and on the axis once 0 and 0 are typed and confirmed, Z probed on
  the module only if ticked, `G28` to the top and then across; lowered onto a round bar
  the tool reads its radius. 3: at A90 the mark on top goes to the front, which is the
  back coming up, as `docs/4th-axis-sizes.md` has it, and a cut with no A
  runs at the feed typed. 4 (not needed since 2026-12-26): after a Z probe on the module,
  Z at the top of travel is the room above the axis. Where the machine does otherwise, the reading was wrong or
  the machine's firmware is another: stop and say so before anything is built on it.
- **Of the first try the owner knows the half already** (said 2026-12-22): a tool is
  changed with the module on, the collet reached. What is left of it is to watch the
  way the spindle goes with the longest tool in.
- **Beside the five**, while the module is on: how A0 is set (whether A is homed, and how
  a rectangular bar's face is brought level: by the probe's `M465`, or by a gauge); the
  jaws' steps and the tailstock's body, as measured sizes to hold the defaults against
  (what a chuck sweeps only where its jaws are said to be none).
- **The checklist, to take to the machine**, in this order. Write each answer down;
  where one differs from what is expected, stop and say so before the next.
  **Done by 2026-12-25**, with firmware 2.3.1c and Controller 2.3.0: a change of tool
  (3), the first try file, with A to 90 and back and the way to the back (4), and a file
  the core made for a round bar 20 mm across in two chucks, marks at 0 and 180 degrees,
  all three of its measurements as expected. That file counts as the check of the jaws'
  tips at 39.4 mm (5). The probe tries of 2026-12-24 gave sizes of the module
  (`docs/4th-axis-sizes.md`). Not done: the scratch at A90 (8) and runout (10).
  1. The firmware's and the Controller's version. Expected: the community's, of late
     2026.
  2. What the machine answers to `model`: the last but one number. Odd means the module
     has a home switch.
  3. With the module on and no bar: a change of tool by hand, the longest tool in.
     Watch the way to the place of change and to the tool setter. Expected: all of it
     at the top of Z, A not turned.
  4. Put the probe in. Clear any levelling kept in the machine. Load the first try
     file: is levelling shown switched off? In the origin dialog type 0 and 0 and
     confirm, tick the Z probe, and run the file with no bar. Expected: no probing, since
     the Controller sends no Z probe for a file with no cutting move; at the end `G28`
     goes to the top, then across.
  5. Jog to X0 Y0. Is the tool over the axis, across the module? Where is it against
     the headstock and the jaws' tips? Measure the jaws' tips from X0. Expected: on the
     axis, and 39.4 mm, the default since 2026-12-25, which rests on one probing.
  6. A round bar of known diameter in the chuck. Before anything else with a bar in:
     measure across the jaws with a caliper against the readings the "?" beside "How the
     jaws hold it" shows, and so for each bar after it. Then lower the tool onto its top and read Z.
     Expected: its radius.
  7. With Z at the top of its travel, read Z, and note which tool is in and how far it
     sticks out of the collet. Z plus that length is how far the flat bottom of the
     collet is over the axis: `axisBelowTop`, which has no default.
     **No longer so since 2026-12-26** (`axis-height-plan.md`): the height is not measured.
     No try in air of the new order is needed, by the owner's word of that day; Soft Limits
     is on in their Controller. The order and that the limit stops a bit are not tried.
  8. The second try file, the scratch at A0 and at A90. First with no bar, watching
     that the tool stays clear of the jaws. Then with the scrap bar the file was
     written for, A0 set. Expected: at A90 the first scratch, cut on top, has gone to
     the front; each scratch 10 mm long at the feed typed.
  9. Measure across the tailstock's body, expected at 47 mm. What a chuck sweeps is
     measured and typed only where its jaws are said to be none: jaws that stand out
     past the body sweep more than 50 mm. The caliper across the jaws is in step 6.
  10. Runout, with a dial gauge, near the chuck and at the free end.
- **What a try file would hold**: for 2, a comment, the units and the plane as every
  file has them, a lift to the machine's top, one `G0 A90`, one `G0 A0`, the end as every
  file has it; no change of tool, no spindle. For 3, with the spindle running: a cut
  0.2 mm deep and 10 mm long across the top of a scrap bar at A0 and again at A90, at a
  feed typed, the tool lifted to the height of travel between them and the spindle
  stopped at the end. It is written for a bar whose size and stick-out the owner gives,
  with every X well clear of the jaws. Nothing for 1, 4 and 5: they are done by hand.

### Open, for the owner

The numbered points here were gone through with the owner on 2026-12-22, each beside a
picture, and are all decided; what is left for the machine is in the tries. The dated
list after them, found while building, is open.

1. **Try files**: decided. The two short files of tries 2 and 3 are written by a
   session, read by a reviewer line by line, and run first with no bar in the chuck.
2. **A0**: decided. The operator sets it at the Controller, by its "A = 0" or its
   probing, and the app only says so before a run. The app writes no probing.
3. **A round bar's page**: decided. As deep as the diameter, drawn shapes cut from the
   crown down.
4. **The height of travel**: decided. Above the circle swept, the chuck and the
   tailstock, at every angle. Since 2026-12-24 above the circle swept alone ("The wall").
5. **A tool that would hit the chuck or the tailstock**: decided. An error, with no
   file.
6. **The chuck's and the tailstock's sizes**: decided, defaults for the Carvera Air's
   module (decision 7 above).
7. **How many directions one list may cut from**: decided, on the owner's question
   whether a bound is needed at all. No bound: past about 36 directions the list warns
   that it will be slow and heavy, and still builds.
8. **A turn to where the bar lies already**: decided, on the owner's question why it
   should begin a side. It is allowed and begins none: the turn stays in the list as a
   step that says the bar is there already, and the steps after it stay on the side
   they were on.
9. **The file's name on the axis**: decided. Named as any file is, by the steps it
   holds; it says a side where every step in it is cut from one side, as a file turned
   by hand does, and none where it holds steps of several. The sides are in the header.
10. **Material left seen at a slant**: decided. Said only where more than two cells
    stand, until 6g has measured what the number should be. Measured 2026-12-23: two holds.
11. **A change of tool on the axis**: closed. The owner knows the collet is reached
    with the module on, so one file holds every tool and waits at each change. A file a
    tool is not built.
12. **Tabs on a bar**: decided. Built as on any step; in a list with a slant the step's
    detail says they are not checked.
13. **X0 along the bar**: decided 2026-12-22. At the Controller's own point by the
    headstock, 0 and 0 typed there for every bar. The app works the bar's place out
    from how far it sticks out of the jaws (decision 6).
14. **Which machine and module**: a Carvera Air, said by the owner on 2026-12-22. Still
    open: whether its module has a home switch, which the machine itself reports and the
    second try reads. The spot the Z probe touches, where the chuck lies from X0, the steps a
    degree and the base's length differ by it. Asked, not guessed.
15. **Which firmware and Controller the machine runs**: the community's, said by the
    owner on 2026-12-22, so what was read is of the machine's own kind. Which version it
    runs is noted at the second try: what was read is the newest of that day, and an
    older one may do otherwise.
16. **X0, once more**: decided 2026-12-22, X0 stays by the headstock (decision 5),
    though Makera's own CAM puts it at an end of the bar. It is the Controller's own
    default for the 4th axis, it stays set between bars, and the tailstock hides the
    bar's free end from the tool.
17. **The defaults for the Air's module**: decided 2026-12-22, the values to hand
    (decision 7). The one with no default, how far the axis lies below the top of Z,
    stopped a step on the axis until it was typed (gone since 2026-12-26); the owner measures it and the jaws'
    sweep later and may check others with a 3D probe. Until a default
    is measured the machine's settings say of it that it is not.

**Found while building, 2026-12-23.** Open; "Left open, as the roadmap had it on 2026-12-27", at the end of this plan, says what is built
meanwhile.

1. "92 mm across": the bar's sides, or the circle it sweeps? Decided 2026-12-24: the
   circle swept, and it only warns.
2. The stretch in the jaws not given: refused, never 0. Keep?
3. Which point is "how far the axis lies below the top of Z" measured to? Decided
   2026-12-24: the flat bottom of the collet, with Z fully up. The number is gone since
   2026-12-26.
4. The safe height on the axis: the setup's 5 mm as built, or the 3 mm of decision 7?
   Decided 2026-12-24: the setup's.
5. A through cut on the bar: what is said in the place of the spoilboard line? Decided
   2026-12-24: that it comes out into air, and what it frees is loose.
6. How tight should the bound on the machine's size be?
7. A safe height under the 2 mm kept, refused where the chuck or tailstock is widest:
   keep? Gone since 2026-12-24: the height of travel clears the bar alone, and such a safe
   height is given beside a wide chuck or tailstock.
8. A shank wider than the edges, with no length typed, refused over the jaws' stretch:
   keep?
9. Where do a contour's tabs go on a round bar? Left as they are for now, by the owner's
   word of 2026-12-24.
10. A part's edge shapes built at 90° on a round bar before 6h: refuse, or leave?
11. A part reaching outside the bar's circle: refuse, or other words?
12. A step that cuts only air says nothing but the crown note: enough?
13. From how little does a tab count as holding nothing?
14. At a slant only a drilling and a pocket on a part's shapes are built (6h). A contour,
    a chamfer, a thread, a cut right through the bar: build which, and when?
15. A shape of `a90:` with the bar at 90° is refused and the back face's shapes named.
    Keep, or build it as the face's are?
16. A step on a face's shapes is still built after its part was moved without the shapes
    being written anew, on the bed too, and cuts at the old place. A slant's shapes are
    refused then (6h). Refuse a face's the same way? Every saved project's steps on a
    part's shapes would then wait until its shapes are written anew.

**Gathered from 6f to 6h, 2026-12-23.** Open, as above.

17. About 18 MB a direction, 952 MB at 36, and an edit nearly doubles it: warn sooner than
    past 36, or drop the old stock first?
18. One slant drops what is left between, what joins and the tabs held for the whole list:
    keep?
19. A Facing of all of a bar thinner than the chuck is refused, its stop inside or not: keep?
    Gone since 2026-12-24: it is laid between the walls.
20. A pocket that clears round its part is refused at a slant while another part has no
    shapes of that angle: keep?
21. A Facing that cuts into a part is filed as drawn "as meant", with no warning (found
    three times): warn?
22. A part with nothing over it still gets a 0.5 mm Facing by default: keep?
23. A Facing made before a turn keeps its depth: keep?
24. Material left under two cells is unsaid in a list with a slant: enough?
25. The least cut into a part said is 0.05 mm: enough?

**From the points shut before the lock, 2026-12-24.** Open, as above.

26. A part over another's hole is refused at a slant, and drilled through with no word at
    0°, 90°, 180° and 270° and on the bed: refuse there too?
27. A flat cleared with no ring, close to a part with no shapes of that angle, is refused
    by that part's box, which is larger than the part: keep?

**From 6j, 2026-12-23.** Open, as above.

28. "Fuller by N mm": N is 1.5 cells of the picture shown (0.3 to 0.6 mm on test bars), and
    the mockup says 0.2 mm: keep?
29. A view from an angle shows the stock as it stands, and a face's view as it was when
    that face was up: keep both?
30. A step's file card at a slant says the bar's size as it lies, not as it first lay: keep?
31. "Turn to" refuses -30 and 360 in a line, and an agent's `task.to` takes any number:
    keep?

**From the owner's answers, 2026-12-24.** Open, as above.

32. A bar or a chuck that would hit the bed as it turns (the widest of the bar's circle and
    each chuck's sweep) is refused where both heights are typed, with
    no margin: only touching refuses. Built so, on the careful side: confirm?
    Dropped by the owner 2026-12-25, gone since 2026-12-26.
33. May a step be built without `axisBelowTop`, with a warning? Asked of the owner; no
    step is cut on the axis without it, as built. Decided against the number by the
    owner on 2026-12-25; how, and what takes the place of its checks, is designed in
    `axis-height-plan.md`. Built 2026-12-26.
34. May `axisBelowTop` be taken from a touch of the tool on a bar? Asked of the owner.
    No longer asked since 2026-12-26: the number is gone.
35. Should the bar's place with two chucks be asked as one number, the free length between
    their jaws? If so, the core is to refuse any cut below the bar's surface past either
    end. With `inChuck` 0 and `inFarChuck` 0 it knows of no material in the jaws: on a
    bar thicker than the chucks a cut that runs past the drawing's end and passes 2 mm or
    more over a chuck gets a file though real material is held there, as the first chuck
    did at `inChuck` 0 before.
36. What each chuck sweeps with its jaws set on the bar is not measured; the default 50 mm
    is the body alone. The owner measures both before any try with a bar. Since the
    stepped jaws and the defaults of 2026-12-25 this holds only where the jaws are said
    to be none: otherwise the jaws are counted from their steps.
37. The owner's rule "never pass over a chuck's jaws" (said 2026-12-24): decided the
    same day, built as "The wall" for the moves of a file. The moves a file does not
    steer wait on the tries.
38. Do the holder and the spindle count at the wall at any height? Answered by the owner
    2026-12-24: the tool and the collet count, the spindle's housing does not, and is kept
    off by height ("The wall").
39. A tailstock is a wall as a chuck is: no move past the bar's end where it is held
    on one. Keep? Open, built on the careful side.
40. The moves a file does not steer: decided 2026-12-24, the tool up, then straight
    back, then along the back, before each change of tool and at a file's end; the rest
    said before a run. Where "back" is: `machine.axis.backY`. Built.

**Stepped jaws, 2026-12-24.** Answered by the owner; built as `jaws-plan.md` says.

41. Which face of the jaws grips the bar is asked, by a picture.
42. A rectangular bar is taken as centred, gripped on its larger side. Not tried on the
    machine.
43. The jaws' profile is typed once, with the machine; a caliper's check is ticked for
    each bar. (The tick was later removed: `jaws-plan.md`, rule 4.)
44. The jaws' steps are under `machine.axis`; the face is the bar's `heldOn`.

## To decide

1. **The approach**, a turn as a step. Recommended. Decided by the owner on 2026-12-27: as built.
2. **A drawn shape after a turn** keeps its place in the material and is cut from the side
   now up. Recommended: it makes slice 1 of use before slice 3, and suits locator holes.
   The other way is to refuse drawn steps after a turn until slice 7. Decided by the owner on 2026-12-27: as built.
3. **By hand, quarter turns only.** Recommended. Any angle is for the 4th axis.
   Decided by the owner on 2026-12-27: as built.
4. **About X and about Y both**, from slice 1. Recommended, since the owner turns either
   way; MeshCAM allows one only, to leave less to get wrong. The header and the heading say
   the turn in words. Decided by the owner on 2026-12-27: as built.
5. **The names of the files after a turn.** Decided 2026-12-19: once the list has a turn
   that counts, every file says its side in its name, the first side's too
   (`Plate-01-side-1-stock.cnc`), and in its header.
6. **What the heading calls a side**: decided 2026-12-19, after the mockup: "Side 1",
   "Side 2", and after a second turn over "Side 3", numbered by the turns that count, not
   by the face up. The same word in the headings, the stock view, the export and the
   file's name.
7. **Whether a file after a turn with Z0 on the top is warned of, or only told** that its
   depths rest on the thickness. Recommended: told, in the header, the heading and at the
   export. A reviewer of this plan held a line in a header to be a weak guard where a
   wrong cut is costly; a warning that stays until the owner has typed the thickness as
   measured would be the stronger one. Decided by the owner on 2026-12-27: told, as built,
   with no warning.

## To learn on the machine

Listed before slice 6 gave out a file, which it does since 2026-12-25 (each made ready, with what to look at and what it
changes, in [Slice 6, as designed](#the-tries-on-the-machine-made-ready)):

- What the Controller does with a file that has an A: levelling, the origin, the Z probe,
  and where X0 then lies along the bar.
- Which way A turns, with a mark cut in scrap at 0° and at 90°.
- The height of the axis above the bed, and the Z left over the largest bar with the
  longest tool (the app has asked for neither since 2026-12-26).
- Whether a tool change works with the module on.
- Runout at the chuck and at the tailstock's end.

For slices 1 to 4:

- How far off a part comes back on locator holes with the probe, on pins, and against the
  bracket, on the owner's bed. It sets what the app may promise between two sides.

## Where it meets the code

| Part | Files | What |
|---|---|---|
| The step | `project.rs` (`Task`, `is_by_hand`, the migration to 21), a new file for the turn and how the material lies | A kind of step, and the lie worked out |
| The stock | `timeline.rs` (`Workpiece`, `file_numbers`), a new file for the views | Views, the turn, the top seen from a side; from slice 6 a turn that ends no file |
| Simulation | `sim/mod.rs`, `sim/problem.rs` | What is under a cut; a cell open by every view |
| The check | `against.rs`, a new file for what is left between sides | A map for each side; the web; what joins |
| Shapes | `features.rs`, `holes.rs`, `levels.rs`, `web/src/model/` | A side in a shape's key; the shapes of a side |
| Files | `build/mod.rs`, `post/carvera.rs`, `gcode.rs`, `toolpath.rs` | The header; the origin as it lies; from slice 6 the A word |
| The page | `web/src/components/` (the list, the 3D view), `web/src/state/` | After the mockup |
| Agents | `web/src/agent/commands.ts`, `mcp/src/commands.json` | The turn, the side, what is left |
| Documents | `guide.md`, `formats.md`, `roadmap.md`, `3d-plan.md` | The turn; version 21; that more than one setup is no longer left out |

`project.rs`, `timeline.rs` and `commands.ts` are long: the new work goes into files of
its own, and those three take only what cannot live elsewhere.

## Not confirmed

- **What is said of the machine** is read, not tried, but for what the runs of 2026-12-25
  and the probe tries of 2026-12-24 showed.
- **What Makera's own CAM writes for the 4th axis** was seen in files it wrote, for
  work that turns while it cuts. What it writes for a cut at a locked angle was not
  seen, and its pages did not load for reading.
- **The height of the axis**, the module's outer size, and whether the owner's module
  has a switch for homing A. The firmware says the first Carvera module has none.
- **What the community firmware and Controller do with the 4th axis** was read in their
  code on 2026-12-22 and is written in "Slice 6, as designed". Makera's own firmware and
  Controller were not read. Which surface of the module the Z probe touches is known
  only as a place in the config.
- **Fusion's tool orientation on one operation** was not read on a page.
- **Mastercam's and SolidCAM's names** are from memory or a product page.
- **How exact pins are**: no measured figure was found. 0.05 to 0.1 mm is a guess.
- **The time of the stock seen from a side** is worked out and not tried. The round view is
  timed natively, not in the page ([the turning plan](turning-plan.md#measured)).
- FreeCAD's wiki, DeskProto's and MeshCAM's manuals did not load; what is said of them is
  from forums and product pages.

## Left open, as the roadmap had it on 2026-12-27

**From "To decide"**

- **More than one setup.** Left for later by the owner's decision of 2026-11-29, which
  the owner took back on 2026-12-18 by asking for a plan:
  [design/setups-plan.md](setups-plan.md). In a job in brass each setup's check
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
  - **The 4th axis's defaults (2026-12-25)**:
    - The A axis's rate stays at 1800 degrees a minute. The community firmware allows
      about 2380. The owner's machine runs 2.3.1c (2026-12-25); whether that version
      allows as much was not checked.

**From "To build"**

The plan is [design/setups-plan.md](setups-plan.md), which holds the detail.

- **Slice 6, the 4th axis locked at any angle, on main: what is left.**
  Designed 2026-12-22, when the owner made it the priority, in the plan's "Slice 6, as designed", which begins with a brief for
  a builder; the choices of the design are made and are there, and the page's mockup is
  approved and kept as `design/mockups/slice6-axis.html`. The points found while building
  are open: under 'From "To decide"' in this part, and in the plan's "Open, for the owner".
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

**From "Further out"**

- **Slice 7 and part 8d** of [design/setups-plan.md](setups-plan.md), in that
  order by the owner's word of 2026-12-25: a drawing on a side, then carving all round.
  They come after slice 6 and parts 8b and 8c, which are in the roadmap under "Cutting while the bar turns". Both can be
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

## Sources

- Fusion 360: [stock from a setup before](https://help.autodesk.com/cloudhelp/ENU/Fusion-CAM/files/MFG-CONTINUE-REST-MACHINING.htm), [cannot verify stock](https://forums.autodesk.com/t5/fusion-manufacture/continue-rest-machining-cannot-verify-stock-that-was-tranfered/td-p/12883143), [an origin cut away](https://forums.autodesk.com/t5/fusion-manufacture-forum/can-quot-stock-box-point-quot-origin-be-made-to-update-relocate/m-p/12122749).
- Vectric: [two-sided machining](https://docs.vectric.com/docs/V9.0/Cut2DDesktop/ENU/Help/Interface/Two-Sided%20Machining.html), [rotary machining and wrapping](https://docs.vectric.com/docs/V11.0/Aspire/ENU/Help/form/rotary-machining-and-wrapping), [a blank that was not square](https://forum.onefinitycnc.com/t/vcarve-two-sided-project-problem/17811).
- MeshCAM and Carbide Create: [two zero points](https://community.carbide3d.com/t/double-sided-machining-solved/1067), [the flip frame](https://community.carbide3d.com/t/carbide-3d-flip-frame-for-2-sided-machining/563), [a two-sided tutorial](https://community.carbide3d.com/t/making-a-wrist-rest-from-an-stl-using-two-sided-machining/70764), [a ridge between the sides](https://community.carbide3d.com/t/major-issues-with-y-axis-and-double-sided-maching/3338).
- DeskProto: [rotary and indexed](https://www.deskproto.com/products/multiax-ed.php), [on the Carvera](https://www.deskproto.com/support-tips-tricks/dp-tips-makera-carvera.php).
- Kiri:Moto: [index and lathe](https://forum.grid.space/t/rotary-4th-axis-stl-rough-lathe-question/1239), [unwinding](https://forum.grid.space/t/lathe-milling-contiuous-indexing/2935).
- FreeCAD: [no simulation across jobs](https://forum.freecad.org/viewtopic.php?style=2&t=87049).
- Estlcam: [two sides by hand](https://forum.v1e.com/t/setting-up-for-double-sided-job-in-estlcam/22273).
- The machine: [the module](https://core-electronics.com.au/makera-carvera-air-4th-axis-module.html), [the firmware](https://github.com/Carvera-Community/Carvera_Community_Firmware), [the Controller](https://github.com/Carvera-Community/Carvera_Controller), [feed on a rotary move](https://carvera-community.gitbook.io/docs/firmware/features/rotary-a-feed-rate), [2.1.0c](https://carvera-community.gitbook.io/docs/updates/firmware-controller-2.1.0c), [G-codes](https://carvera-community.gitbook.io/docs/firmware/supported-commands/gcodes), [probing](https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes/probing), [the module's place](https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes/self-calibration), [safe travel and the tailstock](https://github.com/Carvera-Community/Carvera_Community_Firmware/issues/528), [Makera's machine files](https://github.com/MakeraInc/CarveraProfiles).
- Practice: [locating pins](https://community.carbide3d.com/t/improving-results-when-two-sided-machining-using-locating-pins/27012), [accurate two-sided milling](https://community.carbide3d.com/t/accurate-methods-to-two-sided-milling/81987), [tabs against a skin](https://woodweb.com/knowledge_base/Tabbing_Versus_OnionSkinning_for_Small_Parts.html), [Makera on multi-sided work](https://www.makera.com/blogs/article/tips-and-tricks-for-making-multi-sided-cnc-projects), [the 4th axis](https://www.cnccookbook.com/4-axis-cnc-in-2020-the-definitive-guide/), [when a tailstock is needed](https://www.haascnc.com/video/products/23zdj2W9iTY.html).
