# More than one setup: the plan

A part is often cut from more than one side: a plate turned over by hand, a bar turned by the
4th axis. Today a project is one setup, and the way round is one project per side, each
checked alone. In a job in brass each side's check was clean, and together they left a web
0.36 mm thick along both ends of a plate. This plan makes a turn of the material a step in
the list, carries the stock over it, and says what is left between the sides.

More than one setup was left out by the owner's decision of 2026-11-29
([3d-plan.md](3d-plan.md#later-more-than-one-setup), and the roadmap). The owner asked for
this plan on 2026-12-18, which takes that back.

Slices 1 to 3 are built, the page and the commands of an agent with them. Slice 5's core is
built, version 24 taken, its page not yet. The research behind it was shown to the owner on 2026-12-18 as a page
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

Later, for slice 8: a **round view**, one depth for each place along and round the axis. It
holds a cut made while the axis turns, as long as the tool points at the axis. This is
reasoning and is not tried.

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
- **Other sides have pages of their own** (an edge, a face of a bar), from slice 5. A
  part's shapes lie on them. Drawing on them, or bringing a drawing onto one, is slice 7:
  the owner's case is an engraving on one side of a bar.

## The check

- **Against the part, from each side**: a `ModelMap` for each view, each held against the
  stock as that side sees it. Cut into the part and material left are said for each side.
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
  lint beside it. An A on a cutting line is refused until slice 8.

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
- Slice 6 adds how the material is held (on the module), the bar's shape, and to the
  machine the height of the axis and where the chuck and the tailstock stand.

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
   Starts with the tries [below](#to-learn-on-the-machine); no file with an A is given out
   before them.
7. **A drawing on a side.** A page of a side other than the first can be drawn on, or a
   drawing brought onto it, and its shapes cut by any step that takes drawn shapes. *Done
   when* a line of writing is engraved on one side of a bar turned by the 4th axis.
8. **Carving all round with four axes.** A plan of its own when its time comes. It needs a
   fourth number in a move (the move list, the post, the reader, the simulation), the round
   view, and the part as a round map for the tool to follow, as stage 6 of the 3D plan
   follows it from above with a ball end mill. Chosen faces bound where the tool goes;
   material for the tailstock is a stretch at the bar's end no path enters. The firmware's
   `F` as the speed at the surface suits it.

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
| Check against the part | made | not made, said in words and as a fact (`notCheckedOn`, a side's `notChecked`) to the end of the list, for each side on an edge a step cut on |
| Left between two sides, what still joins | said, unless an edge has been cut before: then not said, in words and as a fact (`betweenUnsaid`: `cutOnEdge`) | not said, in words and as a fact (`endsOnEdge`) |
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

## To decide

1. **The approach**, a turn as a step. Recommended.
2. **A drawn shape after a turn** keeps its place in the material and is cut from the side
   now up. Recommended: it makes slice 1 of use before slice 3, and suits locator holes.
   The other way is to refuse drawn steps after a turn until slice 7.
3. **By hand, quarter turns only.** Recommended. Any angle is for the 4th axis.
4. **About X and about Y both**, from slice 1. Recommended, since the owner turns either
   way; MeshCAM allows one only, to leave less to get wrong. The header and the heading say
   the turn in words.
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
   measured would be the stronger one.

## To learn on the machine

Before slice 6 gives out a file:

- What the Controller does with a file that has an A: levelling, the origin, the Z probe,
  and where X0 then lies along the bar.
- Which way A turns, with a mark cut in scrap at 0° and at 90°.
- The height of the axis above the bed, and the Z left over the largest bar with the
  longest tool.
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

- **Everything of the machine** is read, not tried.
- **What Makera's own CAM writes for the 4th axis.** Its pages did not load for reading.
- **The height of the axis**, the module's outer size, and whether every module has a
  switch for homing A.
- **Fusion's tool orientation on one operation** was not read on a page.
- **Mastercam's and SolidCAM's names** are from memory or a product page.
- **How exact pins are**: no measured figure was found. 0.05 to 0.1 mm is a guess.
- **The time of the stock seen from a side**, and the round view, are worked out and not
  tried.
- FreeCAD's wiki, DeskProto's and MeshCAM's manuals did not load; what is said of them is
  from forums and product pages.

## Sources

- Fusion 360: [stock from a setup before](https://help.autodesk.com/cloudhelp/ENU/Fusion-CAM/files/MFG-CONTINUE-REST-MACHINING.htm), [cannot verify stock](https://forums.autodesk.com/t5/fusion-manufacture/continue-rest-machining-cannot-verify-stock-that-was-tranfered/td-p/12883143), [an origin cut away](https://forums.autodesk.com/t5/fusion-manufacture-forum/can-quot-stock-box-point-quot-origin-be-made-to-update-relocate/m-p/12122749).
- Vectric: [two-sided machining](https://docs.vectric.com/docs/V9.0/Cut2DDesktop/ENU/Help/Interface/Two-Sided%20Machining.html), [rotary machining and wrapping](https://docs.vectric.com/docs/V11.0/Aspire/ENU/Help/form/rotary-machining-and-wrapping), [a blank that was not square](https://forum.onefinitycnc.com/t/vcarve-two-sided-project-problem/17811).
- MeshCAM and Carbide Create: [two zero points](https://community.carbide3d.com/t/double-sided-machining-solved/1067), [the flip frame](https://community.carbide3d.com/t/carbide-3d-flip-frame-for-2-sided-machining/563), [a two-sided tutorial](https://community.carbide3d.com/t/making-a-wrist-rest-from-an-stl-using-two-sided-machining/70764), [a ridge between the sides](https://community.carbide3d.com/t/major-issues-with-y-axis-and-double-sided-maching/3338).
- DeskProto: [rotary and indexed](https://www.deskproto.com/products/multiax-ed.php), [on the Carvera](https://www.deskproto.com/support-tips-tricks/dp-tips-makera-carvera.php).
- Kiri:Moto: [index and lathe](https://forum.grid.space/t/rotary-4th-axis-stl-rough-lathe-question/1239), [unwinding](https://forum.grid.space/t/lathe-milling-contiuous-indexing/2935).
- FreeCAD: [no simulation across jobs](https://forum.freecad.org/viewtopic.php?style=2&t=87049).
- Estlcam: [two sides by hand](https://forum.v1e.com/t/setting-up-for-double-sided-job-in-estlcam/22273).
- The machine: [the module](https://core-electronics.com.au/makera-carvera-air-4th-axis-module.html), [the firmware](https://github.com/Carvera-Community/Carvera_Community_Firmware), [feed on a rotary move](https://carvera-community.gitbook.io/docs/firmware/features/rotary-a-feed-rate), [2.1.0c](https://carvera-community.gitbook.io/docs/updates/firmware-controller-2.1.0c), [G-codes](https://carvera-community.gitbook.io/docs/firmware/supported-commands/gcodes), [probing](https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes/probing), [the module's place](https://carvera-community.gitbook.io/docs/firmware/supported-commands/mcodes/self-calibration), [safe travel and the tailstock](https://github.com/Carvera-Community/Carvera_Community_Firmware/issues/528), [Makera's machine files](https://github.com/MakeraInc/CarveraProfiles).
- Practice: [locating pins](https://community.carbide3d.com/t/improving-results-when-two-sided-machining-using-locating-pins/27012), [accurate two-sided milling](https://community.carbide3d.com/t/accurate-methods-to-two-sided-milling/81987), [tabs against a skin](https://woodweb.com/knowledge_base/Tabbing_Versus_OnionSkinning_for_Small_Parts.html), [Makera on multi-sided work](https://www.makera.com/blogs/article/tips-and-tricks-for-making-multi-sided-cnc-projects), [the 4th axis](https://www.cnccookbook.com/4-axis-cnc-in-2020-the-definitive-guide/), [when a tailstock is needed](https://www.haascnc.com/video/products/23zdj2W9iTY.html).
