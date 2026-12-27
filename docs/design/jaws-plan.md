# The chucks' stepped jaws on the 4th axis

Plan of 2026-12-25 · 7 of 13 done

- [x] W048 The housing reaches its own way to each side of the tool (was J0) · 2026-12-25 · 317f3158
- [x] W049 Stepped jaws in the core: their faces, the housing step by step, the bed (was J1) · 2026-12-25 · 5c8f09aa
- [x] W050 How deep a bit gets along the bar (was J2) · 2026-12-25 · 2be0f919
- [x] W051 The 4th axis's settings on the screen, machine and bar (was J3) · 2026-12-25 · 2be0f919
- [x] W052 The bit's reach in the bar's side picture (was J4) · 2026-12-25 · e6ecf2dd
- [x] W053 The reach as bands over the drawing (was J5) · 2026-12-25 · e6ecf2dd
- [x] W054 A cut that goes through, and a drilling's holes on the bar (was J7) · 2026-12-25 · b5d7e59a
- [ ] W055 The spindle shown at the tool's place in 3D (was J6) · later, on the owner's word and a mockup
- [ ] W056 Four jaws of a rectangular bar in 3D at half its larger side: two stand clear · to decide
- [ ] W057 The wording under the bar's picture and in the bands' box, not in the agreed mockup · to decide
- [ ] W058 The corners of a straight-edged housing against the bar's own material · later, needs the housing's reach to front and back
- [ ] W059 What stands behind the chuck's body is not known to the app · later
- [ ] W060 A try at the machine: whether the chucks centre a rectangular bar on its larger side · waits for the owner

What holds a bar on the 4th axis is a chuck with stepped jaws that can be put in either
way round. This says how the app counts them, what it shows of the limits they set, and
what is built and what is still to build. The wall, the collet and the housing, and the
move to the back are in `setups-plan.md`.

## The jaw

- A jaw is a staircase. It is typed once, with the machine, from its long end: each
  step's `wide` (across the axis when mounted) and `out` (how far it stands out of the
  chuck's face along the bar), and how `thick` the jaw is. Where none is typed the
  app takes the Carvera Air's own, as measured on one machine; `"none"` says there are none.
- Both chucks are taken as having the same jaws, put in the same way.
- A jaw has one face for each way of holding a bar:
  - **`tip`**, the usual way: the end of the long step grips. From the jaws' tips back
    towards the chuck the jaw stands further from the axis step by step.
  - **reversed on a riser** (`inner`, `outer`, `outermost`, named from the short end):
    the riser between two steps grips. The tall part is then at the tips: one radius for
    the whole jaw. The bar's end goes in no further than the tread behind that riser.
- `g`, how far the gripping face is from the axis: half of a round bar's diameter, half
  of a rectangular bar's larger side.
- **Stretches.** From the tips back the jaw is a list of stretches, each with the radius
  its furthest corner sweeps as the bar turns: `hypot(g + U, thick / 2)`, `U` the widths
  summed out to that step.
- **Travel.** `jawsFrom` and `jawsTo`, optional: the nearest and furthest the jaw's inner
  end comes to the axis. One pair gives each face its range. A bar outside the face's
  range is warned of, not refused, and the jaws are counted where they come nearest.

## The rules

1. **The wall.** No tool and no collet goes past the jaws' tips, at any height. The
   steps change nothing of it.
2. **The housing over the jaws.** The spindle's housing may pass over the jaws. It
   counts as over a stretch from `clearance` before it along the bar, and stays
   `clearance` above it. The side of the housing that faces the chuck is the one counted
   (`spindleLeft` the first chuck, `spindleRight` the far end). The height is the tool's
   own over the axis, so a rectangular bar's low face asks more. Over both chucks at
   once the larger need holds. Rapids count as cuts. Behind the last stretch everything
   is as tall as the tallest of the jaws and the chuck's body, without end.
3. **The bed.** As the bar turns, the jaws' furthest corner is what must clear the bed,
   where it reaches further than the chuck's body.
