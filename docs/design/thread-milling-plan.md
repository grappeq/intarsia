# Thread milling: the plan

Plan of 2026-12-13 · 7 of 16 done

- [x] W086 Thread tables and their geometry (was slice 1) · 2026-12-13 · 8fc6bc87
- [x] W087 A thread mill's rows of teeth, tip flat and neck (was slice 2) · 2026-12-13 · 8fc6bc87
- [x] W088 The thread milling operation in the core (was slice 3) · 2026-12-13 · 8fc6bc87
- [x] W089 The hole looked for in the stock (was slice 4) · 2026-12-13 · 8fc6bc87
- [x] W090 The thread step on the page (was slice 5) · 2026-12-13 · 8fc6bc87
- [x] W091 Agents and the documents (was slice 6) · 2026-12-13 · 8fc6bc87
- [x] W092 Threads in a 3D part's holes (was slice 7) · 2026-12-13 · 8fc6bc87
- [ ] W093 Thread mills with several rows of teeth, refused today · later
- [ ] W094 The thread that fits a part's hole, offered in the panel · to build
- [ ] W095 An agent's update of a thread whose mill has several rows is not refused too early · to build
- [ ] W096 No stepover or stepdown shown for a thread mill in the Tools tab · to build
- [ ] W097 Whether an agent keeps the hole and picks the mill as the panel does · to decide
- [ ] W098 Threads on an upright peg · later
- [ ] W099 A button that adds the drilling before a thread · later
- [ ] W100 The fit kept with the tool · later
- [ ] W101 Tries at the machine: the teeth's flat, small arcs, runout, brass and aluminium against the rows, passes, the drill, chips, wood · waits for the owner

A new operation that cuts a screw thread in a hole that is already drilled: a small cutter
goes down the hole, moves out to the wall, and climbs round it one pitch to a turn.
Written 2026-12-13 as a
proposal for the owner to look at, with a mockup beside it.

