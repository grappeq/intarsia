# Fixed numbers in the core

Numbers that are written into the code of `crates/inlay-core` and change how a part is
cut, simulated or checked: which were made settings, which were left fixed and why, and
which are meant to stay fixed.

Made on 2026-11-17 by reading the core's non-test code. What was only searched and not
read line by line is named at the end.

Left out: about 56 rounding guards of the `1e-9` kind, which nothing visible depends on;
numbers set by an outside file format (Fusion, Makera, SVG and DXF units); and the
defaults of fields that are settings already.

## Made settings

Each has a default that keeps what the app did before, and is left out of a file while it
has it.

| Number | Now | Where it is set |
|---|---|---|
| Spindle speed range | The machine's lowest and top speed. The feeds model keeps within them and runs woods and plastics at the top: 13000 rpm on a Carvera Air, where it used 12000. | Settings, Machine: one row, lowest and top. `minRpm`, default 5000. |
| Time per tool change | Added to a file's time for each tool it loads. | Settings, Machine. `toolChangeSeconds`, default 0, which gives the time without tool changes as before. |
| V-bit floor ridge | The file says when it puts the V-bit's passes closer than its cutting settings do. | The V-carve panel, under "Finer points". `floorRidge`, default 0.1 mm. |
| Relief stays below the face | | "Finer points". `reliefKeep`, default 0.5 mm. |
| Face judged below the surface | | "Finer points". `trimDepth`, default 0.1 mm. |
| A chamfer's tip clearance | | The chamfer panel. `tipClearance`, default 0.2 mm. |
| Smallest difference from a part said | Material left on a 3D model's part, or cut into it, under this is not said. | The project's `check.smallest`, default 0.05 mm, from 0.01 to 1 mm. Its field, "Ignore differences under", is behind "More" at the foot of Layers, and an agent sets it with `check_set`. |
| What an agent is told of the check | The answers are bounded: the worst 20 shapes of a part not cut or not cut through, at most 3 places of a held wall, 5 of the largest places of material left, and 10 overlaps, with the counts of what is left out. | Fixed in `web/src/agent/check.ts`: `SHAPES_MOST`, `WALL_PLACES_MOST`, `OVERLAPS_MOST`. |

Spindle power stays fixed at 200 W: it is the same on the Carvera and the Carvera Air,
the only machines the app writes for.

## Left fixed for now

| Number | Where | Now | What it does | Why not yet |
|---|---|---|---|---|
| Simulation grid | `build/`, the call of `cell_for` | about 2 million cells, none finer than 0.05 mm | How fine the simulation is, and so how exact the fit check is. | The roadmap's tiles and finer pass over a region replace it. |
| Join gap on import | `import/join.rs` `JOIN_GAP` | 0.01 mm | Line ends closer than this are joined into closed outlines. | Better offered when outlines stay open than kept as a setting. On the roadmap. |
| Border round a DXF | `import/dxf.rs` `PAGE_MARGIN` | 5 mm | A DXF has no page, so the stock is the drawing plus this on every side. | The stock's size can be changed after import. |
| Finishing pass stepdown | `ops/clear.rs` `finish_walls` | one tool diameter | The pass that finishes walls goes down in steps as deep as the tool is wide, not by the tool's own stepdown. | To decide with "cutting settings shown in the operation". |
| Fewest tabs | `ops/profile.rs` | 3 | An outline gets at least three tabs however far apart they are set. | No one has needed otherwise. |
| Arc fitting | `toolpath.rs` `ARC_FIT_TOLERANCE` | 0.008 mm | Runs of short straight cuts this close to a circle are written as one arc. | Belongs with a second controller, if there is one. |

## Numbers in two places

Put right:

- **Fit verdicts** are the core's: `analysis.rs` holds what counts as seated, pressing
  home and good, as named numbers, and gives a verdict with each fit. The screens put it
  into words.
- **"As drawn"** and "the insert overlaps" for a flat inlay are the core's too, by the
  rule its warnings use.
- **Defaults and limits** of the clearances, the machine, a chamfer's tip clearance and
  a V-carve's finer points are read by the screens from `web/src/core/core-values.json`.
  A test of the core holds that file to what the core says, and writes it afresh when
  run with `UPDATE_CORE_VALUES=1`.
- **The relief's 0.5 mm** in the plug's warning and in the panel is the inlay's value.
- **A V-bit without an angle** cannot be saved: the tool check already refused one, so
  the 90° written in several places is never reached.

Still in two places:

- **An engraver is a V-bit of 45° or less** in both `feeds.rs` and `naming.rs`.
- **The smallest region kept**, 0.01 mm², is defined in both `import/svg.rs` and
  `import/dxf.rs`.
