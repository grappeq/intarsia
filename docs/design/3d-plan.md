# 3D machining from a model: the plan

Plan of 2026-11-29 · 9 of 22 done

- [x] W001 The trial of the STEP reader (was stage 0) · 2026-11-29 · 1de43ea6
- [x] W002 STEP files come into the app, and parts are placed in the stock (was stage 1) · 2026-11-29 · 43515404
- [x] W003 Models kept in a folder and on a server (was stage 2) · 2026-11-29 · 8ba2bf5f
- [x] W004 A part's features become shapes with heights (was stage 3) · 2026-11-30 · d8f347e1
- [x] W005 The stock checked against the part (was stage 4) · 2026-12-02 · 5f77d2f0
- [x] W006 A pocket that clears down to the part (was stage 5) · 2026-12-13 · c492ff4d
- [x] W007 Ball end mills in the simulation, the tool list and the feeds (was stage 6) · 2026-12-13 · 077b4034
- [x] W008 Finishing to the model with a ball end mill (was stage 7) · 2026-12-26 · 55764ff2
- [x] W009 The holder kept off the material, and how far each bit must stick out (was stage 8) · 2026-12-12 · 5bf96604
- [ ] W010 Tries at the machine: a first part from STEP measured, and finishing's short moves · waits for the owner
- [ ] W011 A bull-nose end mill · later
- [ ] W012 A tapered ball end mill, put off by the owner · later
- [ ] W013 Adaptive clearing, a pocket pattern at a constant side load · later
- [ ] W014 Ideas: earlier steps' stock, a smaller ball where needed, climbing chamfers, steps offered, upright arcs, STL and pictures · later
- [ ] W015 More than one setup, in its own plan, [setups-plan.md](setups-plan.md) · building
- [ ] W016 A pocket held to slopes whose build does not end · to build
- [ ] W017 A pocket held to slopes, slow in very many levels · to build
- [ ] W018 A level's pieces, what is left · to build
- [ ] W019 Which parts a step's build wants · to build
- [ ] W020 Finishing to the model, what is left · to build
- [ ] W021 "Leave through holes out" · later
- [ ] W022 "Copy as a drawn shape" · later

What is to be built so that a part drawn in CAD can be cut from its STEP file, in what
order, and why in that order. Written 2026-11-29.

The fine list of every stage is the check-list at the end. What was
done and why goes into [plan.md](plan.md), as for the rest of the app. When every line of
a stage is ticked, the stage leaves [the roadmap](../roadmap.md).

