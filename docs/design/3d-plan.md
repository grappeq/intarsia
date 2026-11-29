# 3D machining from a model: the plan

What is to be built so that a part drawn in CAD can be cut from its STEP file, in what
order, and why in that order. Written 2026-11-29, before any of it was begun.

The checklist at the end is where progress is kept: tick a line when it is done. What was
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
shank, shoulder and length are in the tool list already (`Tool`); only its stick-out and
the holder are not. The simulation looks today for wood within the cutting width above
the flutes (`rubbed`), not for wood the wider shank meets. So the shank is checked from
stage 5 on, and the holder and the machine's Z travel in stage 8.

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
The first four are decided; the rest are not.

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
     on them: choosing, layers, the agents' numbers, the pictures in the project list,
     and an inlay into a model's pocket.
   - Each such shape carries a key that says which feature of which model it is. By it a
     shape is known again after a move, and by it this could be changed later to
     features that are not in the drawing, with a migration of the file.
   - A face that is curved or sloped in height is a shape too: its outline from above,
     marked as a surface, with the heights it runs between. The shape says where; an
     operation "to the model" takes its depth from the model.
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
     so much left above the floor, so much past the bottom for a cut right through.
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
     and cuts the rim alone is on the [roadmap](../roadmap.md), to be built when a part
     asks for it.
   - The window's own cut frees the wood inside it whichever way was chosen, thinner by
     the step's depth here. A contour has tabs for that, and a pocket right through
     leaves nothing loose.
9. **How "to the model" is written in a pocket** (with stage 3, by decision 6). A
   pocket's depth is a number today. An older app must refuse a file that says "to the
   model" and not cut the number, so the file's version is raised. Stage 1 raised it
   once, for the models; a step tied to the model raises it again, with stage 3. How it
   is written is still to be decided.
