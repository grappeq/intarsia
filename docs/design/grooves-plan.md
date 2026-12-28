# Grooves round a bar: the plan

How the grooves that wind round a part on the 4th axis are found, picked and cut. It stands on
[the turning plan](turning-plan.md). Built: all three of its slices, the finding, the cut and the picking with its panel, are in.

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
5. **Its middle** is the longest way through the outline's medial axis, to the part's own face, or to
   where the widest round tool stands: before a wall, and before a chamfer too. Where the groove narrows
   up to such an end, its last bit goes straight on from before that, from two widths back at most: the
   axis turns aside there. Its **depth** is the one most of the middle has.
6. **A groove or a flat**: a groove dips more than 0.01 mm under a straight line from land to land, at two
   of three places along its middle. The line lies across the piece at one X, or at one angle where the
   middle goes faster round the bar than along it.

A groove is over twice as long as wide. A flat, a hole and what lies straight round the bar are none;
grooves that cross say why they are not cut.

**Where the rule errs** (the owner, 2026-12-28: a groove lost is worse than a flat offered), on a bar of 10 mm:

- The flats of a hexagon twisted a turn in 30 mm or less are offered as grooves.
- Wide or very shallow grooves a little slower round than along are not found, and nothing says so: of a
  10 mm ball a turn in 32 to about 60 mm, of a 20 mm ball up to about 90 mm, 0.1 mm deep of a 6 mm ball 32 to 40 mm;
  0.06 mm deep of one a turn in 20 mm and more.
- A groove with upright walls, a turn in 5 to 8 mm, may come out with slivers of its walls as grooves beside
  it, by how the part's file lays its triangles.
- Both are left so by the owner, 2026-12-28.

| Said instead of grooves | When |
|---|---|
| Place the part on the axis | The smallest circle round all of it, seen along the axis, is over 0.1 mm off |
| The surface has gaps from A to B | An edge there has only one triangle: nothing would hold the mill up |

## Picking them

As a pocket's shapes: a click in the 3D view, and "+ N alike" for those of the same length, width and
depth. One step holds one kind (the owner, 1A). A step holds a point of each groove's middle, in the
axes of the part's own file: so it goes with the part when that is moved or turned, and a point that lies
in no groove after the file has changed is said. The panel's **+ N alike**, the part's card for grooves no
step cuts, and an agent's `model_faces`, `step_add` and `step_update` (grooves by their ids) go by the same
list, which may not be complete.

## The cut

- **The path** is the middle, the mill's middle over the bar's axis, X and A together. A groove wider
  than the mill takes more of them side by side, at most 30 to either side of the middle; where the row
  or the ridge asks for more, a note says so. Each goes along the bar. The outermost are as far aside as
  the part lets the mill down, found at each place by trying: the bar turns under the mill, so the top of
  an upright wall comes to it before the foot does, and a little stays at the foot.
- **How low**: against the part itself, not the sheet, for a groove is narrower round at its floor
  than at the land. `heights_along` gives it, exact or too high, never too low.
- **Never deeper than the groove** (the owner, 2026-12-27: "B: never deeper"). Whatever is deeper, a hole
  too, is left and said: "Up to 1.6 mm is left from 26 to 28 mm: the part is deeper there than its grooves."
- **Each mill** cuts to its full depth before the next. Down by the row's depth a pass, in at the
  material's angle, from the far end towards the chuck. The last pass may be run twice. A mill after the
  first goes only where over 0.05 mm is left.
- **A mill as wide as its groove** is taken 0.004 mm narrower to either side, and goes up to 0.02 mm beside
  the middle where the walls hold it up less there. If they hold it up all the same, what stays is said.
- **Past every end** the mill goes straight on until the part holds it up at the land, or it is clear of
  the part, as far as what holds the bar lets it. At a chamfer it runs out so; at a wall it goes no further.
- **A step below grooves that are in another file** warns so, as below every step that turns the bar.
- **What it leaves** is measured against the part from wall to wall, past closed ends to the wall
  there, and along the end face at open ones. Over 0.05 mm it is said, in one line for each reason: the most, from where to where, and in how
  many places. What stands no higher than the ridge between a mill's ways is no fault; at the walls it is. A
  wall left standing counts by its thickness where that is less than its height. Not said: up to 0.07 mm
  at the foot of a wall and 0.11 on a slanted one, and the corners that a flat mill as wide as
  its groove leaves on a round floor, which stand no higher than the floor's middle. The list's check of the cut bar calls what
  stands in a groove "for other steps", and does not stand in for this.
- **A cut that what holds the bar stops** says by how much, counted from where the mill stops. What stays
  past there is not put down to the mill's width.

## The slices

| | What | Done when |
|---|---|---|
| 1, built | Finding: triangles in, grooves out | The made parts and the shapes the old search failed on are found whole, middle within 0.02 mm; under a second for 150,000 triangles |
| 2, built | The step, its cut and its file | No mill over 0.005 mm into the part, tried apart; every warning above has a test |
| 3, built | Picking and the panel | As drawn for the owner, tried in the browser |

The thread on the bar is a piece of work of its own after this, on the same sheet.