When it was written nothing in it had been tried: the readers of STEP were judged from
their own pages and from published scores, and what is said of the app's code was read
from the code. Since then stage 0, the trial, has been done, and
[What the trial found](#what-the-trial-found) says what it showed. Times and sizes given
for work not yet done are estimates.

## What is agreed, and what is only proposed

Agreed with the owner on 2026-11-29:

- 3D machining comes before a 4th axis.
- The models are mostly CAD parts, sometimes more complex shapes, and there is always a
  STEP file.
- In the long run 3D offers pocketing, chamfering and contouring of the model's features,
  and perhaps adaptive clearing.
- More than one setup is out for now, and may come later.

Everything else here is proposed and not yet agreed: the approach, the reader, the order,
and each recommendation under [To decide](#to-decide). Four things are additions the
owner did not ask for:

- drilling the model's holes,
- the check against the model (stage 4),
- finishing a surface with a ball end mill (stages 6 and 7),
- tool reach (in stages 5 and 8).

## What it leaves out

- **More than one setup.** Cutting from both sides and an indexed 4th axis are the same
  problem: see [Later: more than one setup](#later-more-than-one-setup).
- **Wrapped work on a 4th axis, and carving round one.**
- Undercuts, constant-scallop passes, threads, writing STEP.
- STL and grayscale pictures as models. Both fit the approach and wait until one is wanted.

## The approach

### The model is something operations aim at

Every operation today is "these shapes, to this typed depth, with this pattern and these
tools". A model adds two things to that, and no operation is made again:

- **Shapes with heights, read from the model.** Its outline, the area at each flat
  height, its holes and its level edges become shapes in the drawing that carry their own
  heights.
- **"To the model" as a depth.** An operation cuts by levels inside its shapes until it
  reaches the model's surface plus an allowance, in place of one typed depth.

| In the model | Becomes |
|---|---|
| A flat face facing up | The area at its height: a pocket's shape, with its start and depth |
| The outline from above, and upright walls | Contour; through the stock with tabs, to cut the part free |
| An upright round hole that goes through, or ends in a point of a drill's angle | Drilling, where the tool list has a drill of its width |
| Any other upright hole | An area at its floor's height: a pocket or an inside contour, as today |
| A bevel on a level edge | Chamfer, where a V-bit has the bevel's angle; the width is read off |
| A rounded level edge | Chamfer with a corner-rounding bit, where a bit has the edge's radius |
| Floor fillets, drafted walls, free surfaces, and a bevel or rounding no bit fits | "To the model" by levels, then a ball end mill |
| What cannot be seen from above | Named as out of reach in this setup |

One operation is new: finishing to the model with a ball end mill, bounded by shapes like
the rest.

### A shape is the area at a height, not a face

A pocket today keeps the tool's edge inside its shape, and its start depth says that the
wood above is gone (`ops/clear.rs`, `centres` and `ClearParams.start`). A face of the
model is the wrong shape for that. Three cases show it:

- **A counterbore.** The outer floor is a ring. Cut as a ring it leaves the middle
  standing, and the inner hole then starts from a floor that was never cut. The shape
  needed is the whole disc.
- **A pocket open to the side.** A round tool kept inside the floor's face leaves wood of
  its radius in the corners at the open edge, on the part. The shape must run out past
  the open edge into the waste, by more than the tool's radius.
- **A floor with a fillet.** The flat face ends where the fillet begins. No flat-floored
  cut makes the fillet: the area at the fillet's top and the area at the floor leave a
  step where it is. Such a pocket is cut "to the model".

So the shape for a height is everything of the model at or below that height, inside the
walls that rise above it, and carried into the waste where no wall closes it. What rises
above the height inside it are its islands. A flat face under an overhang falls out of
its own accord.

It is worked out on the triangles: the outline from above of all that rises above the
height, taken away from the part's outline grown into the waste. The same serves the
levels of "to the model", and says what can be seen from above. It is built, as
`model.rs`, on the core's 2D shapes (`geom/boolean.rs`), and tried on parts made by hand:
half a million triangles take 0.09 s at one height in a native build, and as long in a
browser. It was then tried on the triangles of real STEP files: see
[What the trial found](#what-the-trial-found).

Not found as features of their own: a countersink is a chamfer on a hole's edge, and an
inner corner sharper than the tool keeps its wood, which the check shows and nothing
removes.

### One depth to a step

A pocket, a contour, a chamfer and a drilling each have one depth and one start for all
their shapes (`Task` in `project.rs`). A model has floors at many heights.

Proposed was that this stays: shapes of one height chosen together, the panel filling in
start and depth from them, and shapes that differ in height in steps of their own. So
features would have needed no new toolpaths.

The owner decided otherwise on 2026-11-29, in decisions 6 and 7 under
[To decide](#to-decide): a step on a model's shapes cuts each
shape from its own top to its own floor, as the model has them, and follows the model.
The steps are made by the user, as now. So features do need the toolpaths changed, to a
start and a depth for each shape, besides the areas, the heights on them and the panels.

### Where the part sits

- Z0 is the top of the stock, as now, and the stock is the drawing's page. A project that
  has only a model gets its page from the part's size and a margin.
- The part stands on the stock's bottom unless it is moved, so that a contour through the
  stock frees it at its true size. Wood above its top is faced off, with the facing that
  is there.
- A part thicker than the stock is refused. A part lifted off the stock's bottom is
  warned of: its underside is then a second setup.
- Which face is up is kept with the part's place in the project, not with the model, so
  that a second setup later adds to the file and moves nothing in it. The file does not
  say which it is: the part's thinnest side is offered, and the user chooses the side.

A way round until there is a second setup, not part of the plan: two projects of the same
STEP file, one per face up. Lining the sides up is the user's own work, with pins or an
edge, and each project's check names the other side's faces as out of reach.

### Reading STEP at the edge of the app

A reader of STEP runs in the web app, in a worker of its own that is loaded when a STEP
file is first imported. It is not part of the Rust core, and the core has no kernel when
it builds. That is chosen, and it has a price: exact sections, offsets in 3D and finer
triangles are not to be had at build time, only by reading the file again.

So the importer works out in advance all the core will need, and writes it as a part in a
format of the app's own:

- each face with its kind and numbers (plane, cylinder, cone, torus, other), and its
  triangles;
- each edge with its kind and numbers, and the faces it lies between;
- each hole's bottom: through, flat or a point;
- the units, and how fine the triangles are.

The STEP file is what is kept, so that it can be read again, more finely or by
another reader. The core is tested natively on parts in this format, whatever the reader
is written in.

**Which reader** was not settled when this was written; since then the owner has chosen
OpenCASCADE as occt-wasm, as [To decide](#to-decide) says. What it was chosen from: in a
comparison of STEP readers of 2026-11-22
([step-conformance](https://github.com/dan335/step-conformance)) three read all 28 shop
parts and all 76 parts of known shape:

| Reader | Shop parts | Parts of known shape | Freeform panel | Note |
|---|---|---|---|---|
| OpenCASCADE 7.8.1 | 28 of 28 | 76 of 76 | 1 of 4 | C++. LGPL-2.1. |
| ogeom 0.11.5 | 28 of 28 | 76 of 76 | 3 of 4 | Rust. See below. |
| solidcraft | 28 of 28 | 76 of 76 | 1 of 4 | Rust. MIT or Apache-2.0. A CAD program, not looked into. |
| truck, master | 23 of 28 | 68 of 76 | 0 of 4 | Rust. |
| brepkit | 20 of 28 | 30 of 76 | 0 of 4 | Rust. AGPL-3.0, or a licence that is bought. |

What the scores do and do not say:

- The shop parts are measured against OpenCASCADE's own mesh, so its 28 of 28 is given,
  and a reader that is right where it is wrong counts as wrong.
- A pass is a mesh that covers the file's faces and lies close to the true surface. The
  kinds of the faces, their numbers, and which faces meet at which edge are not scored.
  Those are what this plan needs, and the trial tests them.

The candidates:

- **OpenCASCADE** has years of use behind it, and the trial showed nothing against it.
  For the browser: [occt-wasm](https://github.com/andymai/occt-wasm), about
  4.5 MB to download and about 21 MB once unpacked, on OpenCASCADE 8.0.1, kept under one
  person's account; it needs Chrome or Edge 114, Safari 17.2 or Firefox 121. The older
  [opencascade.js](https://ocjs.org/docs/getting-started/file-size) appears not to be
  kept up, and its small build, 7.1 MB, has to be made to order.
- **[ogeom](https://docs.rs/ogeom/latest/ogeom/)** is written in Rust by one author and
  was first released on 2026-09-18. Only 0.11.5 is under MIT or Apache-2.0: the releases
  since are LGPL-2.1, as a derivative work of OpenCASCADE by its own account. So it does
  not spare the licence question, unless an old release is kept to.
- **solidcraft** is under MIT or Apache-2.0 and written in Rust. Whether its reader can
  be used apart from the program is not known.

### The model as a height map

A 3-axis machine cutting from above cannot make an overhang, so the model as the machine
can make it in one setup is one height per cell: the same form as the simulated stock
(`sim/mod.rs`, `HeightMap`).

It serves the check, and perhaps finishing. It does not give outlines: those come from
the triangles and the faces, as [above](#a-shape-is-the-area-at-a-height-not-a-face).

- **For the check** the map holds the model's height at each cell's centre, on the
  simulation's own grid: 0.13 to 0.18 mm on a board of usual size. The simulated stock is
  compared with the model moved a cell to every side, so that a wall that falls between
  two cells is not reported. The check is therefore for floors, surfaces and what was
  forgotten. Where a wall stands is given by its outline, not by the check.
- **For finishing**, if the map is used at all, it is another map: with a cell of its own
  set by the tolerance over the part and not by the size of the stock, and holding the
  highest point in each cell, since a map of centres can miss an edge between them and
  cut into it.

### Clearing to the model, level by level

"To the model" is cleared in levels. There is a level at every stepdown, and one at the
height of every flat face, or a floor between two levels keeps up to a stepdown of wood.

At a level, the area to clear is the area at that height, as for a shape. Such areas only
shrink going down, so each lies inside the one above. The allowance is left sideways by
drawing each area in by it, and downwards by stopping that much above each floor.

That nesting is what lets `centres` and `clear_centres` of `ops/clear.rs` be used one
level at a time, with the level above as the start. Their `start` says that the wood
above, where the tool runs, is gone already, and the ramp into a level needs the wood
along it cut down to the level above. Both hold when:

- each tool cuts its own levels from the top down;
- what earlier tools left is worked out level by level, not once for the full depth as
  `already` is today.

Stock that earlier steps have cut does no harm: more is gone, and the tool cuts air.
Adaptive clearing that goes to full depth first and then up through the levels does
break it, and needs its own way in.

Where it is broken, the simulation says so today, as a rapid move through the stock. That
is the test.

`clear_after` is tied to one depth and keeps the walls back for a pass of their own, so
the driver for levels stands beside it.

A pocket to the model has a start and a greatest depth, as the owner asked on
2026-11-29. The start is a pocket's start of today: the wood above it is gone already,
and the levels begin there. The greatest depth is where it stops though the model goes
deeper: no level lies below it. So a part can be cleared to the model in bands, one tool
down to a depth and a longer one below it, and never deeper than a bit reaches. Without
a greatest depth it goes down to the model everywhere.

### What finishes what

- **Flat floors and upright walls** are finished by the flat-floored operations and their
  wall pass, from exact outlines. On a CAD part that is most of it.
- **Sloped and curved faces** are roughed to the model with an allowance and finished
  with a ball end mill: in parallel passes where the surface is shallow, and in passes
  along the levels where it is steep, since parallel passes leave a steep wall rough.

### Reach

Small bits go deep in "to the model", and a 1 mm bit has a shank of 3.175 mm. A tool's
shank, shoulder and length are in the tool list already (`Tool`); only the holder is
not a tool's: it is the machine's. The simulation looks today for wood within the cutting width above
the flutes (`rubbed`), not for wood the wider shank meets. So the shank is checked from
stage 5 on. The holder and the machine's Z travel are checked since stage 8, as a range
each file gives for how far its bits must stick out (`stick_out.rs`).

## What the trial found

Stage 0, on 2026-11-29: the test part and five real parts of the owner's, read with
occt-wasm 5.18.6 and put through `model.rs`, under Node and then, the test part and two
of the real ones, in a browser. The scripts are in
[tools/step-trial](../../tools/step-trial/README.md); how it was done is in
[plan.md](plan.md).

- **The reader gives what the plan needs.** All six files read as valid bodies. Every
  face came with its kind and exact numbers, every edge with its curve, its numbers and
  the faces it lies between, and every triangle with its face. A file written in inches
  read back in millimetres, and a file of two bodies as two.
- **Which way is up has to be chosen.** A STEP file does not say, and the real parts lay
  along Y as often as along Z. Along the part's thinnest side is a good first guess for
  the axis, and right for all five; which of its two sides is up was the other one for
  two of them. Wrong side up, a blind hole is closed above and opens downward.
- **Three of the five real parts have faces that one setup does not reach**: faces that
  face down and lie above the bottom, with the better side up. The wallet back has
  recesses underneath, 282 mm². A knife scale's edge leans outwards, 125 mm², and the
  coin box's bottom edge is bevelled, 790 mm².
- **Upright is told from the triangles, not from a face's kind.** The edges of the knife
  scales are free surfaces, and they slope. A wall along a spline would be upright all
  the same.
- **Upright faces lean by the rounding of their numbers.** Seen from above their
  triangles are slivers a wall long and a micron wide. With the wallet back stood on its
  edge, 132 of them lay across one another and the merging of shapes did not finish in
  minutes. `model.rs` now leaves out what leans by less than a tenth of a millimetre to
  the metre.
- **Slivers.** Wherever a slope or a curved face meets a floor's height, a real part
  gave hair-thin areas, dozens at a height. `model.rs` now drops what is narrower than
  0.02 mm; no part made by hand had shown it.
- **A window through a part** bears on decision 8. The wallet back's window is 1394 of
  its 3075 mm². Counted as floor, the area at the height of the step round it is
  1436 mm², of which 41 are the step.
- **Ways through are areas at every height below the top.** So a feature is an area that
  holds a floor at its height, not any area found there.
- **Every blind hole in the real parts has a flat bottom.** By the table those are
  pockets or inside contours. Only the holes right through are drilled. Each hole's wall
  came as one face; a wall in two halves, as some programs write it, is put together by
  the script and was met in no file.
- **Of this reader**: the triangles are in single precision; a face's group of triangles
  is given as a start and a count of index entries, three to a triangle, where its
  pages say triangles; and it writes to the console when it writes STEP.
- **What it costs under Node**: 55 ms and 51 MB to start, 0.16 to 0.37 s to read a file
  of 35 to 380 KB, up to 0.24 s for its triangles, and 250 to 320 MB in all. The areas
  at one height take 0.2 to 51 ms on these parts; the slowest is the wallet back's top,
  253 faces with 78 rounded corners.
- **In a browser** the reader runs in a worker of its own and the core's areas come out
  the same, number for number. The reader starts in about 80 ms once the browser has its
  module, and in up to half a second the first time; it reads about as fast as under
  Node, in the 128 MB it starts with. The core's areas take one to two times what they
  take natively: 29 to 106 ms at a height of the wallet back, and 0.1 s at a height of
  the hill of 500,000 triangles.
- **The reader's module is a file of its own** when the page is built as the app is
  built, beside the app's code, and the built page runs. It is 20.4 MB as it is. No
  server sent it compressed in the trial; compressed by hand as a server would, it is
  6.5 MB with gzip and 4.4 MB with brotli at its widest window. The app's own build has
  none of it yet, since nothing in the app asks for it.
- **Not done**: any other reader.

## To decide

In the order the decisions are needed. A recommendation is given where there is one.
The first eight are decided; the rest are not.

1. **Which reader.** Decided by the owner on 2026-11-29: OpenCASCADE as occt-wasm. The
   trial found nothing against it, and tried no other.
2. **The licence of the reader.** Decided by the owner on 2026-11-29: the reader is used,
   as a file of its own. OpenCASCADE is LGPL-2.1 where this project is MIT, and what that
   asks is this:
   - The reader's module is a file beside the app's own, fetched when a STEP file is
     first imported, so that it can be replaced by another build. It is not written into
     the app's own code, and OpenCASCADE is not built into the core. A build names such
     a file after its contents; stage 1 gives it a name that stays, so that another
     build can take its place by name.
   - It is not in the repository: it is a dependency of the web app, named with its
     version and held to it by the lock file.
   - What is given out, the page and the server's image, carries a notice that names
     OpenCASCADE and occt-wasm, the LGPL's text, and where the source of that version is.
     The notice also names what comes with the reader under other licences: its own
     JavaScript, which is MIT or Apache-2.0, and comlink, which is Apache-2.0.
   - A change to the reader itself would be given out under the LGPL. None is planned.
3. **Where the model is kept.** Decided by the owner on 2026-11-29: in a store of models
   beside the projects, and a project written to a file carries its models inside it.
   - **The store** holds each model under a fingerprint of its contents: the STEP file's
     bytes as they are, with its name and size. It is written once, when the file is
     imported, and never changed; a STEP file that has changed is another model. The
     projects that use a model share it.
   - **A project holds the fingerprint and the part's place**, and so stays small. It is
     written out 300 ms after every change, sent whole with every call to the core, kept
     whole in each state for undo, and read whole by a server to list projects; a model
     inside it would be carried through all of that.
   - **What is worked out from a model**, its faces, edges and triangles, is not kept with
     the project either. It is made by the reader when the project is opened, and may be
     kept beside the model to save the making, where it can be thrown away at any time.
   - **In the browser** the store is a second one in the app's database, beside that of
     the projects, which holds bytes as they are.
   - **In a folder and on a server** a model is a file of its own, `models/<fingerprint>.step`,
     beside the projects, with no name: the part's name is in the project that places it.
     A project kept there has its models kept there, and the browser's store is then a copy,
     filled from the place when a model is wanted and not there.
   - **A model is removed** when a project is deleted for good and no other project uses
     it. Nothing is removed while a project is worked on, so undo finds its model.
   - **A project written to a file is one file, as now**, with a section added that holds
     its models' bytes. It is made to be passed on, as [formats.md](../formats.md) says
     of a project file, and several projects at once are a zip of such files.
   - **A file that is opened** has its models taken out, each checked against its
     fingerprint, and put in the store unless they are there. The project is kept
     without that section. So what is kept and what is written to a file are no longer
     the same text, as they are today: the one is the other with its models put in.
   - **A project whose model is not there** opens, says so, and asks for the STEP file;
     the fingerprint says whether it is the same one.
   - Not chosen: the STEP file's text inside the project. The owner's parts are 35 to
     380 KB as STEP, and for those it would have cost little and kept a project one text
     everywhere; it was set aside for a project that stays small whatever its model.
4. **How features lie in the drawing.** Decided by the owner on 2026-11-29: as shapes.
   What follows is how that was put to the owner when it was decided; the first point is
   the decision, and the rest is how it is meant to be built.
   - Features are written into the drawing as shapes, marked as the model's, on a layer
     of their own that is locked, and written anew by the app when the part is moved or
     its file changes. They are never changed by hand. So all that works on shapes works
     on them: choosing, layers, the agents' numbers and the pictures in the project list.
     An inlay is not among it: decided by the owner on 2026-11-30, an inlay is for drawn
     shapes, and an inlay step refuses a model's.
   - Each such shape carries a key that says which feature of which model it is. By it a
     shape is known again after a move, and by it this could be changed later to
     features that are not in the drawing, with a migration of the file.
   - A face that is curved or sloped in height is a shape too: its outline from above,
     marked as a surface, with the heights it runs between. The shape says where; an
     operation "to the model" takes its depth from the model. Agreed by the owner on
     2026-11-30: such faces are named on the part's card in stage 3 and written as shapes
     from stage 5, when something can cut them: see
     [Stage 3 in slices](#stage-3-in-slices).
   - How far an open area runs into the waste is fixed when its shape is written: one
     margin for the part, a little more than the widest end mill of the project, and the
     shapes are written anew when it changes. From stage 5 the core has the model while
     it builds, and an operation may take its area from it with its own tool's margin.
   - Not chosen: features made from the part whenever they are asked for, and not in the
     drawing. Nothing would be written twice, and everything that works on shapes would
     need a second way in.
5. **A model that changes.** Decided by the owner on 2026-11-29: features are matched,
   and what is not found is said. A STEP file exported again numbers its faces anew, so
   nothing can be kept by a face's number. When the file changes, new features are
   matched to the old by height and outline, and a step whose shapes are not found says
   that it lacks them, as a step without shapes does today. Never a cut from a stale
   number without a word.
6. **A step's depth: a number or a link.** Decided by the owner on 2026-11-29: a link. A
   step whose shapes are the model's is tied to the model: it cuts each shape from its
   top to its floor as the model has them, and follows the model when the part is moved,
   turned or its file changes. Recommended and not chosen: numbers filled in from the
   shapes, with a word when the model no longer matches them. What follows is how it is
   meant to be built, to be settled when stage 3 is planned in detail.
   - The step holds no start and no depth for such shapes. The panel shows the heights it
     will cut, and they are not typed over. What a number was for is given as an offset:
     so much left above the floors, so much past the bottom for a cut right through. What
     is left is for floors: a shape whose floor is the part's own bottom, its outline or a
     way right through it, goes down to that bottom, lifted or not.
   - A cut can then change without the step being touched. So a step tied to the model
     says when what it cuts has changed since it was last built, with the heights before
     and after, and files made before the change are stale, as after any change.
   - A step on drawn shapes keeps its numbers, as today.
   - The file says that a step is tied to the model, and an older app must refuse such a
     file and not cut a number: this is decision 9, which so comes with stage 3.
7. **One depth to a step, or a depth to each shape.** Decided by the owner on 2026-11-29:
   a depth to each shape. One step may hold floors at different heights, each cut from
   its own top to its own floor. Recommended and not chosen: one depth, with shapes of
   one height chosen together, as was proposed [above](#one-depth-to-a-step).
   - `Task` in `project.rs` has one start and one depth for all its shapes. Pocket,
     contour, chamfer and drilling each need a start and a depth to a shape: in the
     toolpaths, in the simulation, in the time, and in what the panel shows.
   - With decision 6 the heights come from the model, a pair to a shape. Whether a step
     on drawn shapes may have a depth to each shape too is not decided: models do not
     need it.
   - In which order a step cuts its shapes, by height or by place, is decided when it is
     built.
8. **A hole right through the part: floor or waste.** Decided by the owner on 2026-11-29:
   floor, and what is selected says how deep. A shape is the whole outline of a pocket as
   seen from above, with whatever is deeper inside it, and a step cuts it to its own
   depth and no deeper. What is deeper inside it is a shape of its own: selected too, it
   is cut to its own depth. So a counterbore selected alone is cleared as a whole disc,
   also over the hole, down to the counterbore's floor; with the hole selected too, the
   hole is cut right through.
   - A hole right through is no case of its own: a pocket inside a pocket is the same.
   - The same holds for the part's outline: it is the outer edge alone, and a window
     through the part is a shape of its own. Written with its windows as holes, a contour
     of the outline would cut each window that was not chosen, and cut it again, in air
     and with tabs that hold nothing, when it was. In one contour a window is cut out
     before the part round it is cut free.
   - A shape inside another starts from that one's floor. That holds when the one round
     it is cut first, in the same step or an earlier one; a step that would start in
     wood that is still there says so, by the simulation.
   - What it costs: over a wide window, a picture frame's or the wallet back's under
     [What the trial found](#what-the-trial-found), the step round it is cleared across
     the whole window down to the step's depth, wood that the window's own cut takes
     anyway.
   - Not chosen: waste, where an area runs into the hole by a margin only and a wide
     hole keeps a core standing; and floor with waste for a hole wider than some width,
     which was recommended. A step that leaves the holes right through out of its area
     and cuts the rim alone is W021 of this plan's list, to be built when a part
     asks for it.
   - The window's own cut frees the wood inside it whichever way was chosen, thinner by
     the step's depth here. A contour has tabs for that, and a pocket right through
     leaves nothing loose.
9. **How a step tied to the model is written, and how "to the model" is** (the first with
   stage 3, by decision 6). These are two things. A pocket's depth is a number today, and
   an older app must refuse a file that says a step takes its heights from the model and
   not cut the number, so the file's version is raised. Stage 1 raised it once, for the
   models; a step tied to the model raises it again, with stage 3.
   - What stage 3 needs is how a tied step is written. Proposed: `fromModel` on the four
     tasks, with version 6, to be agreed with slice 3.1 (see
     [Stage 3 in slices](#stage-3-in-slices)).
   - How the depth "to the model" of stage 5, clearing down to the model's surface, is
     written is decided with stage 5. The name `fromModel` leaves "to the model" free
     for it. Agreed on 2026-12-12 and built: `fromModel.toModel`, with version 18 (see
     [Stage 5 in slices](#stage-5-in-slices)).
10. **The kernel for finishing** (in stage 7): on the triangles, or on a height map of
    its own. For a ball, dropping it onto triangles is exact and a known method
    ([OpenCAMLib](https://github.com/aewallin/opencamlib)). Decided on 2026-12-26 by
    measurement: on the triangles (`finish/kernel.rs`). Measured on a hill, a dome and a
    wave of 100 by 100 mm, with balls of 1, 3 and 6 mm radius, on a computer busy with
    other builds, so the times are good only for holding one against the other:

    | | Triangles, 51,200 | Triangles, 500,000 | Map, cells of 0.1 mm | Map, cells of 0.02 mm |
    |---|---|---|---|---|
    | To build | under 0.1 s | 0.3 to 0.6 s | 0.3 to 2.5 s | 5 to 31 s |
    | Memory | 5 MB | 51 MB | 4 MB | 100 MB |
    | A million questions | 3 to 21 s | 9 to 102 s | 4 to 327 s | 59 to 5,300 s |
    | Too high by, at most | rounding, 1e-14 mm | rounding, 1e-14 mm | 0.04 mm on the hill, 0.28 on the wave, 1.8 at the dome's upright rim | 0.008, 0.06 and 0.45 mm |

    A map's error is as its cell, so one true to 0.01 mm on a steep face needs cells of a
    few thousandths. The map was asked cell by cell, with nothing to skip cells by: that
    would make it quicker and no truer. A million straight moves of 0.1 mm, each asked
    exactly over its whole length, took the triangles 7 to 214 s. The kernel asks with a
    ball a millionth of a millimetre larger than the one given, so as never to be too low.
11. **A bull-nose end mill**, the usual tool for a floor's fillet: a tool kind the app
    does not have. Not planned. To decide when floor fillets are cut.

## The order

Each stage leaves the app usable. Within a stage the lines of the checklist are in the
order to take them.

0. **A trial.** Real STEP files and a test part through the reader: faces, edges and
   triangles listed, and the areas at each height worked out and held against the part.
   Nothing is built on a reader before it, and of the trial itself only its scripts and
   what was learned are kept. Much of the risk of stages 1 and 3 is met here.
1. **STEP in.** The importer, the part's format, models kept in the browser, the part's
   place in the stock, the part in the 3D view, a project and its model as one file.
   Project file version 5. The largest stage before anything is cut.
2. **Models in every place.** In a folder and on a server, and synced.
3. **Features as shapes with heights.** From here a CAD part is cut with today's pocket,
   contour, drilling and chamfer.
4. **The check against the model.** What is left, what is cut into, and which faces no
   step reaches.
5. **Pocket to the model.** Clearing by levels down to the model plus an allowance,
   between a start and a greatest depth, with the shank checked.
6. **Ball and tapered-ball tools.** In the simulation, the tool list and the feeds. It
   can be done at any time before stage 7, and is half of what the roadmap's tapered
   ball-nose bits for deep V inlays need: the other half is an inlay that cuts with one.
7. **Finishing to the model.** A ball end mill in parallel passes and along levels.
8. **Holder and Z travel.**

What each is for:

- **Stages 0 to 4** are what CAD parts with flat floors and upright walls need. Stage 2
  can change places with stage 3 if models are first wanted in the browser only.
- **Stages 5 to 7** are for what flat-floored operations cannot make: drafted walls, floor
  fillets and the more complex shapes. They can wait, or be dropped, without harm to
  what is before them.

**Beside these, if it is wanted: adaptive clearing**, as a third pattern of a pocket next
to offset and raster. It does not depend on a model. In a pocket to the model it goes to
full depth first and then up through the levels, which is the one order that needs a way
in of its own.

## Stage 3 in slices

Proposed on 2026-11-29, and agreed by the owner on 2026-11-30 with what is said under
[Proposed, for the owner to agree](#proposed-for-the-owner-to-agree). It comes from a reading of the
code against decisions 4 to 8 under [To decide](#to-decide). What is said of how stage 3
is built is how those decisions are meant to be built; what waits for the owner is
gathered under [Proposed, for the owner to agree](#proposed-for-the-owner-to-agree).
Sizes are estimates of changed lines, with their tests.

### What the code says

- **The core never has a model when it builds.** `build_with` reads only the project, and
  a test holds that a placed part changes nothing in what is built. So a model's shapes
  and their heights lie in the project as data, which is decision 4. That changes only in
  stage 5.
- **Time and the simulation follow the moves.** `Stats` is worked out from the
  interpreted G-code, and the simulation runs on those segments; neither needs a depth to
  a shape. The timeline takes each step's built program onto the stock and assumes no
  depth. A rapid move through the stock is already reported (`sim/mod.rs`), which is the
  safety net decision 8 leans on. G-code comments carry no depths.
- **One depth is assumed in few places:**
  - `build_with`: the `(depth, thickness)` match, `through_stock`, and
    `regions = union(placed_regions(..))`, which merges shapes whatever their heights;
  - `Context.depth`, `Context.start` and the flute check in `Context::tool`;
  - `clear_after`: `cleared`, `already`, the finisher's tracks and `where_to` are for one
    area at one depth;
  - `plain_pocket`, `contour`, `chamfer` and `drill`, each with its own start, depth or
    through, and its errors, warnings, notes and `Gone`.
  - `clear_centres` already clears area by area, and `follow` part by part with nothing
    kept between parts. A depth per band is a loop round calls that exist.
- **The page's `ReadPart` has triangles only:** `triangles`, `size`, `bodies`, `starts`
  and counts of face kinds, with no data per face. Holes ending in a point, bevels and
  roundings need faces. Flat areas, the outline and holes right through do not.
- **Changes to the drawing are design snapshots.** `editDrawing` pushes the whole project
  for undo, and undo and redo restore `design` and keep the steps (`stepsAfterUndo`).
  Shapes in `design.regions` come back with undo of themselves.
- **A lock protects little.** A locked layer only stops picking in Edit (`pickable`).
  Agent commands (`shapes_move`, `shapes_rotate` and the like) ignore it, `removeLayer`
  deletes a layer's shapes, and the lock can be turned off.
- **Staleness is compared by identity:** `Output.project !== project`, and the Export
  tab's `made !== project`. Any write into the project after a build makes the files look
  out of date.
- **The relay needs no code for a command that takes a file:** a STEP file goes as bytes
  for any command marked `takesFile`. Only the snapshot `mcp/src/commands.json` changes.
- **The server checks a PUT with the core** (`project_from_file_json` in `api.rs`), so it
  follows the raised version by being built from the same repository.

### How it is built

**Where features are worked out, and what the reader hands on.**

- The reader's worker hands on the faces as they are, in the file's own axes, and judges
  nothing. The core does all the judging, after the part is placed. Every judgement
  depends on the placement (upright or not, facing up, a hole's bottom, a bevel's side),
  and `up` and `turn` change without the file being read again. The core is also tested
  natively on parts in the app's own format.
- Areas, the outline and holes right through come from the triangles in the core
  (`model.rs` as it is). Faces are needed only for holes ending in a point, bevels,
  roundings and what faces down.
- The reader adds `ReadPart.faces?: PartFace[]` (slice 3.5a): `kind` (plane, cylinder,
  cone, torus, sphere or other); `first` and `count`, the face's run of triangles, which
  `meshShape` faces are already; `reversed`; the surface's numbers `normal`, `axis`, `at`,
  `radius`, `semiAngle`, `minor` and `sweep` (radians); `area`; and `meets`, the indices
  of the faces it shares an edge with, found by edge `hashCode` as the trial did. Edge
  curves are not handed on.
- `PART_MADE` in `web/src/model/live.ts` goes from 2 to 3, so that parts kept without
  faces are read once more. The core worker's `given` (`web/src/core/worker.ts`) holds
  `{triangles, faces}` in place of a bare `Float32Array`, and `rangeOf` cuts the faces to
  a body too. [formats.md](../formats.md), "A model's part", gains a table of faces.
- Not chosen: judging in the worker, as the trial's `read-part.mjs` did, which would run
  again for every side up and cannot be tested natively; and edges with their curve
  numbers, which the neighbours and the triangles make needless.

**A model's shape in the drawing.** `DesignRegion.feature?: Feature`, in Rust and in
TypeScript:

| Field | Meaning |
|---|---|
| `model` | The `PlacedModel` id. |
| `key` | Which feature of the part it is, in the file's own axes: `{kind}@{x},{y},{z}` (0.01 mm) of the feature's reference point, the centroid of its outer ring at its floor, put back through the inverse of `place`; a hole or an edge adds its diameter, width or radius; a key already taken gets `#2`. So it survives a move, a turn, a lift and a re-export that grows the part on another side. |
| `kind` | `area`, `outline`, `hole`, `edge` or `surface`. |
| `top` | Height above the stock's bottom where its wood begins, the floor of the shape it lies in. Missing: the stock's surface. |
| `floor` | Height above the stock's bottom of the lowest a flat-floored cut may go without cutting into the model. For a hole ending in a point, the bottom of its cylinder. |
| `open` | An open area: how far it runs into the waste, the margin used. |
| `hole` | `{ diameter, end: through\|flat\|point, angle?, tip? }`. |
| `edge` | `{ side: outside\|inside, width, angle? \| radius?, along? }`, the angle in degrees off upright. `along: { from, to }`, of a bevel or a rounding along part of its rim only: the stretch of the shape's outer ring it runs along, placed as a tab is (edge index plus fraction), forward from `from` to `to`. Since project version 17. |
| `lost` | The feature is not in the model's present file. Such a shape is drawn dashed and cut by nothing. Missing: false. |

- Heights are measured from the stock's bottom, not as depths. A change of the stock's
  thickness then rewrites nothing, and the build turns heights into depths:
  `start = thickness - top`, `depth = thickness - floor`.
- **The part's layer.** `Layer.model?: u32`: one locked layer to a part, named after it,
  made and removed with the part. A model's shapes are guarded in three places, since the
  lock alone is not enough: `arrange.ts` leaves them out of every operation; `Layers.tsx`
  offers neither delete nor unlock for such a layer; and the agent's `shapes_*` commands
  refuse them in words ("shape 12 is the model's: it moves with its part").

Who writes the shapes, and when:

| Event | What happens | Undo |
|---|---|---|
| Part placed (`bring.ts`) | Features worked out for the placement before `change`, written in the same `editDrawing` | One step |
| Moved, turned, lifted (card, drag, `model_place`) | `withModel` carries the part's shapes by the same rigid motion, at once, without the core | One step |
| Another side up, another body | Features worked out through the core first, then one `editDrawing` | One step |
| The file changes (3.7) | Read, worked out, matched, then one `editDrawing` | One step |
| Part removed | Its shapes and its layer go in the same edit; steps lose those shapes, with the confirmation that deleting shapes gives today | One step |
| Undo and redo | The snapshot holds the shapes; nothing is worked out | None |
| Stock thickness, page size | Nothing; the depths follow by arithmetic | None |
| Trimming the board | Already shifts every region and every model together | As today |

- **A move carries the written shapes and does not work them out again.** Working them
  out again takes 0.03 to 0.1 s a flat height in a browser, so up to a second a move for a
  part with ten. A rigid carry gives the same shapes, and meets decision 4's "written
  anew when the part is moved". A turn or a lift carries them the same way.
- **Async writes do not fight the user's edits.** Such an update reads the project as it
  is when applied; drops its result if the part's fingerprint, body or `up` changed
  meanwhile, or the part is gone; carries the found shapes to the current placement if
  only `at`, `turn` or `lift` changed; replaces only regions whose `feature.model` is that
  part's id, so drawn shapes are never touched; and keeps region ids by key, so steps keep
  their shapes. The side and body controls are unavailable while the part cannot be read
  (its model missing), rather than leaving stale shapes.

**Areas for decision 8, and the limit at fillets.** `model.rs` is used as it is, the
trial's method: `areas_at(h, margin)` includes everything at or below `h` within the
walls, fills holes right through by `footprint()`, keeps islands as holes of the region,
carries open areas into the waste by the margin without crossing a wall, and drops
slivers. `features.rs` writes:

- One area for each flat height `h` of `flat_heights()` and each area of `areas_at(h)`
  that holds a floor at `h`, that is at least `FLOOR_AREA` of `floors_at(h)`, which is
  worked out once for a height. An area with no floor at its height, the opening of a
  deeper pocket or a way through, is skipped. Its `top` is the floor of the smallest
  written area at a higher flat height that holds a point of this area's floor.
- The area at the part's top height is the top area: the footprint plus the margin, open,
  with `top` missing.
- Each hole right through, from the holes of `outline()`, as an `area` with `floor` at the
  part's bottom (`lift`), `top` from the area it lies in and `hole.end = through`, filled
  in properly in 3.5b. 3.3a writes that `hole`, with its diameter, on every hole right
  through that is round: a tied drilling takes round holes only, a `hole` or an `area`
  with a `hole`, and the first part on the machine drills these. A way through has no floor at any height, which is why it never
  shows among the flat heights. Decision 8 holds: the counterbore's disc includes the hole.
- The outline: the outer edge of `outline()` alone, `floor` at the part's bottom. The ways
  through are shapes of their own (decision 8): what is chosen is cut, and nothing else.
  Its `top` is proposed as missing, the stock's surface: see (c) below.
- Rings thinned with `geom::simplify` to 0.002 mm, so that projects, sent whole with every
  core call and kept 50 times for undo, stay small. Largest area first in the drawing, so
  that inner shapes are drawn last and take the clicks.
- **A limit to name, not mend.** Where a floor meets a fillet or a drafted wall, the
  floor's area ends at the foot of the slope and its `top` is the next flat floor above.
  A pocket on it leaves the fillet's ring standing: safe, since nothing of the part is
  cut, but not the model. The plan's table sends the case to "to the model", which is
  stage 5. Saying in the build that "this area's walls are not upright" needs the model,
  and is for stage 4.

**A start and a depth for each shape, in the core.**

- `crates/inlay-core/src/heights.rs`: `shape_cuts(project, step) -> Result<Vec<ShapeCut>,
  Vec<String>>`, with `ShapeCut { shape, start, depth: Option<f64> /* None = through */,
  side: Option<Side>, width: Option<f64> }`. A step on drawn shapes gives every shape the
  task's own numbers. A step tied to the model gives `start = thickness - top - L` (0 where
  `top` is missing, and never above the surface), `depth = thickness - floor - leave`,
  through where `floor` is within 1e-6 of the stock's bottom (and `throughCut` goes past
  it as today), and `side` from the shape: `area` inside, `outline` outside, `edge.side`
  for an edge. `leave` is not taken off a floor that is the part's own bottom, lifted or
  not: the outline, and an area or a hole right through the part, go down to it. Left
  short of it, a hole through a lifted part would meet the part's bottom narrower than
  it is.
- `L` is the most wood that may be left on the floor the shape's top is on: the largest
  `leave` of this step and of every other tied step that holds a shape of the same part
  with that floor. The shape round it may be cut by another step with another `leave`,
  and a cut begun below wood that is there by less than the plunge clearance is fed
  straight down into it, unreported. Begun too high, it only cuts air. A chamfer leaves
  nothing above a floor and counts for none. So the panel, agents, `built` and the file
  have one number. A chamfer's own start is not raised, its bevel being anchored to its
  edge's top; it comes down to it from `L` higher, so as not to be fed fast into what
  another step left there.
- It refuses: a drawn shape in a tied step (mixed steps are refused at build and not at
  reading, since a project being changed passes through them); a lost shape; and a shape
  of a part that does not fit the stock (`model_checks` `TooHigh`).
- A shape with nothing to cut, one that `leave` leaves nothing of, the part's top in a
  stock as thick as the part, or a cut right through that begins at the stock's bottom,
  is not refused: it stays among the cuts with `nothingToCut`, why in words, for the
  panel. The build leaves it out with a warning that names it, and refuses the step only
  when nothing else is left to cut.
- `build/context.rs` groups the cuts into `Band { shapes, regions /* union within the band only */,
  start, depth, through, side, open }`, sorted by start, then by depth, through bands
  last. wasm gets `stepCuts(project_json, step_id)`.

Each place that assumes one depth, and how it changes:

| Place | Change |
|---|---|
| `build_with`: depth, thickness and through checks | Per band. The error text keeps today's wording, naming the shape for a tied step. |
| `union(placed_regions)` | Within each band. Drilling keeps its regions apart, as today. |
| `Context.depth` and `start` | `depth` is the deepest band's (messages); `start` the shallowest's. In a pocket each end mill is held to the deepest band it fits in, which is the deepest it cuts: a short tool that clears the shallow bands is not refused for a hole it does not fit in. One band is held as today. |
| `clear_after` (pocket and every inlay) | Tools outer, bands inner: `where_to` is worked out for every band first, then each tool is loaded once and clears band by band. `cleared` and `already` are kept per band, which is the plan's "what earlier tools left, worked out level by level". The finisher runs per band after all tools. "Too wide" and "nothing left" fire only when a tool has nothing in any band. One band gives exactly today's calls. |
| `plain_pocket` | `start >= depth` and `start >= thickness` per band. Through notes and the spoilboard line are said once, from the deepest band; `cuts_loose` uses the union of the through bands; the "mm² not cut" warning is summed; `Gone::over(offset(band, 0.2), band.start)` per band. |
| `contour` | Tracks per region with the band's side; `follow(...)` per band with its own `ProfileParams`, which gives the moves of one call over the same parts, since `follow` keeps nothing between parts. V-bit radius, reach and `tab_thickness` per band. "Shapes too close" stays global. `freed()` uses the rings of through bands only. `Gone` per band. `Cut.through` is the largest. |
| `chamfer` | Per shape: start, width (`edge.width`, or the task's for drawn shapes) and side. `edge_plan` once per distinct width; `follow_depths` per track with its start; the `bottom >= thickness` check per shape; `Gone::beside` and `Gone::over` per shape. The "Run this after the edge" line is said for the deepest, the layers note per width. |
| `drill` | `Hole` gains start, bottom and through. Flute reach, shank and shoulder checks per hole (the deepest decides); "the depth is measured to the drill's point" notes per distinct depth; `Gone` per hole. Two shapes with one centre are one hole, the deeper kept. |
| `chamfer_plan` (wasm `chamferPlan`, the panel's diagram) | For drawn chamfers only; a tied chamfer's panel shows each shape's facts. |
| `Built.stock.through` | The largest over the bands. |
| Simulation, time, timeline, `join`, G-code comments | Unchanged: they follow from the moves. |
| The step's own simulation (`Gone`) | Per band, so an inner band's start is taken as gone, but in a pocket only where no band before it in the step clears it, and with hairlines along a shared wall left out. The list's simulation still reports wood that is really there. |
| Depth fields, `StartDepthNote`, the Groove, Drill and Chamfer diagrams, `ToolSelect` reach, `missingFor`, `missingSettings` and `stepSettingsProblem` in `state/model.ts`, `describeStep`, patterns in `noteKinds.ts` | Slice 3.4a: hidden or per shape for tied steps; reach uses the deepest. |

- **The order within a step.** Each tool does all its bands from the top down; within a
  band, in the order of `union`'s output, as today. Bands go shallowest first, through
  bands last. That keeps the ramp's premise, wood along the run cut down to the band's
  start, wherever the shape round a band is in the same step: an inner band's tool
  footprint lies inside the same tool's reach in the band round it, or in a smaller
  tool's rest pass there.
- **Drawn shapes keep their bytes, and a test holds it.** Such a step is one band with
  the task's numbers and the union of its shapes, so every loop above runs today's calls
  in today's order. Slice 3.0 adds SHA-256 hashes of the G-code, warnings and notes of
  about twenty builds made by today's code, covering every operation and every inlay,
  since `clear_after` is shared by inlays. The project file changes only in
  `"formatVersion": 6`, every new field being skipped when absent.
- **Two more points for the build.** The build cuts an open model area's waste off at the
  stock's edge (only air is lost), since an open area that reaches past the stock would
  otherwise bring "Some of the shapes lie outside the stock" to every such step; about ten
  lines in 3.2a. For a tied step whose shapes start below the surface, a `before` line:
  "Run this after the wood above 2 mm is gone: its shapes start at the part's top."

**The file at version 6**, with a migration that changes nothing, as versions 4 and 5
were raised. It adds `Region.feature`, `Layer.model`, and on the Pocket, Contour, Chamfer
and Drill tasks `fromModel?: FromModel { leave: f64 /* 0..=10, skipped at 0 */, built:
BTreeMap<u32,[f64;2]> }`.

- The field is named `fromModel`. "To the model" stays free for stage 5's clearing to the
  model's surface, which is another thing: see decision 9.
- A step tied to the model keeps its typed `depth` and `startDepth` in the file, unused
  and shown nowhere while it is tied, and they come back if it is untied. This is the
  smallest change, since Pocket's `depth` is required in Rust and TypeScript everywhere;
  decision 6 holds as the owner sees it, in that a tied step shows no depth to type.
- The format is settled whole in 3.1, with `lost`, `built`, `hole` and `edge`, so that no
  later slice changes it, and `fromModel.openEdges` for (a) below. Validation, when a file
  is read: `top` is at least `floor`; numbers are finite and within 100000 mm; widths and
  diameters are above 0; an edge's angle is between 0 and 90 degrees and its side is not
  `on`; `hole`, `edge` and `open` only on the kinds they belong to; a model's shape is no
  open line; `fromModel` only on the four tasks, with `leave` from 0 to 10 and `built`
  from 0 down. How a shape stands to its part, its layer and the drawing is not checked
  there (a `feature.model` or `Layer.model` naming no part, two layers for one part, a
  shape on the wrong layer, a scaled or mirrored drawing), since validation runs on every
  core call and every save, and a rule the page's own edits can break would lock the
  project. `heights::refusals` refuses at build what of it would cut wrongly: a shape of a
  part no longer in the drawing, and a model's shape in a drawing that is scaled or
  mirrored, which `placed_regions` would scale.
- An older app refuses the file ("format 6; this version reads up to 5"), and an older
  tab sees a v6 project in its list and cannot open it. The server validates a PUT with
  the core it was built with, so a server older than the page answers 400 and the page
  shows a save error: one line in [server.md](../server.md). The relay needs only the
  regenerated `mcp/src/commands.json`. `write_fixtures` gains
  `project-v6-model-shapes.json`.

**Matching when the file changes** (slice 3.7).

- A new version is brought by "New version of the file..." on the card and by the agent's
  `model_replace`. The new `at` keeps the file's origin where it was in the stock:
  `at' = at + R(turn)(low' - low) + corner' - corner`, so that unchanged features lie
  where they lay. `lift`, `up`, `turn` and `body` stay: a part that grew at its bottom
  still stands on what it stood on, and its features rise by what it grew. Built as
  `PlacedModel::refitted(&old_triangles, &new_triangles)`, wasm `modelRefitted(placed_json,
  old_triangles, new_triangles)`, which answers the placed model with `at` and `size` put
  right.
- Features are worked out, then matched in `crates/inlay-core/src/matching.rs`, which has
  the polygon booleans that the page lacks: by exact key first, the key without the
  `#2` that follows the shapes' order, where one old shape and one new have that bare key
  and are of one sort (kind, and for an edge its side and bevel or rounding); then, of the same sort, by overlap of outlines (intersection over union
  at least 0.8, one to one, greedy by best, the nearest floor breaking ties); holes (any
  shape with a hole's numbers) by centre within max(0.5 mm, r/2) and a radius within 10%,
  the nearest first; edges only to edges of their side and of bevel or rounding alike, by
  overlap. Every limit is given a thousandth on the generous side (of a millimetre, of a
  share), so that a shape at a limit is the same however the part is turned. wasm
  `matchFeatures(old_json, new_json)` answers an array as long as the old, of an index or
  null.
- What "enough" lets through: a pocket `L` long moved along its length by up to `L / 9`
  (10 mm for one 90 long), and as much across its width by its width; a square moved
  corner-wise by about a seventeenth of its side; a pocket made a tenth wider, or deeper.
  Two pockets of one outline that change places are matched by place, each to the depth
  found there now. A pocket split in two is neither half. A hole 20 mm wide made 21 mm is
  the same hole, and the drilling says at build that its drill no longer fits ("is a hole
  wider than ... it comes out 20 mm wide", or that a wider drill would cut into the part);
  one 6 mm made 7 mm is lost. A grid moved by one pitch is matched by place, its first
  lost and its last new.
- A matched feature keeps its region id, so a pocket deepened in CAD is still the step's
  shape, now cut deeper, and 3.8 says so. An unmatched old feature that a step uses is
  kept where it was with `lost: true`; one no step uses is dropped.
- A step that lost shapes is refused at build: "2 of its shapes are not in the model's new
  file (shapes 14 and 15): take them out, or choose others." Its row says "lost", with a
  "Take out lost shapes" button; lost shapes nobody uses are swept at the part's next
  rewrite.

**"Changed since it was last generated", and the identity trap** (slice 3.8).

- For a tied step the project records `fromModel.built = { shapeId: [start, depth] }`.
  Where the present cuts differ, the panel says so per row ("was 5"), and agents get
  `changedSinceBuilt`.
- `built` is recorded whenever the step is generated, as the owner decided: see (b)
  below. That Generate says once what it found changed, among its notes: "Since it was
  last generated: shape 13 is cut 6 mm deep, was 5; shape 9 starts 1 mm deeper." After
  it the rows say nothing. A preview does not count.
- As built in the core: `heights::was` gives what `built` held of a cut where it differs
  from the cut's `recorded()` by more than a thousandth, or where the shape has nothing to
  cut now; nothing for a shape `built` does not know or a cut of no depth of its own.
  wasm `stepCuts` gives each cut its `recorded` (null for nothing to cut) and that `was`.
  `heights::since_built` words the note; a build of a tied step adds it to its notes and
  writes nothing. Each shape once, in the step's order, a changed start and depth in one
  clause; of more than five, four named and "and N more". A cut through now is said with
  what it was ("now goes right through, was 16 mm deep"), since `built` keeps a cut
  through as the stock's thickness then, which a changed stock makes look blind.
- `fromModel.builtStock` keeps the stock's thickness `built` was taken in, written with
  it by the page: an old cut went through where its end is within a thousandth of it, a
  cut through then and now has changed only where its start has, and a changed thickness
  is said first and once ("the stock is 20 mm thick, was 18"). A `built` without it is
  taken as of the stock's thickness now. `stepCuts` adds `wasThrough: true` to a `was`
  that went through. Neither field is in what a step is kept by (`FromModel::as_cut`): the
  stock through the list, the builds and plugs kept, and the kept previews, so a Generate
  works nothing out again.
- A chamfer's `recorded` and `was` are its edge's own top and foot, mm below the surface.
- Known and left: a shape that had nothing to cut when the step was last generated and
  has a cut now is not said, as it is not in `built`, as a shape added since is not.
- **The trap.** Writing `built` changes the project, which would make
  `Output.project !== project` and the Export tab's `made !== project` mark fresh files
  stale. So recording is one reducer action, `recordBuilt`, which updates the step and, in
  the same state, repoints `output.project` and `timeline.project` where they were
  identical to the project before.
- Not chosen: keeping `built` in the browser's store, which would not follow the project
  to a folder, a server or another computer, where the files may be made.

**Holes, edges, and what cannot be seen** (slices 3.5b and 3.6, from faces after placing).

- **Holes.** Every face is first held against its own triangles (a plane's in one plane
  square to its normal, a cylinder's at its radius from its axis, a cone's and a sphere's
  on them, within 0.01 mm); one that disagrees, or lacks a number its kind needs, is set
  aside and named once for the part. Candidates are upright cylinders, grouped by centre
  and radius, split into pieces one above the other without a gap, each going 360
  degrees (by their sweeps, and by no gap round the axis wider than 45 degrees in their
  triangles); the z range and the circle are measured on their triangles. Hollow is read
  from the triangles, at five heights, by whether points just inside and just outside the
  wall lie in the part's solid; `reversed` (true of a hole's wall) is held against that,
  and where it says otherwise the triangles are believed and it is named. A hollow
  cylinder at an angle to upright is named once for its axis. The bottom is read in this
  order: not reached (anything of the part over its rim: opens downward, closed inside or
  covered in part, named once for an axis); through (the bottom is the part's bottom);
  point (a cone goes on from it, beginning at the hole's radius, narrowing downward and
  coming to a tip on its axis, each on the cone's triangles: the angle is twice the
  cone's semi-angle, or its triangles' where the face has none; a tip on the part's
  bottom is named); flat (the part's material just under it all round); otherwise open,
  which is through where the triangles' way through the part is its circle (a chamfered
  or rounded exit, a recess open underneath, a plate on feet) and its bottom not given,
  named, where it is not.
- A last guard holds every shape against the checks the project's file makes of a
  feature; one that fails is left out and named.
- The part's triangles are sorted once into a grid of squares seen from above, so that a
  point is held against the triangles over its square alone; the faces' numbers and how
  far round they go are looked at before the solid is asked. 400 holes in 200,000
  triangles take some 66 ms in a release build, 2,000 fillet faces 3 ms.
- What is found and is no shape reaches the page as sentences for the part's card,
  through `modelFeaturesNoted`, which gives `{shapes, notes}`; `modelFeatures` gives the
  shapes alone, as before. Faces that do not fit the triangles (runs that miss or overlap
  a triangle, a number that is none, a `meets` out of range) are left aside and named,
  and the holes are those of the triangles. `[]` is no faces. Of one body, `first` counts
  from its first triangle and `meets` from its first face.
- Through and flat holes give their `hole` to the area that matches the circle (centroid
  within 0.05 mm, area within 2%). A hole ending in a point has no flat floor and is a
  shape of kind `hole`: a circle, `floor` at the bottom of its cylinder and `tip` at the
  point.
- A tied drilling takes through holes (through), holes ending in a point (the depth of the
  point less `leave`) and flat holes (an end mill plunged; a drill gets "a drill leaves a
  point in this flat-bottomed hole"). Words are per shape and short: "Ø 6.0: no drill of
  6.0 mm in your list", "point 118°, the drill's is 135°: full width ends 0.3 mm higher".
  A pocket or contour on the same shapes clears them as areas, as the table above says.
- **Edges** (`crates/inlay-core/src/edges.rs`). Which way a face looks is read from the
  part's solid, once for a face, just off its largest triangles. An edge is a sloped plane
  looking up, a cone with an upright axis looking up (a bevel, its angle off upright that
  of its slope, the cone's semi-angle), or a convex cylinder with a level axis, torus with
  an upright axis or sphere (a rounding, a quarter round, its height its radius). Its top
  meets the part's top at a level line, the part just under it and nothing over it, and
  its foot meets a wall that goes down: just below its foot, beside it, is air, which a
  draft down to a pocket's floor does not have; a fillet at the foot of a wall is concave.
  They are grouped by top, foot and angle or radius, and their union seen from above is a
  band. Only a band that is a whole ring (one outer ring, one hole) and of the width its
  top, foot and angle give is a chamfer shape: for an outside edge the region is the
  band's outer ring filled, for an inside edge its hole filled, the side being where its
  faces look; `width` is the band's width, `top` the height of the top face where the
  sharp corner would be, `floor` the foot. The key adds `/w` and the width, or `/r` and
  the radius. A bevel steeper than 10 degrees off upright is a wall with draft and no
  edge: it would need a V-bit under 20 degrees. A band round no hole, or round one of next
  to nothing, that covers its own face's axis is a dome or a cone to a point: a curved
  face, not an edge in part. Which side a band's faces look is told by a distance from
  its hole that is less than nothing inside it, so that faces beside the hole of a finely
  meshed rounding do not vote against it.
- A band that is no whole ring but one even strip is an edge along part of its rim: its
  foot one line with two ends, the band as wide as its top, foot and angle or radius give
  along it, its top meeting the part's top. Its region is the rim filled where the sharp
  corner would be (the part's level faces at its top and every band with that top, in one
  union): along the strip the foot, beyond it the rim as the part has it. The ring of that
  union the foot lies on is its outline, the outer one for an outside edge, a hole for an
  inside one, and `edge.along` the stretch of it the foot runs along, placed on the ring
  as the shape is written. Two bevels on one rim are two shapes of one ring. Its key is
  taken from its band, so two on one rim have keys of their own. A tied chamfer cuts it
  along its stretch alone: each track is today's offset of the ring, cut to the stretch,
  run from one end to the other and lifted. Past an end where the part goes on, the bit
  stops short so as not to cut it, and says what it leaves ("1.2 mm² of the bevel of
  shape 12 is left at its ends, ..."); where it cannot run anywhere along it so, the step
  is refused. The check against the part judges it by its band beside the stretch, and a
  bevel typed wider asks for that band alone. Only a chamfer cuts it. A band that is
  neither a whole ring nor one even strip is still named on the part's card ("A bevel or
  rounding along part of an edge that is not one even strip: 2, not cut by a chamfer."):
  see (e) below.
- A tied chamfer refuses each shape whose angle is more than 0.5 degrees from its V-bit's
  half-angle, or whose radius is more than 0.05 mm from its bit's corner radius. The
  floor beside an edge is read a hundredth beside where the tip runs, so that a bit whose
  axis runs on the edge itself, a corner-rounding bit without a tip, reads the wall going
  down and not the part's top; a hole ending in a point is air down to its cylinder's
  bottom there, as an area is. The bit's profile is held against everything of the part
  within its reach round every place along every track, by the floor of the smallest area
  of the part there, the edge's own band aside: what stands higher than the edge's top on
  its wood side, an island of the area its top is the floor of or what lies beyond it, is
  refused with a width of bit that passes. What a round bit leaves of the edge in the
  corners it cannot reach into, held against the model's mitred edge, is said ("3.5 mm²
  of the bevel of shape 103 is left in its corners, up to 0.36 mm of wood: a round bit
  does not reach into a corner."), for a tied chamfer only. The panel
  words it per shape: "45° bevel, 1.5 wide: no V-bit of 90°", "rounded r 3: no
  corner-rounding bit of 3 mm".
- **What cannot be seen from above:** faces looking down (which way read from the solid,
  as for edges) that lie above the part's bottom, and faces looking up whose triangle
  centroids lie under something of the part higher. The card says the total ("Not reached
  from above: 790 mm² of faces that look down or lie under what is higher."), and
  `modelFeaturesNoted` gives it as `unreached`, mm², for agents.
- **Sloped or curved:** a face of none of these, of no hole, neither upright nor level,
  counted ("Sloped or curved: 12 faces, cut to the model later."; since slice 5.8 the
  card says "Sloped or curved: 12 faces, as 3 shapes a pocket down to the part can be held to.").
- Each of these three kinds of note is said once for a part. On the 400-hole part of
  200,000 triangles, with a countersink round 200 of them, edges and what is not seen take
  some 110 ms in a release build.
- Sloped and curved surfaces: see (d) below.

**The panel.** For a tied pocket, contour, chamfer or drilling, "The cut" shows:

- one line, `Heights from "bracket.step".`, and a compact table of a row to a shape,
  `Shape · From · To`, in mm below the surface, with "through" where through, "was 5"
  where changed since the step was last generated and "lost" where lost. A chamfer's row reads
  "1.5 × 45°" or "r 3", with the fit word; a drilling's "Ø 6, through" or "Ø 3, point
  118°";
- `Leave above the floors [0] mm` for pocket, contour and drilling;
- no Depth or Start fields, and no side picture for a contour or chamfer, since the shapes
  say it; the tabs stay; the diagrams show the deepest shape or are hidden.
- The rows come from the core through the wasm `stepCuts`, as `useChamferPlan` does
  today. A step on drawn shapes is unchanged.
- **How a step becomes tied**, in `clickRegion`: a model's shape chosen into a pocket,
  contour, chamfer or drilling with no shapes sets `fromModel: {}`. A drawn shape into a
  tied step, or a model's shape into a step on drawn shapes, is refused with "Model shapes
  and drawn shapes: not in one operation". An untied step that holds only model shapes
  shows "Take the heights from the model" as a button. The step list's description reads
  "heights from the model".

**Agents.**

- `project_get`: a model's shape in `shapes[]` adds `model`, `kind`, `from` and `to` (mm
  below the surface, or `"through"`, since agents set steps in depths), `open`, `hole`,
  `edge` and `lost`; `models[]` adds `shapes` and, from 3.6, `unreached`; `steps[]` adds
  `fromModel`, `cuts` (`[{shape, from, to}]`, from `stepCuts`) and, from 3.8,
  `changedSinceBuilt`.
- `step_add` with a model's shape ids ties the step and refuses mixed shapes;
  `step_update` sets `fromModel.leave`; `step_settings` documents `fromModel`; the depth
  checks of `missingSettings` and `stepSettingsProblem` are skipped for tied steps.
- `model_place`: a change of side or body waits for the shapes to be written anew, and
  answers with what was found and what was lost. `model_remove` says which steps lost
  shapes. `model_replace` (3.7) is new and `takesFile`. `shapes_*` refuse a model's shapes.
- `mcp/src/commands.json` is regenerated, and `docs/agent-brief.md` follows.

### The slices

**3.0 G-code held as it is** (about 250 lines; beside 3.1).

- After it: a test proves that files made from drawn shapes do not change in stage 3.
- Changes: tests in `crates/inlay-core/src/build/tests/`, and new
  `crates/inlay-core/tests/fixtures/gcode-hashes.json`. A `golden_builds()` of about 20
  projects: pocket with offset and raster, one and two tools, a start depth, as deep as
  the stock; contour outside with tabs through, inside with a depth and a start, on an
  open line, a V-bit groove; chamfer with a V-bit outside and with a corner-rounding bit
  inside from a start; drilling with a drill through and with an end mill blind with a
  start and a wait; a facing; a V-carve pocket and plug; flat pocket and insert, loose and
  on a backer; one combined file.
- Tests: `the_files_of_drawn_shapes_are_as_they_were` compares `model::fingerprint` of
  `gcode + warnings + notes + before` with the hashes, which an ignored
  `write_gcode_hashes` writes from today's code (hashes, not `.nc` files, keep the
  repository small). Nothing in a browser. No risk, and it is committed before 3.2a
  touches anything.

**3.1 The model's shapes in the file, version 6, and a cut for each shape** (about 800
lines; first, with 3.0 beside it).

- After it: a project can hold a model's shapes with their heights, and steps that take
  their heights from the model; an older app refuses such a file. Nothing writes them
  yet: a hand-made v6 file opens and shows the shapes.
- Changes: `project.rs` (`Feature`, `FeatureKind`, `HoleShape`, `HoleEnd`, `EdgeShape`,
  `FromModel`; `DesignRegion.feature`; `Layer.model`; `from_model` on four tasks;
  `PROJECT_FORMAT_VERSION = 6`; the migration `model_shapes`; validation;
  `sample_with_model_shapes()` and its fixture); new `heights.rs` (`ShapeCut`,
  `shape_cuts`); `lib.rs`; wasm `stepCuts`; `web/src/core/types.ts`, `protocol.ts`,
  `worker.ts`; [formats.md](../formats.md) (Region, Layer, the four tasks, the version
  history).
- Tests: `cargo test` for the round trip, v5 read as v6, v7 refused, each validation, and
  `shape_cuts` for drawn steps, tied steps (heights to depths, `top` missing, through at
  the bottom, `leave`, a lifted part not through) and each refusal; the server's tests
  still pass. vitest: the types compile and `normaliseDesign` leaves a model's shapes
  alone.
- Browser: open the v6 fixture, save, reload. It fixes the interface for 3.2 and 3.3:
  `Feature`, `FromModel` and `shape_cuts`.

**3.2a Pocket and contour take a start and a depth for each shape** (about 1200 lines;
beside 3.3a; after 3.0 and 3.1).

- After it: in the core, a pocket or contour tied to the model cuts each shape from its
  top to its floor, nested shapes after the one round them, and the outline through with
  tabs; drawn steps are byte for byte as before.
- Changes: `build/context.rs`: `Band` and `bands()`, `Context.bands`; `clear_after` becomes tools
  outer and bands inner (`clear_in_order`, and the inlay callers pass one band built from
  `ctx.start` and `ctx.depth`); `plain_pocket` and `contour` per band with the side per
  band; `Gone` per band; messages gathered; the open waste cut off at the stock's edge;
  the `before` line. `ops/profile.rs` is unchanged, `follow` being called per band. Until
  this slice, `build_with` refuses every step tied to the model, so that none is cut to
  its typed depths, and says what `heights::refusals` says of every step; this slice
  takes `heights::shape_cuts` in its place for pocket and contour (chamfer and drilling
  stay refused until 3.2b).
- Tests, `cargo test`: 3.0's hashes unchanged; on hand-made model shapes, a counterbore
  disc and a hole right through in one pocket (the hole cut through from the
  counterbore's floor, no rapid move through the stock in the simulation); the
  counterbore alone (a whole disc to its floor); two pockets of different depths with
  two end mills (rest work per band, one tool change each); a contour of the outline
  through with tabs and an inner area cut at its own depth; a tied pocket after a facing
  (no problem in the timeline) and without it (a problem); time and line counts positive
  and growing with the bands.
- Browser: hand-edit a project with tied steps, Generate, look at the 3D view and the
  list step by step.
- Risk: the `clear_after` refactor is the hardest piece of stage 3. The finisher's
  `loaded` and numbering, `seeded` and the warning conditions must come out identical; the
  hashes are the guard.

**3.2b Drilling and chamfer take a start and a depth for each shape** (about 900 lines;
beside 3.3b; after 3.2a).

- After it: in the core, a tied drilling drills each hole to its own depth from its own
  start (through, to a point, or flat with an end mill), and a tied chamfer shapes each
  edge from its own height, width and side, refusing shapes its bit does not fit.
- Changes: `build/drill.rs`: `Hole` with start, bottom and through and the checks per hole;
  `chamfer` per shape with `edge_plan` per width; the checks of angle and radius against
  the bit; `Gone` per shape.
- Tests, `cargo test`: hashes unchanged; a hole right through in a counterbore starting at
  its floor; a hole ending in a point gets the depth of the point less `leave`; a flat
  hole with a drill gets the warning; two edges at different heights and widths in one
  chamfer; a shape of the wrong angle refused in words; a rounding's radius check.
- This slice is the core, 3.3b is web.

**3.3a The core finds areas, the outline and holes right through** (about 850 lines;
beside 3.2a; after 3.1).

- After it: the core gives a placed part's shapes with heights and keys: the areas at each
  flat height with what is deeper inside them, islands, open areas carried into the
  waste, holes right through, the outline. A round hole right through carries `hole`
  (`end: through`, its diameter), which a tied drilling needs to take it.
- Changes: new `features.rs` with `pub struct Found { region: Region, feature: Feature }`
  and `pub fn features(triangles: &[Triangle], placed: &PlacedModel, margin: f64) ->
  Vec<Found>` (setting `feature.model = placed.id`); keys through a new
  `PlacedModel::unplace(point, low)` (`model.rs`, `project.rs`); wasm
  `modelFeatures(triangles, placed_json, margin)`; in the page
  `CoreApi.modelFeatures(fingerprint, placed, range, margin, triangles?)` through
  `withGiven` (`web/src/core/protocol.ts`, `worker.ts`). `ModelAreas` stays for the trial
  page.
- Tests, `cargo test` on `model.rs`'s fixtures: `counterbore(true)` (the disc at 7 with
  `top` at the part's top, the hole with `floor` at the part's bottom and `top` at 7);
  `counterbore(false)` (the hole as an area at 2); `pocket_with_island` (the island kept as
  a hole); `rebate` (open, `open = margin`); `undercut` (the floor under the shelf is
  none); `pocket_with_fillet` (the floor area at 6 with `top` at 10); two bodies; keys
  unchanged by `at`, `turn` and `lift` and changed by `up`; an ignored timing test on
  `hill` and on parts of the owner's, natively. A wasm test that features reach the page.
- Browser: time it on the trial page with the test part.

**3.3b The page writes a part's shapes and carries them** (about 1300 lines; after 3.3a;
beside 3.2b and 3.4a).

- After it: a placed part shows its shapes on a locked layer of its own; they follow it
  when it is moved, turned or lifted, are written anew for another side or body, and go
  with it when it is taken away. Undo and redo take them back and forth. Neither the user
  nor an agent can edit them by hand.
- Changes: new `web/src/model/features.ts` (`withFeatures(design, modelId, found, steps)`:
  the layer made, ids kept by key, new ids above the largest, order kept;
  `carried(design, before, after)`: rotation about the box, translation, z plus the change
  of lift on `top`, `floor` and `tip`; `featureMargin(tools)`; `isModelShape(r)`);
  `place.ts` (`withModel` carries, `withoutModel` drops shapes and layer); an async
  `rewriteFeatures(app, modelId, change)` in `live.ts`, used by `bring.ts`, `partFile.ts` (was `ModelsPanel`)
  (side up, body, "Write the shapes anew") and `model_place`; the guards in `arrange.ts`,
  `Layers.tsx`, `state/layers.ts` and `agent/commands.ts` (`model_place`, `model_remove`
  and the `shapes_*` refusals only); `DesignCanvas.tsx` for order and labels ("Shape 13,
  on bracket.step, floor 4 mm deep").
- Tests, vitest, no DOM: `withFeatures` (ids kept by key, ids of drawn shapes untouched,
  the layer added once, lost shapes a step uses kept); `carried` agrees with a
  recomputation, and four turns of 90 degrees are back within 1e-9; `withoutModel`; a
  stale async result dropped or carried to the current placement; arrange operations skip
  a model's shapes and the commands refuse them; undo and redo of a move with shapes
  (the pattern of `undoDrawing.test.ts`).
- The guards cover more than moving and deleting, as a reading of 3.1 found: `moveToLayer`
  in `arrange.ts` (no drawn shape onto a part's layer, no part's shape off it); duplicating
  (a copy is a drawn shape, without `feature`); replacing the drawing, which keeps the
  parts and drops their shapes and layers (write them anew, or say so); `withoutModel`,
  which takes the part's layer and shapes with it; and the nesting that `settle`,
  `openHoles` and `closeHoles` in `arrange.ts` do on a layer, which a part's layer must be
  left out of, since it holds areas inside areas by design. The file does not refuse any
  of these (3.1): a step they would cut wrongly is refused at build.
- Browser: bring `test-part.step` (made by `tools/step-trial/make-part.mjs`), drag, turn,
  lift, change the side up, undo and redo, reload; a real part, for the time to write its
  shapes; clicking the innermost shape; dragging the part by its outline over its shapes
  in Edit.

**3.4a A step takes its heights from the model; the panel shows them** (about 1000 lines;
beside 3.4b; after 3.2a, 3.2b for drilling and chamfer, and 3.3b).

- After it: clicking a part's shapes into a pocket, contour, chamfer or drilling makes a
  step that cuts each to its own heights, shown shape by shape, with "leave above the
  floors" in place of a depth. **The first part can be cut on the machine.**
- Changes: new `web/src/model/tie.ts` with `chooseShape(step, design, id): { step } |
  { refused: string }`, which 3.4b builds against; `clickRegion` in `state/store.tsx`;
  `ModelCuts` in `OpEditor` (rows from `useStepCuts`, the leave field); `missingFor`,
  `missingSettings` and `stepSettingsProblem` in `state/model.ts` skip depth for tied
  steps; `ToolSelect` reach from the deepest cut; `describeStep`; patterns in
  `noteKinds.ts`; `components/DesignPanel.tsx`; [guide.md](../guide.md).
- Tests, vitest: `chooseShape` (ties, refuses mixing, the untied offer);
  `missingSettings` for tied steps; `noteKinds` for the new messages.
- Browser: the whole run on the test part (pocket, contour through with tabs, drilling,
  Generate, the stock step by step, Export); then the machine, measured against the
  drawing.

**3.4b Agents see and set the heights** (about 600 lines; after 3.3b, beside 3.4a).

- After it: agents see each shape's heights and each step's cuts, add tied steps, and set
  the leave.
- Changes: `web/src/agent/commands.ts`, `mcp/src/commands.json` (regenerated),
  `docs/agent-brief.md`, as under Agents above.
- Tests: vitest (`commands.test.ts`, the pattern of `models.commands.test.ts`); `npm
  test` at the root for the relay's snapshot.

**3.5a The reader gives faces** (about 600 lines; beside 3.5b; after 3.4).

- After it: a part read keeps its faces, and parts kept before are read once more.
- Changes: `web/src/model/reader.worker.ts` gathers faces per solid with `faceGroups`,
  `surfaceData`, `shapeOrientation`, `uvBounds` and the edges' `hashCode`, as
  `read-part.mjs` did; `ReadPart.faces`; `isPart` accepts it; `PART_MADE = 3`; `given`
  holds `{triangles, faces}` and `rangeOf` cuts faces to a body; core calls pass the
  faces as JSON. Files: `reader.ts`, `parts.ts`, `live.ts`, `given.ts`, `bodies.ts`,
  `web/src/core/worker.ts`, `protocol.ts`, [formats.md](../formats.md).
- Tests, vitest: `isPart` with faces; `rangeOf` with faces; the cache key changes.
- Browser: the reader's time and memory on the five real parts again. The `faces` JSON is
  as written in formats.md, which 3.5b parses.

**3.5b The core finds holes** (about 800 lines; beside 3.5a, against the `faces` JSON it
fixes; after 3.4).

- After it: round holes are told apart (through, flat, to a point), ones that open
  downward are named, holes ending in a point become shapes, and a tied drilling's panel
  words what fits.
- Changes: a new `holes.rs` holds `PartFace` with its parsing, the placing of points and
  axes, and hole classification; `features.rs` gains `features_with`, which takes the
  faces and gives the notes; wasm `modelFeatures` gains `faces_json`, fourth and optional,
  and `modelFeaturesNoted` gives the notes too; the drilling rows of `DesignPanel.tsx`.
- Tests: `cargo test` on hand-made parts with faces (a counterbore, a pointed hole, a flat
  hole, a hole opening downward, a hole whose wall comes as two half faces); vitest for the
  panel's words.

**3.6 Level edges, and what cannot be seen from above** (about 1000 lines; after 3.5b).

- After it: bevels and roundings that go all round are chamfer shapes; a bevel along part
  of an edge, faces not reached from above, and sloped or curved faces are named on the
  part's card.
- Changes: a new `edges.rs` for edge detection, the ring check, `unreached` and what is
  sloped or curved, sharing with `holes.rs` its reading of the faces and the solid;
  `features.rs` writes the edges; chamfer's per-shape words; card notes in `PartRow.tsx` (was `ModelsPanel.tsx`) and `DesignPanel.tsx`;
  `unreached` in `agent/commands.ts`.
- Tests: `cargo test` (a 45 degree bevel all round outside and inside, a cone bevel round
  a hole, a rounding on a straight edge and on a curve, a partial bevel named, an
  undercut named); vitest for the words.

**3.7 A changed file: matching, and shapes that are lost** (about 1100 lines; after 3.3b;
beside 3.5 and 3.6).

- After it: a new version of a part's STEP file can be brought; its shapes are matched to
  the old, steps keep what was found, and say what they lost.
- Changes: new `crates/inlay-core/src/matching.rs` with `match_features(old: &[(Region,
  Feature)], new: &[Found]) -> Vec<Option<usize>>`, wasm `matchFeatures`, and
  `PlacedModel::refitted(old_triangles, new_triangles)` in `project.rs`, wasm
  `modelRefitted`; in the page
  `replaceModel()` beside `bringModel` in `bring.ts`, lost shapes kept or swept in
  `withFeatures`, the lost rows and "Take out" in `PartRow.tsx` (was `ModelsPanel.tsx`) and `DesignPanel.tsx`,
  and `model_replace` in `agent/commands.ts` and `mcp/src/commands.json`.
- Two shapes of one part may carry one key in a file, since the file does not refuse it:
  matching takes a key as a first guess, only where one old shape and one new have it, and
  leaves the others to their outlines.
- Tests: `cargo test` (a pocket made deeper is matched and cut deeper; one made wider is
  matched; one removed is lost; a part grown on one side keeps its features in place);
  vitest for `replaceModel` with a fake reader and core; the relay's snapshot.

**3.8 "Changed since it was last generated"** (about 500 lines; last).

- After it: a tied step says which shapes cut otherwise than when it was last generated,
  with the numbers before and after, until it is generated again.
- Changes: the reducer's `recordBuilt`, called whenever a step's files are generated: by
  Generate in the panel, by the list step by step, by export, and by an agent's
  `step_build`, `timeline_build` and `gcode_export` (`state/store.tsx`,
  `components/OutputPanel.tsx`, `components/Export.tsx`, `agent/commands.ts`); the
  core's note from `built` against `shape_cuts` (`build/`, `heights.rs`); the panel's
  "was" mark; `changedSinceBuilt`; a `noteKinds` pattern.
- `recordBuilt` keeps only the step's present shapes in `built`: ids are given again after
  a shape is deleted, and an entry left for a deleted shape would speak for a new one.
- Tests: vitest (`recordBuilt` keeps the output and the timeline fresh); `cargo test` (the
  warning appears and lists the before and after).

**Closing the stage**, in the last slice or a small one of its own: tick the checklist,
add a section to [plan.md](plan.md) (each slice also records its own, as stages 1 and 2
did), take stage 3 off the roadmap, and note time and memory on a full board.

**The order:** 3.0, then 3.1, then 3.2a and 3.3a together, then 3.3b and 3.2b together,
then 3.4a and 3.4b together, then the first part on the machine, then 3.5a and 3.5b, then
3.6 and 3.7, then 3.8. The first slice with which a part can be tried on the machine is
3.4a: a user can pocket a part's areas, contour its outline through the stock with tabs,
and drill round holes right through (3.2b; the drawing's circles come from the triangles,
and today's drilling finds their centre). Holes ending in a point, edges, a changed file
and "changed since generated" come after.

### Where this differs from the plan above

- The plan's importer "works out in advance each face..., each edge..., each hole's
  bottom", but the part as built has triangles only. Stage 3 adds faces, and the core, not
  the reader, works out a hole's bottom.
- Decision 9 and the checklist's "To decide" call stage 3's tie "how 'to the model' is
  written in a pocket", which is stage 5's clearing to the model's surface. They are two
  fields; stage 3's is `fromModel`. Decision 9 is worded so.
- Decision 6's "the step holds no start and no depth" meets a `depth` that is required
  everywhere: the numbers stay in the file, unused while tied.
- The table under [The approach](#the-approach) sends "a bevel on a level edge" to the
  chamfer, but the chamfer of stage 3 went round whole rings only. A bevel along part of
  an edge needs a chamfer along part of an outline, which came later: see (e).
- Decision 4's "written anew when the part is moved" is met by carrying the shapes.
- Decision 4's margin, "the widest end mill of the project": a project's tools are only
  those its steps use, and a freshly placed part has none. The user's tool list is
  proposed instead.
- Decision 4 makes surfaces shapes, but no stage 3 operation can cut them.
- The table "Where it meets the code" says a shape has no height; after 3.1 it has one.

### What is not known yet

- How `DesignCanvas` orders `paths` across layers, and whether the stroke a part is
  dragged by still wins over overlapping locked shapes in Edit. A try in a browser in 3.3b.
- Whether occt-wasm 5.18.6's `meshShape` on a solid gives `faceGroups` that match the
  faces of `getSubShapes(solid, "face")` by `hashCode`. The trial did it on the whole
  shape; the app meshes solid by solid.
- How long writing the shapes takes on the owner's real parts in a browser. A height took
  29 to 106 ms in the trial, so about a second for ten, on the core worker that previews
  also wait on.
- How large projects become with a model's shapes on curved parts, given 50 kept for undo
  and the project sent with every core call. Thinning should keep it to hundreds of KB; it
  was not measured.
- Two parts that overlap cut into each other with nothing said until stage 4: see (g)
  under [Stage 4, for the owner to decide](#stage-4-for-the-owner-to-decide).
- What stage 5 needs of a `surface`. Version 6 gives it a `top` and a `floor` and nothing
  more; if cutting to the model needs more of it in the file, the version is raised once
  more.
- The open areas' extra cost: the finishing pass and the smaller tools follow the edge of
  the waste, since the build does not know where the part's footprint is. It costs time,
  not wood.

### Proposed, for the owner to agree

- **(a) The margin of open areas.** Agreed by the owner on 2026-11-30: the widest flat end
  mill of the user's tool list plus 1 mm, at least 6 mm, with a warning at build when a
  tool's radius exceeds a shape's `open`, and "Write the shapes anew" on the part's card;
  not rewritten by itself when the tool list changes. Not chosen: written anew
  automatically, as one undo step with a notice, whenever the tool list changes.
  - Asked for by the owner with it: **tool containment**, a choice on a step tied to the
    model of where the tool may go at a part's open edges. Outside, as above: the cut
    runs past the edge by the shape's margin, and what a round bit leaves at the end of
    its run falls in the waste. Inside: the tool stays within the part, as where another
    part or a clamp lies beside it, and what the bit leaves stands at the open end.
  - How it is meant to be built: the choice is written in `fromModel`, outside when it is
    not said, so it is part of the file settled in 3.1. The core has no model when it
    builds, and needs none: the part's outline is a shape of the same part in the
    drawing, and for inside an open area is cut off at it, in 3.2a. The panel offers it
    in 3.4a, and agents set it with `step_update`.
  - Built in 3.2a: an open area is kept off every other part in the drawing, by their
    outlines, and off the stock's edge, past which is air, whichever the choice. The
    build says so when the run left past the part's open edge, as written or cut short by
    the stock's edge or another part, is less than the radius of the tool that takes the
    corners; written too short, the word is to write the part's shapes anew, cut short,
    to move the part further away or choose a smaller tool. An open area of which nothing
    is left is said to be left out.
  - Every other shape of a part but its outline is cut within the stock too. A part that
    hangs over the stock's edge has its shapes cut off there alike, so that the bands of
    one step all end at the edge and none runs past it where one round it was kept from
    cutting: a band round another that ended at the edge kept wood there for its
    finishing pass, and the inner band's tool, going on past the edge, came down into it.
    The build says which shapes reach past the edge and that what lies outside is not
    cut. A cut that would start less than a hundredth below the surface starts at it.
- **(b) When "built" is recorded.** Decided by the owner on 2026-11-30: at every Generate.
  The note that a shape cuts otherwise than before means that it has changed since the
  step was last generated, and generating clears it. It is kept in the project, in the
  step, so that it follows the project to another place. Recommended and not chosen:
  only when files are made for the machine, by download or export, so that the note
  would stay for as long as the machine has an older file.
- **(c) The outline's start.** Agreed by the owner on 2026-11-30: the stock's surface. It
  is never wrong, only slower, and a contour round a part in thicker stock is the
  commonest first cut. Not chosen: the part's top, assuming it was faced.
- **(d) Sloped and curved faces.** Agreed by the owner on 2026-11-30: named on the part's
  card in stage 3 ("Sloped or curved: 12 faces, cut to the model later") and written as
  shapes from stage 5, since no stage 3 operation can cut them and a flat cut to their
  lowest point would cut into the part. This changes one bullet of decision 4. Not
  chosen: shapes now, refused by every stage 3 step.
- **(e) A bevel along part of an edge.** Decided by the owner on 2026-11-30: named on the
  card and not cut in stage 3. A chamfer along part of an outline, which would cut it, was
  wanted by the owner later, and came as a slice of its own: a bevel or a rounding along
  part of a rim that is one even strip is an edge with a stretch (`edge.along`, project
  version 17), which a tied chamfer cuts along that stretch and no further, stopping short
  where the part goes on past an end. One that is no even strip is named still.
- **(f) An inlay on a model's shapes.** Decided by the owner on 2026-11-30: there is none.
  An inlay is for drawn shapes, with typed numbers as today, and an inlay step refuses a
  model's shape with a word, when it is chosen and when it is built. So nothing of an
  inlay changes in stage 3, and no inlay follows a model in its shape and not in its
  depth. An inlay on a part is drawn over it, as on any stock. Not chosen: an inlay on a
  model's shape with typed numbers, and one tied to the model. A copy of a model's shape
  as a drawn one, to inlay into without tracing it, is on the
  [roadmap](../roadmap.md) for when it is missed.

All of (a) to (f) are settled, and with them the slices are agreed by the owner on
2026-11-30, who asked for them to be built.

## Stage 4 in slices

Proposed on 2026-12-01. The owner answered the same day what is gathered under
[Stage 4, for the owner to decide](#stage-4-for-the-owner-to-decide), and asked for two
things more: a warning when a piece is cut free, and the smallest difference as a
setting of the project. Every question there is settled, and the owner asked the same
day for the stage to be built. It is built, slice by slice, from 4.0 to 4.6, and what a
tester and a reviewer found in each is mended; what each slice did and chose is in
[plan.md](plan.md). It came from a reading of the code as stage 3 left it, against
[The model as a height map](#the-model-as-a-height-map) and the checklist's lines for
stage 4. Sizes are estimates of changed lines, with their tests.

### What the code says of the check

- **The core has no model while the stock is taken through the list.** `timeline_with`
  reads only the project. A part's triangles are held by the page's core worker
  (`given`, by fingerprint) and handed to each call that needs them; they go with the
  worker when work is called off, and are given again on `NOT_GIVEN`.
- **One grid for the whole stock.** `cell_for(w, h, 2_000_000, 0.05)`: 0.13 to 0.18 mm on a
  board of usual size. `HeightMap` holds a height at each cell's centre, 0 at the stock's
  top and negative below it. It has no bottom: a cut past the bottom is only lower, down
  to `thickness + through`. A model's heights are millimetres above the stock's bottom,
  so the thickness is taken off them.
- **The page gets the stock thinned.** A `Snapshot` has at most 600 cells a side, the
  deepest cell of each block. The stock as simulated is kept in the private `Cache`, and
  only after the last 24 steps. So the check is made in the core, on the full grid, as
  the list is gone through, and what it found is handed on thinned.
- **What a step came to is kept by a key** of the project without its steps, the models'
  places among it, and of the steps up to it. A part that is moved does the whole list
  anew. A check kept with a step's outcome is then never stale, if the key also says
  which parts' maps were at hand.
- **Nothing makes a height map of triangles.** `holes::Solid::top_at`, the highest of the
  part over a point, is there for tests only: it is what the new map is held against.
- **A drill is simulated with its point** (`ToolProfile`, a V of 118 degrees unless the
  tool says otherwise), so a hole that ends in a point compares true.
- **The simulation does not know what falls out.** The slug of a window cut round with a
  contour, and the waste round a part cut free, stand in the map as before. The build
  names what a contour cuts free, in its notes; the map does not drop it.
- **Two maps are compared in one place only:** `analysis::fit`, for a V-carve inlay. Its
  answer, grids of numbers for each cell and a report of a few numbers beside them, is
  the form for the check's answer. `FitView.tsx` draws it from above.
- **The 3D view colours by depth and by whose wood** (`Viewer3D.tsx` `buildStock`). It
  takes no number for each cell, has no legend but the tools', and says the height under
  the pointer only with "Show dimensions". A part is drawn over the wood, seen through.
- **The part's card** (`PartRow.tsx`, was `ModelsPanel.tsx`) shows marks from `modelChecks`, which reads the
  project alone, and from the notes that come with the shapes (`notes.ts`). What cannot
  be seen from above is one area for the part; which faces they are is worked out in
  `edges.rs` (`all_unreached`) and not handed on.
- **The stock is worked out when it is asked for:** when "Stock, step by step" or Export
  is first shown, by "Work it out again", and by an agent's `timeline_build` or
  `stock_render`. It is out of date when the project is another than it was made from.
- **Cautions are sentences.** A file's are `before`, `warnings` and `notes`; a step's in
  the list are `problems`, `errors` and `warnings`. The page sorts them into marks by
  their words (`noteKinds.ts`).
- **An agent's pictures are drawn by the page**, from above (`render.ts` `reliefPng`).
  They show neither parts nor a difference.
- **A piece that comes loose is said from the step's own shapes, as something to do.**
  A contour right through without tabs, the waste in a hole of a tabbed contour, a
  pocket right through all round, a plug and the waste of a loose insert each put "Hold
  … down with tape" among `before` (`freed` in `build/contour.rs`). It is not a check, and it
  does not see a piece that two steps free between them, nor say where the piece is or
  how large.
- **A project's own settings are fields of `Project`** (`base`, `machine`, `setup`), read
  with a default where a file lacks them; a field an app does not know is passed over.
  So a setting of the check needs no new version: an older app has no check to set.
- **Nothing the check finds is kept in the project file.** Version 6 stays.

### How the check is built

**The model's map.** New `crates/inlay-core/src/against.rs`. A `ModelMap` is one placed
part on the stock's grid, kept only over the part's box:

- at each cell's centre the top of the part, the highest of its triangles over that
  point, and nothing where the part is not;
- whether the part's top there is level or sloped, by the triangle's own direction and
  the limits `model.rs` has for upright and level;
- from those, the highest and the lowest of the cell and its eight neighbours: the model
  moved a cell to every side. The lowest is nothing where a neighbour is off the part;
- the cells inside the part's outer edge that hold nothing of it: its ways through.

It is made triangle by triangle, over the cells under each. A map hangs on the model's
file, the body, the part's place and the grid, and is kept under a key of those.

**The comparison.** At a cell over the part, wood is left by the stock's height less the
highest of the nine, and the part is cut into by the lowest of the nine less the stock's
height. So a wall that falls between two cells gives neither, and at the part's edge
nothing counts as cut into.

**From how small a difference.** A setting of the project, as the owner decided: 0.05 mm
unless the project says otherwise, left out of the file while it is that, and no smaller
than 0.01 mm, since a part's curved faces are themselves read to 0.01 mm (`DEFLECTION`
in the page's reader). On a level floor the heights are exact whatever the grid, so a
finer number holds there; on a slope the nine cells give a cell's rise of slack, which
the number does not take away. It is set at the foot of Layers (the panel's section of 3D
models, until that went into Layers), and by an agent.

**While the list is gone through.** `timeline_with` is given the maps of the project's
parts and compares after every entry of the list, on the full grid:

- what the stock holds over the part then: the most left and where;
- what this entry cut into the part: only cells it lowered itself, so that every cut
  into a part has the step that made it, and whether that step is tied to the model.

The end of the list is the last of these. A part whose map is not at hand, its file not
read or not kept here, is said to be unchecked, and the rest is checked.

**Wood that is cut free.** The map does not drop it, so the check does not count it:

- wood is counted as left only over the part itself;
- a wall that goes down to the part's bottom, the outline and each way through, is
  judged by the wood beside it: the second and third cell out from the wall. Where the
  stock there is down to the part's bottom the wall is free; a stretch where it is not
  is a place where the part is held. Whether that is a tab is not judged;
- what stands further out, in a window or round the part, is not looked at.

**A piece cut free is a check.** Asked for by the owner on 2026-12-01: a loose piece of
stock, wood or not, can be thrown by the tool or break it, so that such a cut is only
ever made knowingly. It is found on the simulated stock and needs no model:

- after an entry of the list, the wood that is not cut right through is taken as pieces
  that hang together. A tab, a skin left at the bottom and a glued plug each join. The
  board is the piece with the most cells on the stock's edge, where a board is held;
  where none reaches the edge, or two reach it as far, the largest. Every other piece
  that this entry made of the board is a piece cut free;
- each is said on the step that freed it, and so on its file, as a check: how many,
  and of the largest its size and where. What is narrower than two cells is dropped;
- it is looked for only where an entry cut right through somewhere, so that most
  entries cost nothing;
- the same is done where a step is simulated alone, so that its own card says it;
- "Hold … down with tape" stays among what to do before cutting, from the step's
  shapes as now. The check says that a piece comes loose; that line says what to do.

In the check against the model, a part's outline or way through that is free all round
is such a piece and has this check; the model's check does not say it a second time.

**What is named.**

- **Places.** Wood left that hangs together is one place, with its area, its most and
  where. They are given largest first. A corner a round bit leaves is such a place.
- **Shapes.** Each shape of the part in the drawing is cut, cut in part or not cut: an
  area by the cells of its own floor, a blind hole by its bottom, a bevel or a rounding
  by its own cells, the outline, a way through and a hole right through by the wood
  beside the wall. This is "faces no step reaches", said of what the user can choose.
- **Sloped and curved faces.** What stands on cells where the part's top is sloped is
  counted apart: nothing cuts those before stage 5.
- **Parts that overlap.** Cells that two parts both hold: the area and where.

Stage 3 left to this stage the word that an area's walls are not upright: it is the wood
on the sloped cells beside that area's floor, and is said with the part, not in a build.

**Handed on.** A `Snapshot` gets the difference thinned as the heights are, the worst of
each block, and nothing off the parts. Each step in the list gets what it cut into, and
the list gets, for each part, the numbers, the places and the shapes at its end.

**The page.** The worker gives the core the maps it lacks before it asks for the stock,
as it gives a part today. The card shows what the list came to, the 3D view the colours,
and both say when the project has changed since.

### The slices of stage 4

**4.0 A piece cut free is a check** (about 500 lines; beside 4.1, and of use without a
model).

- After it: a step that cuts a piece free says so as a check, with the piece's size and
  place, in the list, on its file and on its own card.
- Changes: `sim/mod.rs` (the pieces of a map that hang together, given a bottom);
  `timeline.rs` (the pieces before and after an entry, and the check on the step that
  freed one); `build/output.rs` (`preview` says it of a step alone); `noteKinds.ts` (a mark,
  "Cut free"); the guide.
- Tests, `cargo test`: a contour through without tabs frees its inside, and with tabs
  frees nothing; the waste in a hole of a tabbed contour is one piece; two cuts that
  close a loop between them free a piece at the second; a skin of a tenth at the bottom
  joins; a glued plug is not a piece; a board cut in two leaves loose the part with
  less of the stock's edge, and a part larger than the wood round it is what is said;
  a sliver a cell wide is dropped; an entry that cuts nothing through is not searched.
  3.0's hashes are as they were: the check is what the simulation returns, beside a
  build and not in it.
- Risk: every loose insert
  and every plug without tabs gets the check, as the owner decided under (c) below, so
  the pages that say "Simulated without problems" of such a file no longer do.

**4.1 The model's map** (about 500 lines; first).

- After it: the core makes, for a placed part and a grid, the map the check needs.
- Changes: new `against.rs` (`ModelMap`, its key, the nine-cell highest and lowest, level
  or sloped, the ways through); `lib.rs`; wasm: maps kept beside the timeline's cache,
  `modelMap` to make one and to ask whether one is kept.
- Tests, `cargo test`: the map against `Solid::top_at` at every cell of a hand-made part
  with a pocket, a counterbore, a window, a drafted wall and a bevel; a part turned,
  another side up, lifted; a cell on a wall; a part past the stock's edge; the key
  changes with each thing it hangs on. An ignored test times the hill of 500,000
  triangles on a full board and notes the memory.
- Risk: little. The time and memory of a map over a full board are not known.

**4.2 The comparison, as the list is gone through** (about 700 lines; after 4.1).

- After it: the core's timeline says, after every entry, what is left over each part and
  what the entry cut into it, and at the end the same for the list.
- Changes: `against.rs` (`compare`); `project.rs` (the smallest difference said, a
  field of the project with its default and its limits) and [formats.md](../formats.md);
  `timeline.rs` (`timeline_with` takes the maps;
  `Outcome`, `StepRun`, `Snapshot` and `Timeline` carry the check; the keys say which
  maps were at hand); wasm `stockTimeline` (the numbers in `info`, `against(at)` for the
  thinned difference); `types.ts`, `protocol.ts`, `worker.ts` (the maps given first).
- Tests, `cargo test`: a block with a pocket, uncut (left by the pocket's depth over its
  floor), cut by a tied pocket (nothing but the corners), cut by a pocket a millimetre
  off (cut into along one wall, left along the other, each with its place); a wall
  between two cells gives nothing; a part lower than its stock is left on until faced; a
  drawn step that cuts into the part is named as drawn; the list taken through again
  gives the same without redoing a step; a part moved redoes it; a part without a map is
  unchecked; 0.2 mm left above a floor is said at 0.05 and not at 0.3, and a number
  under 0.01 is refused; a file without the setting reads as 0.05 and is written
  without it. vitest: the worker gives maps before the stock.
- Risk: the cache. A check that is kept must never outlive what it was made of.

**4.3 What is named** (about 600 lines; after 4.2, beside 4.5).

- After it: the core names the places, says of each shape of the part whether it is
  cut, counts sloped faces apart, judges the outline and the ways through by the wood
  beside them, and says where two parts overlap.
- Changes: `against.rs` (places, shapes, the wood beside a wall, overlap);
  `timeline.rs`; the types.
- Tests, `cargo test`: a contour through with tabs gives an outline held in as many
  places as it has tabs, and no wood left for the waste; a window cut round with a
  contour is free though its slug stands; a window not cut is not cut; a pocket cut by
  an inside contour alone is left on; a counterbore cut without its hole; a floor with a
  fillet gives the fillet's wood apart; two parts laid over one another; a part of 400
  holes within a time that is noted.
- Risk: the wood beside a wall on a narrow way through, a few cells wide.

**4.4 The card, and the marks in the list** (about 500 lines; after 4.3).

- After it: a part's card says what the list came to, and the step that cut into a part
  is marked in the list and on its file.
- Changes: `PartRow.tsx`, was `ModelsPanel.tsx` (the lines of the check, "Work it out" where there is
  none, that the project has changed since, and the field for the smallest difference
  said); `noteKinds.ts`; `Timeline.tsx` (the
  step's mark and its sentence); `Export.tsx` and `fileStatus.ts`; the drawing lights
  up the shapes that are not cut; a click on a line shows the stock at that point with
  the place marked.
- Tests, vitest: what the card says for each state (not worked out, out of date,
  unchecked, nothing found, left, cut into by a tied step, by a drawn one, overlap); the
  marks by their words. Browser: a hand-made part with a pocket forgotten and one cut a
  millimetre off.
- Risk: the wording. A card with six lines of the check is a wall of text.

**4.5 The difference in colours** (about 450 lines; after 4.2, beside 4.3).

- After it: the stock's 3D view, at any point of the list, colours the part's wood by
  what is left on it and what is cut into it.
- Changes: `Viewer3D.tsx` (`buildStock` takes the difference; a tick box "Against the
  model" where the project has parts; a legend; the number under the pointer);
  `Timeline.tsx`; `route.ts` if the tick is part of the address; `help.tsx`.
- Tests, vitest: the colour for a difference, the legend's steps, the number under the
  pointer from a thinned map. Browser: the two parts of 4.4, turned and step by step.
- Risk: little.

**4.6 Agents, and the docs** (about 350 lines; last).

- After it: an agent gets the check's numbers with the stock, and a picture of it.
- Changes: `commands.ts` (`timeline_build` and `stock_render` say, for each part, the
  most left, the most cut into, where, the places and the shapes not cut;
  `stock_render` takes `against` and draws the difference from above; `project_get`
  says what the last worked-out stock found, and whether it is out of date; the
  smallest difference said is read and set);
  `render.ts`; `mcp/src/commands.json`; [guide.md](../guide.md), [api.md](../api.md)
  where it names the calls, [fixed-numbers.md](fixed-numbers.md), the roadmap, and
  [plan.md](plan.md).
- Tests, vitest and the root's `npm test`: the answers' form, the picture's colours at
  known cells, the snapshot of the commands.

In order: 4.0 and 4.1 side by side, 4.2, then 4.3 and 4.5 side by side, 4.4, 4.6. About
3750 lines.

### Not known yet of stage 4

- What a map costs over a full board, in time and in memory, and what the thinned
  difference adds to every snapshot.
- How a glued plug's wood stands in the stock's map before it is sawn and faced. The
  check takes the top of the wood, whoever's it is.
- How fine the grid is against the owner's parts: a way through or a rib less than some
  half a millimetre wide is three cells, and the nine-cell rule leaves nothing of it to
  compare.
- Whether single-precision triangles put a level floor a few microns off from the
  heights the shapes carry. 0.05 mm is far above it.
- What the difference looks like on a real part with roundings on its edges, cut by a
  corner-rounding bit: the simulation's cove and the model's rounding should agree to a
  cell's slope.

### Left out of stage 4

- Where a wall stands. A pocket a tenth too wide is not seen: walls are given by the
  outlines, as [The model as a height map](#the-model-as-a-height-map) says.
- A finer grid over the part. It is stage 7's.
- Telling a tab from wood that was forgotten, and a corner from a place.
- Which line of a file cut into the part: the step is named, not the line.
- Steps offered for the shapes that are not cut: under "Later, in no order".
- Undersides. What cannot be seen from above stays the one area stage 3 names.

### Stage 4, for the owner to decide

Put to the owner on 2026-12-01 with a page of pictures, and answered the same day. All
of (a) to (g) are settled.

- **(a) A cut into the part that is meant.** Agreed by the owner on 2026-12-01: only a
  step tied to the model is held to the model, and what it cuts into the part is a
  fault; what a drawn step cuts into it, an inlay, an engraving or a V-carve over the
  part, is said plainly, with the step's name, and shown in the picture. Not chosen:
  every cut into a part is a fault, whoever made it.
- **(b) How loud a fault is.** Agreed by the owner on 2026-12-01: a check, the app's ▲,
  on the step in the list, on its file and on the part's card, and the file is still
  given: a drill's point below a flat-bottomed hole is such a cut, and is chosen. Wood
  left is said on the part's card and in the picture only, never on a file. Not chosen:
  a file that cuts into its part is held back.
- **(c) Wood that is cut free.** Decided by the owner on 2026-12-01, with more than was
  proposed: the slug of a window and the waste round the part are not counted as left,
  and the outline and the ways through are judged by the wood beside the wall, "free",
  "held in 4 places" or "not cut", as under
  [How the check is built](#how-the-check-is-built); and whatever is cut free is a
  warning, since a large loose piece of stock, wood or not, can mangle the tool, so
  that such a cut is only made knowingly. That is slice 4.0, and it needs no model. Not
  chosen: the outline and the ways through not judged at all.
  - **Which pieces.** Decided by the owner on 2026-12-01: every piece. The step's own
    shapes already put "Hold … down with tape" before cutting where a plug has no
    tabs, an insert is set to be cut loose, or a contour's tabs are turned off; these
    get the check too, by the one rule that every piece the simulation finds cut free
    is a check. Such a file is then never without a check. Not chosen: no check where
    the step itself is set to cut loose, and a check only for what nobody chose, the
    waste in a hole, an island, a piece two steps free between them.
- **(d) Sloped and curved faces before stage 5.** Agreed by the owner on 2026-12-01: a
  colour and a line of their own, "on sloped or curved faces: up to 2.0 mm, cut to the
  model later", and not counted in the most left. Not chosen: counted as any other
  wood left.
- **(e) The picture.** Agreed by the owner on 2026-12-01: a tick box "Against the model"
  in the stock's 3D view, with a legend and the number under the pointer; agents get a
  picture from above. Not chosen, some 400 lines more: a flat map from above in the
  page too, with a section through a chosen point, as the fit check has.
- **(f) From how small a difference.** Decided by the owner on 2026-12-01: a setting of
  the project, since metal parts, cut some day, may want it finer. 0.05 mm unless the
  project says otherwise. Recommended and not chosen: 0.05 mm, fixed. How it is built,
  and why not under 0.01 mm, is under
  [How the check is built](#how-the-check-is-built).
- **(g) Parts that overlap.** Not answered, and so built as proposed: a check on both
  cards with the area, and nothing is refused. Not proposed: the steps of parts that
  overlap are refused.

### Picking surfaces, 2026-12-04

Decided and built on 2026-12-04:

- **Levels are picked one by one again.** Since version 8 a pocket on a part's outline
  cleared every level. Now it may clear only some (`fromModel.levels`, version 10). The
  levels stay inside the outline, as its `areas`, and are no shapes of their own.
- **A level is known by its geometry.** Its key is a point in the axes of the model's
  file, as a shape's is. So it is known again after a move, a turn, a lift or a new
  version of the file. A key no area has is a level lost, as a lost shape is.
- **Faces in 3D are mapped at view time.** Each face of the part is matched to a level, a
  shape or the outline by its geometry when the view is drawn. No face numbers are
  stored, in the project or anywhere else.

## Stage 5 in slices

Proposed on 2026-12-12, from a reading of the code as stages 3 and 4 and the work since
left it, against [Clearing to the model, level by level](#clearing-to-the-model-level-by-level),
[Reach](#reach), decisions 4 and 9 and the checklist's lines for stage 5. Nothing of it
was built then. The owner agreed (a) to (g) under
[Stage 5, for the owner to agree](#stage-5-for-the-owner-to-agree) the same day and asked for it
to be built; slice 5.8, sloped and curved faces as shapes, is left out of this build,
the owner taking it to be built elsewhere (it was built the next day, 2026-12-13). Sizes are estimates
of changed lines, with their tests. The page's words say "part" and "material", as the
app's do since stage 3; "to the model" is this plan's name for it.

### What the code says of clearing to the model

- **A pocket on a part's outline clears the part's flat levels already.** Since version 8
  the outline keeps the part's areas at its flat heights (`feature.areas`), and a pocket
  tied to it clears each from its top to its floor, all of them or those picked
  (`fromModel.levels`), with a ring of `fromModel.margin` round the part beside what is
  open to the side. What it cannot make is what lies between flat heights: a drafted
  wall, a floor's fillet, a dome. That is what stage 5 adds, to the same step.
- **A driver for levels is there, for levels that all tools share.** `clear_levels` in
  `build/clearing.rs` takes a list of `Level { area, start, depth }`, loads each tool once, clears
  every level in turn with it, and keeps what is cleared level by level. Each tool takes
  its own passes inside a level, by its own stepdown, over one area. To the model the
  area changes with every pass, so the levels are each tool's own: the driver for it
  stands beside `clear_levels`, as the plan said it would beside `clear_after`.
- **`centres` and `clear_centres` take a start.** One call clears one area from `start`
  to `depth`; the tool comes down fast to the plunge clearance above `start` and ramps
  in from there. It then lifts to the travel height. Called once a level, that is a lift
  and a way down for every level of every separate area.
- **The core has no model when it builds.** `build_on(project, step, part, standing,
  stock)` reads the project, and for a pocket of "only what is left" (also one down to the part, level by level) the stock. The wasm
  side keeps the stock's cache and the parts' height maps (`MODEL_MAPS`, at most 8 maps
  and 128 MB), and no triangles. The page's core worker holds up to 6 parts' triangles
  (`given`) and hands them to the calls that take them; a call that lacks one answers
  `NOT_GIVEN` and is asked again with it.
- **A build is kept by a key of the project's text.** A step's file in the list is kept
  under the project without its steps, which names each part by its fingerprint, body
  and place, and the step's own text. The triangles follow from those, so a build that
  reads them needs no new key, only to say when they were not at hand.
- **The areas at a height are `Model::areas_at(h, margin)`**: all of the part at or
  below `h`, inside the walls that rise above it, with ways through filled and open
  edges carried into the waste. It takes 0.2 to 51 ms natively on the owner's parts and
  29 to 106 ms in a browser, a height.
- **No shape was written for a sloped or curved face before slice 5.8.**
  `FeatureKind::Surface` was in the file's format and nothing made one; such faces were
  counted on the part's card ("Sloped or curved: 12 faces, cut to the part later."), and
  `heights.rs` refused the kind in every step. Slice 5.8 writes them: see "Stage 5 as
  built".
- **The simulation knows a tool's flutes and nothing above them.** `ToolProfile` holds a
  radius, a tip, a slope and a rounding. `rubbed` is asked only for V-bits and
  corner-rounding bits; a flat end mill is held to its flutes by depth alone, so wood
  beside it above its flutes is not seen, and neither is wood the wider shank meets.
  Only a drilling checks the shank, from its own numbers, without the simulation.
- **Flutes are checked against one depth**, `Context.depth`, which a tied pocket sets
  for each tool to the deepest band it fits in (`held_to_their_levels`).
- **Progress has a stage for paths with no count.** `Stage::Paths` is reported once as a
  build starts, and the page shows "Working out the paths" with no bar. A task can be
  called off, which ends the worker and with it the triangles it held.
- **The check against the part counts sloped faces apart**, with words that said nothing
  cuts them yet. Slice 5.8 changed the words: a pocket down to the part leaves them as
  stairs, and no step cuts them smooth yet.

### How clearing to the model is built

**What is asked for.** A pocket tied to a part, on the part's outline, with "down to the
part" chosen in place of "its flat levels". It then clears, level by level, everything
above the part inside the outline and the ring round it: the flat floors, and the
slopes and curves between them as stairs a level high.

**In the file**, version 18, on the pocket's `fromModel`:

```json
"fromModel": { "toModel": { "allowance": 0.3, "start": 2, "deepest": 12 } }
```

| Field | Meaning |
|---|---|
| `toModel` | Present, also as `{}`: the pocket clears by levels down to the part's surface. Missing: its flat levels, as today. On a pocket only. |
| `allowance` | Material left on the part, sideways and above, mm, 0 to 10. Default 0; not written when 0. |
| `start` | Where the levels begin, mm below the stock's surface: the material above it is taken to be gone. Default 0; not written when 0. |
| `deepest` | The greatest depth, mm below the surface: no level lies below it though the part does. Missing: as deep as the part goes. More than `start`. |

- The migration changes nothing, as those before it. An older app refuses the file:
  read without `toModel`, the pocket would clear the flat floors with no allowance.
- `leave`, `levels` and `depths` are kept and not used while `toModel` is there, as a
  tied step keeps its typed depth. `margin` is used as it is.
- `built` records the first and the last level, so that "changed since it was last
  generated" says when the part made them other.

**The levels of a tool.** Between `start` and the bottom of the cut:

- one at every flat height of the part, less the allowance above it;
- between two of those, as many more as the tool's stepdown asks, evenly spaced;
- none below `deepest`, which is itself a level where the part goes deeper;
- none through the stock: see (d) below.

So two tools of different stepdowns have different levels, and both have the flat ones.

**The area at a level.** For a level whose floor is at height `z` above the stock's
bottom, with allowance `a`:

- `areas_at(z - a)` of the part, placed in the stock: where the part's surface is `a` or
  more below the tool's floor;
- drawn in by `a`, so that as much is left sideways;
- with the ring of `margin` in the waste only beside what is open to the side at that
  level, as today's levels have it, kept off the other parts and within the stock.

Such areas only shrink going down. With no allowance the tool's floor touches the part
where a level meets it and nowhere cuts into it: all that is left is outside the part.
Worked out once for a height and kept while the step is built.

**The driver**, beside `clear_levels`:

- tools in the step's order, each loaded once;
- each tool its own levels from the top down. At a level it goes where `centres` says:
  inside the level's area, where material is left that it can reach;
- what is left for it is the level's area less what the tools before it swept at their
  own first level at or below this one. A tool that swept lower took everything above;
- each level starts on the floor of the tool's level above, which the same tool, or one
  before it, cleared wherever this level's tool can stand. That is the premise `start`
  needs, and the simulation holds it: a rapid move through the stock is a failed test;
- area by area: a separate hollow is taken to its bottom before the next is begun,
  where the areas nest so;
- no pass along the walls of its own: see (c) below;
- a tool that fits nowhere, or finds nothing left at any level, is not loaded, with
  today's words.

**Flutes.** Each tool is held to its own deepest level where it cuts, not to the
pocket's depth: a short wide tool that has nothing to do below 8 mm is not refused for
a hollow 20 mm deep.

**The model at build.** `build_on` is given the parts at hand: for each placed part its
triangles, set in the stock. The wasm side keeps them beside the height maps, under the
same sort of key and with a limit; the worker gives what a project's to-the-model steps
lack before it asks for a preview, the list or files, as it gives maps today. A step
whose part is not at hand is refused in words ("The file of "bracket.step" is not read
here: bring it, and generate again."), never cut as flat levels.

**The shank and the shoulder**, in the simulation. A tool's profile gains what is above
its flutes: from the shoulder up (the flutes' end where no shoulder is given) it is as
wide as its shank. On every cutting move:

- wood within the shank's width higher than the shoulder above the tip is reported, as
  a problem of the file with its line: "the shank, 6.35 mm wide from 12 mm up, meets
  material";
- wood within the cutting width higher than the flutes is reported for a flat end mill
  too, as it is for a V-bit today, where now only its depth is held.

It holds for every file, not only a pocket to the model. This is the one place that
touches what stage 8 works in (`sim/mod.rs`): the profile gets its shank here, and the
holder goes above it there.

**Progress.** The build counts its levels over all tools and reports each one done; the
page shows a bar, "Working out the paths: level 14 of 46", in the place the uncounted
line is now. Stop is as today.

**The page.** On the panel of a pocket on a part's outline, under "The cut":

- a choice of two: "Its flat levels" (today's table of levels) or "Down to the part";
- with the second: "Leave on the part" (mm), "Start at" (mm) and "No deeper than" (mm,
  empty for as deep as the part), and one line that says what it comes to: "From 0 to
  12 mm, 3 mm bit: 16 levels.";
- "Only what is left" stays, and works level by level if it falls out of today's code;
  if it does not, it is refused with a word in this stage. (It was refused in this stage
  and built after: see "Stage 5 as built".)

**Sloped and curved faces as shapes** (decision 4). The core writes one `surface` shape
for each group of sloped or curved faces that hang together and can be seen from above:
its outline from above, its highest as `top`, its lowest as `floor`. They are drawn, can
be picked in the drawing and in 3D, and are named in a step's rows.

- A pocket "down to the part" may hold surfaces in place of the outline: it then clears
  only what is needed to reach them. The tool still stays above the part everywhere,
  and may run up to the width of the widest end mill of the step outside the shapes
  chosen (decided by the owner on 2026-12-13: the bit's width, not a typed margin).
- No other step takes a surface, as today.
- The card's count stays, with words that no longer say "later". (Built: the card says
  "Sloped or curved: 12 faces, as 3 shapes a pocket down to the part can be held to.",
  or that they are seen from above only in pieces too small to be shapes, or not seen
  from above, where none is found.)

**Agents.** `step_settings` names `fromModel.toModel` and its three numbers; `step_add`
and `step_update` set and take it away; `project_get` shows it, with the levels'
first and last among `cuts`; `step_build` and `timeline_build` answer `NOT_GIVEN` by
being given the part, as the list is today. `mcp/src/commands.json` is made anew.

**The check against the part.** Unchanged in what it measures. A pocket to the model is
a step tied to the model: what it cuts into the part is a fault. What it leaves on
slopes is counted apart, as now, and the words lose "cut to the part later".

### The slices of stage 5

**5.1 "To the model" in the file, version 18** (about 500 lines; first).

- After it: a project can say that a pocket clears down to the part, with its
  allowance, start and greatest depth; an older app refuses such a file; a build of
  such a step is refused until 5.4.
- Changes: `project.rs` (`ToModel`, `PROJECT_FORMAT_VERSION = 18`, the migration,
  validation, the fixture); `heights.rs` (the outline's row of such a pocket);
  `types.ts`; [formats.md](../formats.md).
- Tests, `cargo test`: the round trip, an older file read as 18, 19 refused, each limit, `toModel`
  on any other task refused, 3.0's hashes as they were. vitest: the types.

**5.2 The core has the part while it builds** (about 600 lines; beside 5.3).

- After it: a build can read a placed part's triangles, in the page and natively, and
  says when they are not at hand.
- Changes: `build/mod.rs` (`build_on` and the previews take the parts); `timeline.rs` (the
  parts handed through); wasm (parts kept beside the maps, which are lacking, giving
  one); `worker.ts`, `protocol.ts`, `maps.ts` or a file beside it (given before a
  preview, the list and files).
- Tests, `cargo test`: a build with and without the part at hand; every other build as
  it was. vitest: the worker gives a part before a build that needs it, and again
  after it is started anew.
- Risk: three ways to a build (a preview, the list, files) and each must give the part.

**5.3 The levels and their areas** (about 600 lines; beside 5.2).

- After it: the core says, for a part, a tool's stepdown, an allowance, a start and a
  greatest depth, where the levels lie and what area each has.
- Changes: new `crates/inlay-core/src/levels.rs`; `model.rs` where an area needs it.
- Tests, `cargo test` on `model.rs`'s parts and one with a drafted wall: the levels of
  a plate with a pocket (the flat ones, and those between); `pocket_with_fillet`
  (areas that shrink down the slope); `hill`; each area inside the one above; the
  allowance left sideways and above, measured against the triangles; `start` and
  `deepest`; never through the stock. An ignored test times `hill` at 500,000
  triangles and the levels of a full depth.

**5.4 The driver, and a file** (about 1100 lines; after 5.1 to 5.3).

- After it: the core makes the file of a pocket to the model: each tool its levels from
  the top down, what earlier tools left worked out level by level, flutes held to each
  tool's deepest level, progress reported.
- Changes: `build/clearing.rs` (the driver beside `clear_levels`, the pocket's branch for
  `toModel`, the notes, `Gone` for the step's own simulation, progress);
  `progress.rs` (paths counted); `heights.rs` (`built`).
- Tests, `cargo test`: on `pocket_with_fillet`, a drafted pocket, `hill` and a part
  with two hollows, with one tool and with two: no rapid move through the stock and no
  other problem in the simulation; the simulated stock never below the part, and no
  more above it than the allowance and a level; with an allowance, at least that much
  left everywhere; the second tool cuts only where the first left material; a tool too
  short for its deepest level refused, and one that is long enough for its own not;
  `start` and `deepest` (two bands in two steps join without a rapid through the
  stock); the hashes of drawn shapes and of today's tied pockets as they were.
- Risk: the hardest slice. The premise of `start` across each tool's own levels is the
  point of it, and the simulation is the judge.

**5.5 The shank and the shoulder in the simulation** (about 400 lines; beside 5.4).

- After it: a file whose tool meets material with its shank or shoulder, or beside
  its body above the flutes, says so as a problem.
- Changes: `sim/mod.rs` (`ToolProfile` with what is above the flutes, the check on
  cutting moves); `noteKinds.ts` (the mark).
- Tests, `cargo test`: a 1 mm bit with a 3.175 mm shank deep in a narrow slot is
  reported, and in a wide hollow is not; a tool with no shoulder given; a shank no
  wider than the bit; a flat end mill beside a wall higher than its flutes. The
  hashes are untouched, a problem being beside a build. Which of the 184 kept builds
  now report something is looked at one by one.
- Risk: files that were "simulated without problems" may gain one. Each is either a
  true find or a fault of the check.

**5.6 The panel, and progress on the page** (about 600 lines; after 5.4).

- After it: the owner chooses "Down to the part" on a pocket, types the three numbers,
  sees the bar while paths are made, and can cut.
- Changes: `ModelCuts.tsx`, `model/tie.ts`, `fieldLabels.ts`, `help.tsx`,
  `state/work.ts` and `Progress.tsx` (the counted line), `state/model.ts`,
  [guide.md](../guide.md).
- Tests, vitest: the patch each control makes, what is missing, the line of levels, the
  progress words. Browser: the test part, Generate, the stock step by step, the check
  against the part.

**5.7 Agents and the docs** (about 350 lines; after 5.6).

- Changes: `agent/commands.ts`, `mcp/src/commands.json`,
  [agent-brief.md](../agent-brief.md), the README, the roadmap, [plan.md](plan.md).
- Tests: vitest for the commands, the root's `npm test` for the snapshot.

**5.8 Sloped and curved faces as shapes** (about 900 lines; last, and it can wait).

- After it: such faces are shapes of the part, and a pocket down to the part can be
  held to some of them.
- Changes: `edges.rs` and `features.rs` (the groups and their outlines), `heights.rs`
  and `levels.rs` (a pocket bounded by surfaces), `matching.rs`; the page's kinds,
  rows and picking in 3D; the card's words.
- Tests, `cargo test`: the fillet of `pocket_with_fillet` is one surface with its
  heights; a dome; a face under an overhang is none; a pocket held to the fillet cuts
  beside it and not across the whole part; matching after a new file. vitest for the
  rows.

In order: 5.1, then 5.2 and 5.3 side by side, then 5.4 and 5.5 side by side, 5.6, 5.7,
5.8. About 5000 lines.

### Not known yet of stage 5

- How long the paths of a real part take in a browser. Forty levels at 30 to 100 ms an
  area are some seconds before any path is made; hence the bar.
- How much time the lifts between levels cost on the machine. If it is much, a tool
  stays down from one level to the next where the way is clear: a change to
  `clear.rs` that the hashes guard.
- Whether "only what is left" falls out of today's code for these levels. (It did not at
  first; it was built after the slices: see "Stage 5 as built".)
- How many of the kept builds the shank check speaks of.
- How large a part's triangles are as kept in the wasm side for building, beside the
  maps' 128 MB.
- How well stairs of one stepdown do on the owner's parts with no ball end mill to
  follow: that is stage 7.

### Left out of stage 5

- Finishing a slope smooth: stages 6 and 7.
- Adaptive clearing, and going to full depth first.
- A tool kept from where its shank would rub: the shank is reported, not steered.
- The holder and the Z travel: stage 8.
- A pocket to the model on drawn shapes.

### Stage 5, for the owner to agree

- **(a) How it is written.** `fromModel.toModel` with `allowance`, `start` and
  `deepest`, project file version 18, on top of 17, the chamfer along part of an outline; the helix into pockets took no version. This is the open half of decision 9.
- **(b) The allowance when nothing is typed: 0.** The tool then touches the part at each
  level and never cuts into it; slopes are left as stairs outside the part. Not
  proposed: 0.3 mm, the usual for a ball end mill to follow, since none follows yet.
- **(c) No pass along the walls.** Clearing to the part is a roughing cut: each level is
  cleared to its edge, and the step's finishing allowance is not used. Upright walls
  and flat floors are finished as today, by a pocket on the flat levels or a contour.
  Not proposed: a finishing pass at every level, which doubles the work on a slope for
  stairs all the same.
- **(d) Never through the stock.** Where the part's surface runs down to its own
  bottom, as a dome's does, the levels stop the step's tab thickness above it. The
  part stays held, and a contour with tabs frees it. Not proposed: down to the bottom,
  which cuts the part loose with nothing holding it.
- **(e) Sloped and curved faces as shapes: in this stage, last.** Decision 4 agreed them
  for stage 5. Slices 5.1 to 5.7 do not need them: the outline is enough to clear a
  whole part. Not proposed: left to stage 7, where a ball end mill is held to them.
- **(f) The shank check speaks for every file.** Not proposed: only for a pocket to the
  model.
- **(g) The panel and the bar**, as on the mockup shown with this proposal.

All of (a) to (g) were agreed by the owner on 2026-12-12.

### Stage 5 as built

Slices 5.1 to 5.7 are built; what was measured and found is in
[plan.md](plan.md), "A pocket down to the part". Where it differs from the slices above:

- **"Only what is left" is built** for a pocket down to the part. It was refused at first,
  in words, on the panel, for an agent and at Generate; the refusal is gone and the tick
  is usable.
  - At each of its levels it cuts only what the stock, as the steps before it in the list
    left it, still holds there. A second step with a small tool no longer clears the whole
    part again after a first step with a large tool.
  - It works as it does for an ordinary pocket. The list of steps gives the build the stock
    as it stands at the step's place. Built by itself, with the stock not known, it clears
    everything and warns "The stock as it stands at this step's place in the list is not
    known here, so the whole of its shapes is cleared."
  - Each level starts no higher than the material that really stands over where the tool
    goes, measured on the stock.
  - Material thinner than two cells of the stock's grid along a wall an earlier step cut is
    not seen, and is left: the same limit and the same note as an ordinary pocket's.
  - When the earlier steps took everything, no tool is loaded and the file has no moves,
    with the warning that begins "Nothing of its shapes is left to clear when the list
    gets here, so it cuts nothing." and goes on to the thin material not seen.
  - A file that is right only because of earlier steps names them: "Run this after "X" is
    done: it takes away material this file counts on being gone."
  - Each tool's cutting edges are still checked against its own deepest level where it
    really cuts. The shank and holder checks of the simulation hold as for every file.
  - The project file does not change: the version stays 19 and `fromModel.toModel` stays
    as it is from version 18.
  - Among the tools of one step, each tool still cuts only what those before it left.
- **The helix** of the setup is taken, as in any pocket.
- **No count of levels in the panel's line**: it reads "From 0 to 12 mm. 3 mm bit,
  steps down of 1.5 mm at most."
- **At most 4 parts and 1,000,000 triangles** are kept for building at once; a part
  beyond that is refused in words that say which limit.
- **Slice 5.8, sloped and curved faces as shapes, is built** (2026-12-13), last, after the
  slices above. It differs from the slice's plan as follows.
  - The bound beside the surfaces is the width of the widest end mill of the step, as the
    owner decided on 2026-12-13, not a typed margin and not each tool's own width.
  - `edges.rs` finds the groups (`Surface`: outline from above, top, floor, faces seen;
    a ring keeps its hole; corners within 2 µm hang together; a face under an overhang is
    none; a bevel a chamfer cuts is not found twice; a group smaller than the least floor
    area is none), `features.rs` writes them as shapes of kind `surface` with the key
    `surface@x,y,z`, `heights.rs` takes them for a pocket down to the part and refuses
    them in words anywhere else, and `build/down_to_part.rs` makes the clearing (`DownTo`): level by
    level only over them and beside them, no deeper than their lowest `floor` less the
    allowance, never into the part. All surfaces of one part are one clearing; with the
    outline of the same part in the step the file is the outline's, byte for byte.
    "Only what is left", the start and the greatest depth hold for it. It counts as
    clearing no floor for later steps.
  - `levels.rs` and `matching.rs` needed no change. `parts.rs` did: a pocket held to
    surfaces alone wants the surfaces' part.
  - No new version: the project file stays at 19, and an older app refuses such a pocket
    in words.
  - The card's words: "Sloped or curved: 12 faces, as 3 shapes a pocket down to the part
    can be held to." The page calls the shape a "Slope"; the part's row says "Slopes: 2".
  - The agent's commands tell of the kind and of `toModel` on surfaces; the check's
    words say no step cuts wood on slopes smooth yet.
  - Measured on the test fillet (a test part, in `cargo test`): a 6 mm bit held to the
    fillet 0.54 min against 1.05 min on the outline; 6 mm then 3.175 mm 1.94 against 2.45
    min; the narrow bit held to the fillet after a wide outline step with "Only what is
    left" 1.40 min against 4.13 min clearing everything. Builds take 81 to 194 ms
    natively.
  - No fast move through wood past the bound, at any number of levels, by two guards in
    `build/down_to_part.rs`. The stair (`BOUND_STAIR`, 0.012 mm): each level of each tool is kept that
    much further inside the bound than the one before, a quarter of the bit's width at
    most. The strict start (`start_held`): near the bound's edge the tool starts on a
    level above only where all it stands over, to its full radius, was swept there, the
    swept drawn in by the paths' tolerance, with no slack. Tested with both, with the
    strict start alone, and with neither (which fails, as it should), every rapid move
    judged with none of the 0.02 mm the simulation lets off since (`RAPID_SLACK`). What the
    guards stop is less than that, as far as is measured: over 9,068 such pockets, at
    stepdowns of 0.5 mm and up, the bit went 0.0097 mm into standing wood at most with
    neither guard and with the stair alone, not at all with the strict start alone, and
    0.0003 mm with both; over 626 at a stepdown of 0.1 mm, 0.0026 mm with neither. An outline's pocket computes what it
    did, and no kept file moved.
  - Past the stair's cap (some 66 levels of a 3.175 mm bit, 125 of a 6 mm one, counted
    over all the step's tools) the file is safe and slow, the bit feeding down from
    higher: at a 0.1 mm depth per pass the fillet's pocket takes a 3.175 mm bit 110 min in
    rings where 47 would do, and a 1 mm bit 2565 min where 95 would do. Not mended: it
    needs levels that end on the same rings at the bound, as an outline's do.
  - Mended, and not of this slice alone: a pocket down to the part, mostly in rows, was
    told of "a rapid move goes through the stock" where the bit came down touching the
    wall of the level above, on the test slot turned 45 degrees at 16 of 49 places on the
    part's outline and 24 of 49 held to its slope. The bit went up to 0.0112 mm past what
    that level swept, over 10,800 builds before the mend: two levels' areas lie up to 0.01 mm apart at a corner, and the
    file's arcs and thousandths and the simulation's chords round off the rest. The
    simulation now lets material reach 0.02 mm into the bit's side on a rapid
    (`RAPID_SLACK` in `sim/mod.rs`); no file changed. Swept again after it over 32,736 builds, at turns
    0 to 345 in steps of 15, in rows and rings, on outlines and held to slopes: none told.
  - Limits: a dome given as flat facets, each its own face, reads as rings of bevels and
    splits; wood above the part further than a bit's width from the slope is not cleared
    by such a pocket (the file names the steps it counts on); stairs a level high stay on
    the slope until a ball end mill follows (stages 6 and 7); nothing of stages 3 to 5
    has been on the machine.

## Stage 7 in slices

Written on 2026-12-25 from the code at `40de02fd`. Material held on the bed only.

### Decided by the owner, 2026-12-25

- One step does both kinds of pass: side by side, along X or along Y as the step says,
  where a face is gentle, and round the part at even heights where it is steep. The app
  picks for each region, so that no band is left rough, and the owner does not choose.
- The ball goes over slopes and curves only, and leaves flat floors and upright walls to
  the end mill. The step has a tick to go over everything inside its shapes instead.
- Built before the machine trials. The time of such a step is said to be an estimate.

Decided by default, with no objection: a step type of its own, "Finish to the model", for
a ball end mill alone; it never cuts into the part, and what it cannot reach stays and is
told by the end check; a ridge of 0.01 mm unless typed, the stepover following from it and
the other way round; stairs higher than the ball should take in one pass are warned of;
with a bar on the 4th axis it waits, with a line that says so.

### How finishing is built

- **The kernel** (`finish/kernel.rs`). A placed part in, and one question answered: with
  the ball's axis at (x, y), how low may its tip go before it touches the part, and what
  does it touch there (which triangles, and the way the surface faces). It knows nothing
  of the stock, the step or how the material is held. It works on the triangles, as
  measured for decision 10. Everything after it asks through that one function.
- **What is gone over** is told by what the ball touches, not by where its axis is: a
  place counts where the ball touches a sloped or curved triangle of the step's shapes.
  So a pass ends where the ball first touches the floor at a slope's foot, or a wall, and
  does not roll round the part's outer edge into the waste. With everything asked for, a
  place counts where the ball touches anything within the shapes.
- **Gentle and steep** (`finish/passes.rs`). A region is steep where the surface touched
  stands at more than 45 degrees. Pieces too small to be worth a region join the one round
  them, and neighbours overlap by a pass, so that no band between them is rough.
- **The ridge typed holds everywhere.** On a slope, passes a stepover apart seen from
  above lie further apart along the surface. So a region's side by side passes are laid as
  close as its steepest place across them asks, and its passes at even heights as close in
  height as its gentlest place asks.
- **Never into the part.** Every point of the path is asked of the kernel, and so are the
  stretches between points, which are cut shorter until the straight move stays off the
  part. The path is lifted by what thinning, the file's thousandths and that test may
  lose. The tip never goes below the stock's bottom less the step's tab thickness, as in
  a pocket down to the part.
- **Other parts and the stock.** The ball keeps off the other parts' outlines, as such a
  pocket does.
- **Moves.** A link between two passes stays on the surface where it is short and inside
  the region; any other goes up to the safe height. A move going down is slowed so that it
  goes down no faster than the tool's plunge feed. Rapids come down to 1 mm above the
  material that stands there, never into it.
- **The stock as it stands.** The step is built through the list, as a pocket of what is
  left is, and the material an earlier step left over the path is measured on that stock.
  Where more stands than the tool's depth per pass, a warning says how high and what to
  do. Built by itself, with the stock not known, it says so.
- **The project file**: version 30. `type: "finish"`, with `along` (`x` or `y`), `ridge`
  in mm (0.01 when not given), `everything` and `toolId`. The stepover is not kept: it is
  worked out from the ridge and the ball, so that the two can never disagree.

### The slices of stage 7

| Slice | What | Files | After |
|---|---|---|---|
| 7.1 | The kernel, on triangles and on a height map, both measured, one kept | `finish/` | – |
| 7.2 | The simulation's cost on a finishing file: measured, then cells under the move only, and moves not kept several times | `sim/`, `gcode.rs`, `toolpath.rs` | – |
| 7.3 | The step in the project file, version 30, in every place a step is named; its build refused in words | `project.rs`, `heights.rs`, `parts.rs`, wasm, `build/finish.rs` | – |
| 7.4 | The passes over a part: regions, both kinds, links, thinning, slowed going down | `finish/` | 7.1 |
| 7.5 | The step's file: feeds, the stock as it stands, the warnings, the bar's line, the estimate | `build/finish.rs` | 7.3, 7.4 |
| 7.6 | A finer simulation over the finished faces, so that ridges and a cut into the part are seen | `sim/`, `against`, `between/` | 7.2, 7.5 |
| 7.7 | The panel, as on the mockup the owner agreed | `web/` | 7.5, the owner's word |
| 7.8 | The agents' commands, the guide, the formats | `web/src/agent`, `mcp/`, `docs/` | 7.7 |

**7.6 as built: no finer map.** A map a quarter of the stepover a cell asks some 10 million
cells of a part of 100 by 100 mm, and still sees a steep face badly: there the height
jumps from cell to cell. The part itself is asked instead, of the file as it reads back:

- **A cut into the part** (`finish/into.rs`): every move of the step is asked of the kernel,
  which answers outright. Where a move goes in, its depth is measured the nearest way out,
  so that a hundredth in a wall's side is not told as the wall's height. Told from 0.02 mm,
  or the smallest difference where that is finer.
- **Material left** (`finish/looked.rs`): places on the faces, a quarter of a pass apart, are
  asked how near the ball came. Told above twice the ridge and 0.005 mm: a pass left out
  leaves four times the ridge. What the ball cannot reach is passed over here, and told by
  the stock's cells as before.
- What is found is kept as marks (`timeline/finished/marks.rs`), the worst of each half
  millimetre across and of each half millimetre of height, floors and slopes apart from
  walls and walls apart by the way they look. A later step's moves lower them, a wall's
  material in layers, and they join what the cells find: the worse of the two is told,
  never both. Past 200,000 marks the stretches of height are made longer.
- A finishing is not told that it stops short of what another side cut (`between/end.rs`):
  it has no depth to type. What stands there is told of the part, and of the last other
  step that cut there from that face.
- The moves are taken by strips of 200,000 and the places are at most 1.5 million, so that
  memory has a bound.
- Measured on a hill of 100 by 100 mm, ridge 0.01 mm, 225,000 moves: about 1 s more in the
  page's core, where building and simulating the step took 12 s, and 150 MB at the most
  before and after.

The try file of short moves in the air is made beside these, for `machine-tries/`.

## In every stage

Not repeated in each stage of the checklist beyond one line.

- **Tests** in the suite of each part changed, then a tester and a reviewer, as
  `CLAUDE.md` asks.
- **Parts for tests.** The core is tested on parts in the app's own format. The reader is
  tried on STEP files of the project's own making, so that their licence is not in
  question.
- **A new or changed step type** goes through every place a step type is named: the list
  is the commit that added drilling, 93329ce.
- **Agents.** The commands in `web/src/agent/commands.ts`, their snapshot
  `mcp/src/commands.json`, and [agent-brief.md](../agent-brief.md). A file handed through
  the relay is at most 32 MB.
- **Undo.** What the change does to the states kept for undo, which are whole projects.
- **Docs.** [formats.md](../formats.md), [guide.md](../guide.md), [api.md](../api.md) and
  [server.md](../server.md), where the stage touches them.
- **Time and memory** on a full board, noted in [plan.md](plan.md).

## Where it meets the code

Read from the code on 2026-11-29. Names, not line numbers, which move.

| What | Where | As it is now |
|---|---|---|
| A new step type | `project.rs` `Task`, `build/mod.rs` `build_with`, `web/src/state/model.ts`, `DesignPanel.tsx`, `web/src/agent/commands.ts`, `docs/formats.md` | Drilling touched 25 files. The list is its commit, 93329ce. |
| A change to the project file | `project.rs` `PROJECT_FORMAT_VERSION`, `MIGRATIONS`, `write_fixtures` | Version 4 when this was written. Open lines had raised it with a migration that changes nothing, so that an older app refuses the file and does not misread it. Models raised it to 5 the same way. |
| A shape | `project.rs` `DesignRegion`; `web/src/state/arrange.ts` | An outline, holes, a layer. No height, nothing but 2D, until stage 3. Moving, turning and removing shapes, and the steps they empty, are worked out on these. |
| A model's areas | `model.rs` `Model` | Built for this plan: from triangles, the areas at a height, the floors that can be seen, the outline. No face numbers or kinds yet. |
| An operation's depth | `project.rs` `Task` | One depth and one start to a step, for all its shapes. |
| The stock's size | `project.rs` `Design`, `placed_size` | The drawing's page. There is no stock without a drawing. |
| Clearing | `ops/clear.rs` `centres`, `clear_centres`, `raster_centres`, `ramp_in`; `build/clearing.rs` `clear_after` | One set of regions cut to several depths, each tool from the top down. `clear_after` is tied to one depth and keeps the walls for a pass of their own. |
| The stock an operation starts from | `build/mod.rs` `build_with` and its `standing`; `timeline.rs` `top_in` | An operation is not given the stock, and its file is made from the step alone. One facing is given one number, the highest wood in a rectangle, and for that the steps before it are simulated ahead. |
| A tool in the simulation | `sim/mod.rs` `ToolProfile`, `lowest_over` | Flat, V, corner-rounding, and since stage 6 a ball end mill as it is: a ball (`ball`, its radius) as wide as the tool. `round` is still a cove, not a ball. The lowest point over a cell is worked out outright, with no search, and held against a brute-force sweep to 0.002 mm. A move is tried against the cells under it that it could lower (`sim/under.rs`). |
| A ball end mill in the tool list | `tools.rs` `ToolKind::BallEnd`, `is_used_by_operations`; `model.ts` `CUTTING_KINDS` | Cut with since stage 6, by a contour only (a groove: `build/contour.rs` `groove_kind`; every other operation refuses it in `ball_refused`). Its `tipAngle` is still no taper: [formats.md](../formats.md) keeps it on every kind for the Makera apps, "which store 60 on end mills". The tool library file stays at version 3: a ball end mill was always a kind it could hold. |
| Feeds for a ball | `feeds.rs` `Ball`, `SCALLOP_HEIGHT`; `tools.rs` `cutting_width_at`, `scallop_height`, `stepover_for_scallop` | Judged and suggested from the width the bit cuts at its depth, not its diameter; the feed per tooth raised at most twofold for the chip the curve thins; the stepover from a ridge of 0.01 mm. |
| Adaptive rows | `build/context.rs`, the tool check of `Context` | A row for adaptive clearing is refused: "This app has no such toolpath". |
| The grid | `sim/mod.rs` `HeightMap::cell_for` | About 2 million cells, none finer than 0.05 mm: 0.13 mm on a 200 by 150 mm board, 0.18 mm on 300 by 200. A height is taken at each cell's centre. |
| A map of differences | `analysis.rs` `Fit`, `FitView.tsx` | The fit check compares two height maps and draws the gap in colours. |
| The 3D view | `Viewer3D.tsx` | One surface from the heights, coloured by depth or by whose wood it is. |
| A tool's length | `tools.rs` `Tool`; `sim/mod.rs` `rubbed` | Flutes, shoulder, shank and length are known; no stick-out is kept, a bit being seated anew at each tool change. Each file says the range one must stick out (`stick_out.rs`, `sim/holder.rs`). Wood is looked for above the flutes within the cutting width only; the holder is kept off the wood by the machine's `holderDiameter` and the rest. |
| The machine's travel | `project.rs` `Machine` | X, Y and Z (`travelZ`), and the holder's size and height over the bed. Files are checked against them once the holder is set. Clamps and what is under the stock are not known. Since 2026-12-26 the machine has no `travelZ` and no height over the bed. |
| Where a project is kept | `web/src/storage/` `db.ts`, `fs.ts`, `server.ts`, `sync.ts`; `inlay-server` `store.rs`, `api.rs` | One text per project in each of three places, compared whole to sync. Beside it, in each place, the STEP files of its models, one file to a fingerprint: `placeModels.ts` is what puts them there and fetches them back. |
| What the core holds | `web/src/core/coreClient.ts`, `worker.ts` | Calling off work ends the worker and starts another, and what the old one held is lost. |

## To learn on the machine

- **The first part from a STEP file**, cut with stage 3's operations and measured against
  the drawing.
- **How fast the machine runs short moves.** A finished surface is hundreds of thousands
  of short straight moves: a curve that changes height is not written as an arc, and
  whether the firmware reads arcs in the upright planes was not found out. In the Carvera
  Community Firmware's source (master, read 2026-11-29) the file is read line by line
  from the machine's own storage, lines of up to 128 characters; the planner's queue
  holds 32 moves by default (`planner_queue_size`), so it can slow down over no more than
  those; the junction deviation is 0.05 mm by default; and nothing there makes longer
  moves of short ones. The machine's own settings may differ from these defaults, and
  its acceleration is not known here.
  - First in the air: files of short moves at several lengths and feeds, some changing
    height, each timed against the time the app gives. The app takes every move to reach
    its feed, so it will be too low, and by how much is what stage 7's times need.
  - Then in scrap, for the surface it leaves.
  - And how long a file of that size takes to reach the machine.
- **What a finishing file costs to simulate.** Not on the machine: measured on 2026-12-26,
  before stage 7 is built on it, with made-up files of short moves of a ball over a wavy
  surface, 280 by 180 mm of a 300 by 200 mm stock on about 2 million cells. Seconds of
  the processor, on a busy machine, for the simulation with a holder 16 mm across and a
  spindle over it, before and after it was changed (moves as made: thinning leaves
  146,000 to 189,000 of the 200,000 in the file, and nearly all of the others):

  | Moves | Ball 1 mm | 3 mm | 6 mm |
  |---|---|---|---|
  | 200,000 | 9.1, now 1.6 | 9.7, now 1.3 | 13.8, now 4.0 |
  | 500,000 | 23.6, now 2.4 | 23.9, now 4.3 | 54.9, now 8.3 |
  | 1,000,000 | 48.2, now 2.8 | 48.9, now 7.2 | 117.6, now 15.2 |

  In the page's core (wasm) half a million moves of the 3 mm ball took 30 to 52 s and
  take 5 to 6, by the clock.
  - The time went to two things: working out a ball's lowest point, outright since stage
    6, at every cell of the box round a move, though most stood lower already; and, up to
    three quarters of it, the holder, which looked again at every block of cells within
    the spindle's reach. Now only the cells under a move that it could lower are worked
    out (`sim/under.rs`), and only blocks within reach that could ask more. Every result
    is the same to the bit, which tests hold against the plain loops.
  - Writing a million moves, checking the text and reading it back takes 2 to 3 s.
  - Through the list a million moves took 504 MB at the most and 474 MB kept, and take
    382 and 305: the step's stretch and its file hold the same moves once, and a written
    file keeps no second list of them. What is kept yet is each step's own moves, its own
    file and the joined one.

## Later: more than one setup

Out for now, by the owner's decision. Kept here so that what was learned is not lost.

A setup is one way the part sits on the machine: which face is up, where zero is, and what
the stock looks like from there. A second setup needs a stock that knows what was cut from
another side, which one height map cannot hold. That is the cost, and it is shared by:

- **Cutting from both sides**, with pins or an edge to line the sides up. The flip would
  be a step done by hand in the list, as gluing and sawing are.
- **An indexed 4th axis**: turn, lock, cut a face.

Two more uses of a 4th axis are not setups, and are neither planned nor before the stages
above:

- **Carving round it.** It needs what stages 5 to 7 build.
- **Wrapped work**, where the drawing is the unrolled surface and Y becomes A. It leans
  least on the rest. A flat-cut plug does not seat in a curved pocket, so inlays are its
  weak case.

Known of the machine: from version 2.1.0c the firmware limits A on a cutting move so that
the speed at the surface keeps to `F`
([its page on rotary feed](https://carvera-community.gitbook.io/docs/firmware/features/rotary-a-feed-rate)).

Known of the app: a position would become four numbers, in the move list, the post, the
interpreter and the simulation.

## Checklist

### To decide

- [x] Which reader: OpenCASCADE as occt-wasm
- [x] The licence of the reader: used, as a file of its own
- [x] Where the model is kept: in a store beside the projects, and inside a project
      that is written to a file
- [x] How features lie in the drawing: as shapes, marked as the model's
- [x] A model that changes: features are matched by height and outline, and a step
      that lost its shapes says so
- [x] A step's depth: a link, for a step on a model's shapes
- [x] One depth to a step, or a depth to each shape: a depth to each shape
- [x] A hole right through the part: floor, and what is selected says how deep
- [x] How a step tied to the model is written (stage 3), and how "to the model" is
      written in a pocket (stage 5): `fromModel`, and `fromModel.toModel`
- [x] The kernel for finishing: on the triangles
- [ ] A bull-nose end mill

### 0. A trial

- [x] A test part of the project's own making, as STEP: a counterbore, a pocket open to
      the side, a floor with a fillet, a drafted wall, an island, holes through and
      blind, flat and pointed, a bevel, a rounded edge; and a file with two bodies
- [x] Real STEP files of the owner's: five
- [x] All read under Node; memory and time noted
- [x] Read in a worker in the browser; memory and time noted, and the size of the
      download worked out as a server would compress it
- [x] Faces listed with kind and numbers; edges with kind, numbers and the faces each
      lies between
- [x] Triangles got per face, to a tolerance that is asked for
- [x] Units, axes and bodies read
- [x] The area at each flat height worked out from triangles, on parts made by hand, and
      the time it takes in a native build
- [x] The same on the triangles of the STEP files, in a native build
- [x] The same timed in the browser
- [x] The table of features held against the parts, row by row
- [x] No other reader was tried: under Node the first did not fall short
- [x] Decisions 1 to 4 taken

### 1. STEP in

- [x] The app's own format for a part, as the importer hands it to the core, in
      [formats.md](../formats.md)
- [x] The importer, in a worker of its own, loaded on the first import
- [x] The reader's module under a name that stays from build to build: its own, with
      its version
- [x] With what is given out: a notice of OpenCASCADE and occt-wasm and of the reader's
      own JavaScript, the LGPL's text, and where the source of the version in use is. Not
      of comlink, which the app has none of
- [x] The app's server sends the reader's module compressed
- [x] Which body, which way is up, and the units: a part comes in as all of its file's
      bodies, on its thinnest side, with its size said in millimetres, and the body and
      the side are chosen beside the part afterwards
- [x] The fingerprint of a model's file, worked out by the core
- [x] A store for models in the browser: the STEP file's bytes under a fingerprint of
      them, written once
- [x] Which models a kept project uses, worked out from its own text whenever it is kept
- [x] Taking away the models that no project kept in the browser uses, and none that it
      is told are still wanted
- [x] The browser's database raised to hold the store, and a tab that holds it in an
      older version said, not waited on
- [x] The app puts a model in the store when a STEP file is imported
- [x] The app sweeps when it starts, keeping the open project's models and what was kept
      within a day, and only where the browser is the one place projects are kept in:
      with a folder or a server it does not sweep the browser, and stage 2 sweeps that place
- [x] What is worked out from a model kept beside it, to be thrown away at any time
- [x] Project file version 5: the model's fingerprint and the part's place, a migration,
      a fixture
- [x] The part's place in the file: position, turn, which face is up, and how far it is
      lifted off the stock's bottom; and the one turn that each face up means
- [x] Trimming the board moves the models with the shapes, and makes room for them
- [x] Whatever else moves or sizes the whole drawing takes the models with it: nothing
      else does, and making an old drawing anew leaves them where they lie
- [x] A part is placed when it is imported: its thinnest side up, in the middle of the
      page, standing on the stock's bottom
- [x] The part's place changed in the app: moved, turned, another side up, lifted, and
      the part taken away
- [x] A project with only a model gets its page from the part
- [x] Worked out by the core: thicker than the stock, off the board, lifted off the bottom
- [x] Said by the app when a part is imported
- [x] Said by the app in the panel, beside the part, whenever the part or the stock is
      changed, and to an agent that places a part
- [x] The core is given the part once and keeps it, and is given it again when its
      worker is started anew
- [x] The part's outline in the drawing, with the ways right through it
- [x] The part in 3D: the stock as a block seen through, with the parts in it
- [x] The part in the view of the simulated stock, and in the picture for the project
      list
- [x] The workings of a project file with its models inside: putting them in, taking
      them out, checking them against their fingerprints, and telling which a project
      lacks
- [x] The app writes a project to a file with its models inside; several at once are a
      zip of such files
- [x] The app takes the models out of a file that is opened and puts them in the store
- [x] A project whose model is missing opens, says so, and takes the STEP file when it is
      brought
- [x] A project whose model is missing builds what does not need it
- [x] In [formats.md](../formats.md): the section of models, and that what is kept is
      the file without it
- [x] An agent can import a model, is told of the parts, and can place one and take it
      away
- [x] Tests, agents, undo and docs, as under "In every stage"

### 2. Models in every place

- [x] Models kept in a folder, beside the projects: a file to a fingerprint, in `models/`,
      checked against its name when it is looked at, and written once
- [x] Models kept on a server, the same way: saved, read, listed, removed by a sweep into
      `backups/`, with limits of their own, 64 MiB for one model and 4 GiB for all; in
      [api.md](../api.md) and [server.md](../server.md)
- [x] A model is kept only if its bytes are right: on the server and in a folder a file
      with other bytes than its name says is lacking, checked once for as long as the file
      stays as it is, and put over when the model is put
- [x] The limit for one model, 64 MiB, at import on the page and on the server alike, which
      reads a body whole into memory; a model over it is never sent
- [x] After a project is put in a folder or on a server, and when one is opened from it,
      the models it names that the place lacks are put there from the browser's store; a
      model that could not be put is owed and tried again, but a refusal the server words
      is final for the visit, and what fails otherwise waits a minute
- [x] A model wanted and not in the browser's store is fetched from the place, checked,
      kept in the browser and read
- [x] Models synced between places with the projects that use them: copied from the other
      place, or from the browser's store
- [x] The sweep in a place: the models no project kept there names, but those the open
      project names and those kept within a day; it counts every project file there is
      and takes nothing where it cannot look; run when the app starts, for the place in
      use
- [x] A project written to a file when the place cannot answer for a model: the model is
      named as lacking and the project written
- [x] Tests, agents, undo and docs, as under "In every stage"

### 3. Features as shapes with heights

Grouped under the slices of [Stage 3 in slices](#stage-3-in-slices), in order.

**3.0 G-code held as it is**

- [x] The G-code, warnings and notes of 184 builds of drawn shapes held by hashes, so
      that a test says when a step on drawn shapes changes, with which of them are meant
      to be refused

**3.1 The model's shapes in the file, version 6, and a cut for each shape**

- [x] A shape can carry the height of its top and of its floor, and that it is the model's
- [x] The part's layer in the file: `Layer.model`. That it is one locked layer to a part
      is the page's to keep, from 3.3b
- [x] The file says that a step is tied to the model (`fromModel`), and its version is
      raised to 6 so that an older app refuses it
- [x] The file says of a tied step whether its tool may pass a part's open edge or stays
      inside the part (`openEdges`)
- [x] `shape_cuts`: a start and a depth for each shape, from the task for drawn shapes and
      from the model's heights for a tied step, with its refusals (mixed, lost, too high,
      nothing to cut, a part that is gone, an inlay on a model's shape)
- [x] A part that does not fit the stock is refused when a step is built from it
- [x] Until 3.2a cuts to the model, a step tied to it is refused when it is built

**3.2a Pocket and contour take a start and a depth for each shape**

- [x] Pocket and contour take a start and a depth for each shape, in the toolpaths, the
      simulation and the time
- [x] A pocket or contour on a model's shapes is tied to the model: it takes each
      shape's start and depth from it, with an offset in place of a number
- [x] Tool containment at a part's open edges: outside, the cut runs past the edge by
      the shape's margin; inside, the area is cut off at the part's outline
- [x] An open area is kept off the other parts and within the stock, and says when
      what is left of its run is less than the tool's radius
- [x] A shape no tool fits, one with nothing to cut and one of which nothing is left
      are named and left out, and the rest of the step is cut

**3.2b Drilling and chamfer take a start and a depth for each shape**

- [x] Drilling and chamfer take a start and a depth for each shape, in the toolpaths, the
      simulation and the time
- [x] A drilling tied to the model drills each hole as it ends: right through, to its
      point and no wider than the hole, or to a flat floor with a word about the point
- [x] A chamfer tied to the model shapes each edge from its own height, width and side,
      and refuses an edge its bit does not fit, a tip below the floor beside the edge,
      and a bit whose body would reach a wall of the part or another part

**3.3a The core finds areas, the outline and holes right through**

- [x] The area at each flat height: closed ones as they are, open ones carried into the
      waste, islands kept
- [x] An area holds what is deeper inside it, a hole right through too, and a shape
      inside another starts from that one's floor
- [x] The part's outline from above, its outer edge alone: a way through is a shape of
      its own, and a round one says so with its diameter
- [x] Each feature has a key that is the same after a move, a turn or a lift
- [x] The page's side of it: the call through the core's worker (with 3.3b)

**3.3b The page writes a part's shapes and carries them**

- [x] Features follow the part when it is moved or turned, and steps keep their shapes
- [x] Features are written when a part is placed, and anew for another side up or body
- [x] A model's shapes cannot be changed by hand, by the user or by an agent: the guards
      in `arrange.ts`, in the layers and in the agent's commands
- [x] A part taken away takes its shapes and its layer with it
- [x] A part without shapes says so on its card, with a button that writes them: nothing
      is written by itself

**3.4a A step takes its heights from the model; the panel shows them**

- [x] A step is tied when a model's shapes are chosen into it, and mixed shapes are refused
- [x] An inlay refuses a model's shape when it is chosen
- [x] The panel shows the heights a step will cut, shape by shape, with what is left
      above the floors in place of a depth
- [x] The panel's choice of tool containment: outside the part or inside it
- [x] A step is not ready while a shape of it is lost or its part is gone
- [ ] On the machine: a first part cut from its STEP file and measured against the drawing

**3.4b Agents see and set the heights**

- [x] An agent sees the heights, each shape's and each step's cuts, makes a step tied
      by naming a model's shapes, and sets what is left above floors and the tool's
      containment

**3.5a The reader gives faces**

- [x] The reader hands on the faces of a part as they are, and parts kept before are read
      once more
- [x] A part is used without its faces where they do not fit its triangles, and the
      card says that they were set aside

**3.5b The core finds holes**

- [x] Holes: drilled where they go through or end in a drill's point, areas otherwise
- [x] A round hole says how it ends, right through, flat or in a point, with the
      cylinder's own diameter; a hole is told from a pin by the triangles
- [x] What is found and cannot be given, a hole that opens downward, lies closed inside
      or is at a slant, is named on the part's card

**3.6 Level edges, and what cannot be seen from above**

- [x] Level edges with a bevel or a rounding, with width and angle or radius
- [x] A bevel or a rounding its bit does not fit is refused, with the bit that would
- [x] What cannot be seen from above is named
- [x] A bevel along part of an edge, and sloped or curved faces, are named on the part's
      card
- [x] A bevel or a rounding along part of a rim, one even strip, is an edge with a
      stretch, which a tied chamfer cuts along it alone
- [x] A chamfer's bit is held against everything of the part within its reach, and what
      a round bit leaves in a corner is said
- [x] The panel says, before a file is made, when no V-bit of the tool list has a
      bevel's angle, or no bit a rounding's radius

**3.7 A changed file: matching, and shapes that are lost**

- [x] When the file changes, features are matched to the old, and a step that lost its
      shapes says so
- [x] A new version of a model's file can be brought, by the user and by an agent
      (`model_replace`)
- [x] The part stays where its file's origin was in the stock, and the notice says what
      of the part and of its shapes changed, and how many of them in steps

**3.8 "Changed since it was last generated"**

- [x] A step tied to the model says when what it cuts has changed since it was last
      generated, and generating clears it
- [x] What was cut is remembered with the stock's thickness it was cut in, only when
      files are asked for, and is left out of what a kept step is known by

**All of stage 3**

- [x] Tests, agents, undo and docs, as under "In every stage"

Stage 3 is built but for its one line that is the owner's: a first part cut on the
machine from its STEP file and measured against the drawing.

### 4. The check against the model

Cut into slices under [Stage 4 in slices](#stage-4-in-slices), with the owner's answers
of 2026-12-01. These lines are grouped under the slices when the stage is asked for.

- [x] A piece cut free is a check on the step that frees it, with its size and place
- [x] The model's height map on the simulation's grid, made once for a part and a place
- [x] Simulated stock minus the model, over the part, at the end of the list; as a
      picture after any step
- [x] The model moved a cell to every side, so that walls are not reported
- [x] The smallest difference said is a setting of the project, 0.05 mm unless it says
      otherwise
- [x] On the card: the most left, the most cut into, and where
- [x] The difference in colours in the 3D view
- [x] Faces no step reaches are named
- [x] An agent gets the numbers and the picture
- [x] Tests, agents, undo and docs, as under "In every stage"

### 5. Pocket to the model

- [x] "To the model" as a pocket's depth, with an allowance, in the project file
      (`fromModel.toModel`, version 18)
- [x] A start and a greatest depth: the levels begin at the start, where the wood above
      is gone already, and none lies below the greatest depth though the model does
- [x] The levels: every stepdown, and the height of every flat face
- [x] The area at each level from the triangles, drawn in by the allowance
- [x] A driver for levels beside `clear_after`: each tool its levels from the top down,
      area by area
- [x] What earlier tools left, worked out level by level, among the tools of one step.
      "Only what is left", after other steps, was refused for such a pocket at first
- [x] "Only what is left" for a pocket down to the part: at each level only what the stock
      still holds there when the list gets to it, each level starting no higher than the
      wood that really stands over the tool; the refusal is gone, on the panel, for agents
      and at Generate
- [x] No rapid move through the stock on the test part, by the simulation
- [x] Wood that a tool's shank or shoulder meets is reported
- [x] Flutes checked against each tool's deepest level
- [x] Progress shown while paths are made
- [x] Tests, agents and docs, as under "In every stage". Undo: an edit of a step is
      not undone in the app, of this pocket as of any other
- [x] Sloped and curved faces as shapes of the part (slice 5.8): kind `surface`, one for
      each group seen from above; a pocket down to the part may hold them, and clears
      over them and as far beside them as its widest end mill is wide; no new version.
      See "Stage 5 as built"

### 6. Ball and tapered-ball tools

The owner put the tapered ball off on 2026-12-13: stage 6 is built for the ball end mill alone.

- [x] A ball in `ToolProfile`, checked against a brute-force sweep
- [ ] A tapered ball as a kind or a field of its own: the tool list's file version, its
      imports and exports, the header of a file (put off by the owner on 2026-12-13, not built)
- [x] A ball end mill may be chosen for an operation
- [x] Feeds from the width that cuts at a shallow depth
- [x] Stepover from the height of the scallop
- [x] Tests, agents, undo and docs, as under "In every stage" (for the ball end mill)

### 7. Finishing to the model

- [ ] On the machine: short moves in the air, timed against the app's time
- [ ] On the machine: short moves in scrap, and the tolerance they give
- [x] A finishing file's simulation measured: time and memory
- [x] The simulation changed as that asks: cells under the move only, those it cannot
      lower passed over, the holder looked for only within its reach, moves not kept
      several times. A ball's lowest point is worked out outright since stage 6
- [x] The kernel chosen by measurement, and kept behind one function
- [x] The operation, inside shapes: parallel passes along X or Y where the surface is
      shallow
- [x] Passes along the levels where it is steep
- [x] Stepover and scallop height, each setting the other
- [x] Points thinned to the tolerance
- [x] Feed slowed going down; short links stay on the surface
- [x] The check sees scallops, and a cut of some hundredths into a slope: by the part
      itself and not by a finer simulation, see "7.6 as built"
- [x] Tests, agents and docs, as under "In every stage". Undo: an edit of a step is
      not undone in the app, of this step as of any other

### 8. Holder and Z travel

- [x] No stick-out kept on a tool (a bit is seated anew at every tool change): the machine
      has the holder's and the spindle's size, its height over the bed and the least it
      grips, and each file says the range every bit must stick out
- [x] The holder kept off the model and the stock, and reported by the simulation
- [x] The machine's Z travel, and files checked against it
- [x] Tests, agents, undo and docs, as under "In every stage"

### Adaptive clearing, if it is wanted

- [ ] A third pattern of a pocket, at a constant side load
- [ ] Rows for adaptive clearing accepted by it
- [ ] In a pocket to the model: full depth first, then up through the levels, with a way
      in of its own
- [ ] Tests, agents, undo and docs, as under "In every stage"

### Later, in no order

- [ ] An operation is given the stock earlier steps left, and does not cut air. It
      changes how files are made and kept: today a file depends on its step alone
- [ ] In finishing: a smaller ball only where the one before could not reach
- [ ] A chamfer along an edge that climbs
- [ ] Steps offered for a model's features, in place of making each by hand
- [ ] Arcs in the upright planes, if the firmware reads them
- [ ] STL and grayscale pictures as models
- [ ] More than one setup

## Left open, as the roadmap had it on 2026-12-27

The plan is [design/3d-plan.md](3d-plan.md), which says what in it is agreed and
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
  W121 in the roadmap), and no inlay cuts with one.

## Sources

- [step-conformance](https://github.com/dan335/step-conformance): STEP readers scored
- [occt-wasm](https://github.com/andymai/occt-wasm), its
  [Rust crate](https://docs.rs/crate/occt-wasm/3.0.0), and
  [opencascade.js on file size](https://ocjs.org/docs/getting-started/file-size)
- [ogeom](https://docs.rs/ogeom/latest/ogeom/) and
  [its repository](https://github.com/gilbertorconde/ogeom-rs), for its licence;
  [solidcraft](https://github.com/tangency-labs/solidcraft);
  [brepkit-io](https://docs.rs/crate/brepkit-io/3.0.0), for its licence
- [OpenCAMLib](https://github.com/aewallin/opencamlib): tools dropped and pushed onto triangles
- [Inverse offsetting on Z-map models](https://koreascience.kr/article/JAKO200711850422644.pdf)
- [CNC toolpaths from heightmaps](https://incoherency.co.uk/blog/stories/cnc-heightmap-toolpaths.html):
  one maker's account, with what went wrong
- [3D toolpaths compared](https://www.cnccookbook.com/3d-cnc-milling-machining-cam-toolpaths/)
- [Carvera Community Firmware](https://github.com/Carvera-Community/Carvera_Community_Firmware):
  `Planner.cpp`, `Conveyor.cpp`, `Player.cpp`
