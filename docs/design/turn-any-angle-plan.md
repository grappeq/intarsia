# Turning a part by any angle

Plan of 2026-12-24 · 4 of 9 done

- [x] W102 A tilted part in the core (was slice 1) · 2026-12-24 · 0a3f8baf
- [x] W103 The page's sums for angles, drags and sitting on a face (was slice 2) · 2026-12-24 · 0a3f8baf
- [x] W104 Rotate on the page: handles, fields and the face pick (was slice 3) · 2026-12-24 · 0a3f8baf
- [x] W105 A part's card, the agent's commands and the guide (was slice 4) · 2026-12-24 · 0a3f8baf
- [ ] W106 Cut a tilted part with an edge of the material up, or on the 4th axis at 90 or 270 · to build
- [ ] W107 Faster "clear only what is left" with several pockets down to a tilted part · to build
- [ ] W108 A chamfer of an edge just under the lean limit can be refused as cutting into a wall · to build
- [ ] W109 A part tilted the other way with the same box passes for the part · to build
- [ ] W110 The note on how far arcs leave the rings says 0.005 mm, the fit allows 0.008 · to build

Approved by the owner on 2026-12-24, from a mockup that can be tried
(<https://claude.ai/artifact/AcRsC2JpVVU6nkUik5ZLhc>). It takes the place of the quarter-turn
buttons and of the rings with two arrows each.

## What the owner approved

- **Rotate** is a button of the toolbar (a cube in a circular arrow, no word) and the R key.
  Off at first. R, the button or Escape ends it; that Escape leaves the selection alone.
- While it is on, a ring about each axis has one round handle to drag. The toolbar's second
  row shows the X, Y and Z angles in place of the place and the size, and any angle can be
  typed. The bar keeps its height.
- A drag goes by whole degrees and catches within 3° of every 45°. Shift: steps of 15°.
  Ctrl: free. A label by the handle says the change.
- The rings are centred on the toolbar's reference point, and the part turns about it. The
  point is taken when Rotate is turned on, when the reference point or the selection
  changes, and after "Sit on a face"; between turns it stays, so that turns there and back
  end where they began.
- A part that stands on the stock's bottom stands on it after a turn, and none goes below.
- The same in the flat drawing and in 3D. From above the X and Y rings are lines.
- Drawn shapes, and several things at once, turn about Z only; X, Y and "Sit on a face" are
  greyed for them.
- **Sit on a face**: a flat face is clicked in 3D, and the part is turned the shortest way
  that puts it down, onto the stock's bottom.
- Gone from the toolbar: the quarter-turn buttons of X, Y and Z, "Turn left / right by 90°"
  and "Turn left by".

## How a turned part is kept

The angles say the turn from the file's axes to the stock's: about the stock's X, then its
Y, then its Z, right-handed. As matrices, `R = Rz(z) · Ry(y) · Rx(x)`.

`PlacedModel` gains `tilt`, `[x, y]` in degrees, missing for none. A point of the file is
stood by `up`, then turned about X by `tilt[0]`, about Y by `tilt[1]`, and about Z by `turn`.
`size` is the box of the part's triangles once stood and tilted, before `turn`.

One way of writing each placing:

- A turn that stands one of the six sides up is written with `up` and `turn` and **no
  `tilt`**, as ever. Every project of today, its keys and its files stay byte for byte.
- Any other is written with `up: "+z"`, `tilt` and `turn`. A `tilt` with another `up`, or one
  that comes to a side squarely up, is refused.

A project with a tilted part must not be opened by an older version, which would leave the
tilt out and cut the part as it is not: the project's format version goes up by one.

## Slices

1. **Core** (`crates/`): the field, the placing, everything that reads `up`, and one function
   that turns a part about a point and gives its new placing. Exposed in `inlay-wasm`.
2. **The page's sums** (`web/src/model/`): angles, steps, drags and sitting on a face, free of
   the window and of three.js.
3. **The page**: the mode, the handles in 3D and in the drawing, the fields, the face pick.
4. **Words and agents**: what a part's card says of a tilt, the agent's commands, the guide.

## Left open, as the roadmap had it on 2026-12-27

- **Parts tilted by any angle**, what is left ([design/turn-any-angle-plan.md](turn-any-angle-plan.md)):
  - A tilted part is refused with an edge of the material up, and with a bar on the 4th
    axis at 90 or 270 degrees.
  - A "clear only what is left" pocket in a list with several pockets down to a tilted
    part takes 14 to 28 s in the page.
  - A chamfer of an edge that leans by just under the limit of 0.005 degrees can be
    refused as cutting into a wall.
  - `Parts::of` tells a part by its box and place: one tilted the other way with the same
    box passes it. The keys do hold the tilt.
  - `SWEPT_SHORT` in `build/down_to_part.rs` says that arcs leave the rings by up to
    0.005 mm; the fit of arcs allows 0.008.
