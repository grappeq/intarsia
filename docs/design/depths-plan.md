# From and To for each shape, and a side view

Plan of 2026-12-12 · 5 of 5 done

- [x] W043 From and To of each shape in the file and the cuts (was slice 1) · 2026-12-13 · 0495f246
- [x] W044 A bit's reach measured from the material that stands (was slice 2) · 2026-12-13 · 0495f246
- [x] W045 The depth table on the page, and the agents' commands (was slice 3) · 2026-12-13 · 0495f246
- [x] W046 The side view and the marks in the drawing (was slice 4) · 2026-12-13 · 0495f246
- [x] W047 The guide, the file format, the agent's brief and the roadmap (was slice 5) · 2026-12-13 · 0495f246

Agreed with the owner on 2026-12-12, from a mockup. A step tied to the part takes its depths
from it. Each shape, and each level of a part's outline, can have its own start (**From**) and
end (**To**) typed in place of the part's. "Leave above the floors" goes: a To does its work.

## What the owner decided

1. The depth table has a From and a To field in each row. Shapes that are alike and cut alike
   share one row, and an edit of it is an edit of them all.
2. A side view under the drawing shows the row picked, the wood as it stands and the bit to
   scale. Its two lines, the start and the end, can be dragged.
3. Wood standing above a typed start is warned of in the row. The file is made all the same,
   since the wood may have been cleared by hand, and the simulation's "Do not run this" stands
   where a fast move goes through it.
4. A bit that is too short is refused, as before. How far it reaches is measured from the wood
   that really stands beside the cut, not from the stock's first surface.
5. "Leave above the floors" is taken away. Old projects cut as they did.

## The file (version 19)

In `fromModel`, each left out when empty:

| Field | Meaning |
|---|---|
| `starts` | By shape id, the start typed, mm below the stock's top, 0 or more. Pocket, contour, drilling. |
| `depths` | As before: by shape id, the end typed. Still not for an outline whose levels can be told apart. |
| `levelCuts` | Of a pocket on a part's outline: by the outline's id, by level `key`, `{ "start", "depth" }`, each optional, never both missing. It says nothing of which levels are cleared: that stays `levels`. |
| `builtLevels` | By outline id, by level key, `[start, end]`: as `built`, so that a level's row can say "was". |

- Numbers are taken to the thousandth. A depth is more than 0 and at most 2 mm past the
  bottom (`MOST_PAST`), a start from 0 to less than the stock's thickness, judged at the build
  and not at the reading, as `depths` is today.