What is said of the app's code was read from the code at `bfa75dc`. What is said of other
programs was read from their own pages where that could be done; [Sources](#sources) says
which, and [Not confirmed](#not-confirmed) lists what could not be.

## What is agreed, and what is only proposed

Agreed with the owner on 2026-12-13:

- A hole that the stock does not show is refused, and a tick on the step, "The holes are
  already there", lets a thread be cut in holes made outside the app (decision 5 under
  [To decide](#to-decide)).
- The flanks a large cutter would thin are put right by a smaller circle for the tool,
  but only as far as the bottom of the thread still comes out full (decision 6).
- Decisions 1 to 4 and 7 to 9 are taken as recommended: internal threads only; metric
  coarse and fine, UNC and UNF; wood allowed with a warning; always climb; "Last pass
  twice" on; "Looser by" on the step from 0; a part's holes as the last slice.

The rest below is this plan's own working. The owner's decisions are
gathered under [To decide](#to-decide), each with what was recommended.

## What was found first

Three things that the plan builds on, and that were not expected:

- **The tool list has a thread mill already.** `ToolKind::ThreadMill` is a kind of tool
  (`tools.rs`), with `threadDiameter`, `pitch` and `drillDiameter`, and a cutting row of
  one has `passes`, "radial passes to cut the thread". The sheet shows them, the picture
  draws teeth on a neck (`toolProfile.ts`). Makera Studio's library is written with all
  three, and Fusion 360's with the pitch. No operation cuts with one:
  `is_used_by_operations` leaves it out, and "Add a tool" says "Kept, not cut with here."
- **The feeds model has a rule for it** (`feeds.rs`, `thread_mill`): a speed, and a feed
  that is already the feed at the tool's centre for an internal thread.
- **The starter set holds Makera's thread mills** for M3, M4 and M5
  (`data/starter-tools.json`), with rows for aluminium, brass, copper and plastic.
  Makera sells one bit for each size, M1 to M8, and both its programs have a thread
  milling operation.

So this is less a new kind of tool than an operation for a tool that waits for one.

## What other programs do

| Program | Aimed at | Typed | The tool | The path |
|---|---|---|---|---|
| Fusion 360, 2D Thread | A round face of a hole or a boss, or all holes in a range of widths | Hand, pitch, "pitch diameter offset" (how deep in the radius), passes and stepover, repeat pass, climb or conventional | A thread mill with a pitch and a number of teeth | Arc or helix leads in and out; in passes; the thread itself is not drawn |
| FreeCAD, Thread Milling | Round holes | Hand, a type (metric 6H, imperial 2B and 3B, custom, external ones), major and minor diameter, pitch or TPI, passes, climb or conventional, lead in and out on or off | A tool with a diameter and a crest | Half turns as G2 or G3 with Z; passes of equal area; many turns |
| Vectric VCarve and Aspire | The centres of chosen shapes | Internal or external, hand, a pitch preset (ISO metric, unified), diameter, a fit tolerance, spiral up or down | "Single point" (helix) or "multi-point" (one turn, pitch fixed by the tool) | A helix; no passes and no lead found in the page |
| Makera CAM, Makera Studio | Has the operation; in Makera CAM for 3D files | Not read: videos only | Makera's own bits, one for each size | Not read |
| Estlcam | Lists thread milling as a feature | Not read | Not read | Not read |
| Carbide Create | Has none. Carbide 3D's reason: the preview cannot show an undercut, and no path moves in an arc and down at once | | | Users write G-code by hand or use Fusion |
| G-code generators | Typed numbers only | Major diameter, pitch, cutter, passes, hand, internal or external | A diameter | G2 or G3 with Z, a turn or half at a time |

What they agree on, and this plan takes:

- The thread is cut in a hole that an earlier operation made. No program makes the hole.
- Hand, pitch and diameter are the thread; a table fills them in; a number tunes the fit.
- Climb milling is the default. For a right-hand thread in a hole that means from the
  bottom up, counter-clockwise.
- The tool comes to the wall round an arc, never straight at it.
- In hard material the thread is cut in more than one pass in the radius, and the last
  one may be run twice.

What none of the hobby programs does, and this app can: say before the cut that the hole
is not there, or is too small or too shallow, from the stock as the steps before left it.

## What it is aimed at

- **Drawn shapes**, as a drilling: a thread at the centre of each, in the order a
  drilling takes them (`holes_in_order`). A circle is the natural shape; its drawn width
  is checked against the thread, and is not what is cut.
- **The holes of a 3D part.** A part's upright round holes are shapes with a width, a
  top, a floor and an end already (`HoleShape`: through, flat, a point). A thread step
  tied to the model takes each thread's top and length from the hole, as a tied drilling
  takes its depth. A STEP file says nothing of threads: a threaded hole comes in as a
  plain one at its smallest bore, so which thread goes in which hole is chosen in the
  step. The panel offers the thread whose drill fits the hole's width.
- **Internal threads only**, at first. A thread on a peg is the same helix run round the
  outside, and is left for later: it needs the peg cut to size, room round it, and a
  different check of the stock.

There are no points in the drawing, and none are added.

## The settings

A step of type `thread`. Lengths in mm.

| Setting | In the file | Default | Limits | What it is |
|---|---|---|---|---|
| Thread | `diameter`, `pitch` | M3, 0.5 | 1 to 30; 0.2 to 4, and under half the diameter | The outer diameter and the pitch. Picked from the table or typed |
| Hand | `hand` | `right` | `right`, `left` | Which way the screw turns in |
| Right through | `depth` is `null`, as a drilling's | on | | The thread runs the whole thickness |
| Thread length | `depth` | | above 0 | How deep below the start the tool's end goes |
| Start depth | `startDepth` | 0 | 0 or more | Where the hole begins, as a drilling's |
| Drilled hole | `hole` | from the table | above the tool's width, under the thread's | The width of the hole that is there |
| The holes are already there | `holesThere` | off | | The holes were made outside the app: the stock is not asked for them |
| Passes | `passes` | the row's, else 2 | 1 to 10 | Passes in the radius |
| Last pass twice | `spring` | on | | The last pass run again at the same width |
| Looser by | `looser` | 0 | -0.2 to 0.5 | Added to the thread's diameter, to tune the fit |
| Tool | `toolId` | | a thread mill | |

From the setup every step has, a thread step uses the travel height, "Plunge from" and
"Cut past the bottom". Tabs, the ramp angle, the helix and the finishing allowance do
not touch it.

A new type of step is not a field with a default. An older app cannot read it either
way: it stops on a type it does not know. Proposed is that **the project file's version
is raised**, with a migration that changes nothing, so that the older app says the file
is from a newer version in place of a fault in the file. No type of step has been added
since versions began, so there is no earlier case to go by. The number is whatever is
next when it is built.

### The thread tables

One table, in the core, in a file of its own (`threads.rs`), given to the page and to
agents from there, so that the numbers are in one place:

- ISO metric coarse, M1 to M12.
- ISO metric fine, the common ones from M4×0.5 to M12×1.5.
- Unified coarse and fine (UNC, UNF), #2 to 1/2 inch, kept in mm.

Each line holds a name, the diameter, the pitch and the usual drill. The rest is worked
out, not stored, from the ISO profile (60°, H = 0.866 × pitch):

| Number | Formula | M3×0.5 | M4×0.7 |
|---|---|---|---|
| Smallest bore (minor diameter) | D − 1.0825 × P | 2.459 | 3.242 |
| Largest bore the standard allows (6H) | above, plus a tolerance by pitch | 2.599 | 3.422 |
| Usual drill | from the table | 2.5 | 3.3 |
| Flat at the bottom of the groove | P / 8 | 0.0625 | 0.0875 |

A thread typed by hand has no line, and its drill is offered as D − P, rounded to 0.1.

Pipe threads are left out: G threads have a 55° profile, which wants another cutter, and
NPT is cut on a cone.

## The tool

The kind is there. What it lacks for cutting, proposed as three fields:

| Field | In the file | Default | What it is |
|---|---|---|---|
| Rows of teeth | `teethRows` | 1 | 1 is a single-form cutter. More is a multi-form one, and then its `pitch` is the only pitch it cuts |
| Tip flat | `tipFlat` | its pitch / 8, else 0 | The width of the flat on a tooth's point. Says the finest pitch the cutter can cut, 8 × the flat, and how far out it must go for a coarser one |
| Neck | `neckDiameter` | none | The width above the teeth. For the picture, and for the check that the neck clears the bore |

What the fields that are there mean for the operation:

- `diameter` is across the teeth. `fluteLength` is how deep the tool reaches, as the
  starter set has it (9 mm for the M3 bit); a `shoulderLength`, where one is given, is
  where the shank begins. `threadDiameter`, `pitch` and
  `drillDiameter` are the thread the cutter was sold for: they fill in a new step and a
  single-form cutter is not held to them.
- `tipAngle` is the profile's angle, 60. Any other more than 0 is refused by the operation;
  none, or 0, is taken as 60.
- `passes` on a cutting row is the step's default.

What follows from them:

- **The tool library's version is raised.** By the rule in `formats.md` an older app
  would read the list without the new fields and write it back without them. The
  migration changes nothing.
- `is_used_by_operations` takes the thread mill in, so a thread mill without a cutting
  row or a flute length is marked as other cutting tools are, and "Add a tool" loses
  "Kept, not cut with here."
- **The picture** draws as many rows of teeth as the tool has, in place of "the last few
  pitches", with the flat and the neck where they are known.
- **Fusion 360's library** is written with the number of rows, where it writes 1 for
  every thread mill today. **Makera's libraries** have no place for the three fields,
  and are written as before.
- **The simulation's tool** stays a cylinder as wide as the teeth: see
  [What the simulation shows](#what-the-simulation-shows).

## The path

For one hole. D is the thread's diameter plus "Looser by", P the pitch, d the cutter's
diameter across the teeth, f its tip flat, h the drilled hole's width. So "Looser by"
moves the last pass out by half of itself, and nothing else.

**How far out the tool goes.** A tooth's point has to reach the bottom of the groove:

- With a flat of exactly P / 8 the point runs at the thread's own radius, D / 2.
- A sharper tooth makes a narrower groove at the same radius, and a tight thread. It
  goes further out by 0.866 × (P / 8 − f).
- A flat wider than P / 8 cannot make the pitch: refused.

The tool's centre then runs on a circle of radius R = that radius − d / 2. For M4×0.7
and the starter set's cutter of 3.15 mm, R is 0.425 mm: the whole operation is a circle
under a millimetre across.

**Passes in the radius.** The first pass starts from the hole's wall, h / 2, and the last
ends at the full radius. Between them the passes take equal areas of the groove, so the
first is the deepest in the radius and the last the lightest: pass i of n reaches the
share √(i / n) of the depth. With "Last pass twice" the last is run again.

**Which way.** The spindle turns clockwise. Climb milling in a hole is counter-clockwise,
always, so the hand decides only whether the tool climbs or descends:

| Thread | Arcs | The tool goes |
|---|---|---|
| Right hand | `G3`, counter-clockwise | up, from the bottom |
| Left hand | `G3`, counter-clockwise | down, from the top |

**The moves**, for a right-hand thread, each pass:

1. Above the hole's centre, at travel height; down fast to "Plunge from" above the start.
2. Down the middle of the hole to the bottom, at the row's plunge feed. The first time
   this is a feed move; the hole is checked to be there and wide enough.
3. **Lead in**: half a circle from the centre to the wall, counter-clockwise, rising a
   quarter of the pitch, so that the tool meets the wall along it and already climbing.
4. **The helix**: half turns, each rising half the pitch, as many as bring the tool's
   end to the start height or above, so that the teeth have run out of the top.
5. **Lead out**: half a circle back to the centre, still rising.
6. For the next pass, down the middle again. After the last, up to travel height.

A left-hand thread is the same list turned over: lead in at the top, the helix
descending, lead out at the bottom, then up the middle.

A cutter with more than one row cuts as many turns of thread at once, so its helix is
shorter by the rows less one, and never less than one whole turn.

**A thread right through** goes past the stock's bottom by the pitch and "Cut past the
bottom", so that the last turn is whole. The file's notes ask for a spoilboard, as a
drilling's do.

**In a blind hole** the tool's end stops short of the floor by 0.2 mm, and the thread
ends about half a pitch above that. A hole drilled with a pointed drill has its floor
where the full width ends.

### The G-code

Arcs are written directly, as `Move::Arc`, which the toolpath has and the writer writes
as `G2` or `G3` with `I`, `J` and, where the height changes, `Z`. Today only `fit_arcs`
makes them, out of short straight pieces, as the helix into a pocket does; for a circle
0.3 mm in radius its tolerance of 0.008 mm is too coarse, and the arcs are known
exactly, so the builder says them itself. That is one new method on `PathBuilder`.
`fit_arcs` and `thin` pass an arc that is there through untouched, and the limits of
`fit_arcs` (4 radians, a radius of 0.05 mm) are not met by an arc said directly.

Half turns keep every arc clear of a full circle, which the app's own reader takes an
arc with the same start and end to be.

M4×0.7, right hand, 5 mm deep, hole at X20 Y15, the last pass, R = 0.425, about as the
writer would put it. The helix is 14 half turns:

```
G0 X20.000 Y15.000
G0 Z1.000
G1 Z-5.000 F96
G3 X20.425 Y15.000 Z-4.825 I0.213 J0.000
G3 X19.575 Y15.000 Z-4.475 I-0.425 J0.000
G3 X20.425 Y15.000 Z-4.125 I0.425 J0.000
...
G3 X20.425 Y15.000 Z0.075 I0.425 J0.000
G3 X20.000 Y15.000 Z0.250 I-0.212 J0.000
G0 Z5.000
```

An `F` is written where the feed changes: an earlier pass has a lower one.

The firmware's source spreads the change of height evenly over an arc
(`Robot::append_arc`), and cuts an arc into pieces within 0.002 mm of it unless the
machine's settings say otherwise. No cutter compensation (`G41`, `G42`) is used: the
stock firmware has none, and the width is tuned with "Looser by".

## Feeds

The feed in the file is the feed of the tool's centre. On so small a circle the teeth
move much faster than the centre: for M4 with a 3.15 mm cutter, 4.7 times as fast.

- The feeds model already gives a thread mill's row its feed at the centre, for the
  thread the tool is sold for. The starter set's rows are made so: 96 mm/min in brass
  for the M4 bit is 452 mm/min at the teeth.
- The operation keeps the feed **at the teeth** the same in every pass, and works out
  the centre's feed for each pass's own circle: centre feed = teeth feed × R / (R + d/2).
  An early pass, on a smaller circle, is written with a lower feed.
- A cutter used for a wider thread than its own gets its feed from the same rule, so the
  teeth are never fed faster than the row means.
- The row's speed is used as it is. Its stepdown and stepover are not read: the pitch
  and the passes take their place.
- The time is the path's length over its feeds, as for every file. An M4 thread 5 mm
  deep in two passes and one more is under a minute.

What the model cannot say: a feed for wood. Makera gives none of its thread mills a wood
row in its programs; its shop page gives one line for "woods and plastics".

## Checks, errors and warnings

Refused, with no file:

| Case | As it would read |
|---|---|
| Tool wider than the hole | `"M4×0.7 Thread Mill 12 reach" is 3.15 mm across its teeth, and the hole is 3 mm: it does not go in. Drill the hole 3.3 mm.` |
| No hole in the stock | `There is no hole at X 20, Y 15: the stock stands 5 mm high where the tool goes down. Drill it first, 3.3 mm wide and 5.2 mm deep.` |
| Hole too shallow | `The hole at X 20, Y 15 is 4.1 mm deep, and the thread needs 5.2 mm.` |
| Hole too narrow in the stock | `The hole at X 20, Y 15 is about 2.9 mm wide in the stock, and the tool is 3.15 mm.` |
| Thread deeper than the tool reaches | `The thread goes 12 mm deep, but "M3×0.5 Thread Mill 9 reach" reaches only 9 mm.` |
| Pitch too fine for the tooth | `The flat on the teeth of "…" is 0.1 mm, too wide for a pitch of 0.5 mm: the finest it cuts is 0.8 mm.` |
| Multi-form cutter, other pitch | `"…" has 3 rows of teeth 0.7 mm apart: it cuts that pitch and no other.` |
| Hole as wide as the thread | `The hole is 4.1 mm wide: nothing is left for an M4 thread.` |
| A fit so tight the tool has no circle | `Looser by -0.2 mm leaves "…" no room to go round inside an M4 thread: make the fit less tight.` |
| A pass cutting more than half the tool's width into the wall | `The first pass would cut 1.77 mm into the wall of the hole, more than half the width of "…", 1 mm. Drill the hole wider or take more passes.` |
| A pass fed under 1 mm/min | `On its circle of 0.425 mm, "…" would be fed only 0.5 mm/min at its centre to keep its teeth at 2 mm/min: choose a narrower thread mill, or give its row a faster feed.` |
| The neck, given, reaching the wall on the last pass (a thread longer than the teeth are tall) | `The neck of "…" is 2.6 mm wide: on the last pass it would rub the wall of the 3.3 mm hole above its teeth. Choose a thread mill with a slimmer neck.` |

Warned of, with a file:

| Case | As it would read |
|---|---|
| Hole wider than the standard's largest bore | `The hole is 3.6 mm wide, and M4×0.7 wants 3.24 to 3.42 mm: the thread comes out about half as deep as it should.` |
| Hole narrower than the smallest bore | `The hole is 3 mm wide, under the 6.65 mm M8×1.25 wants at the least: the first pass cuts 0.88 mm into the wall.` |
| Cutter large for the thread | `"…" is 88% of the thread's width: the flanks come out 0.05 mm thin. A looser fit, not a fault.` Only above a threshold |
| Wood | `A thread this fine in softwood is weak across the grain. Makera gives no feed for it.` |
| Thread longer than is of use | `The thread is 14 mm long, more than 3 times its width: the far end adds little and the tool bends.` |
| Stock not known | `Whether the holes are there could not be checked: the steps before this one are not built.` |
| A drawn circle of another width | `1 shape is drawn 5 mm wide, and M4×0.7 is drilled 3.3 mm: the thread is cut at its centre.` |

**The hole, from the stock.** A drilling does not look at the stock today; a pocket set
to "Only what is left" and a short end mill's reach do, through `OnStock`. A thread step
joins them: over a disc as wide as the cutter at each centre, the stock's highest cell
has to be at or below the thread's bottom. The stock is a grid of heights, so a width is
known to within a cell, and the message says "about". The steps that made the holes are
named in "Run this after", as for a short end mill.

**"The holes are already there."** Holes drilled by hand, or by a file of another
program, are not in the app's stock, and a refusal would stop a good file. With the tick
on:

- The stock is not asked whether the holes are there, how wide or how deep. The three
  refusals for it fall away, and so does "Run this after".
- The file's notes say what is counted on, before the cut: `Make sure each hole is
  there, 3.3 mm wide and at least 5.2 mm deep: the app did not check.`
- Everything typed is still checked: the tool against the typed hole, the reach, the
  pitch.
- The simulation shows the tool going down where it has no hole, and the stock after it
  bored to the thread's outer width. The step's notes say that the holes were taken as
  there.
- The tick is off in a new step, and is the step's own: it is not a default.

**How large a cutter may be.** Tool makers say: no more than 70% of the thread's width,
because a round cutter in a round hole thins the thread's flanks. Makera's own bits are
about 80% (2.4 for M3, 3.15 for M4, 4 for M5, 4.8 for M6). So the rule as a wall would
refuse the owner's most likely tools. Proposed is to work the thinning out and say it in
mm. Off each flank, measured along the hole's axis, it is about

    P² × (r − R) / (8π² × 0.577 × r × R)

with r the thread's radius and R the radius of the circle the tool's centre runs on (not
the cutter's own). Measured across the hole it is 1.73 times that.

| Thread | Cutter | R | Along the axis | Across | Sandvik gives |
|---|---|---|---|---|---|
| M30×3 | 21.7 mm | 4.15 | 0.034 mm | 0.060 mm | 0.07 mm |
| M30×3 | 11.7 mm | 9.15 | 0.008 mm | 0.015 mm | 0.01 mm |
| M3×0.5 | 2.42 mm, Makera's | 0.29 | 0.015 mm | 0.026 mm | |
| M4×0.7 | 3.15 mm, Makera's | 0.425 | 0.020 mm | 0.034 mm | |

So it lands near Sandvik's two published figures, and for Makera's bits it is about 3%
of the pitch. A warning only above a twentieth of the pitch. The formula is this plan's
own working, for a small angle, and wants a second pair of eyes when it is built.

**What a published paper says of it.** Fromentin and Poulachon (2010) work the same loss
out without a short formula: they take the surface the mill sweeps and find its edge by
numbers. Their table gives the loss across the hole for thirteen threads and cutters.
This plan's formula, across the hole (0.038 × P² × (r − R) / (r × R)), lands on all of
them, 4 to 12% high:

| Thread | Cutter | The paper | This plan |
|---|---|---|---|
| 8×1 | 6 mm | 0.026 mm | 0.029 mm |
| 16×1 | 6 mm | 0.0028 mm | 0.0029 mm |
| 16×1 | 12 mm | 0.013 mm | 0.014 mm |
| 16×2 | 12 mm | 0.053 to 0.057 mm | 0.057 mm |
| 16×4 | 12 mm | 0.204 mm | 0.228 mm |
| 32×1 | 6 mm | 0.0005 mm | 0.0006 mm |
| 32×2 | 12 mm | 0.0056 mm | 0.0057 mm |
| 32×4 | 12 mm | 0.022 mm | 0.023 mm |
| 32×2 | 24 mm | 0.027 mm | 0.029 mm |
| 32×4 | 24 mm | 0.107 mm | 0.114 mm |

Two more things the paper finds:

- The flank stays straight and at its angle (60.07°): the loss is the whole flank moved
  outward, as if the cut were that much too deep.
- So it can be taken back: the circle the tool's centre runs on is made smaller by the
  loss. The thread's outer width then comes out smaller by twice that (15.77 mm for 16),
  which the paper mends with a sharper tooth.

**What the app does about it** (the owner's decision 6). It takes the loss off the circle
the tool's centre runs on, but never so far that the bottom of the thread comes out
shallower than the thread's own.

- The tooth's "Tip flat" says how far it reaches past the thread's root:
  0.866 × (P/8 − tip flat). The circle is made smaller by the loss across the hole, or
  by that reach where it is the smaller of the two.
- A tool with no tip flat given is taken as P/8: it reaches no further, and nothing is
  taken off.
- For M4×0.7 and Makera's 3.15 mm bit the loss is 0.034 mm across with no tip flat given, and a little less for a sharper
  tooth, whose circle is larger. A tip flat of 0.05 mm
  or less takes all of it back; one of 0.07 mm takes back 0.015 mm and leaves 0.018 mm.
- The circle itself hardly moves by this. A sharper tooth is first run further out, by
  its reach, so that its flanks land on the thread's; what is taken back comes off that.
  With a tip flat of 0.05 mm the circle's radius is 0.458 mm before and 0.426 mm after;
  with 0.07 mm, 0.440 and 0.425; with none given, 0.425 and 0.425. Said the other way:
  the tooth's tip is never run inside the thread's own outer width, and a tooth sharp
  enough is run so that its flanks come out right.
- The step's facts say both: "Taken back for the cutter's size: 0.015 mm" and "Flanks
  still thinned by: 0.018 mm".
- What is left is warned of where it is more than a twentieth of the pitch, along the
  axis, as before.
- "Looser by" is added after this. A cutter that bends away from the wall cuts tight, and
  with the loss taken back nothing loosens the thread but that setting: the first thread
  on the machine says how much it wants.

**The tool's reach and its shank.** The thread's depth is held to the flute length, as a
drilling's, or to the shoulder length where the tool gives one. The simulation's check of a shank that meets material does the rest: the M3
bit's shank, 3.175 mm, is wider than its thread.

**The holder and the Z travel** are checked from the file's moves, as for every file.
Nothing new is needed.

### What the simulation shows

The stock is one height for each cell, and a thread is an undercut: the grid cannot hold
it, and no tool in the simulation is wider below than above. Carbide 3D gives this as
its reason for having no thread milling at all. What the simulation can honestly do:

- **Show the hole bored out to the thread's outer width**, down to the thread's bottom.
  That is all the material the cutter can have touched, and it is what a later step
  should count as gone.
- **Find a tool that cuts where no hole is**, a rapid move through material, the shank
  in the wood, and the holder.
- **Not show the thread.** The step's notes say so once: "The simulation shows the hole
  at the thread's outer width, 4 mm. The thread itself is not drawn."

Against a 3D part the bored-out ring is wider than a hole modelled at its drill size.
For a thread step that ring is asked for, as a chamfer typed wider than the part's
bevel is (`asked.rs`), and is not counted as a cut into the part.

The thread is drawn where it can be: in the panel's section through the hole, to scale,
worked out from the numbers and not from the stock.

## The page

The mockup shows each of these. In short:

- **The step's line**: `Thread M4×0.7, 5 mm deep, 4 holes`; `Thread M3×0.5 left hand,
  through, 1 hole`; tied to a part, `Thread M4×0.7, depths from the part, 4 holes`. A
  tied step's line names only its type today (`stepSummary`), so the thread's name there
  is a change.
- **The panel**, in the order of a drilling's: name and shapes; "The thread" (table or
  typed, hand, the facts worked out); "The cut" (section through the hole, right through
  or a length, start depth, drilled hole); "Tool" (a thread mill, its row, passes, last
  pass twice, looser by); "Clearances"; the file.
- **The drawing**: after a build, each hole gets two dashed circles, the drilled width
  and the thread's outer width, as a drilling's holes are drawn dashed today.
- **The section** takes the place of a drilling's diagram: the hole, the thread's
  profile on both walls, the cutter with its teeth and neck at the bottom of its climb,
  each pass's depth, and the line where the tool's reach ends.
- **The tool's sheet** gains "Rows of teeth", "Tip flat" and "Neck" among the shape's
  facts.
- **For agents**: `thread` in `step_settings`, `step_add` and `step_update` with the
  settings above, the table under `step_settings`, and `checkTools` taking a thread mill.

## What a first version leaves out

- Threads on a peg (external).
- Pipe threads, and any profile but 60°.
- Threads of more than one start.
- Conventional milling, as a choice.
- Making the hole: it is a drilling, a pocket or a contour before this step. A button
  that adds the drilling could come later.
- A chamfer at the thread's mouth: it is a chamfer step.
- A thread in a hole that is not upright.
- The fit kept with the tool. "Looser by" is the step's.
- The thread in 3D, in the stock or the fit view.

## The slices

In the order to build them. Sizes are guesses: small is a day or so of a builder, medium
a few, large a week.

| # | Slice | Size | Tests |
|---|---|---|---|
| 1 | **Tables and geometry**, `threads.rs`: the table, bores, the tool's circle, passes, flank thinning | Small | Bores against published tables; the circle for each starter bit; passes of equal area; the thinning against Sandvik's two figures |
| 2 | **The tool**: three fields, validation, the picture, the sheet, Fusion's rows, the library's version | Small to medium | Old library reads the same; round trip; export fixture; a tooth too flat for its own pitch refused |
| 3 | **The operation in the core**: the task, arcs said directly, both hands, passes, through and blind, the project's version | Large | G-code for M4 checked by hand; every point of a helix on the thread's own helix; no arc over the writer's limits; the tool never past the outer radius nor into the wall on its way down; the file read back by the app's own reader; the time |
| 4 | **The hole, from the stock**: `OnStock`, the refusals, "Run this after", the tick "The holes are already there", the bored-out ring in the stock | Medium | No hole, too narrow, too shallow, stock not known; each of them with the tick on gives a file and the note; a drilling then a thread in the timeline; a later pocket counts the ring as gone |
| 5 | **The page**: panel, section, line, icon, help, the drawing's circles | Medium | The line's text; the section's numbers; a typed thread; a tool that does not fit |
| 6 | **Agents and the documents**: commands, the snapshot, guide, formats, README | Small | The commands' own tests; `step_add` with a thread mill and with a drill |
| 7 | **A part's holes**: a tied step, lengths from the hole, the ring asked for against the model | Medium | Through, flat and pointed holes; the check does not call the ring a cut into the part |

Slices 1 and 2 touch no file the others in flight touch. Slice 3 adds a case to every
`match` on `Task`, which will meet the branches for sloped faces and ball end mills.

Later, each by itself: external threads; "Add the drilling"; the fit kept on a tool's row.

## To decide

1. **Internal threads only at first?** Decided 2026-12-13, as recommended: yes. Nearly every use is a tapped
   hole, and a peg needs checks of its own.
2. **Which tables.** Decided 2026-12-13, as recommended: metric coarse and fine, UNC and UNF; no pipe threads.
   A table is cheap, and a typed thread covers the rest.
3. **Threads in wood.** Decided 2026-12-13, as recommended: allowed in every material, with a warning for a
   fine pitch in wood, until a cut says whether they hold. The other choice is to refuse
   wood and point to threaded inserts.
4. **Always climb, with no setting?** Decided 2026-12-13, as recommended: yes. Fusion and FreeCAD offer
   conventional; it is one more thing to get wrong, and can be added.
5. **A hole that is not in the stock: refuse, or warn?** Decided by the owner on
   2026-12-13: refused, with a tick on the step, "The holes are already there", for
   holes made outside the app. Recommended was to refuse: a thread mill fed into solid
   brass breaks. The tick was the owner's choice among the three put to them.
6. **A cutter over 70% of the thread: the makers' rule, or the thinning worked out?**
   **Decided 2026-12-13:** neither as it stood. The loss is worked out and taken off the
   tool's circle, as far as the bottom of the thread still comes out full; what is left
   is said in the step's facts and warned of where it is large. First recommended was
   only to work it out and warn; the correction came from Fromentin and Poulachon's
   paper, and the limit from what it costs: a blunt tooth on a smaller circle leaves the
   bottom shallow, and a full-size screw rubs there. The makers' rule of 70% would have
   warned of every Makera bit.
7. **"Last pass twice" on from the start?** Decided 2026-12-13, as recommended: on. It costs seconds, and a
   thin-necked cutter bends away from the wall.
8. **Where the fit lives.** Decided 2026-12-13, as recommended: "Looser by" on the step, starting at 0. Once
   cuts show a number for a bit and a material, it could move to the tool's row.
9. **A part's holes in the first version?** Decided 2026-12-13, as recommended: yes, as the last slice. The
   owner's parts come from STEP files.
10. **Which thread mills the owner has**, and what they look like. Not a choice but a
    fact. Looked up on 2026-12-13 from the owner's tool list and the shop pages its
    tools link to:

    | Bit | From | Cutter | Reach | Shank |
    |---|---|---|---|---|
    | M1.4×0.3 | Kortools | 1.05 mm | 4.4 mm | 4 mm |
    | M1.6×0.35 | Kortools | 1.2 mm | 5 mm | 4 mm |
    | M2×0.4 | Kortools | 1.5 mm | 6.2 mm | 4 mm |
    | M2.5×0.45 | Kortools | 1.95 mm | 7.7 mm | 4 mm |
    | M3×0.5 | Makera | 2.42 mm | 9 mm | 3.175 mm |
    | M4×0.7 | Makera | 3.15 mm | 12 mm | 3.175 mm |
    | M5×0.8 | Makera | 4.0 mm | 15 mm | 3.175 mm |
    | M6×1 | Kortools | 4.8 mm | 19 mm | 6 mm |

    - **One ring of teeth, all eight.** Kortools says so in words ("single-form", one
      level of the profile at the end of the tool, which is not one flute); Makera's
      pictures show one ring at the end of a thinner neck. So "Rows of teeth" is 1 for
      every bit the owner has, and a first version can leave bits with several rings
      out without leaving any of the owner's out.
    - **The flat on a tooth's tip: on neither page.** It stays to be measured, and until
      it is, nothing is taken back for the cutter's size (decision 6).
    - **The neck's width: on neither page.**
    - **Flutes:** 3 on the Makera bits, counted on the bits by the owner's tool notes.
      Kortools does not give a number.
    - `tipDiameter` in the tool list (0.2 on the Kortools bits, 1.0 on Makera's) is not
      the tooth's flat, and what it stands for is not known.
    - **One of them has cut.** The M1.4 bit's row holds four logged runs in aluminium:
      holes of 1.15 mm, 12000 rpm, 20 mm/min, 3 passes to path radii 0.122, 0.149 and
      0.175 mm, lubricated; "screw a bit stiff the first time in". The last radius is
      the thread's own radius less the cutter's (0.7 − 0.525), with nothing added or
      taken back: what this plan's path gives for a tooth with no tip flat typed. A
      thread a little tight from that is what a tooth sharper than the thread's root
      would leave, or a cutter bending away: it does not say which.

## To learn on the machine

- **The flat on the teeth.** Every bit the owner has is known to have one ring of teeth
  (decision 10); the flat on a tooth's tip and the neck's width are on neither shop's
  page. A loupe with a scale, or a thread cut and tried with a screw, settles it.
- **Arcs this small.** A helix 0.3 mm in radius, cut by the firmware into pieces of some
  0.07 mm: whether the machine runs it evenly, and what its `config.txt` has for
  `mm_per_arc_segment` and `mm_max_arc_error`.
- **Runout.** The spindle's and the collet's runout is added to the thread's width. A
  first M3 in brass with a real screw says what "Looser by" should start at.
- **Brass and aluminium against the rows.** The starter rows came from the feeds model
  and have not cut. The model itself says a thread under M2 is untested, and names one
  cut: M1.4×0.3 in 6082 at 20 mm/min in 3 passes, lubricated.
- **How many passes.** Makera's page gives a depth of cut equal to the pitch, which
  reads as one pass. A buyer's review tells of 4 passes and a repeat in Delrin.
- **Chips in a blind hole**, climbing from the bottom, with air and without.
- **Wood.** Whether an M6 or M8 in hardwood holds a screw at all, along and across the
  grain, and whether a drop of thin glue in the thread is worth saying.
- **The drill before it.** 2.5 mm for M3 and 3.3 mm for M4 are not in every set, and a
  drill that wanders moves the thread with it.

## Where it meets the code

| Part | Where | What changes |
|---|---|---|
| The task | `project.rs` `Task`, `validate`, `tool_ids`; the version and `MIGRATIONS` | A variant; a migration that changes nothing; a fixture |
| Thread tables | new `threads.rs` | New |
| The builder | `build/thread.rs`, beside `drill`; `toolpath.rs` `PathBuilder` | A builder; a method that says an arc |
| The stock | `build/reach.rs`/`build/mod.rs` `stands_on_the_stock`, `OnStock`; `timeline.rs` | Thread steps built on the stock |
| The tool | `tools.rs` `Tool`, `validate`, `is_used_by_operations`; its version | Three fields; a migration that changes nothing |
| Feeds | `feeds.rs` | Nothing at first: the rule is there |
| Simulation | `sim/mod.rs` `ToolProfile::of` | Nothing: the cylinder is the right tool. The comment that no operation cuts with one goes |
| Against the model | `asked.rs`, read by `against.rs` | The ring asked for (slice 7) |
| Exports | `export/fusion.rs` | The rows, where it writes 1 |
| The page | `model.ts` (`STEP_LABELS`, `defaultInlay`, `stepSummary`, `CUTTING_KINDS`), `DesignPanel.tsx`, a new diagram, `ToolCard.tsx`, `toolProfile.ts`, `help.tsx` | A panel and its parts |
| Agents | `agent/commands.ts`, `mcp/src/commands.json` | A type, its notes, the snapshot |
| Documents | `guide.md`, `formats.md`, `README.md`, `design/requirements.md` | The operation; both versions; the kinds the app cuts with |

## Not confirmed

- **Makera CAM's and Makera Studio's settings** for thread milling: both have the
  operation (Makera's own videos say so), and the panels were not read.
- **Estlcam's dialog.** Its site lists the feature and no more was read.
- **SolidCAM and Mastercam.** No page of either was reached.
- **Fusion's G-code, and which way "climb" runs there.** Its help names the settings
  and shows no output. FreeCAD's source gives the table used here; Sandvik agrees for
  internal threads.
- **Whether Fusion's thread mill has fields for a tip flat.** The export writes
  `thread-tip-type` as a point today; nothing here changes it.
- **What `tipDiameter` 1.0 means on the starter set's thread mills.** The plan does not
  read it.
- **The standard's largest bores** (2.599, 3.422 and so on) are from memory of ISO 965,
  and agree with a tolerance by pitch; one line was seen in a maker's table. To check
  against the standard in slice 1.
- **Rules of thumb of 2/3 or 85%** for a cutter's size, and splitting passes 65 to 35:
  not found on any maker's page.
- **The firmware on the owner's machine.** Helical arcs and full circles were read in
  Makera's source; the community firmware's list of known faults was not searched.
  Cutter compensation was merged into its development branch in November 2026 and is
  not relied on.

## Left open, as the roadmap had it on 2026-12-27

- **A thread changed by an agent, against the panel.** Since 2026-12-18 `step_update`
  picks the mill by the panel's rule when a thread's width or pitch changes. Two things
  differ still:
  - The panel sets the hole back to the usual drill; the agent keeps a typed hole, and a
    hole that no longer fits is refused or warned of at the build.
  - `step_add` picks by another rule than the panel: where the chosen mill has the new
    thread's pitch and another mill is sold for the new thread exactly, the panel and
    `step_update` keep the chosen one, and `step_add`'s rule would switch.

The plan is [design/thread-milling-plan.md](thread-milling-plan.md), which lists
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
  [Cutting while the bar turns](../roadmap.md#cutting-while-the-bar-turns).

## Sources

- Fusion 360, 2D Thread: [reference](https://help.autodesk.com/cloudhelp/ENU/Fusion-CAM/files/GUIDEB015068-A98E-48EE-A066-9D6053ECAB4A.htm), [steps](https://help.autodesk.com/cloudhelp/ENU/Fusion-CAM/files/2D-THREAD-STEPS.htm); a single-form walk-through on [Carbide 3D's forum](https://community.carbide3d.com/t/thread-milling-single-form-fusion/103734).
- FreeCAD: [ThreadMilling.py](https://github.com/FreeCAD/FreeCAD/blob/main/src/Mod/CAM/Path/Op/ThreadMilling.py), [the generator](https://github.com/FreeCAD/FreeCAD/blob/main/src/Mod/CAM/Path/Base/Generator/threadmilling.py).
- Vectric: [Thread Milling Toolpath](https://docs.vectric.com/docs/V12.5/Aspire/ENU/Help/form/ThreadMillingStrategy/index.html).
- Makera: thread milling bits with a [1/8 inch shank](https://eu.makera.com/products/thread-milling-bit-1-8-shank) and a [6 mm shank](https://eu.makera.com/products/thread-milling-bit-6mm-shank); videos for [Makera CAM](https://www.youtube.com/watch?v=RIjdWSy70B4) and [Makera Studio](https://www.youtube.com/watch?v=4Yx0X6D0wwA).
- Carbide Create: [why it has none](https://community.carbide3d.com/t/thread-millinggg/83956).
- Estlcam: [its feature list](https://www.estlcam.de/).
- The loss on the flanks: [Fromentin and Poulachon, "Modeling of interferences during thread milling operation", Int J Adv Manuf Technol 49 (2010)](https://hal.science/hal-00880753/document), read in full. Not read: Dogrusadik (2022), "Analytical derivation of thread profile in internal thread milling process" (behind a paywall), and ISCAR's threading handbook (the page would not load).
- Practice: [Sandvik Coromant, application tips](https://www.sandvik.coromant.com/en-us/knowledge/threading/thread-milling/application-tips) and [formulas](https://www.sandvik.coromant.com/en-us/knowledge/machining-formulas-definitions/threading-formulas-definitions); [CNCCookbook](https://www.cnccookbook.com/threadmills-and-thread-milling-speeds-feeds/); [Harvey Tool](https://www.harveyperformance.com/in-the-loupe/tag/thread-milling/).
- Threads: [ISO metric screw thread](https://en.wikipedia.org/wiki/ISO_metric_screw_thread), [Unified Thread Standard](https://en.wikipedia.org/wiki/Unified_Thread_Standard), [drill sizes](https://www.engineeringtoolbox.com/metric-threads-d_777.html).
- Firmware: [Makera's Robot.cpp](https://github.com/MakeraInc/CarveraFirmware), [Smoothie's arc settings](https://smoothieware.org/motion-control-options), [cutter compensation in the community firmware](https://github.com/carvera-community/carvera_community_firmware/pull/303).