4. **The caliper is advice.** A tick on the caliper's readings, without which no step was
   cut, was built and then removed on the owner's word of 2026-12-25. In its place a "?"
   beside "How the jaws hold it" draws the jaws from the side with the reading to expect
   (`2 × (g + U)`) at each step, reversed one, across the widest place. Nothing waits on it,
   and nothing in the app catches jaws that stand out further than typed or are mounted
   another way than said.
5. **The jaws said to be none, and what the chuck sweeps not typed**: no step is cut on the axis. The
   default width is the chuck's body alone and does not cover the jaws.
6. **Reversed, too far in**: more of the bar in the jaws than the step lets in is
   refused.

## The slices

| Slice | What |
|---|---|
| J0 | The housing's two sides |
| J1 | The jaw, its faces, the housing by stretch, the bed, the tick (later removed, rule 4) |
| J2 | The reach: how deep a step's bit cuts along the bar |
| J3 | The 4th axis's settings on the screen, machine and bar |
| J4 | The reach drawn in the bar's side picture |
| J5 | The reach as bands over the drawing, switched on and off |
| J6 | The spindle shown at the tool's place in 3D |
| J7 | A spot that says "through", and where a drilling's holes go |

## J2 to J5

- **J2.** For a step (its tool, how the bar lies), the stretches along the bar with the
  deepest cut each allows, and how far the bit would have to stick out to reach a given
  depth there; none where the collet would pass the tips. It asks the same check a
  step's file is refused by and copies none of it.
  Built: `axis/reach.rs`, `reachOnBar` for the page and `bar_reach` for an agent. The
  collet and the housing are counted over the bar as nothing has cut it yet. How far they let
  the tip go is `deepest`; how deep the tool cuts, no more than its cutting edges are long, is
  `cuts`, with what ends it (`boundBy`). A place and a depth are answered with the lines a step
  is refused in, those for how deep it goes among them.
- **J3.** The machine's panel in four groups: the module with the far end's choice; the
  chucks' jaws, or what each chuck sweeps where no jaw is typed; the spindle with the
  housing's two sides; heights and the back. Limits and the A axis are folded away. The
  bar's panel: with two chucks one number, the material between the jaws' tips; the
  jaws' faces as pictures to tap; the caliper's readings (their tick later removed, rule 4);
  the picture with what is kept off the chucks. The axis's height below the collet is typed
  (no longer so since 2026-12-26: the number is gone), with a
  picture of what to measure.
- **J4.** In the bar's side picture, for one bit: the depth it reaches along the bar,
  shaded, a number on each stretch, no cut at the tips. One line says how far to stick
  the bit out to reach the axis everywhere.
- **J5.** Over the flat drawing of a bar, a layer the user switches on and off, kept
  with the view and not in the file. For the open step's bit: bands of no cut at the
  tips, shallower bands beside the jaws, each with its depth. A shape deeper than its
  band is outlined as refused, with the step's own line.
  Built: a switch "Reach" (Off, On) with the drawing's view controls, kept in the browser. The
  bands are of the open step's first tool, or the one chosen among its own; while the drawing is
  edited, which closes the step, they stay those of the step that was open. Shapes are marked
  with the bar at 0 or 180; a chamfer's are not. The bands are where the tool's middle goes.

## J7, a cut that goes through, and a drilling's holes

Two things the core says for the bands, so that the page works out neither.

- **A spot can say `through`.** The cut goes right through the bar there, to `depth`,
  which is past the bar's far side by what the step goes past it and a drill's point.
  - Asked: a spot as before (`from`, `to`, `across`, `depth`), with `through`.
  - Answered: as any spot, `stickOut`, `refused`, `uncutBar`. For a tool that may go
    through (a drill; an end mill never was refused for it) the line that the cut is
    deeper than the stock is not said, and the rest is asked at the whole depth: the
    cutting edges and the shank where it is wider than the drill, as the drilling's
    build asks them, then the collet and the housing down to the far side, and the
    range the bit can stick out. A ball end mill and a V-bit do not cut through, and
    are refused as before.
  - Without `through`, a depth at or past the bar's thickness is refused as before.