10. **The kernel for finishing** (in stage 7): on the triangles, or on a height map of
    its own. For a ball, dropping it onto triangles is exact and a known method
    ([OpenCAMLib](https://github.com/aewallin/opencamlib)). No recommendation before the
    two are measured.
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
| A new step type | `project.rs` `Task`, `build.rs` `build_with`, `web/src/state/model.ts`, `DesignPanel.tsx`, `web/src/agent/commands.ts`, `docs/formats.md` | Drilling touched 25 files. The list is its commit, 93329ce. |
| A change to the project file | `project.rs` `PROJECT_FORMAT_VERSION`, `MIGRATIONS`, `write_fixtures` | Version 4 when this was written. Open lines had raised it with a migration that changes nothing, so that an older app refuses the file and does not misread it. Models raised it to 5 the same way. |
| A shape | `project.rs` `DesignRegion`; `web/src/state/arrange.ts` | An outline, holes, a layer. No height, nothing but 2D. Moving, turning and removing shapes, and the steps they empty, are worked out on these. |
| A model's areas | `model.rs` `Model` | Built for this plan: from triangles, the areas at a height, the floors that can be seen, the outline. No face numbers or kinds yet. |
| An operation's depth | `project.rs` `Task` | One depth and one start to a step, for all its shapes. |
| The stock's size | `project.rs` `Design`, `placed_size` | The drawing's page. There is no stock without a drawing. |
| Clearing | `ops/clear.rs` `centres`, `clear_centres`, `raster_centres`, `ramp_in`; `build.rs` `clear_after` | One set of regions cut to several depths, each tool from the top down. `clear_after` is tied to one depth and keeps the walls for a pass of their own. |
| The stock an operation starts from | `build.rs` `build_with` and its `standing`; `timeline.rs` `top_in` | An operation is not given the stock, and its file is made from the step alone. One facing is given one number, the highest wood in a rectangle, and for that the steps before it are simulated ahead. |
| A tool in the simulation | `sim/mod.rs` `ToolProfile`, `lowest_over` | Flat, V and corner-rounding. A ball end mill is simulated as a cylinder; `round` is a cove, not a ball. A move is tried against every cell in the box round it. |
| A ball end mill in the tool list | `tools.rs` `ToolKind::BallEnd`, `is_used_by_operations`; `model.ts` `CUTTING_KINDS` | Kept and written for other programs, cut with by nothing. Its `tipAngle` cannot be taken for a taper: [formats.md](../formats.md) keeps it on every kind for the Makera apps, "which store 60 on end mills". So a tapered ball needs a kind or a field of its own. |
| Feeds for a ball | `feeds.rs` | A flat end mill of the full width, with depth held to half the width. |
| Adaptive rows | `build.rs`, the tool check of `Context` | A row for adaptive clearing is refused: "This app has no such toolpath". |
| The grid | `sim/mod.rs` `HeightMap::cell_for` | About 2 million cells, none finer than 0.05 mm: 0.13 mm on a 200 by 150 mm board, 0.18 mm on 300 by 200. A height is taken at each cell's centre. |
| A map of differences | `analysis.rs` `Fit`, `FitView.tsx` | The fit check compares two height maps and draws the gap in colours. |
| The 3D view | `Viewer3D.tsx` | One surface from the heights, coloured by depth or by whose wood it is. |
| A tool's length | `tools.rs` `Tool`; `sim/mod.rs` `rubbed` | Flutes, shoulder, shank and length are known. Stick-out and the holder are not. Wood is looked for above the flutes within the cutting width only. |
| The machine's travel | `project.rs` `Machine` | X and Y only. |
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
- **What a finishing file costs to simulate.** Not on the machine, but to be measured
  before stage 7 is built on it. The largest file so far, 1.2 million lines with a flat
  3.175 mm bit, took 13 s. A ball has no worked-out lowest point on a move that changes
  height and would be searched for, cell by cell, over a box that is mostly not under
  the move; a finer grid multiplies that. The moves of a file are also kept several
  times over. Minutes, and hundreds of megabytes, are to be expected unless the
  simulation is changed.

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
- [ ] How "to the model" is written in a pocket
- [ ] The kernel for finishing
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

- [ ] A shape can carry the height of its top and of its floor, and that it is the model's
- [ ] A part that does not fit the stock is refused when a step is built from it
- [ ] The area at each flat height: closed ones as they are, open ones carried into the
      waste, islands kept
- [ ] An area holds what is deeper inside it, a hole right through too, and a shape
      inside another starts from that one's floor
- [ ] The part's outline from above
- [ ] Holes: drilled where they go through or end in a drill's point, areas otherwise
- [ ] Level edges with a bevel or a rounding, with width and angle or radius
- [ ] What cannot be seen from above is named
- [ ] Features follow the part when it is moved or turned, and steps keep their shapes
- [ ] When the file changes, features are matched to the old, and a step that lost its
      shapes says so
- [ ] Pocket, contour, drilling and chamfer take a start and a depth for each shape, in
      the toolpaths, the simulation and the time
- [ ] A step on a model's shapes is tied to the model: it takes each shape's start and
      depth from it, with an offset in place of a number
- [ ] The file says that a step is tied to the model, and its version is raised so that
      an older app refuses it
- [ ] A step tied to the model says when what it cuts has changed since it was built
- [ ] The panel shows the heights a step will cut, shape by shape
- [ ] The panel says when no V-bit has a bevel's angle, or no bit a rounding's radius
- [ ] An agent sees the heights
- [ ] On the machine: a first part cut from its STEP file and measured against the drawing
- [ ] Tests, agents, undo and docs, as under "In every stage"

### 4. The check against the model

- [ ] The model's height map on the simulation's grid, made once for a part and a place
- [ ] Simulated stock minus the model, over the part, at the end of the list; as a
      picture after any step
- [ ] The model moved a cell to every side, so that walls are not reported
- [ ] On the card: the most left, the most cut into, and where
- [ ] The difference in colours in the 3D view
- [ ] Faces no step reaches are named
- [ ] An agent gets the numbers and the picture
- [ ] Tests, agents, undo and docs, as under "In every stage"

### 5. Pocket to the model

- [ ] "To the model" as a pocket's depth, with an allowance, in the project file
- [ ] A start and a greatest depth: the levels begin at the start, where the wood above
      is gone already, and none lies below the greatest depth though the model does
- [ ] The levels: every stepdown, and the height of every flat face
- [ ] The area at each level from the triangles, drawn in by the allowance
- [ ] A driver for levels beside `clear_after`: each tool its levels from the top down,
      area by area
- [ ] What earlier tools left, worked out level by level
- [ ] No rapid move through the stock on the test part, by the simulation
- [ ] Wood that a tool's shank or shoulder meets is reported
- [ ] Flutes checked against each tool's deepest level
- [ ] Progress shown while paths are made
- [ ] Tests, agents, undo and docs, as under "In every stage"

### 6. Ball and tapered-ball tools

- [ ] A ball in `ToolProfile`, checked against a brute-force sweep
- [ ] A tapered ball as a kind or a field of its own: the tool list's file version, its
      imports and exports, the header of a file
- [ ] A ball end mill may be chosen for an operation
- [ ] Feeds from the width that cuts at a shallow depth
- [ ] Stepover from the height of the scallop
- [ ] Tests, agents, undo and docs, as under "In every stage"

### 7. Finishing to the model

- [ ] On the machine: short moves in the air, timed against the app's time
- [ ] On the machine: short moves in scrap, and the tolerance they give
- [ ] A finishing file's simulation measured: time and memory
- [ ] The simulation changed as that asks: cells under the move only, a ball's lowest
      point, moves not kept several times
- [ ] The kernel chosen by measurement, and kept behind one function
- [ ] The operation, inside shapes: parallel passes along X or Y where the surface is
      shallow
- [ ] Passes along the levels where it is steep
- [ ] Stepover and scallop height, each setting the other
- [ ] Points thinned to the tolerance
- [ ] Feed slowed going down; short links stay on the surface
- [ ] A finer simulation over the model, a quarter of the stepover or less, so that the
      check sees scallops
- [ ] Tests, agents, undo and docs, as under "In every stage"

### 8. Holder and Z travel

- [ ] Stick-out of a tool, and the holder's shape
- [ ] The holder kept off the model and the stock, and reported by the simulation
- [ ] The machine's Z travel, and files checked against it
- [ ] Tests, agents, undo and docs, as under "In every stage"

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
