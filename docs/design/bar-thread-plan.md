# A thread on the bar: the plan

Plan of 2026-12-31 · 8 of 13 done

- [x] W244 A screw's numbers: root, flanks, how thin a bought screw is, what a V's tip leaves · 2026-12-31 · 487aec3b
- [x] W245 A thread by its numbers cut on a plain peg: the step, its file and its checks · 2026-12-31 · 75f7f95d
- [x] W246 A thread drawn on the part, read from its groove and cut the same way · 2026-12-31 · f31dea44
- [x] W247 What the page is given: the pegs and the threads of a part, and what is said of the step · 2026-12-31 · 1a8fac79
- [x] W248 The panel, picking in 3D, an agent's commands and the guide · 2026-12-31 · 3ab6aaa5
- [ ] W249 Tries at the machine: passes that fall into one another, the hand, an M6 with a bought nut · waits for the owner
- [x] W250 A step below a thread is told how thin the thread made a stem or a neck, not how thick it was left · 2026-12-31 · e4888d25
- [x] W251 The shank and what of the V's side does not cut go into nothing of a bar that stands thicker past an open end, and each stem is told of truly · 2027-01-01 · 649d97f5
- [ ] W252 By a shoulder the first pass goes down in more depths than it needs, over air: the bar counts as thick as the shoulder within the V's radius · to build
- [x] W253 Grooves is refused where a mill's shank, or its side over its cutting edges, would go into what stands of the bar, and warns where a shank of no typed length may · 2027-01-01 · 83acd6f7
- [ ] W254 A plain rod as thick as its peg, with no profile above, has no stem: a thread over its far end that leaves it under 4 mm warns no step past it, and whether it should · waits for the owner
- [ ] W255 A square bar's height is asked only at the places of a way: a corner that comes up between two may be cut deeper at once than the row says, in Grooves too · to build
- [ ] W256 Where Grooves is refused for the bar, the words do not say that the profile above needs a narrower mill to come into a waist, or a lower ridge on a slope, where that alone would do · to build