- **Chip thinning** is worked out in `feeds.rs` and again in
  `web/src/state/feedsView.ts`.
- **Curve flattening**, 0.01 mm, is `FLATTEN_TOLERANCE` in `import/svg.rs` and `FLATTEN`
  in `web/src/state/shapes.ts`, which makes the outlines of shapes drawn in the app.
- **A new cutting row** starts at 12000 rpm, feed 500, plunge 150, stepdown 0.5 and a
  stepover by kind of tool, set in `ToolCard.tsx` only. A row added and not edited cuts
  with these.

## Suggested to stay fixed

Thresholds and tolerances that a user has no reason to turn.

**Toolpaths**

| Number | Where | Value | What it does |
|---|---|---|---|
| Narrow parts | `ops/vcarve.rs` `NARROW_TAPER`; `build/` | 0.17 (about 20°); 0.5 mm | Which parts of a V-carve count as too narrow for the plug to seat, and the least length that is warned about. |
| Smallest relief | `ops/vcarve.rs` `MIN_RELIEF`; `build/` | 0.02 mm; 0.5 mm | Reliefs smaller than this are skipped; the warning needs this much ridge. |
| Smallest margins | `build/` | saw-gap radius + 0.5 mm; tool + 1 mm | The least plug margin and insert margin before an error. |
| Run past a blank's edge | `build/inlay_flat.rs` `edge_overrun` | 0.25 mm | How far an end mill runs past a cut-out plug's blank when the strip is narrower than the tool. |
| Border rounded up | `build/` | whole mm | The cut-out border is rounded up so the plug sits on the simulation's grid. |
| Tab rules | `ops/profile.rs`; `build/` | as much cut as tab; fewer than 2 means none; half the depth | Where tabs fit, and their thickness in a cut that is not through. |
| Chamfer and V-bit entry | `build/`; `ops/vcarve.rs` | straight plunge | These bits never ramp; the ramp angle is for end mills. |
| Rubbing above the flutes, simulated | `sim/mod.rs` | a cell's width at the flank's slope, plus 0.02 mm | How far material may stand above a V-bit's or corner-rounding bit's flutes, in the simulated stock, before it is reported. |
| A part handed over, against its placing | `parts.rs` `PLACED_WITHIN` | 0.01 mm | How far the size, the place and the lift of a part handed to a build may differ from what the project says of it before it is refused as placed otherwise ("Place it again"). The part is turned back by the placing's turn first, so a part is judged alike whatever its outline and turn. A part that matches differs by 4.4e-11 mm at most, measured once over a disc, a counterbored disc, a cone and a three-sided prism, 2161 turns and three places up to 99 m off (2026-12-14, the test in `parts.rs`); the least mismatch a test asks to be refused is 0.05 mm. Size and place are each judged by it, so a part may lie up to about 0.02 mm off, as before. A box does not tell a round part turned otherwise, nor any part turned by half a turn: the page keeps each part by its turn. |
| A rapid move's side, simulated | `sim/mod.rs` `RAPID_SLACK` | 0.02 mm | How far into the bit's side material may reach on a rapid move before it is reported. The areas of two levels of one wall may lie 0.01 mm apart at a corner, and the file's arcs, thinning and thousandths and the simulation's chords round off up to 0.0164 mm. All of it one way would be more than 0.02, but the widest met in a sweep of 10,800 pockets down to a part was 0.0112 mm (2026-12-13; the sweep is not kept, a smaller one is in `build/`). Material further in under the bit is reported however thin. A bit whose radius less this is under 0.71 of a cell could then stand between the middles of the cells unseen, so it is judged at its whole width. |
| The shank, simulated | `sim/mod.rs` `SHANK_SLACK`, `met_by_shank` | 0.05 mm; 1e-6 mm beyond the cutting radius; 1e-9 mm wider | How far material may stand above a shank's underside (its shoulder, or the flutes' end where no shoulder is given, above the lowest the tip is while the shank is over the material) before it is reported, once for a tool in a file; material the move itself cuts is the cutter's, not the shank's; a shank no wider than the cutting diameter is not checked. |
| A chamfer's passes | `ops/chamfer.rs` `GROOVE_SLACK`, `RUB_TOLERANCE`, `MAX_PASSES` | 1 %; 0.001 mm; 2000 | A pass may take 1 % over the row's groove where that saves a pass of a sliver; the bit's uncut part may touch material by the section's own rounding; an edge needing more passes is refused. The limits themselves are the row's stepdown and its groove, not fixed numbers. |
| Levels down to the part | `build/down_to_part.rs` `MOST_LEVELS` | 500 | A tool of a pocket down to the part that would go down to one part in more levels is refused, in words that name it, its stepdown and the count: 50 mm of stock at a stepdown of 0.1 mm. More is a stepdown mistyped, which took minutes to work out with nothing said. |
| Shortest ramp | `ops/clear.rs` `MIN_RAMP_RUN` | 0.5 mm | Shorter runs are plunged. |
| A helix's circle | `ops/clear.rs` `HELIX_WIDEST`, `HELIX_NARROWEST`, `HELIX_SIZES` | 0.9 to 0.5 of the tool across, in 5 even steps | With `helix` on, the circle the tool's centre goes round on its way down into an area it clears: the widest that fits. Under the tool's width no core is left in the middle; under half of it, the tool goes down as without the helix. |
| Where a helix fits | `ops/clear.rs` `helix_place` | centres every 5° | A circle fits where its centre is in the area the tool's centre may go and at least its radius from the area's edge, holes included, so that the tool's centre never leaves the area. Of the centres that fit, the one with the most room. |
| A helix's turns | `ops/clear.rs` `HELIX_MOST_TURNS` | 100 | A helix that would take more, at a ramp angle a hair over 0, does not fit, and the tool goes down there as without it. Titanium's 1° with a 1 mm tool and a 1 mm drop takes some 20. |
| A helix back along the way in | `ops/clear.rs` `HELIX_BACK`, `HELIX_BACK_STEPS` | one tool width, at 8 places | Where no circle passes through the point the tool was to arrive at, the helix may end that far back along its way there, and the tool goes on to the point at depth: room for a circle in a corner, where side-to-side passes begin. |
| A helix's pieces | `ops/clear.rs` `HELIX_SAG` | 0.002 mm | How far the straight pieces a helix is worked out in lie inside its circle, well within the arc tolerance, so that the file has it as arcs, two or so to a turn. |
| Staying down between passes | `ops/clear.rs`; `ops/vcarve.rs` | within 2 tool diameters; within 4 stepovers | When the tool stays in the material to reach the next pass instead of lifting. |
| Rest machining | `ops/clear.rs` `REST_SLIVER`, `REST_MARGIN`, `MISSED_OVERLAP` | 0.02, 0.05, 0.01 mm | What a later tool treats as left over. |
| Small-share warning | `build/clearing.rs` `SMALL_SHARE` | 1 % | Warns that an end mill before a V-bit removes almost nothing. |
| Finisher only just fits | `build/` | 0.02 mm | Where the finishing pass barely fits, the area is cleared without the allowance. |
| V-carve thinning | `ops/vcarve.rs` `RAMP_TOLERANCE`, `MIN_RAMP_DEPTH`, `SLIVER`, `RING_TOLERANCE` | 0.005, 0.005, 0.01, 0.002 mm | Corner ramps and floor rings too small to matter are dropped. |
| Round joins | `geom/offset.rs` `ARC_TOLERANCE` | 0.005 mm | How closely an offset's rounded corners follow a true arc. |

