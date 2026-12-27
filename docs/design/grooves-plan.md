# Grooves round a bar: the plan

How the grooves that wind round a part on the 4th axis are found, picked and cut. It stands on
[the turning plan](turning-plan.md). Being built: the first of its three slices, the finding, is in.

## The idea

The skin of the bar is rolled out flat: X stays, and the angle round the bar becomes the second
direction. A groove is then a pocket in a flat sheet, and is found, picked and followed as one. The
owner's own idea, 2026-12-27. It takes the place of a search for perfect helices, which needed a rule
for every groove that bends, sinks or starts oddly.

Asked for nowhere: lead, hand, starts. A groove that keeps no lead is cut as well as one that does.

## Finding them: `crates/inlay-core/src/grooves/`

The part comes as its triangles about the bar's axis, all of them, those that stand upright too.

1. **How far under the land** a corner lies: the part's outline at its X (`lathe::Outline`) less its
   distance from the axis. So a cone, a chamfer and a step are land like the rest.
2. **What is kept**: triangles that look out from the axis, cut off at 0.05 mm under the land. Inner
   walls of holes, end faces and shoulders look elsewhere and fall away.
3. **A groove is one connected piece** of them, joined at shared edges; at a shoulder it ends, and
   another begins. Each is rolled out from its first triangle on, angle after angle, so one that goes
   round ten times stays one strip, without a seam. Its triangles are known, its walls' too.
4. **Its outline** is the edges that only one of its triangles has, X by angle times how far out most
   of them lie. A hole across a groove is a hole in it, and is filled.
5. **Its middle** is the longest way through the outline's medial axis, to the part's face, to where the
   land falls to a level floor, or to where the widest round tool stands in a closed end. Its **depth**
   is the one most of the middle has.

A groove is bent inwards along the bar, at its walls or within, and over twice as long as wide. A flat,
a hole and a ring are none; grooves that cross say why they are not cut.

| Said instead of grooves | When |
|---|---|
| Place the part on the axis | The smallest circle round all of it, seen along the axis, is over 0.1 mm off |
| The surface has gaps from A to B | An edge there has only one triangle: nothing would hold the mill up |

## Picking them

As a pocket's shapes: a click in the 3D view, and "+ N alike" for those of the same length, width and
depth. One step holds one kind (the owner, 1A). A step holds a point of each groove's middle, in the
axes of the part's own file: so it goes with the part when that is moved or turned, and a point that lies
in no groove after the file has changed is said.

## The cut

- **The path** is the middle, the mill's middle over the bar's axis, X and A together. A groove wider
  than the mill takes more of them side by side. Each goes along the bar.
- **How low**: against the part itself, not the sheet, for a groove is narrower round at its floor
  than at the land. `heights_along` gives it, exact or too high, never too low.
- **Never deeper than the groove** (the owner, 2026-12-27: "B: never deeper"). Whatever is deeper, a hole
  too, is left and said: "Up to 1.6 mm is left from 26 to 28 mm: the part is deeper there than its grooves."
- **Each mill** cuts to its full depth before the next. Down by the row's depth a pass, in at the
  material's angle, from the far end towards the chuck. The last pass may be run twice.
- **Past an open end** the mill goes on until it is clear, as far as what holds the bar lets it.
- **A step below grooves that are in another file** warns so, as below every step that turns the bar.
- **What it leaves** is said along the middle: where a mill is too wide, or may not go. All else that is
  left is found by the check of the cut bar against the part, as for every step.

## The slices

| | What | Done when |
|---|---|---|
| 1, built | Finding: triangles in, grooves out | The made parts and the shapes the old search failed on are found whole, middle within 0.02 mm; under a second for 150,000 triangles |
| 2 | The step, its cut and its file | No mill over 0.005 mm into the part, tried apart; every warning above has a test |
| 3 | Picking and the panel | As drawn for the owner, tried in the browser |

The thread on the bar is a piece of work of its own after this, on the same sheet.