An outside thread on a bar on the 4th axis: a V cutter over the axis goes along X while the bar turns,
one lead to a turn. It stands on [the grooves' plan](grooves-plan.md) and
[the turning plan](turning-plan.md). Written from the code at `5b95cd21`.

Mockup of the panel: <https://claude.ai/artifact/Dfdj6Gu6NnhtqhUU8jVtec>.

## The owner's answers

| When | What |
|---|---|
| 2026-12-26 | A thread starts as a bought screw, not exact |
| 2026-12-26 | A step of its own, "Thread on the bar", in the section "4th axis", after Grooves |
| 2026-12-26 | It shares code and fields with the thread in a hole where it can |
| 2026-12-27 | The peg, or a thread drawn on the part, is picked by a click in 3D |
| 2026-12-27 | The part's card says only what is short or missing |
| 2026-12-27 | Never deeper than what is drawn: whatever is deeper is left and said |
| Grooves | Simple code, nothing the repository does not need. A slow simulation is no blocker |

"Thinner by" is the one thing that goes deeper than a drawing, and only as far as it is typed.

## The idea

**One cut, two ways to its numbers.** A thread is a few numbers: lead, starts, hand, the angle it begins
at, how thick the crest and the root are, how wide the groove is at the root, from where to where. They
come from the table with the fit, or from the drawn groove. Passes, depths and file are then one code.
Only what else holds the V up differs: the drawn part itself, or what stands beside a plain peg.

## Reading a drawn thread

`grooves_of` was tried on 27 made parts on 2026-12-31: 22 with threads, 5 with grooves alone. The threads
were M3 × 0.5 to M20 × 1, right and left hand, one, two and four starts, and one with a narrow root. Each
part was tried with fine triangles (0.01 mm) and rough ones (0.05 mm).

| Part | What the finder says |
|---|---|
| 17 threads that end flat, at a chamfer, at a relief groove or square in the bar | One groove for each start, the lead true within 0.01%, and within 0.11% with four starts on rough triangles |
| The same, at a chamfer or a closed end | **The middle strays there**: by up to 0.16 mm at a chamfer and by 0.19 to 0.63 mm at a square end, over the last 0.2 to 1.5 turns |
| 4 swept half a turn at a time, 3 of which fade out | In pieces of half a turn: faces stand across the groove where the halves meet |
| 1 that sinks by the end face | Not cut, and said so |

- **The stray is the finder's rule for grooves**, which goes on straight from no more than two widths
  back. A thread's groove loses one wall over a whole turn before the other. Cut along that middle a
  first turn stays too thick for a nut. Nothing of the part would be cut into.
- **So a thread's line is not its middle.** It is a straight line, X against the angle. Of the turns of
  the middle the one is taken whose straight line the most of the middle lies on, within 0.02 mm, and the
  line is laid once more through all of that. Then it is laid between the flanks, half the way up them,
  all along: a middle strays by some hundredths of a millimetre over most of a short thread with a chamfer
  at each end, too much for its lead. The finder is not changed.
- **It is a thread** where that line holds for a whole turn or longer, the lead for each start is no more
  than half the thickness, each flank leans 30° within 1° and both together 60° within 1°, and all its
  starts are alike and evenly apart. Root and flanks are asked of the triangles rolled out flat, the
  flanks at three heights, and not taken from the groove's width.
- **One whose lead or root is not the same all along**, as on a cone, is none, though every turn of it
  looks like a thread's: read as one straight line it would be cut beside its drawing.
- **Anything else is a groove**, which Grooves cuts, or is said by the line that is there today. A
  thread in pieces, or one that sinks, is not cut by this step, by its numbers neither: a cut that begins
  at another angle would take its drawn crests. It says to draw the peg plain.

## The numbers

Taken from `screws.rs` on the old branch (see below), with its tests against published tables.

- **Flanks** of 60°. **Root** at the outside less 1.2269 pitches, a sixth of the pitch wide.
- **As a bought screw**: the middle of class 6g, or 2A for UNC and UNF. M6 × 1 comes out 0.08 mm thinner
  at the flanks. **Exact**: nothing off. **Thinner by**: -0.2 to 0.5 mm more, across.
- **What does not come along as it is**: it calls `VGroove`, `Way` and `ThreadFit`, which main has not, and
  `Thread::is_unified`, which is private. The first two are left out, and the fit is in `screws.rs`.
- **Size** from the table of the thread in a hole, or typed: 1 to 30 mm, pitch 0.2 to 4. Starts 1 to 8.
- **The crest is not cut.** It is as the lathe profile left it.

## The cut

- **The tool** is one V cutter of 60° or sharper, its middle over the axis. A blunter V, a flat or a ball
  mill, and a thread mill are refused, each with why. The tip's flat may be a quarter of the pitch at
  most, and the V is to be as wide as the groove at the crest: a narrower one is refused with the width.
- **The passes** lie across the groove by its numbers, one right against each flank. Between them at the
  root, and up the flanks for a V under 60°, no more stands than `ridge` (0.02 mm, from 0.005 to 0.5), and
  at the root no more than 0.07 of the pitch, where a nut's crests would touch it.
- **By its numbers, how low**: the root over the stretch. Beside the stretch what holds the V up is the
  part's outline as a round body, which is never inside the part (`lathe::Outline`), under all of the
  cutter and its shank. So no triangles are asked, and the peg does not hold up its own thread.
- **The stretch goes on past the peg** where the outline only falls from there to the root or lower: through
  a chamfer to the free end, or into a relief groove. Else a chamfer would hold the first turn up.
- **A drawn one, how low**: as low as the part lets the V down on the thread's line (`Tip::heights_along`),
  less half of "Thinner by", and never under the root less the same. Where the part holds it up less than
  0.05 mm over the root, the root counts: that much is how its triangles lie. Where it holds it up more,
  the drawing is shallower there, as where a thread fades out, and stays so, and is said.
- **In a root that is drawn round** the corner of the V's flat tip goes into the round by 0.0265 of the pitch:
  0.027 mm at a pitch of 1, 0.04 at 1.5. A pass beside the middle that the part holds up by more than
  0.035 mm for the most part goes higher up its flank, until it is less. So a coarse pitch stays under the
  0.05 mm from which the check calls it a fault.
- **"Thinner by" moves a drawn thread alone.** What stands beside it, a shoulder or the bar its groove ends in,
  holds the V up as ever. The check lets off as much as is typed and no more, by the drawn numbers.
- **Whatever is deeper than the root**, a hole across, is not followed down in either.
- **Depth by depth**, in at the material's angle and from the far end towards the chuck, as Grooves:
  `passes.rs`, `bar.rs` and `turned_path.rs`. They are opened to the rest of `build/`, not copied. `Bar` is
  asked to keep the cut stock, which it does today for two mills or more: else each pass beside the
  first would go down through air again. `way.rs` stays the grooves' own, and the thread has its places from
  its numbers.
- **At a free end** the V comes in from the air, or through what a profile leaves there: its middle goes
  half the groove's width past the end, and the depths are counted from what stands. A stem is no longer
  than the profile's mill is wide, and a wide shank comes past it. **By a shoulder** its slope keeps it off. **In the middle
  of a bar** it lifts out. The step says from where to where the thread is not whole.
- **"Last pass twice"** as in Grooves. The G-code of Grooves stays the same to the byte.

## Refused and said

| Refused | When |
|---|---|
| The peg is not round and of one thickness | By its numbers, over 0.02 mm along the stretch, or round over less than half the turn |
| The peg is no thicker than the thread's root | Always |
| The peg is so thick that no crest stays between two turns | The groove is a pitch wide at the peg's skin: M6 × 1 exact from 6.22 mm, as a bought screw from 6.14. Where "Thinner by" alone takes the crest, it says how little that is to be |
| The bar still stands thicker than the peg | By over 0.05 mm, the bar as Grooves counts it: as it was put in, and the lathe profiles above that count as cut |
| The shank, or the V's side over its cutting edges, would go into the bar beside the thread | Past an end that is free in the drawing, or beside a stretch in the middle. The bar as the profiles left it, a square one by its corners. Its own edges may cut there. A wider shank of which no length is typed is taken to begin where the V reaches its full width, and then the refusal says that it is not known and what to type |
| The cutting edges are shorter than the thread is deep | Always |
| What holds the bar, or another part, is in the way | As in Grooves, but refused: a thread cut short is no thread |
| The picked thread is not where it was | The part's file has changed. It says to pick it again |
| The picked groove is no thread | It says why, and to cut it with Grooves |
| The picked thread is in pieces, or crosses another or sinks | It says to draw the peg plain |

| Said | When |
|---|---|
| The peg is thicker than the largest screw | Over it by more than 0.003 mm |
| The peg is thinner than the least screw, and how much a nut still holds | Under it |
| The root stays high, and by how much | A tip wider than a sixth of the pitch, or a drawing shallower than its root |

## The checks and the file

- **The check of the cut bar against the part** takes the thread's own groove as asked for, over its
  stretch and down to its root. A cut deeper or beside it is a fault as ever.
- **How far the bar may stick out** counts the root as its thickness there.
- **A stem or a neck the thread runs on over** is as thick as the root for the steps below it, where it was
  left thicker: a cut into or past it says that, names the thread, and goes by it whether a far stem is under
  4 mm. Only the half a groove's width that the thread goes past its end counts so. A bar with no profile's stem or neck
  there has none that a step is told of. Of another part's stem that only the V's side comes into, the thread
  is told to keep clear.
- **The project file** gets a step of its own, `bar_thread`, in the next free version, 36 today. An
  older file reads as it was.

## The screen

As the mockup has it, on the panels that came after it.

- **A peg** is a stretch of the outline that is of one thickness within 0.02 mm, 1 mm long or more, and
  round over half the turn or more. The core gives the list, with the thread nearest above each.
- **From and To** are the picked peg's ends, and can be typed or dragged shorter. They count from the
  part's low end.
- **A click in 3D** goes to the open step. With a Thread on the bar open it picks a peg or a drawn thread.
  With no step open a drawn thread is picked as a groove is, and both buttons then make a step of it.
- **Grooves still lists a drawn thread**, last, with "Looks like a thread", as the mockup says.
- **A picked drawn thread** shows its numbers, and of the fit "Thinner by" alone.
- **Shared with the thread in a hole**: the table, the typed size and the hand of `ThreadPick`, and "Last pass
  twice" of `ThreadPasses`, taken out into a file of their own first. The hole's facts, the drill and the
  choice of mill stay with the hole. Picking goes through `usePartPicking.ts` and `partPicking.ts`.

## How it is tried

- **The numbers**: against the published tables, as on the old branch.
- **What is cut, by the file's own moves**: the groove's width at the pitch diameter within 0.01 mm of the
  standard's, the root within 0.01 mm of its number, the lead and the hand over the whole stretch, two
  starts half a turn apart. For M3 × 0.5, M6 × 1, M10 × 1.5, M20 × 1 and one of UNC.
- **Never deeper than drawn**: a thread that fades out, and one that ends in the bar, by the file's moves
  against the part. And a peg of 10 mm with M6 is refused.
- **A drawn thread and the same by its numbers**, exact: the same file within 0.01 mm, the first turn too.
- **The ends**: free, chamfered, a relief groove, a shoulder, in the middle of the bar. Nothing of the
  part next to the thread is cut.
- **The made parts** of the finding above, each at several angles round the bar, for which slivers the
  finder offers differs between Windows and Linux.
- **Not carried over from the old code**, each with a test: a thread on a plain peg said to be a cut into
  the part, the stick-out without the root, and a step added off the axis.

## The old branch

`claude/slice-8c-helix-plan-c3b94b`, on the owner's computer alone and never pushed. Its search for
helices was given up for the grooves' sheet. Taken from it: `screws.rs` with its tests, the panel
(`BarThreadFields`, `BarTeeth`, `barThread`, `barTeeth`), and the script that makes threaded parts. The
rest is read for its cases and not copied. Its last mend, `0f708be0`, was never reviewed, so its rules
(a peg too thin, a drawn root too high) are tested anew.

## Left out

- Threads that are not 60°, and threads on a cone. Drawn, they are cut as grooves.
- The crest cut to size and the chamfer at the start: the lathe profile's.
- A thread upright on the bed (W098).