**G-code**

| Number | Where | Value | What it does |
|---|---|---|---|
| Arc limits | `toolpath.rs` | sweep up to 4 rad; radius 0.05 to 2000 mm; 3 pieces at least | Which runs can become an arc. |
| Rounding | `post/carvera.rs` | 0.001 mm; 0.1 mm/min | Coordinates and feeds as written. |
| Line length | `post/carvera.rs` `MAX_LINE_LENGTH` | 128 | The firmware's limit. |
| Height after a tool change | `gcode.rs` `TOOL_CHANGE_Z` | 100 mm | Where the simulation takes the tool to be after M6. |
| Fallback plunge clearance | `toolpath.rs` `PLUNGE_CLEARANCE` | 1 mm | Always overridden by the setting; only tests reach it. It could be removed. |
| Spindle power | `feeds.rs` `SPINDLE_W` | 200 W | Quoted in the feeds notes. The same on both Carveras. |

**Simulation and fit check**

| Number | Where | Value | What it does |
|---|---|---|---|
| Touching | `analysis.rs` `CONTACT` | 0.05 mm | A wall gap up to this counts as contact. |
| Floor and wall bands | `analysis.rs` | 0.01 to 0.02 mm | Sort cells into floor, wall and full height. |
| Problems listed | `sim/mod.rs` | 50 | The list of simulation problems stops there. |
| Holder clearance | `sim/holder.rs` `CLEARANCE` | 1 mm | How far the holder, and a spindle wider than it, are kept above the wood when a bit's least stick-out is worked out. |
| Holder margin | `sim/holder.rs` `margin` | one cell of the map and 0.005 mm | How much wider than the holder (at least the bit's shank) and the spindle the wood is looked for: the map knows a wall only to a cell, and arcs are cut along chords up to 0.005 mm (`gcode.rs` `ARC_TOLERANCE`) off them. |
| Corner-rounding bit | `sim/mod.rs` | 16 samples | How finely its profile is sampled on a sloped move. |
| What is named of a part | `against.rs` `MOST_PLACES`, `RIM`, `CUT_SHARE`, `SMALL_CUT_SHARE`, `NOT_CUT_SHARE`, `WHOLE`, `MOST_HELD` | 12 places; 2 mm; 2 %; 25 %; 75 %; 90 %; 12 places | At the end of the list: at most 12 places of material left are handed on. A shape is cut where material is left on no more than 2 % of its cells farther than 2 mm from its outline: a corner's material reaches 0.29 of the bit's radius from the walls, under 2 mm for a bit up to some 13.8 mm. A shape with no cell that far is cut where material is left on no more than 25 % of its cells: a square pocket as wide as its bit keeps 21.5 % in its corners. It is not cut where material stands at 90 % of the height there was to cut, or more, on 75 % of its cells or more; an untouched bevel keeps an eighth of its band under the smallest difference said. Beside a wall, standing material holds the part only where it reaches farther from it than 2 mm, by a straight distance, across the cut to the material beyond: a corner's material, a sliver and a speck do not. A way through with no cell farther than 2 mm from its wall, under 4 mm across, and the part of one that runs on past 2 mm from its wide part narrower than that, as a slot, are judged by their own cells: cut where the stock stands on 25 % of them or less, not cut on 75 % or more. At most 12 places where a wall is held are handed on. |
| Maps of parts kept | `against.rs` `Maps::MOST_BYTES` | 256 MB | The maps of 3D models' parts kept together; a project's own are held within it, and a part whose map does not fit is unchecked. Ten maps of a part over a whole stock. |
| The setting's edge, and where it is most | `against.rs` `HAIR`, `MOST_HAIR` | 0.00001 mm; 0.0001 mm | A difference that far under the smallest said is still said; cells that close to the most are where it is most. |
| A piece cut free | `sim/mod.rs` `NARROWEST`, `THROUGH` | 2 cells; 0.0001 mm | A loose piece no wider than two cells anywhere is a sliver and is not said; material no thicker than this over the stock's bottom is cut right through. |
| Flat inlay checks | `build/` | 0.01 mm, 0.01 mm²; 0.2 %; 0.5 mm² | Overlap that is ignored, the "cannot follow the drawing" warning, and material left between inserts on a backer, which is an error. |

**Feeds model.** `feeds.rs` holds a table of nine material classes with about fourteen
numbers each, five aggressiveness stops, and rules for particular cutters (engravers,
corner rounders, large V-bits, small drills, thread mills, adaptive clearing). They were
kept number for number with the tooling library. Once that program is retired they are
the app's own to change, but as a model, not as settings.

**Import**

| Number | Where | Value | What it does |
|---|---|---|---|
| Curve flattening | `import/svg.rs` `FLATTEN_TOLERANCE` | 0.01 mm | How closely lines follow a curve; DXF arcs and splines use it too. |
| Smallest region | `import/svg.rs`, `import/dxf.rs` `MIN_REGION_AREA` | 0.01 mm² | Smaller regions are dropped as specks. |
| Closed without saying so | `import/svg.rs` `CLOSED_GAP` | 0.001 mm | An SVG path whose ends meet this closely is closed. |
| Spline sampling | `import/dxf.rs` | 0.05 mm, 8 to 2000 points | Before thinning. |

**Limits on settings.** `Setup::validate` in `project.rs`: safe height 1 to 50 mm, plunge
clearance from 0.1 mm to the safe height, cut past the bottom 0 to 2, tab width 0.5 to 50,
tab spacing 5 to 1000, tab thickness 0.1 to 20, cut-out border 0 to 100, ramp angle 0 to
45°, finish allowance 0 to 1. First tool number 1 to 99. Tip clearance of a chamfer 0 to
5. A V-carve's floor ridge 0.01 to 1, relief below the face 0 to 5, face judged 0 to 2
below the surface. A tool change 0 to 3600 s. An operation's own lengths have no upper limits. The feeds model suggests nothing
outside a diameter of 0.1 to 25 mm, 1 to 8 flutes, and lengths to 500 mm.

## What was not read line by line

Read in full: `ops/clear.rs`, `ops/profile.rs`, `ops/vcarve.rs`, `toolpath.rs`,
`gcode.rs`, `post/carvera.rs`, `sim/mod.rs`, `analysis.rs`, `geom/offset.rs`. In
`build/` every operation was read, and its first 460 lines and the code for combined
files were searched for numbers only. In `feeds.rs` the adaptive section and what follows
it were searched only, as were `tools.rs`, `naming.rs`, `file.rs`, `geom/medial.rs`,
`geom/simplify.rs`, the tool-library readers and the export writers. `web/src` was
searched for likely values, so a number there under an unexpected name could be missing.
