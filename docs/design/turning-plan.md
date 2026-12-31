# Cutting while the bar turns: the plan

Slice 8 of [the setups plan](setups-plan.md) was cut into four parts by the owner on
2026-12-25: 8a, 8b, 8c, then slice 7, then 8d. This file holds 8a in full, and 8b (a profile
turned with a flat end mill) under its own heading at its end, which stands on what 8a
makes. The grooves of 8c (a cut along a helix) have [a plan of their own](grooves-plan.md).

8b's part begins at [8b: a profile turned](#8b-a-profile-turned-with-a-flat-end-mill).

**8a: an A word in a cutting move (the move list, the post, the reader), and a round
stock in the simulation, so that a bar cut while it turns is read and checked.**

Written on 2026-12-25 from the code as slice 6 left it and from the setups plan's parts
"Any angle: the stock and the check", "A turn the machine makes, and the A word", "What
the firmware and the Controller do, as read" and "The lock, and what became of it".
**8a is built** ([The sub-slices](#the-sub-slices)) and held by tests. It was timed
natively ([Measured](#measured)). Nothing is tried in the page or on the machine. What was
the owner's to choose is under [Open, for the owner](#open-for-the-owner).

## What 8a is, and is not

- **It is the ground, with no step on it.** No kind of step makes a cut with an A until
  8b. So nothing a user or an agent can do in the page changes with 8a, and **the screen
  stays as it is**: no mockup is owed. The round stock is shown in the page with 8b,
  after a mockup then.
- **It was behind main's lock**, taken out on 2026-12-27 on the owner's word, before the tries.
  The lock knew such a file by its text: an A anywhere but in `G0 A<number>` alone on its line, a
  `G93` or a `G92.4`. 8a added no way round it.
- **The project file stays at version 29 and the tool library at 4.** 8a adds nothing a
  project holds.
- **Cuts at fixed angles are as they were**: every file of a list with no cut while
  turning is the file it was, byte for byte, and its stock the stock it was.

## How it was before 8a

- **A move is three numbers** (`toolpath::P3`). The 4th axis is in one move alone,
  `Move::Turn { a }`, which moves nothing else.
- **The post** writes that as `G0 A30.000` alone on its line, and its lint on the axis
  refuses any other A.
- **The reader** (`gcode.rs`) gives the cuts as `Segment`s of two points, and the turns
  beside them with their place among the segments (`Interpreted::turns`). It refuses an
  A on a cut, on an arc, beside X, Y or Z, further than one turn from 0, and below the
  height of travel.
- **The stock** is a height map for each direction cut (`views/`). A list with a slant
  keeps them by angle, counted from the axis, and reads one from the others by the walk
  (`views/by_angle.rs`, `views/walk.rs`). A list of quarter angles reads them by the
  cubes.
- **The simulation** (`sim/mod.rs`, `run_segments`) lowers one flat map, and finds the
  rapid through stock, the cut below the bottom, the cutting edges too short, the shank
  and the holder against that map.
- **What reads only the machine's frame** needs no stock: the wall over what holds the
  bar (`axis/wall.rs`), the chuck and the tailstock (`axis/places.rs`), the reach under
  the top of Z (`axis/reach.rs`), the machine's size (`axis/past_machine.rs`), the
  spindle's housing over the jaws (`axis/housing_over.rs`). Each asks a straight move of
  X, Y and Z, at any angle.

## A move with an A

- **One new move**: `Move::FeedTurn { to: P3, a: f64, feed: f64 }`. The tool goes in a
  straight line to `to` while the axis turns evenly to `a`. `to` alone may stay where it
  was (the bar turns under a tool that stands), and so may `a` (then it is a `Feed`, and
  the builder says a `Feed`).
- **`a` is the number the file says**, as in `Move::Turn`: degrees, the machine's sign in
  it. It is not held within one turn of 0: see [Winding](#winding), which adds one more
  move, `Move::Unwind`, that moves nothing.
- **The three numbers of `to`**: X along the bar as every move has it; Y and Z **from
  the axis**, since a bar that turns has no face up to count from. The frame of such a
  step puts the file's zero on the axis (`InFile::zero` gives it for a step that cuts
  while turning).
- **`feed` is mm a minute of the tool against the material at the place it cuts**, which
  is what a builder knows and what a tool's feeds are typed as. What the file's `F`
  says for it is the post's to work out: see [The feed](#the-feed-while-a-turns).
- **Every other move stays as it is.** `P3` stays three numbers, and no builder of today
  is touched. A rapid never holds an A beside X, Y or Z: between cuts the bar is turned
  by `Move::Turn`, at the height of travel, as now.
- **`PathBuilder`** learns the angle it stands at: `turn_to(a)` (today's turn, said
  through it) and `feed_turn_to(to, a, feed)`. A `FeedTurn` before any angle was said
  since the tool was put in is not written: the builder panics in a test and the post
  refuses.
- **What passes a move list through** (`measured_from`, `fit_arcs`, `thin`) takes a
  `FeedTurn` as it is: X is measured from the origin, and no arc is fitted through it,
  nor a point of it thinned away.
- **A step is cut at a locked angle or while turning, not both.** One whose list holds a
  `FeedTurn` is a step that cuts while turning: all of its cuts, the straight ones too,
  are taken from the round stock.

## The post

- **A cut with an A** is `G1`, the words in the order X, Y, Z, A, F, only those that
  change, A always, X, Y, Z and A to three places: `G1 X12.000 A360.000 F0.6667`. A straight
  cut in the same stretch has no A.
- **Never on a rapid beside X, Y or Z, never on an arc.**
- **The lint on the axis** takes an A in two places, and no other: `G0 A` alone on its
  line (a turn), and on a `G1` line as above (a cut).
- **The angle before it is said**: a file's first A after each change of tool is a turn
  alone, at the height of travel, as now. A cut with an A always starts from an angle
  the file has said.
- **A file on the bed** is as it was: an A anywhere is refused.

### The feed while A turns

**As read**, on 2026-12-25, in the community firmware's `Robot.cpp` (release 2.2.0,
commit `2c97111`), by a reader on sonnet, and its lines then looked at by the session.
The setups plan read commit `22de9d9`; which version the owner's machine runs is still
to be read off it. **Read, not tried.**

- **Under `G94`, as every file of today is**, on a `G1` with an A beside X, Y or Z: the
  firmware takes the move's length from X, Y and Z, then sets the speed anew by the
  turning alone. The time it takes is the arc A goes through, at the radius of the
  move's **end**, over `F`. The radius is the work Y and Z of the tool there. The length
  along X, Y and Z is not counted.
  - So `F` is the speed of the turning at the tool's own distance from the axis, and no
    more. A long move along X with little turning runs as fast as that little turning
    lets it: X's own limit was looked at before, and is not looked at again.
  - A tool that stands off the axis in Y is taken to cut at its own distance from the
    axis, which is not where it cuts.
- **Under `G94`, with A alone** on the line: the same reckoning, the time is the arc over
  `F`, at any radius under 57.3 mm. A radius under 0.1 mm is taken as 1 mm.
- **Under `G93`** `F` is one over the minutes the line takes, whatever moves: the
  firmware does none of the reckoning above. Every `G1` must hold an `F`, or the machine
  halts with an error. A `G0` runs at the rapid's speed as ever. `G94` ends it.
- **The axis's own limit holds either way**: 1800° a minute in the firmware's config
  files, five turns a minute. A line that asks for more is slowed to it, with no word.
  At 5 mm from the axis that is 157 mm a minute at the surface, at 1 mm 31.
- **A move of A alone starts from near a stop, and so does the move after it.** A move
  of X and A does not. So a pass is best one long line, not many short ones.
- **The firmware's own pages say otherwise in one place**: that under `G94` `F` is "still
  millimetres per minute of path". The code does not count the path along X.

**Recommended: `G93` for every step that cuts while turning.**

- The post writes `G93` on a line of its own before the step's first cut, an `F` on
  every `G1` of it, with or without an A, and `G94` on a line of its own after its last
  cut, before the tool goes up to turn, to be changed or to end. A step at a locked
  angle is written as it was.
- **`F` is one over the minutes** the move is to take: its length against the material,
  over the move's `feed`.
- **The length against the material** is how far the middle of the tool's tip goes
  against the bar: along X, Y and Z, and round the axis at its own distance from it,
  taken together along the move. One function says it, for the post and for the reader
  (`axis/` in a file of its own), so that what is read back is what was written.
- **Written to four digits that count**, at least three places: a pass of several
  minutes has an `F` under 1.
- **Why**: a line then takes the time the file says, by one rule the app holds, at any
  radius, on or off the axis, with X beside the A or not. Under `G94` the time would
  hang on where Z0 and Y0 were set, on the radius at a move's end, and X could run away
  on a steep helix.
- **What it costs**: an `F` on every line. A file stopped inside such a step leaves the
  machine in `G93`; every file here says `G94` in its header already, so the next file
  run puts it right.
- **Faster than the axis turns**: the reader counts a line at the axis's limit where it
  asks for more, as the machine would run it, and the step says so. 8b bounds its feeds
  by it.

**Not known until the tries**: whether the machine does as read, on the version it runs;
whether a line of X and A runs evenly; what the Controller does with `G93` when a job is
paused or started again at a line.

### Winding

A bar turned along 40 mm at 1 mm a turn goes round 40 times. Slice 6 holds every A
within one turn of 0, and goes straight to each. Both cannot stay.

**As read**, in the same source:

- **A does not wrap and has no limit**: `A14400` is 40 turns, and the place is kept
  exactly that far.
- **`G92.4 A0 S0` calls the angle by its place within one turn, and moves nothing**: an
  angle of the work coordinates further than 360 from 0 is brought back by whole turns,
  its sign kept. It waits for the moves before it to end. The firmware's page names it
  for this: "useful for continous rotation machining".
- **It did otherwise before release 2.2.0c**, by the firmware's own list of changes.
- **`G92.4 A0 R0`, which Makera's own CAM writes, turns the axis**, and writes the work
  coordinates into the machine's memory. Not to be written.
- Without it a turn back to 30 after 40 turns unwinds them: 8 minutes at 1800° a minute.

**Recommended: a cut may wind, and the file calls the angle back after it.**

- **In a cut the A goes on as far as the cut does**, in one direction, with no bound of
  one turn. A turn alone (`G0 A`) stays within one turn of 0, as now.
- **One more move**: `Move::Unwind`, written `G92.4 A0 S0` alone on its line, with the
  tool at the height of travel. After it the file's angle is what it was, less whole
  turns. The reader takes that line and no other `G92`, and reckons the same.
- **The post writes it by itself** at the end of a stretch of cuts wherever the angle stands
  further than one turn from 0, so that no turn after it unwinds.
- **The firmware it needs** is said by every file with that line in it: see "The firmware line
  as built".
- **If the machine does otherwise**, the other way is at hand with no change to the
  move list: the post leaves the line out and the file turns back, slowly.

## The reader

- **A cut with an A is a `Segment`** as any cut is, with one more field:
  `turns: Option<[f64; 2]>`, the angle the file has at its start and at its end. None on
  every segment of today. Its two points are X along the bar and Y and Z from the axis,
  as the file says them.
- **Why on the segment and not in a list beside**: everything that asks a move in the
  machine's frame (the wall, the chuck and the tailstock, the reach, the machine's
  size, the housing) then holds a cut while turning with no change, since such a cut is
  a straight move there. Only what reads the stock must know of it.
- **What reads the stock flat says so, loudly**: the flat simulation given a segment that
  turns takes nothing off and says an internal error. So no cut while turning is ever
  taken from a flat map without a word.
- **Taken**: an A on a `G1` beside X, Y, Z or alone, with an F as any cut has, the
  spindle running, an angle said by a turn since the tool was put in, under `G93`. At any
  height.
- **Refused**, each with its line: an A on a `G0` beside X, Y or Z; on an arc; in a file
  on the bed; on a cut before any turn since the change of tool, or under `G94`; not of
  three places; `-0.000`; words out of order. Under `G93`: an arc, a `G1` with no F, a cut
  that goes nowhere against the material. `G92.4 A0 S0` in `G93`, below the height of travel
  or before any turn since the change of tool.
- **The angle the file stands at** after a cut with an A is that cut's last:
  `Interpreted::angle_at` and `turn_minutes` count from it, and `axis::misturned` holds
  a step at a locked angle against it as now. For a step that cuts while turning it
  holds only that an angle was said.
- **The time** of a cut with an A is how long the firmware takes for it, worked out from
  the `F` read, by the same rule the post wrote it by, turned round.
- **Read back to the same moves**: a move list with `FeedTurn`s, written and read, gives
  segments with the same ends, the same angles and the same feed, to the file's
  thousandths. A test holds it for a cut of A alone, of X and A, of Z and A, and of all
  four.

## The round stock

### What it holds

- **One number for each place along the bar and each direction round it**: how far from
  the axis material may stand along that line. No material stands further out. It is
  the round view the setups plan speaks of ("one depth for each place along and round
  the axis"). In the code: `around::Around`, in a module of its own,
  `crates/inlay-core/src/around/` (`views/round.rs` is taken: it is a round bar at
  quarter angles).
- **Along the bar** it has the cells every view has, from the same start. So a row
  round the bar is the same slab of material as a row across a flat view, and the two
  are read against each other a slab at a time.
- **Round the bar** it has a whole number of steps, a multiple of four, so many that a
  step at the circle the bar sweeps is no longer than a cell. Direction 0 is up as the
  bar first lay, and they count the way `axis::Angle` does: at 90 the back face is up.
- **Uncut**, a round bar is its radius everywhere, a rectangular bar its roof along
  each line (`views::Shape`), where the corners stand furthest. A corner falls between two
  lines, so a rectangular bar has one line more at each corner, cut and asked as the others.
- **It is kept as a height map** (`sim::HeightMap`), a column for each cell along and a
  row for each step round, each number counted down from the circle swept: 0 there,
  below it negative. So what reads a flat map cell by cell with no size across in it
  (who cut into a part, the check's cell by cell) reads this one.
- **What it costs**: four bytes a cell, and more while a stretch is cut. A bar 20 mm across
  and 100 long at 0.1 mm: 632 steps round by 1,000, 2.5 MB, and 5.7 MB more while cut. The
  largest bar, 92 across and 200 long: 2,892 by 2,000, 23.1 MB, and 52.1 MB more.

### What it cannot hold

- **One number a line.** A pocket cut at a locked angle whose wall stands off the line
  from the axis leaves material, then air, then material along that line: the round
  stock keeps the outermost, and stands fuller there than the bar does. A hole drilled
  beside the axis is not in it at all. That is why slice 6 does not stand on it, and it
  stays so: **the flat views hold what was cut at locked angles, the round stock what
  was cut while turning.**
- **Fuller is the careful way for a cut** and the wrong way for what holds a part. So in
  a list with a cut while turning, what is left between sides, what still joins and the
  tabs held are unsaid, in words, as in a list with a slant.

### How a cut is taken from it

- **The tool stands upright in the machine, anywhere**: its middle at the file's X and
  Y, its tip at the file's Z, Y and Z from the axis. On the axis (Y 0) its middle points
  at the axis. Off the axis it does not, and its bottom edge or its side cuts.
- **At one instant** the bar stands at one angle. Each line of the round stock under the
  tool is cut back to where it comes into the tool's body, as far out from the axis as
  that is. The body is the tool's own shape (`sim::ToolProfile`): flat, ball, V, corner
  rounding, with its straight side above.
  - A flat end mill on the axis with its tip at Z leaves the radius Z across its width.
  - A flat end mill off the axis by more than its radius cuts with its bottom edge or,
    below the axis's height, with its side: the radius left is how near that edge or
    side comes to the axis.
  - A ball leaves its round, a V cutter its cone, each wherever it stands.
- **Along a move** X, Y, Z and A go evenly from the start to the end. The move is taken
  in stamps, so close that no point of the tool moves more than half a cell against the
  bar between two: what a stamp misses between itself and the next is far under a cell,
  and it is always towards more material.
- **A cut with no A in a step that cuts while turning** (a plunge, a pass along the bar
  at one angle) is taken the same way, with the bar standing still.
- **Never less than stands**, as every view: a line is cut back only where the tool's
  body was.
- **Gaps are kept while a step is cut** (`around::Cutting`): what was cut out of the middle
  of a line. With one distance a line and no gaps, what is left would depend on which way the
  bar turns. They are let go with the step.
- **How long it takes**: see [Measured](#measured).

### Beside the flat views

One project has both: flats cut at locked angles, and the bar turned between them. The
setups plan's one question holds, and the round stock is one more view that answers it:
**does this small box of material lie wholly outside your surface?**

- **Such a list is laid from the axis**, as a list with a slant is (`views/by_angle.rs`),
  from its first stock, and read by the walk. The cubes never meet a round stock.
- **The round stock is one more kept view** there, by its own cuts alone, as each kept
  view is. One line is different: a line a turning cut shortened further than the flat views
  had is kept as it stands.
- **A flat view comes up after a cut while turning**: the walk asks the round stock of
  each box, beside the other views. A box is gone where every line through it is cut
  back to nearer the axis than the box's nearest corner.
- **The round stock comes up after cuts at locked angles**: each of its lines is walked
  inward from the bar's surface, box by box, every flat view asked of each, to the first
  box none says is gone. What lowered it is the flat views', and is taken out again when
  it goes aside.
- **How close**: within a cell and a half, as between two flat views at a slant, and
  always towards more material. The tests hold it against the slow reckoning.
- **A line no cut shortened says nothing of the bar beside it**, and an edge between two
  lines is never said gone.
- **A list with no cut while turning** holds no round stock and is laid as it was.

## The check against the part

- **The part as a round map**: for each line of the round stock, how far out the part
  reaches along it, from its triangles as the part lies in the bar. It is kept with the
  part's other maps (`between::round_maps::give_round`).
- **The page gives it with the part's other maps** since 8b-6, in a list where a step turns
  the bar in its cuts. Where it is not at hand a step that turns says it is not checked
  against the part.
- **A cut went into the part** where the round stock stands nearer the axis than the
  part does along a line, by more than the least the check says today (0.05 mm). It is
  said by the step that cut it, with how deep, and where: how far along the bar, and at
  how many degrees round it.
- **It is the flat check turned round**, with the same limits: the part hollow under its
  outermost is not seen along that line, and a wall of the part that stands along a
  line gives nothing.
- **A cut at a locked angle is checked from its own direction, as now.** No cut is
  checked twice.
- **Who cut into a part (`cut_by`) is not kept for a turning step.** The step is named by
  `Against::cut_round` and by a warning, and the worst such step of the list by the part's
  summary (`tiedRound` and `drawnRound`), which the agent's answers say too.
- **Material left** over the part, seen round, is the round stock less the part's map. What
  is said of it is under "What the page is given as built".

## The problems still found

For a step that cuts while turning, each as near to today's words as it can be:

| Problem | How it is found |
|---|---|
| A rapid through stock | A rapid, which has no A, is held against the round stock at the angle the file stands at: no line of it may reach into the tool's body |
| Too deep into the part | The check above |
| To the axis or past it | The tool's tip at or below the axis while its body stands over it: the bar is cut through. An error in 8a; 8b's parting off says when it is meant |
| The cutting edges too short | Material of the round stock beside the tool above where its edges end, on a cut |
| The shank, the holder and the collet | Material of the round stock inside them as the move runs: the least a tool must stick out is worked out as on a flat map, from the highest the bar reaches under the holder at each stamp |
| The wall over what holds the bar | As built: a cut with an A is a straight move in the machine's frame |
| The chuck, the tailstock or the second chuck | As built, the same |
| The spindle's housing over the jaws, the reach under the top of Z, the machine's size | As built, the same |
| An A the file never said | The reader refuses it |

**The slack of each**, before it is said:

- A rapid: 0.02 mm, or half a cell where that is more. Where no cut has come within a cell,
  0.02 mm alone, or a quarter of a cell for a pointed tool where that is more.
- The cutting edges: one cell beside a straight tool; on a shaped one, a cell times the
  slope of its flank (a cell at the least) and 0.02 mm.
- The shank: 0.05 mm.

- **The bar turned under a tool that is down** is new: at a locked angle the bar turns
  only with the tool at the height of travel. On a cut with an A it turns with the tool
  in the material, which is the point. A corner of a rectangular bar, or a part of it
  not yet cut, that comes round into the tool, its shank or its holder is found by the
  stamps above, as any material is.
- **What is not found in 8a**: the piece cut free where the bar is cut through; the pull
  of the cut on the axis, which a stepper alone holds; chatter on a bar held at one end.
  The first is 8b's. The others are the machine's.

## What is shown

Nothing changes on the screen in 8a. The page's types know the two new kinds of problem
(`turning`, `to-axis`) and `cutRound`.

- No step makes a cut with an A, so no list has a round stock but in a test.
- The words of the problems above are new, and are met in the page only once 8b has a
  step. They are listed with 8b's mockup for the owner's word.
- What an agent is told (`mcp/`, `docs/agent-brief.md`) stays as it is.

## How 8a is tried

Nothing but a test can make a cutting move with an A before 8b. So:

- **Move lists written in tests**, by `PathBuilder` or by hand, posted with
  `write_on_axis` and read with `interpret_on_axis`: the same way a step's file goes.
- **G-code written by hand** in tests, for what the reader refuses.
- **The round stock cut by segments made so**, and held against a second, slow
  reckoning written only for the tests: the bar as fine points, each asked whether the
  tool's body ever held it.
- **The same cut both ways**: a flat cut at a locked angle taken from a flat view and
  read into the round stock by the walk, against the same cut taken from the round
  stock. They must agree to the rounding. It holds the hand of turning.
- **A list in a test**: flats at locked angles built by today's steps on a bar written in
  the test, then a step whose moves are swapped for cuts that turn, then a flat again.
- **Not tried**: anything in the page, and anything on the machine.

The tests that would fail on a wrong cut:

- **A wrong radius**: a flat end mill on the axis, tip at Z 4, the bar turned once
  round, leaves 4 mm from the axis over the tool's width and the bar as it was beside
  it. Off the axis by its radius and 2 mm, tip at Z 0, it leaves 2 mm.
- **A wrong hand of turning**: a short cut with the bar going from A0 to A90 lowers the
  lines of the quarter that the flat view at 90 calls its own, not the opposite
  quarter. The machine's sign (`a_sign`) turned over gives the other.
- **A wrong place along the bar**: the same cut at X 30 lowers the cells at 30 mm from
  where the bar starts, with the jaws' stretch and the file's X0 in it, and none at the
  mirror place.

## The sub-slices

One slice, one fresh builder, one at a time. Each starts from the commit before it.

**Built**: 8a-1 in `90dd9421`, 8a-2 in `a6f30037`, 8a-3 in `2c6b8deb`, 8a-4 in `bd5444ba`.
Main's lock was merged in after them, in `e56a23fb`. The table is as planned.

| | What | Done when | Builder |
|---|---|---|---|
| 8a-1 | **The move, the post, the reader.** `Move::FeedTurn`, `Move::Unwind`, `PathBuilder`, the post's line and its lint, the reader's segment with its angles, the feed and the winding as the owner decides them, the time of a file, `misturned`, the flat simulation's internal error. New code in files of their own beside `post/carvera.rs` and `gcode.rs` where it is more than a few lines | A move list with cuts of A alone, X and A, Z and A and all four is written and read back to the same moves. Each refusal has a test. Every file of today is byte for byte the file it was. The lock's tests hold | `builder-core` |
| 8a-2 | **The round stock and the cut.** `around/`: the map, how it is laid for a round and a rectangular bar, a cut by a flat end mill, a ball, a V cutter and a corner rounding bit on and off the axis, held against the slow reckoning. Timed | The three tests above fail on a wrong radius, hand and place. The times are written here. Nothing else calls it yet | `builder-core` |
| 8a-3 | **Beside the flat views.** The round stock as a kept view of a list laid from the axis; the walk asks it; it is walked from the flat views when it comes up. A list with no cut while turning is untouched | A flat cut, then a turned stretch, then a flat cut on one bar: each stock stands never less than the slow reckoning and no more than the rounding above it. A list of slice 6 gives the stock it gave, to the bit | `builder-core` |
| 8a-4 | **The check and the problems.** The part as a round map, the check, the rapid through stock, the axis reached, the edges, the shank and the holder on the round stock; the list gives a stretch that turns to the round stock (in a file of its own under `timeline/`, with only the call in `timeline.rs`) | On a test part of `tools/step-trial`: a turned cut that keeps to the part says nothing; one 0.2 mm too deep says so with its place; a rapid through the bar, a tip at the axis, a holder in a corner of a square bar are each said. A cut while turning over the jaws is refused by the wall as built | `builder-core` |
| 8a-5 | **The documents.** `docs/formats.md` and `docs/guide.md` where they speak of the file's A; the setups plan's lines "A fourth in a move is slice 8", "No A on a cutting line" and the reader's refusals, each pointing here; this plan's numbers as measured | A reviewer finds no line that says what is no longer true | `builder` |

- **Files and their sizes**: `timeline.rs` and `heights.rs` are over the limit and take
  only a call. `sim/mod.rs` takes only the flat simulation's refusal. A builder that can
  only go on by adding to a listed file stops and reports.
- **Tests that loop** over tools and places are a test a case.
- After 8a-4, and again after 8a-5: a tester and a reviewer, then the full check.

## Measured

Native, release, on a busy machine, cells of 0.1 mm, tools of 6 mm. **Nothing was timed in
the page.**

| What | Time |
|---|---|
| A 50 mm pass on the 20 mm bar at 1 mm a turn, flat end mill | 3.4 s |
| The same, ball | 6.0 s |
| The same, V cutter | 10.6 s |
| The same, corner rounding bit | 21.4 s |
| A 200 mm pass on the 92 mm bar | 27.6 s |
| The 50 mm and 200 mm passes with the checks on | 5.3 to 5.9 s, and 48 to 59 s |
| The round stock brought up from four flat views, a bar 20 by 20 by 50 | 89 ms |
| A flat view at 30 read after a turned cut, and before | 113 ms, 14 ms |

## Limits

- A rapid shallower than its slack into material is not said.
- At a corner that cuts have made, the holder's reach reads up to half a cell short. At one
  of the bar's own it reads to 0.007 mm on cells up to 0.4 mm.
- A hollow part counts to the axis: how deep a cut goes there counts the hollow.
- The length a feed is counted over leaves out the hand of turning where the tool moves in
  Y while the bar turns.
- A tip exactly on the axis with A alone is refused: it goes nowhere against the material,
  so no F says how fast it turns.

## What 8a leaves

**To 8b (a profile turned):**

- The step itself, how it is said in the project file (version 31) and on the screen,
  and its mockup; the round stock shown in 3D.
- That a list is known to cut while turning before it is built, so that it is laid from
  the axis: 8a gives the stock the way to be laid so, 8b the step that says it.
- Whether the mill stands off the axis in Y. 8a's stock and move take either.
- Parting off, and the piece cut free.
- Which way the bar turns against the cutter (climb or not), and how fast.
- What is left over the part, said to the user.
- The call of `give_round` and `round_key` where the page gives a part's maps.
- The line that says which firmware `G92.4 A0 S0` needs. Built since.

**To 8c (a cut along a helix):**

- The move is the same one: X and A together by a lead. Nothing more is owed by the
  move, the post or the reader.
- A thread's or a groove's flank against the part: the check along lines from the axis
  sees the bottom of a groove and not a flank that leans over.

**What 8b and 8c call:**

- `toolpath::Move::FeedTurn` and `Move::Unwind`; `PathBuilder::turn_to`, `feed_turn_to` and
  `angle`; `toolpath::fit_arcs_in_a_file`.
- `axis::against_material`: a move's length against the material, for a feed.
- `post::carvera::write_on_axis` and `lint_on_axis`, as now.
- `gcode::interpret_on_axis`, `gcode::Segment::turns`, `gcode::Interpreted::turning`.
- `around::{Around, Stroke, Cutting, Body, run, lines_of, cut_into}`.
- `Workpiece::round_stock` and `put_round_aside`.
- `between::round_maps::{give_round, round_key}`.
- The kinds of problem `turning` (a turning cut given to a flat stock) and `to-axis`.

## Only the machine can answer

Added to the tries of the setups plan, after its five, all in air first:

- **What `F` does on a cut with an A**: a turn of A alone at an `F` typed, timed with a
  watch; the same with X beside it. It settles the post's rule for the feed, or says
  which other rule to take.
- **Whether X and A run together evenly** on one line, and from line to line with no
  stop between.
- **Which way A turns**, as try 3 has it. A cut while turning cuts the wrong quarter if
  it is wrong, and climbs where it should not.
- **Whether A may wind** past one turn, and how it is called 0 again.
- **Whether the axis holds against a cut**: a light cut on scrap with the bar turning,
  watched for the bar being pushed round or chattering.
- **What the Controller's preview and its sending do** with an A on a `G1`.

## Open, for the owner

**Decided by the owner on 2026-12-25: all nine as recommended**, after a page of
pictures (<https://claude.ai/artifact/5Q7vWyZ5CGnfJthK8UbUrv>). The questions stay as
they were asked.

1. **How the file says the feed of a cut with an A**: by time, `G93`, for each step that
   cuts while turning (recommended), or by the firmware's own reckoning under `G94`?
2. **What a feed means there**: the speed of the middle of the tool's tip against the
   bar, along and round together (recommended)?
3. **May a cut wind the axis past one turn**, the file calling the angle back after it
   with `G92.4 A0 S0`, which needs firmware 2.2.0c or later (recommended), or does the
   file turn back, 8 minutes for 40 turns?
4. **Nothing on the screen in 8a**, and the round stock shown in 3D with 8b, after its
   mockup (recommended)?
5. **A step cuts at a locked angle or while turning, not both**: all cuts of a step that
   turns are taken from the round stock (recommended)?
6. **A tool's tip at the axis or past it is an error in 8a**, and 8b's parting off says
   when it is meant (recommended)?
7. **In a list with a cut while turning**, what is left between sides, what still joins
   and the tabs held stay unsaid, as in a list with a slant (recommended)?
8. **A cut that asks the axis to turn faster than it can**: counted at the axis's limit
   and warned of in 8a, bounded by 8b (recommended), or refused?
9. **One plan for 8a, 8b and 8c**, this file, each part under its own heading
   (recommended), or a file each?

# 8b: a profile turned with a flat end mill

**Designed on 2026-12-25.** What is built of it is under [The sub-slices of 8b](#the-sub-slices-of-8b).
Written from the code at `40de02fd`. The owner
took all three choices as recommended that day ([Open, for the owner: 8b](#open-for-the-owner-8b)).
The numbers below are worked out from the geometry, for a mill of 3.175 mm unless said
otherwise. **None is tried on the machine.** Its files are given out since the lock was taken
out on 2026-12-27, on the owner's word.

The words used here: the **outline** is how far the part reaches from the axis at each
place along it. The **low end** is the one in the chuck, the **free end** the other.

## Two kinds of step

- **The profile** (`Task::Lathe`, `lathe` in the file): a part's outline, roughed and
  finished.
- **Parting off** (`Task::PartOff`, `part_off`): the slot at the part's low end. It is
  a step of its own (choice 2): flats at locked angles and 8c's grooves are cut between the
  two, while the bar still holds the part.
- `Task::Turn` is the bar turned by itself, so neither is called a turn, in the code or on
  the screen. The name on the screen is the mockup's to settle; "Lathe profile" is proposed.
- Both turn the bar in their cuts. **`Task::cuts_while_turning`** says so before anything is
  built, and a list that holds one not suppressed is laid from the axis from its first stock.
  What such a list leaves unsaid is choice 7 of 8a.

### What the user picks

| | Profile | Parting off |
|---|---|---|
| The part | One part on the bar | One part on the bar |
| The stretch | All of the part, or from one place to another along it, in mm from the part's low end, so that it goes with the part when that is moved. The page offers the outline's corners | None: at the part's low end |
| The mills | One flat end mill or more, in the order used. Each cuts only what those before it left, as in a pocket | One flat end mill |
| Left for the finish | 0.2 mm, on radii and on shoulders | None |
| Ridge on slopes | 0.02 mm, the most the finish leaves standing on a cone or a dome | None |
| Neck | Where the far end is held: 2 mm across | 2 mm across; 0 is right through (choice 3) |

Speeds and depths come from each mill's cutting row, as in every step.

## The outline, from the part

- **At each place along the bar, the furthest any of the part reaches from the axis**, all
  the way round: the circle the part sweeps there. It is taken from the triangles as the
  part lies in the bar. On a triangle cut across at one place the furthest point is an
  end of the cut, so it is worked out and not sampled.
- **So the outline is never inside the part.** Flats, grooves along a helix, cross holes
  and bores do not show in it: what they take off is left for other steps.
- **Between two places** the outline is a chain of straight pieces with its upright steps
  kept as steps: a shoulder is one place with two radii, not a steep slope.
- **How true**: the reader's triangles have their corners on the surface. Between two rings
  of them a dome is a straight piece, up to about 0.00125 of its radius inside: 0.005 mm at 4 mm.
- **What counts as round**: a place is round where the part stands within 0.05 mm of its
  outline over a tenth of the turn or more. It is asked of the triangles, so a mesh and a
  STEP part are read alike.
  - A cylinder with flats milled on it is round between them, and is turned.
  - A square or hexagonal stretch is not. It is turned to the circle its corners sweep, and
    the step says so with its place: "Not round from 12 to 20 mm: turned to the circle its
    corners sweep."

- **A part a little off the axis** counts as round up to about 0.9 mm off at a radius of 6, and
  comes out thicker by as much. Over 0.05 mm off, the step says how far: "The middle of "Handle"
  lies 0.4 mm off the bar's axis: it comes out that much thicker."

**Refused, in words:**

- A stock on the bed.
- **Another part in the way**: one that lies where this step would cut, past a free end, beside
  the stretch within the mill's reach, or in the slot of the parting off.
- A stretch where nothing is round about the bar's axis. It says how far off the axis the
  part's own middle lies, where a cylinder of it lies along the bar beside the axis.
- A part that reaches out of the bar over the stretch.
- A stretch nearer to a chuck or the tailstock than the mill or the collet may come, with how
  much is missing. It is not cut short without a word.
- A tool that is not a flat end mill.
- A turning step of a part after that part's parting off. Of any step: see "What still drives the
  bar as built".

## Where the mill stands across the bar

This is the question the owner left to this plan. A bar turned under a mill that stands on
its tip has one line on top, over the axis, where the final size is made.

The three places are drawn on the owner's page, <https://claude.ai/artifact/3taQEEU2C45aTbR8kMWH3a>.

With the tip at height `h` over the axis, the mill's radius `r` and its middle `e` off the
axis, the mill leaves at `d` along the bar from its middle the radius

    sqrt(h² + g²), where g = max(0, e - sqrt(r² - d²))

| | Middle over the axis (`e` = 0) | **Rim over the axis (`e` = `r`)** | Beside the bar (tip below the axis) |
|---|---|---|---|
| What cuts | The mill's side takes the outside of a deep cut. The last 0.3 mm or so, and all of a thin finishing cut, rises into the end face. Where the mill goes straight down, its middle has to cut there, and hardly moves | The bar comes at the mill's side. Always the edge at full speed, as in flat work | The mill's side |
| Radius cut | The tip's height | The tip's height. Y out by 0.1 mm too far makes 0.001 mm at radius 4 | The mill's own width and Y, mm for mm |
| A cylinder | Exact, up to the mill's width a turn | 0.002 mm of ridge at radius 4 and 0.006 at 1.5, at 1.27 mm a turn | 0.13 mm of ridge at 1.27 mm a turn |
| A square corner | Square | Not square: over the last part of the mill's radius it rises, to 0.30 mm at radius 4, 0.68 at 1.5 | A rounding of the mill's radius |
| A cone or a dome | Steps like a stair: 0.04 mm a turn at 45° for a ridge of 0.02 | 0.13 to 0.27 mm a turn at 45° | 0.50 mm a turn at any slope |
| Room | None needed | None needed | The mill must reach down past the axis with the collet over the bar |

**The owner's choice: the rim over the axis for all cuts, and onto the axis only to square up a
corner.**

- **Which side**: the one the top of the bar moves towards. The bar then meets the mill's
  side at full height. On the other side it would rise into the end face, the middle too.
- **Going down is off the axis too**, so the mill's middle never cuts: in a groove as wide as
  the mill, it goes down with its rim over the axis, turns once at depth, and then slides in Y
  onto the axis over one turn and back. The slide takes only the thin strips at the
  two walls, with the mill's outer edge.
- **The same slide at every square corner** of the outline, on the finish.
- **Beside the chucks nothing changes**: they are kept off along X, at any Y. The housing and
  the holder are checked move by move in the machine's frame, as built.
- **The round stock takes it as built**: a stroke has any Y. Its tests are at Y 0 and at the
  mill's radius and 2 mm; 8b adds the rim exactly over the axis.
- **Beside the bar is left out.** It would save a little more on slopes, but the size then
  hangs on the mill's true width, and a cone would not meet its cylinder.

## Which way it goes

- **Along X from the free end towards the chuck**, on every pass: the material still thick
  stands on the chuck's side, and the push is into the jaws. Back again it goes by a rapid
  at the height of travel.
- **The bar's top moves away from the operator, to the back**: `Angle` counts down, since at
  90 the back face has come up. The mill then stands at plus Y by its radius.
- **So it climbs**: with the spindle turning clockwise from above, the edge at the front of
  the cut (towards the chuck) moves to the back, as the material does. A test holds the
  sign with the machine's `a_sign` both ways.
- Climbing pulls the bar along with the cut. If the axis has play it would jerk: that is a
  try's to show, and the other way round is one sign of A and of Y.

## How fast

- **The bar turns so that the material furthest out in the cut goes at the row's feed.** The
  tip is nearer the axis and slower. The step works out the turning; the `feed` of its
  `FeedTurn` is then the tip's own speed, by `axis::against_material`, and the post writes the
  time (8a's rule).
- **Never faster than the axis turns** (`turnRate`, 1800° a minute, 5 turns). This is the
  usual bound, not the feed:

| At radius | The material passes at |
|---|---|
| 10 mm | 314 mm a minute |
| 6 mm | 188 |
| 3 mm | 94 |
| 1 mm | 31 |

- So on a small part the mill takes much thinner chips than its row means. **The step does not
  change the row's speed**: it says in its detail how slow the slowest cut is against the row's
  feed. A row with a lower spindle speed is the user's to make.
- **Going down**: over one turn or more for each depth, at the row's plunge feed at the most.

## Roughing

- **Depths** from the bar's swept circle inwards, by the row's depth a pass. With a second
  mill, from what the first left, by the formula above.
- **How low the tip may go at each place** is one function: the highest of what the outline
  under the mill asks for, by the formula above turned round. The outline is first grown by
  what is left for the finish, both outwards and along the bar. The path never goes lower.
- **At each depth**, over each stretch where the tip may stand that low:
  - Down at the end nearest the free end, or from the air past the bar's end.
  - One full turn there.
  - Along towards the chuck, X and A together on one line, by the row's stepover a turn.
  - One full turn at the other end; up; back.
- **A last roughing pass follows the outline** at the finish's allowance, so that the finish
  meets a like skin on slopes too: 0.2 mm on a cylinder, up to 0.28 square to a slope of 45°.
- **The angle is called back after each pass** (`Move::Unwind`, at the height of travel), so
  that no number of degrees grows long.
- **Lines along the bar at locked angles were weighed** for the roughing: about 41 minutes against
  49 on the example below, with facets for the finish to take. Not worth a second way.

## Finishing

- **Cylinders** by the row's stepover a turn.
- **Slopes** by as much a turn as leaves the ridge, measured square to the surface, worked
  out for the slope and the radius. X, Z and A go together.
- **Shoulders and grooves**: down along the wall, a full turn at depth, the slide onto the
  axis. **A corner between a slope and a wall** is finished with the middle over the axis for
  the last stretch the rim cannot reach.
- **The tip of a dome is finished with the middle over the axis too**, by the edge towards the
  chuck, the mill's middle past the part: with the rim over the axis a button of 0.85 mm stays.
  The same wherever the rim cannot hold the ridge.
- **A slope that rises away from the foot of a wall** makes a notch no flat mill reaches to the
  bottom, over the axis either. What stays there is said as any such place.
- **A groove as wide as the mill** is one place. **A wider one** is a stretch with two walls.
  **A narrower one is not cut**: the mill stays over it, and the step says where, how wide
  and how deep, unless a later mill of the step takes it. "As wide" has 0.01 mm of slack.
- **What no mill of the step reaches** over 0.05 mm is said so: the outline against what the
  mills leave, by the same formula, before anything is simulated.

**An example**, a part of 58 mm in a 14 mm bar: collars of 12 mm, a groove as wide as the
mill, a neck of 8 mm, a cone, a domed end of radius 5.5. Rows of 0.5 mm deep and 1.27 across.

| | Turns | Minutes at 5 turns a minute |
|---|---|---|
| Roughing, 13 depths | 246 | 49 |
| Finishing, the rim over the axis | 138 | 28 |
| Finishing, the middle over the axis | 251 | 50 |

Rapids are not in it, nor is the last roughing pass along the outline. **Turning a small
part takes more than an hour and a quarter**, and nearly all of it is the axis's own speed.

## The ends of the part

- **A free end** (nothing holds it): all the bar past the part is turned away down to the
  axis, and a dome is finished to its middle. More than two mill widths of waste there is said,
  with how long it takes: a shorter bar saves it.
- **An end on a tailstock or in a second chuck**: the bar must keep holding. The profile
  leaves the neck there, and a dome ends in it.
- **The low end**: a stem stays until the parting off, half as thick as the outline beside
  it and no thinner than the neck. The profile does not cut below the stem there; parting off
  finishes that end's own rounding and then cuts the slot.

## Parting off

- **With a flat end mill** of the user's choice, in a slot wholly in the waste, beside the
  part's low end. The slot is a quarter wider than the mill, cut by going down at two places in
  turn, so that the mill does not bind in a deep slot. Its side is the part's end face, and
  gets a finishing turn and the slide onto the axis.
- **How the part is held as it comes free**: by a **neck** of 2 mm across at the part's end face
  (choice 3). The mill stops there; the part stays on the bar, and the operator saws or snaps
  the neck with the spindle off and files the stub.
- **Right through** (a neck of 0) is allowed only where the far end is held. With the far end
  free it is refused: "Nothing holds the part once it is cut free. Leave a neck."
- **It is the last cut of its part.** A step below it that cuts the same part is refused. The far
  end's neck is cut by the profile, before it: the chuck drives the bar through the low end.
- **What the operator does** is among the lines before a run: which necks, how thick, where.
- **A neck at a hole of the part** as wide as it is warned of and cut: the part as drawn has no
  material there, but the bar may, where that hole is not cut yet.
- **The mill must reach**: its cutting edges as long as the slot is deep. 8a's check says it.

### A cut to the axis

- 8a makes a tip at or past the axis an error, `to-axis`. **It stays one everywhere but where
  the step says it is meant**: past the part at a free end, at a free end's dome, and in a slot
  with a neck of 0. The step hands the run those stretches along the bar; anywhere else, and
  in any other step, it is an error as now.
- **8a asks it of the tip, and only with the tool over the axis.** With the rim over the axis a
  rounding to a thousandth puts the mill just off it, and the question would be missed. So it is
  asked of the stock too: a place along the bar with material on both sides of it, left
  thinner than 0.1 mm across, is cut through. How that is taken from the lines from the axis,
  and what it misses, is under "The checks of a bar cut through as built".
- **A neck thinner than was asked** is the same question with the neck's size.
- **The piece cut free** is not followed: the round stock keeps it where it was. The step says
  that it is free.

## What 8a left

| Left | In 8b |
|---|---|
| `give_round`, `round_key` | **Taken.** Called in `inlay-wasm` where the page gives a part's maps, beside the maps for the edges; the key is among those a part wants in a list laid from the axis |
| A turning step whose part lines are not at hand, marked | **Taken**, as `notCheckedRound` on the step's line for that part, so that an agent is not told that it took nothing |
| The part's card for a turned cut | **Taken, after its mockup**: "Cut into while the bar turned", with the step, how deep, where along and round. Not "by no step known" |
| The firmware line | **Taken**: a file with `G92.4 A0 S0` in it says in its header and before a run that it needs the community firmware 2.2.0c or later. Read from the file's text. The owner's 2.3.1c is later. **Done**: see "The firmware line as built" |
| The round stock in 3D | **Taken, after its mockup** |
| Material left over the part, seen round | **Taken**: beside what the mills cannot reach, by the round stock less the part's lines. Under a flat of the part it is not a fault, and is said as left for other steps |
| Stick-out and `in_the_bar` | **Done in 8b-5b**: tested, and nothing was wrong with either. See "The checks of a bar cut through as built" |
| How long the simulation takes | **Taken**: 390 turns is eight times what 8a timed. By 8a's 68 ms a turn, on a 20 mm bar with a 6 mm mill, that is about 27 s natively. Measured first, in the page too. **The guess was low**: see "How long it takes as built" |
| `misturned` with no angle; `build/pocket.rs`; arcs in a stretch that turns; `InFile::zero` | **Minded**: both steps are laid with Y and Z on the axis (0 across, 0 high), hold no arc, and go through none of the pocket's code |
| The feed's length leaves out the hand of turning | **Left**: only the slide onto the axis moves in Y while the bar turns, 1.6 mm on a way of 25 |

## The project file

**A new `formatVersion` is needed: 31.** An older app stops on a type of step it does not know,
with words of a fault in the file; the version has it say that the file is newer, as for threads
(20) and turns (21). Both kinds of step go in at once, so that 8b takes one number. Nothing in an
older file changes.

## The screen

Each is a mockup first, published as an Artifact, after the choices below and before any page
slice:

1. **The step's panel**: the outline drawn along the bar with the stretch to drag, its corners
   caught, what the mills cannot reach marked on it; the mills, the allowance, the ridge; the
   time. Parting off: the slot and the neck drawn. No paragraphs: what is said at length is
   behind the **?** of its field.
2. **The part's card**: the row for a turned cut, and what is left for other steps.
3. **The 3D view**: the bar as the round stock has it, with its shoulders, in place of the view
   from above, once a list has turned it; the difference from the part in colour on it; the mill
   beside the axis.
4. **The words** of 8a's problems and of this plan's refusals.

An agent gets the same: both kinds of step in `web/src/agent/`, with their fields and refusals.

## How it is tried

- **A test part of its own**, made by `tools/step-trial/make-turned-part.mjs`: collars, a square
  shoulder, a groove as wide as the mill and one narrower, a cone, a domed end, one flat, a
  cross hole. Written for this, and like no part of the owner's.
- **Steps built from it, posted and read back below the gate**, cut on the round stock and held
  against the part.
- **The tests that must fail on a wrong cut:**

| Wrong | The test |
|---|---|
| A radius | Each cylinder stands at its radius, within 0.01 mm and never under, with the rim over the axis and in the middle of it |
| A place along the bar | The shoulder's step lies at its X, with a stretch in the jaws. The part moved 3 mm moves it 3 mm |
| A shoulder cut into | A planted path one mill radius too far is said by the step and by the card. A built one says nothing |
| A corner left | With the slide taken out, 0.30 mm is found left at radius 4 |
| A groove missed | The groove as wide as the mill is cut to its depth. The narrower one is said, with its place, and is cut by a second, narrower mill |
| The hand | The mill stands on the side the top moves to, for both signs of A |
| Cut through | A neck of 2 stands 2 across. With 0 and the far end free it is refused |

- **The gate**: a test holds that `Gate::built`, `Gate::passed`, the page's export and an agent's
  answers give out no file of either step.
- **By hand in the page** on the test part, and on the owner's own only where they point to it.

## The sub-slices of 8b

One slice, one fresh builder, one at a time. The core and the page are apart. A new file each in the
core, with its tests beside it: `lathe/` for the geometry, `build/lathe.rs` and `build/part_off.rs`
for the steps. `project.rs`, `timeline.rs`, `heights.rs` and `commands.ts` take only a call.

| | What | Done when | Builder |
|---|---|---|---|
| 8b-1 | **The outline and what a mill can reach.** The outline from triangles, what is round, its corners; how low the tip may stand and what it leaves, for any `e`; how far a turn for a ridge. The test part. No step | Each is held against a slow reckoning in the tests; a shoulder stays a step; a flat does not show; the table of "Where the mill stands" comes out of the code | `builder-core` |
| 8b-2 | **The two steps in the project.** Version 31, both tasks in a file of their own, their checks and refusals, `cuts_while_turning`, the list laid from the axis | A file of 30 reads as it did, one of 31 goes round. Each refusal has a test. Neither step writes a move yet, and says so | `builder-core` |
| 8b-3 | **The profile, roughed.** Depths, passes, the way round, the speed, the calling back, several mills, both ends | On the test part no cut goes within the allowance of the outline. The turning never passes `turnRate`. The hand's test | `builder-core` |
| 8b-4 | **The profile, finished.** Cylinders, slopes, corners squared, grooves, what is not reached | The first five of the table of wrong cuts | `builder-core` |
| 8b-5a | **Parting off.** The low end's own finish, the slot, the neck, right through; another part in the slot refused, a neck at a hole of the part as wide as it warned of | A neck of 2 stands 2 across. With 0 and the far end free it is refused. The profile, flats at a locked angle and the parting off in one list | `builder-core` |
| 8b-5b | **The checks of a bar cut through.** `to-axis` where it is meant, from the part's own end; cut through and a neck too thin, by the stock; stick-out and `in_the_bar`; the slowest cut without those next to the axis | Each stretch that is not meant is still an error, with the rim over the axis too | `builder-core` |
| 8b-6 | **What the page is given.** `give_round` in the wasm, the mark, the material left, the firmware line, the round stock as numbers for 3D. The simulation timed, natively and in the page, and made faster if the example takes over 10 s in the page | The part is checked in the page with no step's word that it is not. The times are written here. The gate's test | `builder-core` |
| 8b-7 | **The steps on the screen**, after the mockup: the panel, the list, the lines before a run, the agent's commands | A user and an agent can add both steps; the page and an agent give out no file, with the lock's line (the lock is since taken out) | `builder` |
| 8b-8 | **The card and the 3D view**, after their mockups | A turned cut into a part is named with its step; the bar is seen round, step by step | `builder` |
| 8b-9 | **The documents**: `formats.md`, `guide.md`, `agent-brief.md`, this plan as built | A reviewer finds no line that is untrue | `builder` |

- A tester and a reviewer after 8b-5b, on what is cut, and after 8b-8, on the whole.
- 8b-3 needs nothing in `gcode.rs` or `post/`. 8b-6 adds the firmware line to the header: main is
  merged in before it, with the new order after a change of tool.
- 8b-7 and 8b-8 wait on the mockups; the core's slices do not.

**Built**: 8b-1 in `6e5e03a9`, the module `lathe/`. 8b-2, the two steps in the project and what
refuses them (`build/turning_tasks.rs`, `build/lathe.rs`, `build/part_off.rs`). 8b-3, the
profile roughed (`build/lathe/`, `build/turned_path.rs`, `build/turning_file.rs`). 8b-4, the
profile finished (`build/lathe/finish.rs`, `along.rs`, `standing.rs`). 8b-5a, parting off
(`build/lathe/parting.rs`, `build/part_off.rs`). 8b-5b, the checks of a bar cut through
(`build/means.rs`, `around/thin.rs`, `timeline/cut_through.rs`). After them, from a test and two
reviews: what still drives the bar (`build/driven.rs`), what a neck covers, and how far the bar
sticks out (`build/lathe/above.rs`).

**The roughing as built** says these where the plan was silent or was wrong:

- **It counts from the bar's circle always.** What a lathe profile above it took is cut again, in
  air: whether that step gave a file is not known where this one is built, and material taken for
  gone would be plunged into.
- **At the low end** the mill's middle goes past the part's end by its radius at the most, so
  the stem is cut for one mill's width. A stretch that begins or ends inside the part keeps
  the mill's edges inside it, and one shorter than the mill is wide is refused.
- **At a held far end** the neck is cut in a slot a quarter wider than the widest mill. Where what
  holds the bar leaves no room for a mill beside the part, no neck is cut, and the step says so.
- **A passage up a wall** is made with the bar standing, after a turn at the wall's foot.
- **The last roughing pass** leaves ridges of half the allowance at the most, or the step's own
  ridge where that is more.
- **To the axis** is handed over (`Built::means`): from the part's own far end on, also where the
  part is turned off the square. A free end only, with the stretch going to it.
- **The slowest cut** is a number of the built step (`Built::slowest`) and a line in its notes.
- **The test part**: 319 turns and 65 minutes with 12 mm of waste past its end, 21 of them there.
  How long that takes is under "How long it takes as built": the 8.5 s that stood here were on
  cells of 0.1 mm, and the list is cut on 0.05.

**The finish as built** says these:

- **Which mill finishes what**: each mill roughs and finishes before the next is put in, so none is
  put in twice. The first finishes the whole outline. A later one goes only where over 0.05 mm
  is left, and there it leaves no more than the first does elsewhere.
- **The rim over the axis goes over all of it first**, also where the middle is to come after it. With
  its middle over the axis a mill may never go lower than with its rim, so where the rim has been
  nothing stands under the middle: its edge cuts, on the slide and along a slope.
- **The middle goes along a slope** where the rim cannot hold the ridge or would need a shorter way a
  turn than the middle does. At the tip of a dome of 5.5 with a mill of 3.175 that is the last 0.2 mm.
- **From the foot of a slope the middle goes 0.35 mm up it.** The rim comes to the foot in less than
  a turn and left a strip of up to 0.1 mm on part of the way round. A slope steeper than 5 in 1 beside
  the foot counts as a wall.
- **The slide**: one turn onto the axis, one there, and back with the bar standing, as nothing is cut
  on the way back. It is made at the foot of a wall and of a slope that rises from a level stretch, on
  the face of a flat free end, where a button would stay, and at the ends of a stretch inside the part.
- **On a cylinder** the way a turn is the row's stepover, or as much less as keeps the ridge under
  0.01 mm.
- **With its middle over the axis the tip goes to 0.001 mm of it**, not to 0: at the axis itself a turn
  is no way at all, and the file could say no speed for it.
- **At the part's low end** nothing is squared: a flat face there is not reached at all, as the mill
  goes past it by its radius at the most. Parting off cuts it.
- **What stays** is `Built::left_standing` (`leftStanding` for the page): from, to and how deep, in mm
  from the part's low end, and whether it is a groove. In words the four deepest, and the rest
  counted. A foot of a wall that a slope rises away from is a "Corner".
- **A bar that sticks out**: from each place past the jaws to the bar's own free end, however short
  the stretch, against how thick the bar is there once the step is done. Where this step or a profile
  above turned away what lay past its part, the bar ends there. A place that a profile above made
  thin counts too, of any part. Over five times is said, at the worst place, for a free end alone.
- **What the neck covers of the part** is said and is in `Built::left_standing`, marked `neck`: where
  the part tapers to a held far end and the neck is thicker than its end. "The neck of 8 mm covers
  the part from 15.25 to 20 mm: up to 1 mm stays on it." Not of up to 1 mm along the part: the tip of
  a dome or a point is freed as the neck is sawn.
- **At the low end** the same is said where the neck itself makes the stem and no parting off below
  clears it. A stem of half the part's thickness is every profile's, and is said by nothing.
- **The test part**: 466 turns and 95 minutes, 147 of the turns the finish's; four turns more since 8b-5b. How long
  that takes is under "How long it takes as built".
- **The slowest cut** leaves out cuts whose furthest material is nearer the axis than the mill's
  radius, unless there is no other: those at a dome's tip or an end face passed 1 mm/min, which is of
  no use. Where a slower one was left out the line says "But for those next to the axis".

**Parting off as built** says these:

- **The slot counts from the bar's circle**, as the roughing does. At each depth the mill goes down
  at the place further from the part, lifts, and goes down beside the part, 0.2 mm off its end face
  (a tenth of the mill's width where that is less). One turn or more on the way down, one at depth.
- **A rounded or a sloping low end** is roughed and finished in the same step, as far along as the
  stem reached that a profile above it left, or that one with this mill would leave. The place beside
  the part then goes along over it at each depth, so that the neck is thin only at the last.
- **The end face** is finished by the profile's own finish: down in the 0.2 mm that was kept, one
  turn, and the slide onto the axis. The face stands at its X or up to 0.001 mm short of it.
- **The neck** is as low as the mill goes. Where a rounded end comes to the neck's radius the neck
  begins, so the point of the end stays inside the neck and is freed when it is sawn: the part is
  cut nowhere. A slope beside the neck is finished as any other, within 0.03 mm.
- **Right through** the same is done with 1 mm across left round the axis. Then the mill goes to the
  axis with its middle over it, a turn or more for each depth of the row, along the point of a
  rounded end where there is one. It ends beside the end face, at 0.001 mm of the axis: 0.002 mm
  across is through. In this last depth the mill's middle does cut: with the rim, a needle would
  stay on the part that is free already.
- **To the axis** is a stretch with two ends (`Built::means`, `around::run_meaning`),
  asked of the mill's middle: from its place at the far side of the slot to that beside the part.
- **How the part hangs** is `Built::parted` (`parted` for the page): the part, how thick its neck
  is, 0 where it is free, and where along the bar from its end in the chuck. In words it is among
  the lines before a run: "The part hangs on a neck of 2 mm. Stop the spindle, then saw it." In a
  joined file the name of its step stands before it.
- **What a neck joins** is asked just inside the part, where the neck meets it. It is built always. Where
  under a hundredth of its section is the part's it says that it holds only while the part's hole
  there is not cut. Under nine tenths it says over how
  many mm² it joins: a bore a little narrower than the neck, or an end thinner than it.
- **What its neck covers of the part** is said as a profile's is, over 1 mm along the part.
- **On a free bar** a slot with bar still past the part is said by the rule of a bar that sticks out:
  from the slot to the bar's end, against the neck. The part alone on its neck is not said, however
  long: that is what choice 3 leaves a neck for.
- **A neck thicker than the stem** a profile above it left is refused, with how thick it can be. So the
  file of a parting off hangs on the profiles of its part above it, and they are in the key it is kept
  by: before 8b-5b an old file could be given after such a profile was changed.
- **The test part**, in a bar of 14 mm with a mill of 3.175: 59 turns and 13 minutes with a neck of 2, 67
  turns and 15 minutes right through.

**The checks of a bar cut through as built** say these:

- **When it is asked**: after every step of a list laid from the axis, flats too, of the places along
  the bar that the step's tools came over. A place that was cut through before the step is not said again.
- **How thick the bar is across its thinnest** at a place along it: the ends of the lines from the axis
  are taken as points, and the least distance between two parallel jaws that hold them all is the
  thickness. Where a flat view of the bar at an angle has been cut, how high the bar stands as it lies
  there counts too: it finds a leaf left beside the axis, which the lines hold as full to the axis.
- **What it misses**: a thin place beside the axis that no one view shows whole; two thick
  sides joined by a thin web, which the jaws hold as thick; a thin place shorter along the bar than a
  cell. **What is said thin is thin**: a line never stands lower than the bar. Only a sharp edge between
  two lines is lost, a hundredth or two on cells of 0.1 mm.
- **Where it is meant**: in the slot of a parting off right through. Past a free end nothing needs to be
  meant: what is turned away to the bar's end has nothing past it, and a rest left there is an error.
- **A neck** is asked of the step that leaves it, over all of its length, and after each step below that
  comes over it: thinner than asked by more than 0.01 mm is an error, `thin-neck`, with both numbers.
  The stock stands no thinner than the bar on any cells, so its cells are no part of the 0.01.
- **It costs** mostly 10 to 200 ms a step, 0.6 s at the most seen, natively with other tests running, where the
  cut itself takes seconds.
- **The least a tool sticks out** was right already: a cut that turns asks it of the round stock, the
  corners of a square bar with it, and a flat after a profile asks it of the bar as turned. The joined
  file takes the most of them.
- **`in_the_bar` asks a flat at a slant of the bar uncut.** Its underside is lower than what a profile
  leaves, so it can miss a cut through the turned bar, which the check above then says where nothing
  thicker than 0.1 mm stays across. A hole or a pocket through a turned bar that leaves material beside
  it is not said by either. That is read from the code, not tested.

**How long it takes as built**: the test part's profile (58 mm, a bar of 14, a mill of 3.175, 472
turns), simulated on cells of 0.05 mm, from nothing to the list worked out. In seconds:

| List | Native before | Native now | Page's build before | Page's build now |
|---|---|---|---|---|
| The profile, with the page's own machine: its collet, and the housing over it | 302 | 5.5 | not timed | 9.0 to 9.8 |
| The profile, with a holder as thin as the mill | 48.5 | 4.9 | 81 to 86 | 7.3 to 9.2 |
| Profile, flat, parting off, thin holder | 57.5 | 8.0 | 101 | 12.6 to 14.3 |
| Parting off alone, 18 mm bar, mill of 6, thin holder | 29.1 | 2.9 | 48.5 | 4.2 to 4.8 |

- **In the page itself**, from a press on "Generate file" to the 3D view, the first list takes 9.2 s.
- **The machine**: a Ryzen 5900X, one thread used, other programs taking 5 to 40 % of it. With all
  of it taken by other work the same list takes twice as long. The page's build was run by node and
  by a browser without a window.
- **Every number is the same to the bit**, and every check is asked at every place it was. The way it
  was done before stays in the tests as plain functions, and the new one is held against it, line by
  line, in both copies of the bar.
- **A flat end mill's places are taken at once as the bar comes round** (`around/round_at_once.rs`):
  a line ends where it is in the tool the furthest in, and that place is worked out, not looked for.
  Which places those are is as it was. A ball, a V and a rounding bit go place by place, and so do a
  tool that goes across the bar, a bar that stands, a steep way down and fewer than 24 places.
- **The holder and the shank are asked first of the bar with the last cuts not yet taken**. It has
  no less on it than the true one, so what asks nothing there asks nothing.
- **The housing is asked only of what could reach it**. It stands high over the bar, and yet
  every line under it was gone through at every place: about 240 s with the page's machine.
- **Where the rest goes**, native, the first list on a run of 6.7 s: taking the cuts 3.1 s, building the file 1.4, the
  holder 0.9, the flat view after it 0.8.

**What still drives the bar as built**: the chuck turns the bar at its low end.

- **After a cut right through** every step below that cuts is refused, wherever it cuts: the piece
  past the slot is loose.
- **After a parting off with a neck** a step below that cuts past the part's low end is refused,
  whatever it cuts: another part, a flat, a hole, a drawn shape, a facing. So is one that comes into
  the neck itself, over the slot and nearer the axis than the neck's radius, at any angle of the bar.
  Nearer the chuck, and over the slot above the neck, it is allowed.
- **Past the neck of a profile** at a held far end a step below is warned, not refused, with the
  profile's name and how thick the neck is, and one that comes into the neck is told that it does.
  Past is past the slot the neck is cut in, so work on the part itself up to its end says nothing.
  Only where a neck is cut: not where what holds the bar leaves no room for a mill, nor where the
  neck is as thick as the bar.
- **Several profiles of one part** give one warning, of the thinnest neck of those that count as cut. A profile of the same part
  is told nothing of it as long as it stays within the slot of that neck: it cuts its own there. With a
  wider mill or more left for the finish its slot goes further, through bar as thick as it was, and it
  is told that it cuts past the neck as any other step is.
- **Into the stem of a profile** (`build/driven/stems.rs`), between where its mills come nearest the
  chuck and the part's low end, a step below is warned: "This step cuts into the stem that "A" above
  leaves, 9.6 mm thick at 20 mm from the bar's end in the chuck: only that stem drives the part. Keep this
  step clear of it." It does not say to move the step: cut before the profile it would leave the stem as
  thin.
  - **How thick it is** is worked out from where the mills went. They stop beside the part's end, so before a
    square end of 10 mm across a mill of 3.175 leaves 9.6 mm; before a dome it comes down to half the
    part's thickness, less than which no profile leaves.
  - **A flat on the part** that runs out over the stem says nothing: one cut that goes on from 1 mm inside
    the part without a break, no deeper over the stem than there (`build/driven/goes_on.rs`). Asked place by
    place, 0.1 mm wide; its side may lie askew by 1 in 8. A second cut in the same step is asked by itself.
    Less than half as far from the axis as the part reaches it is said all the same. Said needlessly: of a
    flat whose sides spread faster than that, or whose floor falls towards the chuck or has ridges.
  - **Over a dome or a cone's tip** the stem goes on into the part to where that is as thick. A cut wholly
    there is said, one that goes on into the part is not.
  - **Nothing is said** by the part's own parting off or a second profile of it, nor by any step once the
    part is parted off. Of several profiles of one part one stem is said, the thinnest that is cut into.
- **It is read from the moves** of the step's own file. A tool counts as wide as it is at each height
  over its tip, a V bit, a ball and a rounding bit too, in slices of 0.02 mm, each as wide as at its
  top. Past the slot the bar is taken as wide as it was: how far it was turned down is not counted.
- **A refused profile turned nothing**: no neck, no stem, and the bar past its part still stands.
  What only a part's triangles say, as that nothing of it is round, refuses it here too.
- **Whether a turning step counts as cut is one rule, in one file** (`build/counts.rs`), of a profile and a
  parting off alike: not suppressed, not refused at any stage, stopped by no internal error, and with no
  problem of its own. The necks, the stems, the slot of a parting off, a neck too thick for the stem, how far
  the bar sticks out and what the part's card and the agent say of a part turned all round or parted off go by
  it. One that does not count left nothing, so nothing is said of its neck or its stem.
  - **Being in the simulated stock is another question**, in the same file. The stock is cut with a file that
    has a problem too, and the steps below say that they were checked on it. What is measured on that stock,
    as a neck found too thin, goes by this.
  - **What the simulation finds comes after the files are made**, so the steps are told again then
    (`timeline/not_run.rs`). It changes nothing of what a step is refused for, nor its moves: a step past the
    slot of a parting off that has a problem stays refused.
  - **By all the profiles above, counted or not**: how far a parting off finishes the low end. That is of its
    moves, and further is no fault.
  - **By what is known without a build**: that a part is cut after its parting off, or a bar after it was cut
    in two (`turning_tasks::parted_off`), which is refused before any part is at hand.
  - **It costs** a build of the step that is asked, and is asked only where the answer changes what is said.
    In a list that was just built nothing is built to be asked: what each came to is kept.
  - **Two necks of one part**: a thicker one cut after a thinner is found too thin. With a problem of the first
    neither counts, and the steps below say that both are to be mended first.
- **A step whose file is not to be run** does not count either (`timeline/not_run.rs`): one the list
  has a file for and finds a problem in as it cuts the stock with it, of whatever kind, above all a
  holder that hits the bar. So does one whose bit no seating works for in its own file, where the
  list puts that on another step. It leaves the bar past its part standing, and its neck hides none.
  - **It is known once the list is cut**, after the files of its steps are made. What the steps below
    warn of is worked out again then, for their own files and the list's. Their moves are the same, and
    nothing is cut again. It costs one more build of each step below that turns the bar, once, and
    nothing in a list where no step that turns the bar has a problem or is refused.
  - **Every file given out takes it from the list**: the list's own, one saved for some of its steps,
    and a step shown by itself, for the page and for an agent. Each takes the list through first, from
    what is kept. Only the core's own `build_given`, which no call of the page uses for such a list,
    does not know it.
  - **A parting off that is not to be run** makes no step below it say less: what it refuses it refuses
    all the same, and it is not counted as making the bar shorter.
- **The stock is cut with such a file all the same**, as with that of any step that has a problem, a
  parting off as well as a profile. What the simulation finds of the steps below is found of the bar as
  if it had been run, and a holder may hit what then still stands. So each step below that cuts, flats
  and holes too, says it in its own file: `"A" above has a problem, and this step was checked as if its
  file had been cut. Mend that step first.` Of several it names each in one line. It is a warning, and
  makes no other file one not to be run. Below a step that is refused nothing is said: that cut nothing.
  A step that does not turn the bar and has a problem gives no such line below it, nor does any on the
  bed.
- **What a profile's neck covers of the part at its low end** is left to a parting off below to say.
  Where that is refused, or its file is not to be run, the profile says it itself, with its place among
  what is left standing. It is worked out once the list is cut, with the rest.
- **Where the bar was cut to is told from the triangles of the parts.** Every step that cuts is
  built with the parts of the steps above it that turn the bar, whatever it does itself: a hole and
  a facing too (`parts::wanted_by`). A part drawn off the square and set straight again ends short of
  the box round its box, by 4.33 mm for one of 15 by 10 at 30 degrees. By that box its neck stood in
  the wrong place, and with its length typed it had none. The slot, the neck, the stem and
  where the bar ends are the part's own.
- **The neck begins where the profile cuts it**: inside the part where that tapers thinner than the
  neck, as `Built::means` has it.
- **The page waits for those parts**: they are among what `buildPartsLacking` asks for of such a
  step, and a file kept is kept by which of them were at hand and by where they lie.
- **With a part truly not at hand** (its file is not brought, or there is no room for it) the step
  below is built all the same, and more is said: the neck is taken to begin at the first place where
  the part may end, and the bar past it still stands. The step that turns the part is refused then.
  How thin such a profile left the bar is not known, and is not said.
- **Still by the box**: whether a drawn shape lies over a part that was parted off, and whether
  another part is in the way of a mill. The box is never shorter than the part, so that refuses more
  and never less.

**What the page is given as built** (8b-6, the part of it done):

- **A part's lines round the bar** are made and kept in the call that makes its own map
  (`modelMap`), and are among what `modelMapsLacking` asks for (`inlay-wasm/src/round_maps.rs`).
  Only in a list where a step that is not suppressed turns the bar in its cuts: one laid from the axis
  for its slants alone wants none. The page's own code did not change. They take eight bytes a line.
  Where every step that turns is suppressed, the maps of the list with those steps in it are wanted
  too, after its own: such a step shown by itself is checked against the part as any other.
- **Not checked**: `notCheckedRound` is `true` on the step's line for the part (`against`), and the
  part's summary names such steps in `notCheckedRoundSteps`. The agent's answers do not say either yet: 8b-7.
- **Material left, seen round**, is `leftRound` in the part's summary, once a step turned the bar and
  the part's lines are at hand. Each kind has the most, where along and round, the area and the volume:
  - `overOutline`: further out than the part reaches anywhere round it at that place along the bar.
    Turning leaves it: a stretch not turned, a corner no mill reaches, what a neck covers of the part.
  - `forOtherSteps`: under that, on a flat, in a hole or a slot. No turning takes it, and it is no fault.
- **It is of the part's own length alone.** The neck, the stem and the rest of the bar past the part's
  ends are not in it. The first and the last cell of the part are left out, as beside every edge of
  a part in the flat check: a cell of the stock stands as far out as anything in it, the bar beside too.
- **It is said from the smallest difference of the check** (0.05 mm), not from two cells as the flat views
  of such a list are: a line of the round stock is not read from boxes. The flat views' own `end` and
  `places` stay as they were.
- **The gate** is tested on the core's own files: a profile, a parting off, and both with a flat at
  a slant between them, by step, by list, and saved alone, by twos and all together. Only the flat's
  own file is given.
- **Left of 8b-6**: the round stock as numbers for 3D, and the times in release and in the page.

**A step shown by itself as built** (`timeline/from_the_list.rs`, handed out by `previewPart`):

- **Every step that cuts, in a list where a step turns the bar in its cuts**, is shown out of the list:
  the stock at its place, its problems, its checks and its cut into the part are the list's. By itself
  it was cut from a fresh flat board, which said an internal error for each turning cut.
- **The flats too**, above and below. By itself a flat below a profile asked the holder to clear
  material that was turned away, so that a bit that fits could be refused, and it said nothing of a
  neck it thins, a bar it cuts through or a part it cuts into. A list that turns the bar only between
  its cuts is as it was.
- **After the list it cuts nothing again**, and the list goes on from what a preview left. With nothing
  kept, the first preview takes all of the list through.
- **The file is the step's own.** A problem of the list is put on the same move in it: the cuts of the
  two files are the same one by one, the rapids at both ends are not.
- **A bit no seating works for** that the list puts on another step is a warning of the file, as in the
  file saved for that step alone.
- **A suppressed step** is shown as the list would have it with that step in it. That is not kept, and
  is worked out again each time.
- **No call of the page says** that a turning cut was given to a flat stock: tested call by call.

**The firmware line as built** (`axis/words.rs`):

- **Its words**: "Have the community firmware 2.2.0c or later on the machine: an older one takes the
  turns of this file otherwise." It is `axis::NEWER_FIRMWARE`.
- **Where**: in the header, first under "Before a run, in this order", and first of the lines before
  a run. Once in a joined file, not once for each part.
- **Which files**: each one whose own text has the line `G92.4 A0 S0`, be it of a step, joined, or of
  a part of the list. A flat's own file in the same list does not have it.
- Every other file is what it was, to the byte.

**What 8c calls**: the outline, the turning's speed, its hand and side, `cuts_while_turning`,
`give_round`, the round stock in 3D and the card's row.

## Limits of 8b

- A hexagon whose corners reach 1.5 mm or less counts as round, by the 0.05 mm of "What counts
  as round".
- A groove narrower than the narrowest mill is left. One up to 0.01 mm narrower is cut, up to
  0.005 into each wall. Undercuts and hollows are not cut.
- The size hangs on Z0, mm for mm on the radius: twice that on the diameter. There is no field
  to correct it after measuring.
- How far a thin bar bends under the cut is not worked out. A stretch sticking out more than
  five times its own thickness with a free end is said, but for a part alone on its neck.
- Between two rings of the reader's triangles a dome may be cut 0.005 mm small.
- What is left between sides, what still joins and the tabs stay unsaid in such a list.

## Only the machine can answer: 8b

After 8a's six, on scrap, each a light cut:

- **Whether the axis has play** that a climbing cut jerks, and holds at the depth of the rows.
- **Whether the edge cuts cleanly** at the slow speeds of a small radius, or rubs.
- **The size**: a cylinder turned and measured with a caliper, for Z0's error.
- **The corner**: whether the slide onto the axis leaves it square to the eye.
- **The neck**: whether 2 mm holds through the parting off, in brass and in wood.
- **How long a file takes** against what the app says: many short lines on a slope, under `G93`.

## Open, for the owner: 8b

**Decided by the owner on 2026-12-25: all three as recommended** (1B, 2B and 3A on the page of
pictures, <https://claude.ai/artifact/3taQEEU2C45aTbR8kMWH3a>). Nothing under "Decided here" was
objected to. The questions stay as they were asked.

1. **Where the mill stands across the bar**: its middle over the axis; **its rim over the axis,
   and onto it only to square up corners (recommended)**; or beside the bar?
2. **Parting off**: the end of the profile step, or **a step of its own, so that flats and
   grooves can be cut in between (recommended)**?
3. **How the part is held as it comes free**: **a neck of 2 mm is left and sawn by hand, and right
   through only where the far end is held (recommended)**; or cut right through always?

**Decided by the owner on 2026-12-26: "A warning is enough".** Asked whether a step below a turning
step that the lock held back was to be held back too. It was not: its own file was given out, and it
said that the check was made as if the file above had been cut. That line went with the lock, and
a like one stands in its place (`timeline/not_in_the_file.rs`): a file that does not hold the turning
step above one of its steps says `"A" above is not in this file, and this step was checked as if it
had been cut. Run its file first.` Found as the lock went: a drilling with a start depth, saved
without the profile above it, comes down fast to that depth less the plunge's clearance, into a bar
that is still whole. Nothing is said where the turning step is in the same file, or has a problem of
its own, which `timeline/not_run.rs` says.

**Decided by the owner on 2026-12-27**, the lock is taken out and an untried turning file says
nothing on its card or in the file (1A on https://claude.ai/artifact/Qz8czwbV6EYhYx6kPyu5AL). The
tries above are still to be done.

Decided here unless the owner objects:

- The outline is the circle the part sweeps, so flats and grooves are left for other steps.
- The finish leaves a ridge of 0.02 mm at the most on cones and domes. 0.2 mm is left for it.
- Passes go from the free end towards the chuck, climbing.
- The spindle's speed stays the row's, and the step says how much slower than its feed it cuts.
- A square or hexagonal stretch is turned to the circle of its corners, and said.

# Parting off at either end

**Decided by the owner on 2026-12-30**, on the page of pictures
<https://claude.ai/artifact/TVkJEFXEtER56NFSuqfJ3c>: one end a step (1A). The far end takes a neck of
0, and lower, so that the mill goes some way past the middle. Nothing under "Decided unless you
object" there was objected to. Where this part and the one above differ, this one holds.

## What it is

- **A lathe profile cuts no neck.** At a held far end it leaves a stem by the rule of the low end:
  half as thick as the outline beside it, its mills past the part by their radius at the most. A
  free far end is as it was: the bar past the part is turned away.
- **A parting off has an end** (`task.end`): `chuck`, the low end, which a file that names none
  means, or `far`. The far one is the low one mirrored: the slot in the waste past the part, that
  end's own rounding, its end face, and the neck.
- **Offered at a held far end alone.** At a free one it is refused, in words.

## The neck at the far end

- Above 0 it is how thick the bar is left, 0.5 to 50 mm. **0 is right through.**
- **Below 0, down to -1, it is right through and the tip goes that many mm past the axis**, so that
  an error in the height leaves no pip. -0.2 is 0.2 mm past the middle.
- The tip goes past the axis only in the slot, beside the part's end face. Along the point of a
  rounded end it stops at the axis as now: there the part itself is under the mill.
- **It goes there in the plunge that cuts the bar in two**: down beside the end face to that depth,
  once round, up to the axis, and from there over the point. The mill does not lift and come down
  a second time beside a piece that is loose.
- **Where the mill's edge touches a blunt point** at the part's end it stands 0.001 mm further off,
  in the finish and in the last plunge alike, with a neck and right through. Held up by the point,
  it would leave the bar beside the end face as thick as that.
- A number below 0 is for the far end alone. At the end by the chuck it is refused.

## What holds the part, and the order

- **The far end is parted first**, since the chuck drives the bar through the low end. After a
  parting off by the chuck, one at the far end of the same part is refused, as any cut of it is.
- **The far end may always be cut through**: the stem or the bar by the chuck still holds.
- **By the chuck, right through is refused** where the far end is free, and also where a step above
  cut the bar through anywhere further out: nothing would hold the part.
- After a far end with a neck, a step on the part itself is allowed. One past the neck or into it is
  warned of, as past a profile's neck before.
- **Past the far stem of a profile** a step is warned of the same way where that stem is under 4 mm
  across, as beside a pointed or a thin end: it alone drives the bar there. The line says how thick
  it is, where, whose it is, and to move the step above that one. Of several profiles of a part the
  thinnest stem is said. Nothing is said of a stem of 4 mm or more, of the one at the low end, where
  the step is told already that it cuts into that stem, or once that end is parted off: then
  the neck's line or the refusal holds. The parting off of that end itself is told nothing.
- After a far end cut through, a step on the part is allowed and the bar counts as sticking out
  from there. A step that cuts past the slot is refused: that piece is loose, or with a
  second chuck nothing drives it. The line of the parting off says the same of the bar past it.
  Where a parting off above cut the bar through further out too, the piece between is loose and is
  said to be. Whether any other step above cut it through there is not known as the file is made:
  with a second chuck the line always says that nothing drives the bar past the slot, and that what
  of it does not reach the second chuck is loose.
- **What is loose is asked of the simulated bar** after every step that cuts it. A place less than
  0.1 mm across counts as cut through.
  - What reaches the first chuck is held, however short, and so is what reaches a second one.
  - What reaches a tailstock alone is held once a parting off by the chuck cut it off there, right
    through. After any other cut through it is loose. That is kept from step to step.
  - What reaches none of them is loose. A free far end holds nothing.
  - Of what a second chuck alone holds, the step that cut it off from the first one says from where
    on that is, which parts are in it and that nothing drives it. It is no loose piece. A parting
    off right through has a line of its own for it.
  - A part in a loose piece is cut loose by the step that freed it. Of a piece that a far parting
    off frees with no part in it, that step's own line is enough.

## Older files

- The project file goes to version 35. A lathe profile's `neck` is dropped as it is read, and the
  page says so once. Where the neck was thinner than half the part beside it, as the default of
  2 mm mostly was, more material stays on the bar there than before. Where it was typed thicker
  than that, less may stay: the stem is half as thick as the part, and 2 mm at the least.

## The pieces

1. The core: parting off at the far end, its checks and its order.
2. The core: the profile without a neck, the stem at a held far end, version 35.
3. The page, the agent's commands and the guide: the End choice, the field gone.
