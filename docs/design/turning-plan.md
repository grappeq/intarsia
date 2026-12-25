# Cutting while the bar turns: the plan

Slice 8 of [the setups plan](setups-plan.md) was cut into four parts by the owner on
2026-12-25: 8a, 8b, 8c, then slice 7, then 8d. This file holds 8a in full. 8b (a profile
turned with a flat end mill) and 8c (a cut along a helix) add their parts under their own
headings at its end, and stand on what 8a makes.

**8a: an A word in a cutting move (the move list, the post, the reader), and a round
stock in the simulation, so that a bar cut while it turns is read and checked.**

Written on 2026-12-25 from the code as slice 6 left it and from the setups plan's parts
"Any angle: the stock and the check", "A turn the machine makes, and the A word", "What
the firmware and the Controller do, as read" and "What stays locked until the tries".
**8a is built** ([The sub-slices](#the-sub-slices)) and held by tests. It was timed
natively ([Measured](#measured)). Nothing is tried in the page or on the machine. What was
the owner's to choose is under [Open, for the owner](#open-for-the-owner).

## What 8a is, and is not

- **It is the ground, with no step on it.** No kind of step makes a cut with an A until
  8b. So nothing a user or an agent can do in the page changes with 8a, and **the screen
  stays as it is**: no mockup is owed. The round stock is shown in the page with 8b,
  after a mockup then.
- **It is behind the lock.** The lock is now main's (`axis/lock.rs`). It holds back a file by
  its text: an A anywhere but in `G0 A<number>` alone on its line, a `G93` or a `G92.4`. A
  file cut at locked angles is given out. 8a adds no way round it.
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
- **Not built: the firmware it needs**, as a line of the header and of the page's export,
  with the lines of slice 6. It is owed before a step makes such a file.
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
- **Nothing outside tests calls `give_round` yet.** 8b calls it where the page gives a
  part's maps. Until then a step that turns says it is not checked against the part.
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
- **Material left** over the part, seen round, is the round stock less the part's map.
  8a makes the two maps; what 8b says of it (a profile not yet down to size) is 8b's.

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

- The step itself, how it is said in the project file (version 30) and on the screen,
  and its mockup; the round stock shown in 3D.
- That a list is known to cut while turning before it is built, so that it is laid from
  the axis: 8a gives the stock the way to be laid so, 8b the step that says it.
- Whether the mill stands off the axis in Y. 8a's stock and move take either.
- Parting off, and the piece cut free.
- Which way the bar turns against the cutter (climb or not), and how fast.
- What is left over the part, said to the user.
- The call of `give_round` and `round_key` where the page gives a part's maps.
- The line that says which firmware `G92.4 A0 S0` needs.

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