- A start at or below the end leaves nothing to cut, said as any such shape is.
- Entries for shapes or keys the step does not hold mean nothing.
- `toModel`: none of these is used while it is there.
- **`leave` goes.** Reading a version 18 file turns it into typed ends: for each shape the
  step cuts to a floor (not one right through, not a chamfer's, not with `toModel`), and for
  each level it clears, the part's end less `leave`, unless an end is typed already. What was
  cut stays cut alike, to the thousandth of a mm. A hole ending in a point: its point's depth
  less `leave`. Where an area of the outline has no key (from before version 10), the number
  cannot be kept by level: there alone `leave` stays in the file and is honoured as it was, and
  the panel says so in a line, with a button that takes it away. `toModel` steps lose `leave`.

## What is cut

- A start typed is where the cut starts, whatever lies above. Without one: as today, but a
  shape whose top is a floor that is **typed shallower** by a tied step starts that much higher,
  as it did for `leave` (`left_on_the_floor_under`): an end typed short of the part's floor
  leaves that much standing on it. This also mends typed depths as they are today.
- The ring round the part (`margin`) goes as deep as the open level is really cut.
- A level typed deeper than the part is cut into the part, and the check against the part says
  so. One typed past the stock's bottom goes through, with what a cut through says.
- `ShapeCut` gets `levels` for an outline: each cleared level's key, start, end, through, why
  there is nothing to cut, and the part's own start and end where one is typed.

## The wood that stands

The list's simulation keeps the stock as a grid of heights. A pocket that clears only what is
left is already built on the stock at its place in the list. So is, from now on, a pocket, or a
contour cut with an end mill:

- with a start typed, or
- with an end mill whose cutting edges are shorter than its deepest cut.

Every other step is built as before, byte for byte, and hangs on nothing above it.

**The bit's reach.** For each band: the highest wood over the band and within 0.5 mm, or two
cells if wider, of it, as it stands when the step gets to the band: before the step, less what
the step's own shallower bands have really cleared round it by then. The cut's end less that height must be no
more than the cutting edges' length. Where the stock is not known, or a glue-up above could
not be done, it is measured from the surface, as before. A step above that cuts and could not be
made took nothing, and the stock shows what it left. Refused in a sentence that says how deep the
bit reaches there. The simulation's own check of a straight end mill is made in the same way:
wood beside the part of the bit above its cutting edges, in place of the depth alone. It may
only ever find fewer problems than before. The check of a wider shank stays as it is.

Where a file is right only because earlier steps took wood away, its `before` lines say which
steps must have been run.

**Beside a contour** it is the same, measured on every lap its end mill really makes, down to
where that lap ends: the laps short of the wall, the pass that takes what was left on it, the
laps between the tabs and those along open lines. What counts is the wood within 0.5 mm, or two
cells, on both sides of the strip the mill runs in, and within the reach of a wider shank; and
of the strip itself what that lap still meets: no more than one stepdown, where it is cut lap by
lap, and all its height where a pass takes it at once. What is left for the finishing pass stands beside the
laps short of the wall too. A tab stands from its top. What the step's own laps before have cut
is gone, those of its shallower shapes among them. Where the wood does not stand as high all
along, the sentence says near which place it does.

The measure is stricter than the simulation in one way, as a pocket's is: wood that stands clear
of the mill's side by less than 0.5 mm counts, where the simulation speaks only of what the mill
touches. With a finishing allowance and tabs that can be all that stands against a cut.

A contour cut with a V-bit is measured by its cone, as before. Drillings take a start, and are
measured from the surface, as before. So is a pocket that clears down to the part.

**`stepWood(project, stepId)`**, a call of the page into the core, answers for a tied pocket,
contour or drilling: by shape and by level the highest wood over it and beside it, mm below the
surface; and for a line across the stock, the wood's heights along it, for the side view. It
uses the cache of the stock step by step. Null where the stock cannot be worked out.

The answer, all depths mm below the surface, larger is deeper:

```
stepWood(project, stepId, line: [[x, y], [x, y]] | null) ->
{ "shapes": { "7": { "over": 3, "reachFrom": 3 } },
  "levels": { "0": { "area@...": { "over": 3, "reachFrom": 3 } } },
  "line": { "length": 106.5, "wood": [0, 0, 3, ...] },
  "after": ["Facing 1"] } | null
```

`over`: the highest wood over the shape itself, nothing beside it. `reachFrom`: the highest over
and beside it, which a bit's reach is measured from, as the build measures it. Both as the step
gets to that shape: before the step, less what its own earlier bands have cleared by then. Of a
contour `over` is of the strip its tool runs in, and `reachFrom` is right for the shape's whole
depth: the bit is too short where that less `reachFrom` is more than its edges are long. Beside a
lap that ends higher, as at the tabs' tops, it lies as much deeper than the wood there. It is 0 for
a V-bit, a drilling and a pocket down to the part. So a
typed start is judged by `over`, and the wall beside an inner pocket never counts against it. `line.wood`:
heights at even places from the first point to the last. `after`: the steps whose cuts lowered
the wood there, by name.

## One pocket inside another

The owner asked on 2026-12-12 that this be checked with care. A level's area holds the deeper
levels inside it, so every rule above has to be right for each of these, in the cut, the G-code
as simulated, the rows, the side view, the reach and the warnings:

1. Both cleared in one step, the part's numbers: outer first, inner from the outer's floor.
2. Only the inner, and only the outer, cleared.
3. Outer ends shallower than the part: the inner starts on what is left standing there.
4. Outer ends deeper than the part: short of the inner's floor, just at it, and below it.
5. Inner ends above the outer's floor: the outer clears over it, and the inner has nothing to cut.
6. Inner starts higher than the outer's floor (air), and deeper (wood, unless it is gone).
7. The two in two steps, either one first, and with the first one suppressed.
8. With "Only what is left" on the second.
9. Three deep, two inner ones in one outer, an island, and an inner that runs out to the side.
10. A short bit that reaches the inner's floor from the outer's floor but not from the surface:
    allowed where the outer is cleared round it first and wide enough for the shank, else refused.
11. A round hole with an id of its own inside a level.
12. Alike inner pockets in outers of different depths: they are not alike cut, and get rows apart.

## The panel

- A row to a group: "5 areas", the size ("39.5 × 6.5 mm", or "Ø 7.6 mm" for a round one), and
  which ("A to E", "7, 8"). Then From, To and the X, which takes the group out.
- Alike: the same kind, size (0.01 mm) and part's depths, and the same start and end as cut.
  A triangle opens the group: each shape a row of its own. One changed gets its own row.
- Levels have no id. They are lettered A, B, C... by place in their outline's list, with the
  outline's id before the letter where the step has more than one outline. Shapes keep their
  numbers, which the core's sentences use.
- An outline whose levels can be told apart has no row of its own: its cleared levels have,
  also where all are cleared. Any other outline has one row.
- The part's number is grey. A typed one has the blue frame, with "Part's: 3 to 22.75" under
  the row, which gives both back. Typing the part's number is no number typed.
- With "Only what is left" ticked, a From with nothing typed shows where the wood stands,
  when that is known and deeper.
- Short warnings under a row, with a button that mends: "Wood still stands here from 3 mm"
  with **Start at 3**; "Too deep for this bit: it reaches 12 mm here" with **Stop at 12**;
  "0.75 mm into the part". No more than a line each.
- "was ..." stays, as today. A chamfer's rows stay as they are. So does *Down to the part*.
- A drilling's row keeps its words for what its end is (the point, the floor, the full width).

## The side view

- Docked under the drawing, for a pocket, contour or drilling tied to a part. It can be closed,
  and the browser remembers it.
- A cut through the middle of the first shape of the picked group, across its narrow side,
  with a dashed line on the drawing that says where. To scale.
- Shows: the wood as it stands before the step, the part's floors, what the step cuts (the
  picked group stronger), and the first bit standing on the end of the cut: cutting edges,
  then the shank at its own width.
- One line of words: "12 mm of wood beside the bit, 12 mm of cutting edge: reaches".
- The start and end lines are dragged in steps of 0.25 mm and hold on to the wood's top, the
  part's floor and the bit's reach. One drag is one undo. The fields do the same by keyboard.
- Picking a row, focusing its field, or clicking its shape in the side view picks the group in
  all three places.

## For agents

`step_add` and `step_update` take `starts` and `levelCuts`, merged as `depths` is, null to take
one away. `leave` is refused, with what to use in its place. `project_get` gives each level's
cut under `cuts`.

## Slices

1. Core: the file, the cuts, `leave` away.
2. Core: the wood that stands, the reach, `stepWood`.
3. Page: the table, its model, the agents' commands.
4. Page: the side view and the marks in the drawing.
5. The guide, the file format, the agent's brief, the roadmap.