- **Where a drilling's holes go.** For a drilling step and a tool, each shape's hole as
  a spot: the centre of area of its outline along the bar and across it, in the frame
  the bar is cut in at the step's angle; the depth of the tool's tip as the build takes
  it, a drill's point included; and `through`. It is the build's own working of the
  centre and the depth, and copies none of it. What the build refuses of a hole's
  depth or of the tool is said in that hole's `refused`, at its place, so that its
  shape is marked. Only a step with no place to say (no shapes, a step refused as a
  whole) gives lines and no holes (`holesRefused`).
  - A hole is asked as cut from the top of the bar: one that starts below it may be
    marked for its cutting edges where its step is cut.
  - `reachOnBar` takes `holesOf`, a drilling step's id, and answers `holes`: each with
    its shape, its place and depth, and what the spot there asks.
- **The page's two workarounds go.**
  - A drilling was asked over its shape's whole box, the page not knowing the centre.
    It is asked at its hole. A shape whose box comes into a band where the tool's
    middle never goes is no longer marked.
  - A hole through was asked twice, at its depth and just short of the thickness, the
    line of the stock dropped and the two made one; a shank wider than the drill, with
    no cutting length typed, was then not judged, and a note said so. It is asked once,
    with `through`, and the note is gone: such a hole is marked, in the build's line.
- **For an agent.** `bar_reach` takes `through` on a spot, and with `stepId` of a
  drilling answers `holes`.
- Nothing on the bed changes, and no file is made by either.

## J6, the spindle at the tool's place

A slice of its own, to be built when the owner says.

- **Shows.** In the 3D view the spindle (bit, collet, housing by its two sides) stands
  where the pointer is along a step's path, and at the place a refusal names. It is red
  where the housing would be too low over a jaw. One line gives the spare or the
  shortfall in mm, and how far to stick the bit out.
- **Needs first.** J1 to J3, with the stepped jaws drawn in 3D.
- **In the core.** A new `axis/spare.rs`: a pass of its own over every move of a step,
  giving the least spare between the housing and what it is over, where, and at what
  angle of the bar. The check that refuses a file stops at its first refusal and skips
  moves early, so nothing can be kept from it. Tests: 0 at the reach, negative by the
  shortfall where refused, the place is the move's, and it agrees with the check on what
  is refused.
- **On the page.** `axisScene.ts`, and new files for the spindle's shape and its state.
  A refusal with no place (a size not typed) shows no spindle.
- **From the owner before it is built.** How far the housing reaches to the front and
  to the back of the tool's middle, how tall it is drawn, and a word on a mockup of the
  3D look.
- **Open for that slice.** Whether the spindle follows the simulation's playhead too;
  whether J5's bands are drawn on the bar in 3D; whether the jaws turn with the bar in
  the picture.

## Open

- Against the bar's own material the housing is counted as a round disc of its wider
  side. A straight-edged housing's corners beyond that disc are not counted. It needs
  the housing's reach to the front and the back, as J6 does.
- What stands behind the chuck's body (the module's headstock) is not known to the app.
  Everything behind the jaws' tips counts as tall as the jaws and the body.
- Whether the chucks centre a rectangular bar on its larger side has not been tried on
  the machine.

## Left open, as the roadmap had it on 2026-12-27

- **The stepped jaws and the reach, on the screen**:
  - In 3D a rectangular bar's four jaws all stand at half its larger side, as the core
    counts them, so two stand clear of the narrow faces.
  - The wording under the bar's picture and in the bands' box is not in the mockup the
    owner agreed to.
- Not counted, and no check refuses it: the corners of a straight-edged housing
  beyond the disc it is counted as, against the bar's own material
  (`docs/design/jaws-plan.md`). It needs how far the housing reaches to the front
  and to the back.
- Not tried on the machine: whether the chucks centre a rectangular bar on its
  larger side, as the core counts the jaws. What stands behind a chuck's body is
  not known.
- Not asked for before the lock was turned:
  - **J6, the spindle shown at the tool's place in 3D**, when the owner says
    (`docs/design/jaws-plan.md`). It needs how far the housing reaches to the front and
    to the back, and a mockup.
