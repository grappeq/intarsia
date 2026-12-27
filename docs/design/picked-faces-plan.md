# A lathe profile on picked faces: the plan

Asked for and settled by the owner on 2026-12-27, on
[a page of pictures](https://claude.ai/artifact/WcL54KZhDCxpG3t74dJ8Fg) and
[a mockup](https://claude.ai/artifact/9t5tEodnngDCeGuRfneSk9) ("Build as in mockup"). It adds to
[turning-plan.md](turning-plan.md); a lathe profile all round stays as it is, to the byte.

## What it is

A lathe profile cuts **all round**, as before, or **picked faces**: the bar then turns only as far
as those faces need. How the mill moves over them is a setting:

- **Along the bar** (the default): the bar is held still for each line, and turned between lines
  with the mill lifted. No cut of such a file turns the bar.
- **Round the bar**: the bar rocks from one side of the faces to the other as it cuts, and the mill
  goes a little along the bar at each end. A flat face is still cut along, the bar held still.

## In the project file (version 33)

`task` of a `lathe` gains `faces`, missing for all round:

    "faces": { "moves": "along" | "round", "picked": [{ "first": 12, "count": 8, "area": 3.21, "middle": [x, y, z] }] }

- `first` and `count`: the face's run of triangles, counted from the first of the body placed.
- `area` and `middle` (mm² and the area's middle, in the file's own axes) are of that run. They
  tell a part that was read otherwise since: the face is then refused, to be picked again. It is
  never guessed at.
- An empty `picked` is read and refused where the step is built. So is a run past the part's end.
- `from`, `to` and `neck` stay in the file and are not used with faces picked.
- An older file has no `faces` and means what it meant.

## The cut

**The height of the tip is asked of the whole part.** With the bar at an angle, a flat mill at a
place along and across it comes down to the highest point of *any* triangle under its disc. So no
line cuts into the part, whichever faces are picked. Everything below only chooses where lines go.

- **Which angles.** Each picked face is looked at along its own outward normals, about the axis:
  a flat face has one angle, a curved one a range. Faces that touch, and whose ranges meet, are one
  group; other groups are cut one after another, the mill lifted between.
- **Along the bar.** A curved face takes lines at angles so close that what stands between two of
  them is at most `ridge`. A face wider than the mill's flat reaches takes lines side by side, by
  the row's stepover. A face that leans along the bar takes them so close that the rim leaves at
  most `ridge`. A line reaches past the face's ends by the mill's radius where the part and what
  holds the bar let it.
- **Round the bar.** The height at each angle is never under the one asked for, between angles too:
  a straight move in height and angle stands over the curve, not through it. The way along the bar
  between two sweeps is by the row's stepover.
- **What stands over the faces goes first**, over those faces only, depth by depth by the row, with
  `allowance` left for the finish. It is counted from the bar as it was, as all round is.
- **Several mills**: each cuts only what those before it left.

**Refused, with the reason in one line**: no face picked; a face that is not as it was read; a face
that looks along the bar; one the mill cannot come down to, as a hollow narrower than the mill
(more than 0.05 mm would stay on it); a line too near what holds the bar.

**What the rest of the app takes from a profile above** (its neck, its stem, where the bar ends,
that a part is turned all round, which faces no side reaches): a profile on picked faces gives none
of the first four, and counts as reaching the picked faces alone.

## Slices

| # | What | Done when |
|---|---|---|
| 1 | **Core: the faces and the way over them.** The field, version 33, the run looked up and checked, angles and groups, the tip's height over the whole part, what no mill reaches. What reads a profile above. The step with faces is refused as not built yet | An old file reads as it was; heights are never under the part, by chance parts too |
| 2 | **Core: along the bar.** Roughing and finish | The simulated stock is cut nowhere into the part and stands at most `ridge` over the picked faces; a hexagon with rounded corners and a taper is a test case; no `G1` has an A |
| 3 | **Core: round the bar** | The same, and flat faces are cut with no A in the cut |
| 4 | **Page: the panel and the picking**, as the mockup | The panel's states are tested without a window; tried in the page |
| 5 | **An agent's commands, the guide and formats** | An agent can list a part's faces, pick them and read back how far the bar turns |

## On the screen

As the mockup: **Cut** (All round, Picked faces); **Faces** (what is picked, Add all alike, Clear);
**Mill moves** (Along the bar, Round the bar); **Ridge on curves**; **Bar turns**; the time once the
file is made. With faces picked the stretch and the neck are not shown. Picked faces start with a
ridge of 0.005 mm, all round keeps 0.02. A part from an STL has no faces, and the panel says so.

**Alike** is the same kind of surface, the same size and as far from the axis, within 0.01 mm.

## Not tried on the machine

Any of it. A file cut along the bar has no cut that turns the bar, so it leans on less that is
untried than one cut round it.
