# Architecture and build plan (v1)

The plan the app was built to, kept as a record of how it is put together and why, with
the results of each milestone. Written 2026-11-14. Requirements are in
[requirements.md](requirements.md).

Library choices marked "to verify" come from research, not from use; milestone 0 exists
to confirm them before anything is built on top.

## 1. Architecture

### 1.1 Shape of the system

A static web app with two halves:

- **Core** (Rust, compiled to WebAssembly): all geometry, toolpath generation, G-code
  writing, G-code interpretation, simulation and fit analysis. No browser dependencies,
  so it is tested natively with `cargo test`.
- **UI** (TypeScript, React, Vite, three.js): import, shape selection, parameters, tool
  list, 3D and 2D views, storage. It calls the core through a Web Worker so long
  computations never freeze the page.

```
web/ (TypeScript UI)                    crates/ (Rust core)
  views, forms, three.js viewer           inlay-core   pure library, native tests
  storage (IndexedDB, file export)        inlay-wasm   thin wasm-bindgen wrapper
  worker.ts  <---- messages ---->         (loaded inside the worker)
```

### 1.2 The pipeline

Every job runs the same one-way pipeline. Each stage has a plain data output that can
be inspected and tested on its own.

1. **Import**: SVG -> closed regions (outer boundary plus holes), in mm.
2. **Selection**: the user picks regions; each selection becomes an inlay job with a type
   (V-carve or flat), tools and parameters.
3. **Part geometry**: the job is turned into two target shapes, pocket and plug/insert
   (mirrored), each with its own stock.
4. **Toolpaths**: operations per part produce a controller-independent list of moves
   (rapid, feed, arc, tool change, spindle).
5. **Post**: the Carvera profile turns moves into `.cnc` text.
6. **Interpret**: a strict G-code interpreter reads that text back into moves. It rejects
   anything it does not know.
7. **Simulate**: the interpreted moves cut a height map of the stock.
8. **Analyse**: fit analysis and safety checks run on the simulated parts.

Stages 6-8 work from the exact text that would be saved, so the preview shows what the
machine will receive, including any mistake in the post.

### 1.3 Core modules

| Module | Responsibility |
|---|---|
| `geom` | Polygons with holes, booleans, round offsets, medial axis, arc fitting |
| `import` | SVG parsing, units, transforms, curve flattening, clean-up into regions |
| `tools` | Tool model, app tool-list format, limited `tools.yaml` import |
| `project` | Project model, versioned file format, migrations |
| `ops::vcarve` | Pocket and plug V-carve paths, narrow-feature detection |
| `ops::clear` | Area clearing with a flat end mill (takes a list of tools) |
| `ops::flat` | Corner rounding, allowance, pocket, insert profile, tabs |
| `toolpath` | The move list shared by ops, post and simulator |
| `post::carvera` | Carvera Community Firmware output |
| `gcode` | Strict interpreter for the dialect the post emits |
| `sim` | Height-map material removal, tool profiles |
| `analysis` | Fit (gap map, section, trimmed face), safety checks, 2D flat-fit check |

### 1.4 Key technical decisions

**Geometry**
- Coordinates are snapped to a 1 µm integer grid for booleans, offsets and the medial
  axis; this is what the robust libraries require.
- Curves are flattened once, in design space. Pocket and plug are both derived from that
  same polyline, so their vertices correspond.
- Offsets and booleans: the `i_overlay` crate (verified in M0).
- Medial axis: segment Voronoi via the `boostvoronoi` crate (verified in M0), filtered to the
  inside of the region, with spurious branches from curve flattening pruned.

**V-carve inlays**
- User parameters map to cut depths as: pocket depth = engagement + glue gap; plug start
  depth = engagement; plug flat depth = saw gap.
- Depth along the medial axis = (inscribed radius - tip flat radius) / tan(half angle),
  clipped at the flat depth. Tip flat comes from the tool's tip diameter.
- Pocket: end-mill clearing of the flat floor first, then the V-bit along the walls and
  corner ramps, in depth passes with a final full-depth pass.
- Plug: same computation on the waste region around the mirrored design, shifted by the
  start depth; the uncut stock underneath is the backer.
- Narrow-feature warning: regions whose inscribed radius is below engagement x tan(half
  angle) are highlighted on the design.
- Clearing takes a list of tools from day one; v1 UI fills it with one.

**Flat pocket inlays**
- Both parts come from one "cuttable shape": the design opened then closed by a radius
  >= the finishing tool radius. This is where the tool diameter limits corner radius.
- The UI shows the design against the cuttable shape and the largest deviation, and the
  result changes live when a different tool is picked.
- Allowance is split between pocket (grown) and insert (shrunk).
- Wall fit is checked in exact 2D (insert outline vs pocket outline), not on the height
  map, because vertical walls blur on a grid.

**G-code (Carvera profile)**
- One file per part per job (pocket file, plug file), with `M6 Tn` between tools; on the
  Air that is a manual change prompt.
- Work coordinates G54, Z0 at stock top, XY origin at the lower-left of the stock. The
  file never homes, probes or sets offsets.
- All firmware rules from requirements are enforced by the writer and asserted in tests
  (line length, spacing, uppercase, I/J arcs, F after rapids, no G20/G43/canned cycles).
- Tool numbers: a per-project mapping, numbers above 6 by default so the same file is
  also correct on a Carvera with a rack.

**Simulation**
- Height map (one height per grid cell), stored in tiles allocated only where cutting
  happens. Default cell 0.05 mm; an "inspect" action recomputes a chosen region finer.
- Each tool is a radial profile (flat, V with tip flat), extended with shank and holder
  as non-cutting parts for collision checks.
- Each move is evaluated analytically per cell, not stamped at sub-steps.
- The simulation is authoritative on the CPU; the GPU only draws the result.

**Fit analysis (V-carve)**
- Mirror the simulated plug, lower it onto the simulated pocket until first contact,
  then report: seat height vs intended, glue gap under the plug, wall contact, where it
  touched first, and the face as it will look after trimming flush (with any visible
  voids measured).

**Safety checks**
- Rapids through remaining stock, cuts below stock bottom, machine travel (300 x 200 x
  130 mm), cut depth beyond flute length, shank or holder touching stock, spindle speed
  above the machine maximum.

**Storage and formats**
- Project and tool list are JSON with a `formatVersion` number.
- Loading runs a chain of migrations (v1 -> v2 -> ...). Each released version gets a
  fixture file in the test suite that must keep loading forever.
- Browser storage is IndexedDB; export and import use the same JSON.
- The project file embeds the tools it uses, so it opens correctly on a browser with a
  different tool list.
- Formats are documented in `docs/formats.md`, including which `tools.yaml` fields the
  import reads.

## 2. Testing

- **Analytic cases**: a straight V-groove, a circle and a square have exact answers for
  depth, cross-section and seat height; the generator and simulator must match them.
- **Property tests**: tool never leaves the allowed region; depth formula holds; no move
  outside machine travel; simulated heights never rise.
- **Round trip**: post -> interpreter returns the original moves within tolerance.
- **Golden files**: G-code per fixture design, compared by interpreted moves; firmware
  rules checked on the raw text.
- **Fit fixtures**: each sample design has bounds for seat height, glue gap and surface
  void width.
- **Format fixtures**: project and tool files from every released version.
- **UI**: a small end-to-end test of import -> generate -> export in a real browser.

## 3. Milestones

Each milestone ends with something you can try.

**M0. Foundations and risk checks**
- Repository, build, CI, Rust-to-WASM in a worker, an empty app that loads.
- Verify the library choices: medial axis on test shapes (letters, shapes with holes,
  curves), offsets and booleans, licences.
- A hand-written minimal `.cnc` file for you to run as an air cut on the Carvera Air.
  This confirms the firmware findings on the real machine before the post is written.
- Done when: the three checks pass or the plan is adjusted.

Results so far (2026-11-14):
- Medial axis: `boostvoronoi` 0.12.1 (BSL-1.0) works. Square, rectangle, L, frame with
  hole, star and a 180-segment circle match their exact answers, and 2000 random spiky
  shapes with a hole all satisfy the inscribed-circle property to within 2 µm.
- Offsets: `i_overlay` 9.1.0 (MIT or Apache-2.0, pure Rust) is used instead of the
  `clipper2` crate, which wraps C++ and would complicate the WebAssembly build. Inset,
  outset, opening and closing match exact areas; a shape opened then closed is stable
  under re-opening to within 0.02 mm.
- WebAssembly: both libraries build for the browser (209 kB module). `boostvoronoi`
  needs a random source, selected in `.cargo/config.toml`.
- App shell: the core loads in a Web Worker and computes a medial axis in the browser.
- Air cut: `machine-tests/m0-air-cut.cnc` is written but not yet run on the machine.
- Not done: CI (no remote repository yet).

**M1. Projects, tools, design import**
- Project model with versioned save, load, export, import.
- Tool list: manage, export, import, limited `tools.yaml` import; format documentation.
- SVG import with clean-up; 2D view; select regions and create inlay jobs.
- Done when: you can import an SVG and your tools, pick shapes and reload the project.

Results (2026-11-14): done.
- Core: tool and project models with validation; versioned file envelope with a
  migration chain (tested with fake migrations) and a version 1 fixture per file kind;
  SVG import via `usvg`; limited `tools.yaml` import. 54 tests.
- The real tooling library imports as 51 tools (36 end mills, 15 V-bits), 47 left out.
- UI: design view with clickable shapes, scale and mirror, inlay list and editor, tool
  list with editor, project open/new/import/export, autosave to IndexedDB, and
  drag-and-drop for every file type.
- Formats are documented in `docs/formats.md`.
- The WebAssembly module grew to 1.2 MB (about 0.5 MB compressed) because of the SVG
  parser.
- Region rule chosen here: shapes from different SVG paths stay separate regions even if
  they overlap; an inlay's geometry will be the union of its regions (M3).

**M2. G-code and simulation backbone**
- Move list, Carvera post, strict interpreter, height-map simulator, 3D viewer.
- Proven with the simplest operation: clearing a pocket with a flat end mill.
- Done when: a simple pocket exports as `.cnc` and shows correctly in the 3D preview.

Results (2026-11-14): done, with the caveats below.
- Move list, clearing operation, Carvera writer with a firmware-rule lint, strict
  interpreter, height-map simulator and 3D viewer are in place. 100 core tests.
- Checked by test: the written file reads back to the same moves; the simulated pocket is
  at full depth everywhere the tool can reach and untouched everywhere outside the shape;
  the simulator matches exact answers for a flat slot, a V-groove and a sloped V-bit move.
- In the app a flat inlay generates its pocket file: the sample design (4 pockets, 3 mm
  deep) builds and simulates in about a second.
- Tool numbers start at T1, in the order the tools are used. On the Carvera Air every
  change is a manual prompt. (A Carvera with a tool rack would auto-load slots T1 to T6;
  rack support is out of scope for v1.)
- Arcs are written, read and simulated, but no operation produces them yet: curves go out
  as short straight moves. Arc fitting is still to do.
- The simulation uses one dense grid sized to about 2 million cells (0.05 mm at best);
  tiles and a finer "inspect" pass are still to do.
- Caveat: the writer follows the firmware rules as read from source. The air cut
  (`machine-tests/m0-air-cut.cnc`) has still not been run, so no generated file should
  cut wood until it has.

**M3. V-carve pocket**
- Medial-axis V-carving with tip flat, flat-depth clipping, clearing plus V-bit, depth
  passes.
- Done when: the simulated pocket matches the ideal surface within tolerance on the
  fixtures, and a test pocket cut on the machine looks right.

Results (2026-11-14): built and checked in simulation; not cut on the machine.
- A V-carve inlay generates its pocket file: the end mill (T1) clears the flat floor,
  then the V-bit (T2) cuts wall rings at each pass depth, ramps along the medial axis
  into every inside corner and narrow part, and rings over the floor the end mill left.
- Checked by test: the simulated pocket is never more than 0.02 mm deeper than the ideal
  surface (depth = distance to the outline / tan(half angle), down to the floor) and
  never more than 0.12 mm higher, with and without an end mill. 120 core tests.
- The end mill is optional. Without one, or when it does not fit the floor, the V-bit
  clears the floor alone and the job says so.
- On the floor the V-bit's passes are spaced to leave ridges of at most 0.1 mm, even when
  the tool's own stepover is larger (tool libraries give a share of the body diameter).
- Outlines made of short segments have a medial branch at every vertex. Branches at
  nearly straight joints are left out when that leaves under 0.005 mm of material.
- Curved medial edges (between a vertex and a segment) are split into short straight
  pieces in `geom::medial`.
- Warning when a whole shape is too narrow to reach full depth. Narrow parts of a shape
  that is wide elsewhere are not reported yet; that comes with the plug in M4.
- Not done: the V-bit takes each wall ring as a full-width cut at its pass depth; there
  is no arc fitting; the test cut on the machine waits for the air cut.

**M4. V-carve plug**
- Mirroring, start depth, waste boundary, plug stock, engagement / glue gap / saw gap
  parameters, narrow-feature warnings.
- Done when: pocket and plug files are generated together from one job.

Results (2026-11-14): built and checked in simulation; not cut on the machine.
- A V-carve inlay generates a plug file as well as a pocket file, each with its own
  board, preview and download. They are generated one at a time from the same job.
- The plug is the shapes mirrored left to right, left standing in a blank that is
  otherwise cut to a flat floor. The outline is met at the engagement depth, so the
  shapes are narrower than drawn at the top and wider at the floor; the floor is
  engagement + saw gap deep.
- The plug blank is the shapes' bounding box plus the plug margin on every side. Its
  edge is not a wall: the floor runs out to it, so nothing stands proud around the plug.
  The end mill stays inside the blank; the V-bit's flank passes slightly beyond it.
- Two new job settings, both with defaults so older files still open: plug margin
  (8 mm) and plug blank thickness (10 mm).
- Checked by test: the simulated plug is never more than 0.02 mm lower than the ideal
  shape and never more than 0.12 mm higher, with and without an end mill; the bit never
  cuts closer to a shape than its depth allows, including in narrow gaps between shapes.
  127 core tests.
- Narrow parts: stretches where the pocket is shallower than the engagement depth are
  found from the medial axis, reported with their total length, and drawn in red on the
  design after generating.
- Fixed on the way: along a medial edge between two corners the inscribed radius was
  taken as changing evenly, which let the bit cut 0.15 mm into a shape beside a narrow
  gap. Such edges are now split finely, like the curved ones.
- Known limit, to be measured in M5: with a tip flat the pocket's corner ramps and
  narrow grooves are shallower than the plug's matching ridges by tip radius / tan(half
  angle), 0.09 mm for a 0.1 mm tip on a 60° bit.
- Not done: pocket and plug are separate buttons rather than one action; plug parts keep
  their drawing positions (no packing); no cut-out or trimming path for the blank.

**M5. Fit analysis and safety checks**
- Seating, gap map, cross-section view, trimmed-face view, all safety checks.
- Done when: the app predicts the fit of an M4 job, and a real glued-up test inlay agrees
  with the prediction.

Results (2026-11-14): fit analysis built and checked against known cases; not compared
with a real glue-up.
- "Check fit" on a V-carve inlay simulates both files, turns the plug over, lowers it
  onto the pocket until first contact and reports: how far from the designed depth it
  rests and where it touches first; how much wood would have to crush to press it home;
  share of the wall in contact and the largest wall gap; glue gap under the plug; and
  visible gaps in the finished face, judged 0.1 mm below the surface.
- A Fit view shows the finished face or the gap map from above, with a cross-section
  through any clicked point at true proportions.
- Checked by test: a matching groove and ridge seat exactly with the designed glue gap; a
  plug 0.2 mm too wide rides high by 0.2 / tan(half angle); one too narrow drops to the
  floor and shows the wall gap; pocket left uncovered shows as a gap. A generated inlay
  cut with a perfectly pointed bit fits within 0.03 mm. 135 core tests.
- The plug is sampled between cell centres, so the two grids need not line up.
- Limit: features narrower than about two cells (0.1 mm at best) are only partly seen.
  The 0.09 mm mismatch a 0.1 mm tip flat causes along corner ramps reads as about 0.03.
- Safety checks now in place: rapids through stock, cuts below the board, cuts deeper
  than the flutes (which also keeps the shank out of the wood), spindle speed over the
  machine's limit, and a cut wider than the machine's X or Y travel (300 x 200 mm).
- Not done then: holder collisions and Z travel (done since 2026-12-12, below); the fit view
  for flat inlays (M6); comparison with a real glued-up inlay.
- Fixed on the way: the simulator missed the lowest point under a perfectly pointed bit
  on a sloped move, leaving corner ramps looking 0.2 mm shallow.

**M6. Flat pocket inlays**
- Cuttable shape with deviation view, allowance, pocket, insert profile, tabs, 2D fit
  check.
- Done when: a flat inlay cut on the machine fits with the chosen allowance.

Results (2026-11-15): built and checked in simulation; not cut on the machine.
- A flat inlay generates an insert file as well as a pocket file.
- Cuttable shape: each selected shape is closed then opened by the tool's radius, so
  every corner the end mill cannot cut, inward or outward, is rounded to that radius, and
  anything narrower than the tool is dropped. Both parts are cut to this shape: the
  pocket grown by half the allowance, the insert shrunk by half.
- The outline that will really be cut is drawn dashed on the design after generating,
  and the output says how much of the drawing is left out and how much is added.
- Insert: not mirrored, cut right through its own board (0.2 mm past the bottom) by
  going round each shape in depth passes, holes first. The board is the shapes' outer
  size plus the insert margin.
- Tabs (optional): 4 mm wide, 1 mm thick, about every 40 mm round the outline, at least
  two per insert; inserts too small for two get none and a warning.
- Two new job settings with defaults: insert board thickness (4 mm) and insert margin
  (8 mm).
- 2D fit check, shown with either part: smallest and largest gap between the insert as
  cut and the pocket as cut, any overlap, and how far the insert stands proud.
- Checked by test: the simulated insert is untouched inside its outline and cut through
  all round it; the gap equals the allowance all round on the fixtures; the tool stays
  its radius from every part; tabs are left where expected. 143 core tests.
- Shapes closer together than the tool is wide cannot have their inserts cut apart where
  they are drawn; the job says so and asks for separate inlays.
- Not done: no deviation picture beyond the dashed outline; inserts keep their drawing
  positions (no packing); tabs are placed evenly, not steered onto straight stretches;
  plunges are straight down, no ramping.

**M7. Several clearing tools, in order** (added 2026-11-15)
- A job takes an ordered list of clearing end mills instead of one, for V-carve and flat
  inlays, pocket and plug or insert. The user sets the order; the app suggests largest
  first.
- Each tool after the first cuts only what the tools before it left (rest machining),
  with a tool change between them. The V-bit, where there is one, still comes last.
- Flat inlays: the smallest tool in the list sets the corner radius of the cuttable
  shape and cuts the insert out.
- The output lists time and tool changes per tool, and warns when a tool in the list
  removes nothing or almost nothing.
- Project files written before this open with their one tool as a list of one.
- Done when: a pocket cleared with two end mills simulates to the same shape as with the
  small one alone, in clearly less time, and each later tool stays out of wood already
  removed except where it must pass to reach its work.

Results (2026-11-15): built and checked in simulation; not cut on the machine.
- Both kinds of inlay take an ordered list of end mills. A flat inlay's old single tool
  is read as a list of one; project files keep format version 1.
- Rest machining: a later tool's centre goes only where it is within its radius of wood
  the earlier tools left (plus 0.05 mm), and never closer to a wall than its radius.
  Leftovers thinner than 0.04 mm count as rounding and are not visited.
- A tool that fits nowhere, or finds nothing left, is not loaded at all and the output
  says why. With a V-bit to follow, a tool that removes under 1% of the floor is used
  but flagged as hardly worth its tool change.
- Flat inlays: the smallest end mill in the list, whatever its place, sets the corner
  radius and cuts the insert out on its own. Where its cutting edges are too short for
  the insert board, the smallest that reaches cuts loose inserts out instead, in three
  stages and mirrored, as the end cut first is the one that goes into the pocket: it cuts
  round the inserts to the pocket's depth and `insertFitExtra`, short of the walls by the
  finishing allowance; the smaller end mills clear what it left there, with its trench
  given to `clear_after` as cut already, and the smallest finishes the walls; it is then
  loaded again and goes through the board from that depth. Both parts keep the smallest
  tool's corners. The timeline stands such inserts in their pockets as plain blocks.
- The output lists each tool's number and its share of the time, and counts the tool
  changes.
- In the app the list can be added to, reordered and trimmed; when a smaller tool comes
  before a larger one it says so and offers to put the largest first.
- Checked by test: a flat pocket cut with a 6 mm and a 3.175 mm end mill simulates to
  the same board as with the 3.175 mm alone (under 0.2% of cells differ by more than
  0.05 mm) in under 80% of the time; the small tool's moves stay within its radius of
  leftover wood; a V-carve pocket and plug cut with two end mills and the V-bit still
  fit as designed. 151 core tests.
- Not done: walls are not given a finishing pass by a single tool, so a faint step can
  show where two tools' cuts meet; plunges are still straight down; the larger tools do
  not help cut the insert out.

**M8. Review of the app's screens** (added 2026-11-15)
- Go through the whole flow as a first-time user: new project, import, select shapes,
  set up tools, generate, check, download. Note every point of confusion, every step
  that could be dropped and every number that needs explaining.
- Make it simpler and nicer to use without removing any feature: sensible defaults,
  settings grouped by how often they are changed, plain wording, clearer state (what is
  out of date, what is running, what to do next), consistent layout, keyboard and
  screen-reader use.
- Includes the error messages and empty states first listed under the finishing
  milestone.
- Done when: the coaster can be taken from SVG to both files and a fit check without
  reading documentation, and you agree with the list of changes before they are made.

Results (2026-11-15): done on the developer's own judgement, at the user's request,
without the list being agreed first; checked in the browser on the coaster and the
sample drawing. No feature was removed.
- Found on the walk-through: nothing said what to do first or that tools were needed;
  the header's four file buttons were hard to tell apart; settings, output and results
  were one long scroll with the generate buttons below the fold; each part and the fit
  check had its own button and replaced the others' results; a hint under every field;
  a missing tool only showed up as an error after generating.
- Start screen for a project without a drawing: the four steps from tools to files,
  with the tool list's state, the import button and a sample drawing to try.
- One button, "Generate files", makes the pocket, the plug or insert and (V-carve) the
  fit check together. Each simulated part is kept in the core, so the fit check no
  longer simulates them again: about 14 s for the coaster where it was 17 s for the fit
  check alone. Results stay side by side: a card per file with its checks, time per
  tool, things to know and download, and a card for the fit with a one-line verdict.
- The button sits in a bar at the foot of the panel with the current state: what is
  still to choose, which step is running, whether the files match the settings.
- An inlay opens as its own panel, grouped as depths and fit, wood and tools, and the
  plug blank or insert board (folded away). A cross-section drawn from the current
  numbers replaces most of the hints.
- A new inlay takes the V-bit or end mill by itself when the tool list has only one.
- The drawing area's tabs are Drawing, Pocket in 3D, Plug or Insert in 3D, and Fit.
- Header: views first; "New project", "Projects…", "Open file…", "Save to file".
- Look: cool greys with one blue for what can be acted on, so the wood colours of the
  board and plug are the only warm things on screen; IBM Plex Sans, bundled with the
  app so it still works offline.
- Also: dialogs close on Escape; replacing a drawing that has inlays asks first; the
  fit verdict treats gaps under 0.1 mm as hairlines.
- Not done: no walk-through with a second person; dark colours are defined but were
  not looked at; the tool editor dialog is unchanged.

**M9. Finish**
- Wider set of SVG test files (exports from Fusion, Inkscape, Illustrator and others;
  open paths, overlaps, transforms, units).
- Documentation, performance on a full-bed job, format fixtures frozen as version 1.
- Added at the user's request on 2026-11-15: DXF import; a set of generated test files
  and the app tested against them; both kinds of plug can be cut out of their board as
  one piece, with or without tabs.

Results (2026-11-15): built and checked in simulation and in the browser; not cut on
the machine.
- DXF import (text DXF): lines, arcs, circles, ellipses, polylines with bulges and
  splines; units from the file; separate pieces joined into closed outlines where their
  ends meet within 0.01 mm. The same joining now applies to SVG outlines drawn as
  separate segments. See docs/formats.md.
- Test drawings: 14 SVG and 10 DXF files with a manifest of what each must import as,
  both written by `tools/make_test_drawings.py`. All 24 import as expected. From the
  three largest shapes of each, every kind of inlay is built (over 200 files): each
  builds, or is refused with a plain reason (the thin letters, for the flat inlay).
  Three drawings are simulated in full with no problems found.
- Found and fixed through the test drawings: shrinking then growing an outline made of
  very many short pieces (a spline) left slivers of no area that stopped a flat insert
  from being cut out; shrinking a shape by more than its width was correct but very
  slow.
- Cut-out: a V-carve plug, or a flat inlay's plug, can be cut out of a larger board as
  one piece after it is carved, round the edge of its blank, with or without tabs. The
  largest chosen end mill that is long enough does it and keeps its tool number.
- Flat inlays have a second way to make the insert: one plug with the shapes standing
  on a shared backer, mirrored, glued in face down. The loose-pieces way remains.
- Performance, full bed (290 x 190 mm, 40 shapes, natively compiled; the browser is
  somewhat slower): 2 to 6 s per file to generate and simulate, 13 s for the flat plug
  on a backer, whose file is 1.2 million lines because a 3.175 mm tool clears the whole
  board. The flat pocket took 20 s before the slow shrinking was fixed.
- File format version 1 is frozen, with fixtures that every later version must read.
- User guide: docs/guide.md.
- Known limits: the fit check works on a grid, so gaps and heights under about one cell
  (0.05 to 0.2 mm, coarser for larger boards) are noise; a V-bit with a tip flat makes
  a plug with sharp corners ride high by about 0.1 mm until pressed, which the fit
  check reports; DXF blocks and binary DXF were not read then (they are since
  2026-11-21, below); no arc fitting; no holder or Z-travel checks (made since 2026-12-12, below); inserts are not
  packed to save wood.
- Still to do by the user: the air cut in `machine-tests`, and a first real cut.

### After milestone 9: first use on the user's own DXF (2026-11-15)

Found by the user and fixed:
- Bits of wood were left standing on a plug's floor. An end mill whose stepover is more
  than its radius misses an island in the middle of an area where the next ring in no
  longer fits, and at some corners. Clearing now finds those islands and cuts them. The
  warning about a stepover above half the diameter is gone, since it no longer applies.
- In the fit view, clicks landed in the wrong place whenever the picture did not fill
  its frame.
- The fit verdict now allows for the V-bit: a plug held off by no more than the bit's tip
  flat explains (its radius over the tangent of the half angle) "seats once pressed".

Found on the way, with a new test drawing of several parts (`dxf-11-several-parts.dxf`):
- Two shapes that share an edge, chosen together, could stop the carving: merging them
  left a hair-thin sliver along the edge. Merging and cutting shapes now drop these.

Added at the user's request: arranging the drawing. Parts or single shapes can be
selected, moved (dragging, arrow keys or typed position), resized, mirrored and deleted,
with undo; the board grows with the shapes and can be trimmed to them. See docs/guide.md.

The first version was tested hands-on by a separate agent, which found it clumsy and
limited (2026-11-15). Reworked from its report:
- It edited filled areas, so deleting or moving an inner outline left a hole behind. It
  now works on outlines: an outline takes along what is inside it, the hole it makes in
  the shape around it follows, closes when the outline is deleted, and opens where the
  outline is dropped wholly inside another shape. Parts are found from these links, not
  from bounding boxes.
- Selection: a click replaces it, Shift-click adds or removes, empty board or Escape
  clears, dragging across empty board selects what the box encloses. Shapes that belong
  to an inlay show as selected too.
- Typed numbers apply on Enter or on leaving the field, as one undo step. Undo and redo
  (50 steps, kept after "Done"), the arrow keys, Delete, Ctrl+A and Ctrl+D work wherever
  the focus is; a run of arrow keys is one undo step. The Delete key asks and refuses
  exactly as the button does, and an inlay left without shapes is removed.
- New: turn (90° and any angle), scale by percent, centre on the board, copy, "keep only
  this" (one part on a board of its own), zoom and pan, a live read-out of size and
  position while dragging, Shift to drag straight, Escape to abandon a drag.
- Shapes stop at the board's left and bottom edges instead of shifting everything else.
  Shapes lying partly on each other are outlined in red and listed.
- Not done: snapping, aligning or spacing parts against each other.
- Added afterwards at the user's request: resizing by dragging handles on the selection's
  frame (corners keep the proportions, sides stretch one way, Ctrl resizes about the
  middle), and typed sizes from any corner, with or without the proportions.

Also added at the user's request: a fuller tool-path view in the 3D preview. The path was
already there as a tick box under the view, easily missed. It is now above the view, each
tool has its own colour, the board can be hidden, the moves in the air switched off, and
a slider draws the path up to any move, naming the G-code line and the tool. For this the
core hands over each move's tool number and line.
- The logic is in `web/src/state/arrange.ts` with tests (`npm test` in `web`).

## 4. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| Medial-axis library is not robust on real SVGs | V-carve paths wrong or missing | Checked in M0; fallback is a per-point inscribed-circle method (as F-Engrave uses), slower but simple |
| Firmware behaves differently from the source reading | Bad first cut | Air-cut test in M0; conservative header and footer |
| Simulation too slow or memory-heavy at fine resolution | Sluggish preview | Tiles, coarse-then-fine, worker threads; measured in M2 |
| Fit prediction disagrees with real wood | False confidence | M5 compares against a real cut; tool tip and angle are editable per tool |
| Dirty SVG input (open paths, overlaps) | Import failures | Clean-up stage reports what it fixed and what it could not |

## 5. Decided: core language

Rust core compiled to WebAssembly (decided 2026-11-14).

- Why: robust geometry libraries exist (segment Voronoi, Clipper2), the simulation is
  fast, and the core is tested natively.
- Rejected: an all-TypeScript core. One language and no new toolchain, but no solid
  segment-Voronoi library, so the medial axis would have to be written here or replaced
  by a slower per-point method.
- Setup needed on a development machine: rustup, the `wasm32-unknown-unknown` target, a
  C++ linker for native tests, and `wasm-pack` (or `wasm-bindgen-cli`).

Also added at the user's request: settings for values that were fixed in the code.

- The machine (name, travel in X and Y, top spindle speed, rapid speed, first tool number)
  is set under "Tools and machine" (now "Tools and settings"), kept in the browser like the tool list and copied into
  the open project, so the core reads it from the project. Presets: Carvera Air, Carvera.
- "Clearances and tabs" are per project: travel height, plunge height, tab width, spacing
  and thickness, the cut past the bottom of a board, and the board left around a cut-out
  plug. Project files without them read with the old fixed values.
- Later, at the user's request after the first air cut:
  - Clearances and tabs moved from the project to each inlay (`Job.setup`; the project's
    remain for inlays from older files). Their defaults for new inlays are kept in the
    browser, like the tools and the machine.
  - The end mill that cuts a plug out of its board can be chosen per inlay
    (`Job.cutOutToolId`). Left alone it is the largest of the inlay's end mills that
    reaches through the board, as before. A chosen tool whose flutes are shorter than
    the cut is refused.
  - The tools view became "Tools and settings": three pages (tools, machine, new inlays)
    with a list of the pages beside them.
- Still fixed: the least number of tabs (3), the V-bit's floor ridge (0.1 mm), the
  simulation's detail, the import tolerances. No ramped entry or choice of cut direction.

### Stock, several drawings, other operations, colours (2026-11-15)

Added at the user's request. Three things were asked of the user first: operations get a
file each and can be put into one file per download; facing must serve both to flatten the
stock and to remove a plug's backer; an inlay's colour is its wood's colour everywhere.

- **Stock.** The drawing's page already was the base board; it is now called the stock and
  sized by typing. The drawing-wide scale and mirror are gone from the screens: on opening
  a project they are worked into the shapes (`normaliseDesign` in the UI; the core still
  reads them), so a shape's numbers are where it lies on the stock. Scaling and mirroring
  are done on selected shapes, under arranging. No new fields: the project file keeps
  format version 1.
- **Several drawings.** A further file's shapes are given new ids and put in the middle of
  the stock, selected, with arranging switched on; the stock grows when they do not fit.
  Several files can be picked or dropped at once. `sourceName` lists the files.
- **Operations.** Pocket, facing, contour and chamfer are further variants of a job's
  `inlay`, so they share its name, wood, shapes, clearances and place in the list, and go
  through the same pipeline: moves, G-code, read back, simulated. An operation has one
  part. Only inlays own shapes; operations use any.
  - Pocket: the existing clearing with several tools in order.
  - Facing: clearing with the tool's centre taken to the edge of the area (the stock, or
    the rectangle around the shapes plus a margin, which is what a plug's blank is). It is
    worked out as if the top of the standing wood were the surface, then lifted by that
    much, so it starts above Z0 and travels above the wood.
  - Contour: the insert's profiling, opened up to tracks outside, inside or on the
    outlines (`ops::profile::follow`), to a depth or through the stock, with tabs.
  - Chamfer: the same along tracks beside the outline, with a V-bit, at the depth that
    gives the bevel its width. The tip is kept 0.2 mm beyond its flat from the edge.
- **One file for the stock** (`build::build_combined`): the programs of the ticked jobs'
  stock parts joined in list order. Tools are numbered once for the file by tool id. Where
  the next program starts with the tool already in the spindle, the stop, the `M6` and the
  restart are left out, the tool crosses at the higher of the two travel heights, and only
  a changed speed is written. The joined file is written, linted, read back and simulated
  like any other.
- **Colours.** `color` on a job and on `base`. A new inlay is given a wood not yet used;
  inlays from older files keep the colours they were drawn in. The drawing's page is
  filled with the stock's colour and the outlines take an ink that shows on it.
- Checked by test: each operation against the shape it should leave in simulation
  (pocket depth and untouched surround, facing level and start height, the tool's side
  and distance for the three kinds of contour, through cut with tabs, the bevel's slope
  and width on both sides); the one file against the files it joins; the new jobs through
  the project file. 186 core tests, 35 UI tests. Looked at in the browser: a contour
  round an inlay's shape, a facing set from an inlay's plug, one file from two jobs, a
  second drawing added.
- Known limits: wood above the surface is not simulated, and jobs that come before a
  facing in one file do not allow for it (the file says so); no ramped entry or lead-in
  on contours; tabs are placed evenly; a chamfer does not check that its edge has been
  cut; facing follows rings, not straight passes.
- Recorded for later: a curated list of default tools (see requirements).

### Fillet bits, path shapes, dragging, the arranging toolbar (2026-11-16)

Added at the user's request, after trying the above.

- **Corner-rounding bits.** A third kind of tool, `corner_round`, with a corner radius and
  a tip diameter. The simulator's tool profile gained a quarter-circle underside; on a move
  that also changes height its lowest point is found by trying points along the move, as
  there is no slope to solve for. The chamfer operation takes either a V-bit or such a bit
  (`toolId`; `vbitToolId` is still read). `tools.yaml` cutters that were left out as
  corner-rounding are now imported as this kind, with the radius worked out from the body
  and tip diameters.
- **Path shapes.** `pattern` on pockets and facings: `offset` (the rings there were) or
  `raster`, straight passes along the longer side of each area, back and forth, linked
  along the area's edge without lifting where the way is clear. A pocket's raster ends
  each depth with a pass round the walls; a facing's needs none, its area having no
  walls. Facing defaults to `raster`, also for files that say nothing.
- **Dragging.** One hook (`components/sortable.tsx`) for both lists. A line is dragged by
  its grip; on the grip the up and down arrows do the same, which replaces the arrow
  buttons for keyboard use.
- **Symbols.** One line drawing per kind of job (`components/icons.tsx`): cross-sections
  for the inlays, the pocket and the chamfer, views from above for the contour and the
  facing. A chamfer with a corner-rounding bit shows a rounded corner.
- **Arranging.** A bar above the drawing switches between picking shapes and arranging,
  and adds drawings. While arranging, a toolbar under it holds the actions as buttons and
  the selection's position and size as inline fields; the side panel keeps only what is
  selected, the stock and the keys. The six kinds to add became tiles with their symbols,
  with one line of explanation for the kind pointed at.
- Checked by test: the rounded edge against a quarter circle, in the simulator alone and
  through a generated file; a pocket cut side to side against the same pocket cut in
  rings; a facing's passes and its single plunge; old files without `pattern` or with
  `vbitToolId`. 192 core tests, 35 UI tests. Looked at in the browser: the toolbar while
  arranging, dragging a line of the list, a facing's side-to-side path in 3D.
- Not checked: a corner-rounding bit was not entered and used through the screens, only
  through the core's tests; whether the Carvera controller draws a `radius mill`.

### Cut quality, and relief of the plug's ridges (2026-11-16)

Chosen by the user from the list of things put off: what stands between the app and a
good first cut. All of it is in the core.

- **Ramped entry** (`ops::clear::ramp_in`). An end mill no longer plunges into wood. It
  comes down along the stretch of path that leads up to where it starts cutting, at the
  ramp angle, and goes back and forth along that stretch where it is too short. In ring
  clearing the stretch is the ring about to be cut, or the way in from the next ring when
  the innermost is too small; in side-to-side clearing, the first pass; in profiling, the
  outline itself, which also does for a lead-in. Below the top of the tabs it keeps to the
  stretch between the last tab and the start. Along the ramp the tool moves at the cutting
  feed, slowed where that would take it down faster than its plunge feed. A tool already
  in the cut where it must go deeper stays in it. `rampAngle` in the clearances, 5° unless
  set; 0 plunges as before.
- **Finishing pass.** With `finishAllowance` (0.1 mm unless set), the end mills clear a
  pocket short of its walls by that much, and the smallest then follows every wall once
  at full depth, in steps no deeper than its diameter (`ops::clear::finish_walls`). Parts
  the smallest tool only just fits into would be left out by the allowance altogether, so
  they are cleared as they are. A part that is cut out (an insert, a contour) is cut down
  on a track that much further out, to where the tabs start; the outline's own track then
  takes the wall in one pass and cuts the rest, with the tabs, alone. Not where the wider
  track would close the way between two parts. Not for V-carve floors, whose walls the
  V-bit cuts, nor for a plug's cut-out, whose edge is waste.
- **Arcs** (`toolpath::fit_arcs`). Before a program is written, runs of level cuts at one
  feed that lie within 0.008 mm of a circle become arcs of at most 4 radians. The program
  kept for joining files and for tests is the unfitted one. A full bed's largest file went
  from 1.2 million lines to 178 thousand.
- **Relief** (`ops::vcarve::plug_relief`). On the medial axis of the plug's shapes, where
  the inscribed circle is smaller than the bit at the engagement depth, the plug has a
  ridge of height radius / tan(half angle), and the pocket a groove that deep less what
  the tip flat costs. The V-bit is run along those stretches, corner edges included, with
  its tip below the ridge's point by twice the lowering wanted less the tip-flat term: a V
  cut into a ridge of the same slope lowers it by half the depth of the cut. The lowering
  wanted is the glue gap plus the tip-flat term, reduced near the outline so that the cut
  never comes within 0.5 mm of the finished face, and left out where under 0.02 mm.
  `relief` on a V-carve inlay, on unless a file says otherwise.
- Checked by test: slopes and absence of plunges in ring and side-to-side clearing and in
  profiling, with whole tabs; the back-and-forth ramp; roughing keeping off the walls
  until the floor is reached, and the same pocket with and without the allowance; a
  rounded rectangle becoming four arcs and four lines, a disc's pocket written in under a
  third of the lines and simulating round; with relief, less than half the wood in the
  way of the test inlay's plug, the face unchanged. 202 core tests, 35 UI tests. A full
  bed takes 2 to 13 s per file, as before. Looked at in the browser: a V-carve inlay
  generated, simulated without problems and fitted.
- Ramps were first written as they were worked out, a straight cut per point of the
  outline, which round a corner is dozens of cuts a tenth or two of a millimetre long: the
  machine cannot plan those at an even speed, and stutters. Since then a part that is cut
  out, and the pass along a pocket's walls, are entered where the outline runs straight
  for the length of the ramp (`ops::clear::ramp_start`), or at the end of its longest
  straight stretch, so that the ramp is one cut; and `fit_arcs` takes a run that goes down
  evenly round a curve as a helical arc, `G2`/`G3` with a `Z`, which the firmware
  interpolates (`Robot::append_arc`, the height spread evenly over the arc's pieces). The
  rings that clear a pocket are still entered at their nearest point.
- Known limits: the finishing
  pass goes round every wall, also walls an earlier tool never touched; relief treats a
  corner edge as it does a ridge, which lowers it somewhat more than needed; nothing here
  has been cut in wood.

### One tool model with the tooling library (2026-11-16)

The first step towards making this app and `cnc-tooling-library` one: the app holds, reads
and writes everything that project's `tools.yaml` holds. The feeds model, the libraries for
Makera CAM, Makera Studio and Fusion 360, and a server with an API are later steps.

- **Tool model** (`tools.rs`). Three more kinds, which no operation accepts. A material is
  a key, not one of two woods. A cutting row can belong to a toolpath profile, remembers
  whether its stepover was given in mm or percent, and carries a field log; its current
  result is the newest entry cut at its present numbers. Tools gain group, number,
  coating, style, note, recommended materials, source, inventory, things to verify and
  Makera ids. A tool file also holds materials, profiles and groups, and is refused when
  a tool refers to one it lacks. Everything is additive: both file versions stay at 1,
  and a tool that uses none of it is written as before.
- **`tools.yaml`** (`import/tools_yaml.rs`). Read whole and strictly; written one key per
  line. Comments directly above a tool go into its note. A percentage is kept as mm to six
  decimals, which gives the same percentage back at three.
- **Row choice** (`Job.row_profiles`, `Project.profiles`). Per tool and job. Any profile
  may be chosen for any operation, since the tooling library's own flags do not say which
  cuts a profile suits; only adaptive clearing is refused. A cut-out keeps the plain row.
- **Materials**. A job takes any material; outside wood the build warns. The list has a
  page of its own in the settings.
- **Project files** leave out what is the owner's: source, inventory, logs, ids.
- Checked by test: a made-up `tools.yaml` with every key read, written and read again to
  the same library; mistakes reported with their place; the frozen tool file read and
  written unchanged; a chosen row's feed in the G-code; an adaptive row refused. 227 core
  tests, 35 UI tests. Checked outside the repository, on the author's real file: 98 tools
  and 530 rows in, none left out, and the tooling library's generator makes byte-identical
  Makera CAM, Makera Studio (with the clock held) and Fusion 360 libraries from the
  original and from the file written by this app. Looked at in the browser with a pocket:
  import, export, the row list, a job in aluminium, the materials page.
- Known limits: the tool editor edits plain rows only, and none of the new tool fields;
  field logs and inventory are kept and not shown; the simulator would draw the three new
  kinds as cylinders, which nothing can reach yet; a material added in the app has no
  record in the Makera apps, and the tooling library refuses a `tools.yaml` that lists
  it; a corner-rounding bit's radius is not in a `tools.yaml`; nothing has been cut in a
  material other than wood, and no row of a profile has been run.

### The feeds model and the tool sheet (2026-11-16)

The second step of joining with `cnc-tooling-library`: its feeds model and its tool sheet.

- **Feeds model** (`feeds.rs`). The tooling library's model, number for number: nine
  material classes, five stops, the power cap that falls with spindle speed, the
  long-reach rules, the field rules for aluminium, the reshaping for adaptive clearing and
  the cautions. `tests/fixtures/feeds-reference.json` holds that model's answers for 38
  made-up tools in 11 materials at every stop, 3002 cases, and the test requires the same
  here; with one constant changed on purpose, 170 of them fail.
- **Row check** (`feeds::check_row`). A row's chip load against the material's band and a
  full slot's power against the hardest stop's cap, with a warning in words. An adaptive
  row is judged at its own stepover. The limits are the tooling library's; the wording
  and what is flagged are this app's.
- **Tool sheet** (`ToolSheet.tsx`). A page per tool in place of the dialog: every field,
  every row, the row check, the five stops with "Use these values", the field log, stock
  and source. A result or a lost cutter can be logged.
- **Needs attention** (`tools::needs_attention`). Failed and unconfirmed rows, things to
  check, tools without cutting settings or flute length, worst first.
- A material of the user's can name the material it cuts like (`feedsAs`).
- Checked by test: the reference cases; a suggested row passing its own check; the chip
  band and the cap; the attention list through a failure, a later ok and changed numbers.
  235 core tests, 35 UI tests. Looked at in the browser with made-up tools: the sheet,
  taking a suggestion, logging a failure and a broken cutter, the list.
- Known limits: profiles cannot be added or edited yet; the stops are a row of buttons,
  not the tooling library's ruler; no drawing of the cutter; the suggestions are for a
  Carvera Air and say nothing of the machine set in the app; nothing here has been cut.

### Joining with the tooling library: the phases

The phases of the join, and what was done in each. What is still to do, of this and of
everything else, is in [../roadmap.md](../roadmap.md): an item is moved from there to here
when it is done.

1. **One tool model.** Done.
2. **Feeds model and tool sheet.** Done, with the workbench's tool list and sheet matched
   as told below.
3. **Libraries for other programs.** Done on 2026-11-17. `export/makera.rs` and
   `export/fusion.rs` write what the tooling library's generators write for the same
   tools, byte for byte, with its warnings; `import/makera.rs` reads an app's export and
   offers its differences to tick. The fixtures were made by running the tooling
   library's own generators on the made-up list; the scripts that do so are kept with the
   tooling library (`scripts/inlay_cam_*.py`), since they need its code.
4. **A server.** Begun on 2026-11-18, as told under "A server" below: the server, the
   shared tool file, the API and the backups are built. Not done: it is not deployed, and
   the Python repository is not archived.
5. **What only the joined app can do.** Not started.

Parity with the workbench, reached on 2026-11-16: the list's search, chips with "only"
and "hide", four sort orders and the Needs attention kinds (`toolFind.ts`, ported with its
tests); the drawing; editing in place; the suggestion at the foot of an edited table; tool
settings at the foot of the sheet; a tool's description kept and written back as comments.

Reached on 2026-11-17:

- The suggestion's reasoning, one to one. The core gives a row everything at once
  (`feeds::suggest_entry`: every stop with and without a ramped entry, adaptive clearing
  and lubrication, the default combination, and `feeds::limits`). The reference fixture
  now holds every combination for every made-up tool and material, 16 720 answers and the
  limits, and the core must give the same. On the screen, `state/feedsView.ts` is the
  workbench's `ruler.js` and the suggestion part of its `app.js`: a row is placed by
  volume per revolution (a drill by plunge per revolution), flagged for a chip outside
  the class's band or power over the hardest stop's cap, and matched against every
  combination. Its tests are the workbench's own smoke-test cases. Differences that
  remain, on purpose: a row here always has numbers, so there is no "empty" row and no
  fill-in of blank fields; and a suggestion's stepover goes into the row in the row's own
  unit, which the workbench also does.
- Name templates (`naming.rs`, the workbench's examples as its tests), offered under the
  name while a tool is edited.
- A logged result and a wear entry can be corrected or removed.
- "Goes to" for a cutting row, and the warnings for a material a Makera app does not have
  and for a profile row an app gets for want of a plain one. Shown only once a material
  is tied to a Makera material.
- The known coatings as a pick list, and items to check added by hand.
- The Settings pages, redone as a list of four beside the page picked, each setting on
  one line with what it does beside it.

Found by testing on 2026-11-17, and since done:

- "Generate" is off, with the reason under it, while a tool of the job has no cutting
  settings for its material.
- In the arrange bar, Ctrl+Z in a field with something typed takes the typing back and
  leaves the drawing. Undo and redo put the drawing back and the inlays a deleted shape
  took along; an inlay made or changed since keeps what it has now.
- A resize the stock's edge holds back says so under the numbers. The line under the
  canvas says it gives the bottom-left corner.
- A number that is not kept says why under its field. A stepover wider than a diameter
  made smaller is marked, and the save error names its row.
- A tool's edited cutting table fits its sheet: at 900 px and under it drops the scale
  while it is edited.
- "Delete this tool…" is in Tool settings without editing too.
- The tools list is as it was left when another tab was visited.
- 300 lines of rules for replaced screens are out of `app.css`.

Facing and chamfer show their options as small pictures to pick from, in place of
dropdowns, and so does a pocket's path (2026-11-17, `PictureChoice.tsx`).

A pocket cleared side to side takes the same choice of pass direction as facing, per
shape. A chamfer's tip clearance, 0.2 mm in the code until now, is a field of the chamfer:
it is a choice about one cut and one bit, so it sits with the width and not in the
clearances. Neither is written to a file at its default, so files from before read the
same. The core's other fixed numbers were listed, in
[fixed-numbers.md](fixed-numbers.md) (2026-11-17).

Of the core's fixed numbers, five were made settings, each with the old value as its
default and left out of a file at it (2026-11-17). The machine has a lowest spindle speed
and a time per tool change, and the feeds model keeps to the machine's speeds instead of
its own 5000 to 12000 rpm. A V-carve inlay has three "finer points", closed until asked
for: the V-bit's ridge height on a flat floor, how far a relief stays below the face, and
where the fit check judges the face. Spindle power was to be a setting and is not: both
Carveras have 200 W. What counts as a good fit moved from the screens into the core, and
the screens read the core's defaults and limits from a file a test keeps true.

Drawing in the app, a first part (2026-11-17). Asked for as "vector drawing features";
of basic shapes, a pen, point editing and combining shapes, the basic shapes were chosen,
kept as plain outlines.

- Rectangle (with a corner radius), ellipse, regular polygon and star, as tools of the
  arrange toolbar: a drag on the stock draws one. The shape comes in selected with the
  tool put away, so the fields that were there already give its exact size and place.
- A drawn shape is a region like an imported one from the moment it is finished
  (`state/shapes.ts` makes the outline, `addShape` in `state/arrange.ts` puts it in).
  The project file is unchanged, and everything after the drawing takes it as it takes
  any shape. The price: a circle cannot later be edited as a circle.
- Curves are straight runs within 0.01 mm, the tolerance imported curves get. The number
  is now in the screens' code as well as the core's.
- It joins the drawing by the rule arranging already had, in both directions: inside
  another shape it is a hole there, and around parts it gets a hole for each. The second
  direction is new, and only drawing has it: a shape *moved* over a smaller one still
  only reports the overlap.
- "Arrange" can be chosen on a stock without shapes, which it could not.
- Not done: a pen, editing points, combining shapes, text, snapping. On the roadmap.

Changed the same day, at the user's request. The star tool is out: rectangle, ellipse and
polygon remain. "Arrange" is called "Edit" on the screens and in the guide, since it draws
as well; the code still says `arranging`. And the toolbar keeps its height: the
selection's numbers are always there, empty without a selection, and a drawing tool's
options lie over them. Before, the bar changed height with every selection, and the
drawing under it moved.

Found by the user the same day: a rectangle drawn around a picture could not be selected
without the shapes in it, so it could not be moved, resized or deleted by itself. Since a
drawn shape gets holes for what it is drawn around, it was the outside of those shapes,
and an outline always took along what is inside it.

A choice of three ways to select was built first (whole parts, an outline with what is
inside it, one outline alone) and found too much: the user asked for the last as the only
one. So selecting changed for imported drawings too. A click selects one outline, and the
functions of `state/arrange.ts` act on the outlines they are given and nothing else: they
let go of what is inside (`release`), act, and cut the holes again from where everything
then lies (`settle`). "Select whole parts" is gone; a part with everything in it is
selected by dragging a box around it. Outlines selected together still move as one, holes
and all.

Not done: an outline moved or resized gets no holes for shapes it newly comes to lie
around; only what it held before is looked at. Such shapes are reported as overlapping.

The red marking of shapes that lie on top of each other is gone, with its warning
(2026-11-17). It asked the user to move such shapes apart "before making inlays from
them", and nothing after the drawing needed that: an inlay is the union of its shapes,
and the core never looked at the check. A filled drawing of a disc with a star on it came
in all red, though the star cut into the glued-in disc is an inlay in an inlay. The one
case it could have warned of, two inlays cut in one go over the same wood, cannot be told
from the drawing.

A facing that trims a glued-in plug, from the inlay (2026-11-17). Facing could do this
already (wood above the surface, and an offer to fill the fields in), but the way there
was to add a facing, Shift-click the inlay's shapes and find the offer. An inlay with a
plug on a backer now has "After the glue-up" in its panel, with one button: it adds the
facing to the list as an operation of its own, set to the plug's blank, from the top of
the backer down to flush, in the plug's wood. Decided with the user: one number says
where the cut starts, the whole backer by default and to be lowered when the backer is
sawn off first; flush, with nothing left proud; not for loose inserts; an operation in
the list, not a third file of the inlay. The numbers are copies: after a change to the
inlay the facing's panel offers to set them again, as before. `trimFacing` and `trimOf`
in `state/model.ts`.

A facing may end above the surface (2026-11-17): its depth below the surface can be less
than 0, down to the wood above the surface with the sign turned, so that a plug is left a
little proud for sanding. The user proposed the negative depth; a second field for it was
weighed and left, since one number already says where the cut ends. The check in
`project.rs` took the place of "0 or more"; files from before read the same.

The glue-up as a step, and the stock step by step (2026-11-17). The user asked to see
glued-in plugs: a glue operation that adds the plug to the stock in its own colour, a list
that can be reordered, and a 3D view to step through. What was missing under that: every
file was simulated on a fresh block, so nothing carried the stock from one line of the
list to the next, and gluing is the one thing that changes the stock without the machine.

- **The model.** `timeline.rs` holds a `Workpiece`: the height map, plus one body per
  glue-up (the wood's underside, and the surface it was put on, over a window of the
  grid) and, per cell, whose wood the surface is in. A cut lowers the surface
  (`sim::simulate_onto`, the old `simulate` without the fresh block); `settle` then finds
  the owner of every cell from the last glue-up down, and where a cut went right through
  a body the surface drops to what lay under it. One height per cell is still enough: a
  3-axis cut from above sees the top only, and what is under a body is kept with the body.
- **A glue-up is a job**: `Inlay::Glue { inlay_id }`, a line of the list like the others,
  so the list is the order the stock goes through and reordering needed nothing new. It
  has no file (`build` refuses it by name). No new version of the project file: a new
  `type` is an addition. Renaming `Job` and `Inlay`, which now also hold a step done by
  hand, is left for a version 2 file.
- **Seating.** A plug on a backer is turned over and lowered until it touches the stock
  as it is at that step, by the fit check's rule (seat = highest of surface + cut). It
  rests where it rests: not pressed to the designed depth, so that a plug held up shows
  as standing proud. Over 0.25 mm proud the step says so; less is what a tip flat leaves.
  Loose inserts are rasterised from their outlines and rest on the highest wood under
  each. For this a flat plug on a backer now has a `frame`, and loose inserts an `origin`,
  in `Built`.
- **What comes out.** `timeline(project)` builds each line's stock file, runs it on the
  one block, and keeps a snapshot after each line: heights and owners thinned to 600
  cells a side, the way the 3D view thinned them. A line that cannot be built leaves the
  block as it was and the rest go on. The simulation's own check, "a rapid move goes
  through the stock", now also finds a file that travels through a glued-in plug.
- **The screens.** "The stock, step by step" in the panel; a stage tab with the list as
  buttons and a slider over the 3D view. `Viewer3D` takes owners and colours, and keeps
  its camera in an object its parent holds, so that stepping does not reset the view. An
  inlay's "After the glue-up" became "The glue-up, and after it", with the glue-up first.
- Checked by test: a backer plug glued in and faced flush, with the plug's wood inside
  the shapes and the stock's around them; a V-carved plug's seat; loose inserts; a pocket
  cut through a plug into the stock; a glue-up before its pocket, twice, and of an inlay
  that cannot be built. In the app: a V-carve inlay with glue-up and trim, stepped
  through.

Not done, and on the roadmap: files from the order of the list in place of the tick
boxes; the trim's height read from the stock; only the changed line and those after it
worked out again; the backer's overhang drawn as it is.

Files from the order of the list, and a facing that takes its height from it
(2026-11-17). The second stage of the above.

- **One file per run.** The jobs from one step done by hand to the next are one file,
  since the machine stops there anyway; `timeline::file_numbers` says which. The tick
  boxes and "One file for the stock" are gone, with `previewCombined`. What they could do
  that this cannot is leave a line out of the file; a line still has its own file.
- **The file that is shown is the file that is cut.** The timeline no longer runs each
  job's own file: it joins a run (`build::join`, the body of the old `build_combined`,
  which is kept for its tests) and runs that. To stop after every line it has to find the
  lines of each part again, which arc fitting and the dropping of a tool change make
  impossible to count. So the joined program has a comment where each part begins
  (`Move::Comment`, "Step 2: name"), and the part is every line from its comment to the
  next. The comment is also what someone reading the file at the machine wants. A run
  with a line that cannot be built is joined from the rest, to show them, and marked not
  complete, so that it is not offered for download.
- **Names.** Every file is named by `build::project_file_name`: `<project>-NN-<what>.cnc`,
  where NN is the place in the list of the file's first entry and `what`
  (`build::stock_file_label`) is `build::cut_label` of the entry when the file cuts one
  (its name, and for an inlay its part), "stock" for a whole stretch of several, and
  "<first> and N more" for some of a stretch.
  So a file has one name whether it is made in its step's panel, the Files tab or by an agent.
- **A facing's height from the list** (`aboveAuto`, `build::facing_start`). The trim held
  a copy of the inlay's numbers and offered to set them again. Now it can take the height
  from the jobs before it: by the inlays' own numbers, not from the simulated stock.
  Decided so because a file must not depend on a simulation having been run, and because
  the two differ only when a plug does not seat, which is then a matter for the user. The
  simulated stock is still asked: a facing that starts lower than the wood stands gets a
  warning with the difference. The trim an inlay adds has it switched on. The margin is
  still a copy.
- The sentence "the simulation shows the stock only" is out of a facing's warnings: it is
  not true of the stock step by step.
- Checked by test: a run of two jobs as one file with one tool change, its two stretches
  cut apart at the comment, the stock after each; file names; an incomplete run; a
  facing's height after, before and without a glue-up and after an earlier facing; the
  warning for a start that is too low. In the app: two files around a glue-up, and the
  facing's panel.

The stock step by step is a tab, and the panel's section for it is gone (2026-11-17). The
user found the way in hidden: a button far down the panel, and a glue-up that could only
be added from the foot of an inlay's panel. Now "Stock, step by step" is a tab beside
"Drawing" as soon as the list has a line, and works the stock out the first time it is
opened; "Glue-up" is a tile under "Steps done by hand" where inlays and operations are
added. The user then asked whether the panel's section was still needed. It was not: what
it held went into the view. The lines of a file stand in a frame with the file's download,
"Generate again" is beside the slider, and the file's time, tools and warnings open under
the line that is shown. A result that is out of date is not made again by itself, since
that takes seconds: the view says so and holds the downloads back.

The files are a tab of the panel (2026-11-17). Download buttons among the step buttons
made the stock's view look poor, the user said, and asked where else they could go. Three
places were built and looked at in turn: a tab of the stage with a sheet of cards, a menu
at the end of the row of tabs ("better"), and then, at the user's wish, a tab of the
panel on the right, beside "Inlays and operations". "Files" lists in the order things are
done: the files for the stock, the glue-ups, and now also every inlay's plug or insert
file, placed before the glue-up that needs it, which until then could only be had from
the inlay's own panel. For that `timeline` returns `parts`: it simulated the plugs it
glued in anyway, and now does so for every inlay. A row has the file's time, tool changes
and checks, its warnings folded away, and its download; the tools by name and the board's
size are left to the inlay's or operation's own panel. The files are made the first time
the tab is shown. The stock's view keeps the frames around the lines of a file and nothing
to press but the steps.

Jobs are steps, and a project file is version 2 (2026-11-17). The third stage of the
stock step by step. What the list holds was a `Job` with what it does under `inlay`,
names from when the app made inlays only; by now it also held plain operations and
glue-ups, and `Inlay::Facing` read badly. In the core and on the screens it is a `Step`
with a `task` (`Task::Vcarve` … `Task::Glue`), and a project has `steps`. "Inlay" is left
for what is one: `isInlay`, `TrueInlay`, the inlay a glue-up names by `inlayId`. The
timeline's record of how a step went is a `StepRun`.

The project file follows, which is not an addition: `formatVersion` 2, with the first
migration the format has had (`project::steps_from_jobs`: `jobs` to `steps`, each `inlay`
to `task`). Projects in browser storage are file text and go through it when opened; they
are written back as version 2. `project-v2.json` is the fixture for it, and the two
version 1 fixtures still have to load: one test holds that the version 1 fixture comes
out as the version 2 one. An older build of the app refuses a version 2 file.

Done as one mechanical renaming with the compilers and the tests as the check, and by hand
where a name stood for two things: a step of the list and its run in the timeline. The
names of CSS classes were left (`job-row`), since the stylesheet has a `.step` of its own.


Four things left over from the stock step by step (2026-11-17).

- **Sawing the backer off is a step** (`Task::Saw { inlay_id, leave }`), done by hand like
  a glue-up, so it splits the files too. On the stock it lowers the plug's wood to `leave`
  above the surface; where all of that wood was higher, as the backer is over the saw
  gap, nothing is left and the surface is what lay under it. `leave` starts at the
  inlay's saw gap, the most a saw running in the gap can leave. The height a facing takes
  from the list goes down to it.
- **A facing's height from the stock.** `aboveAuto` went by the inlays' numbers, and the
  simulation warned when a plug stood higher. In a file for the stock the facing is now
  built for what stands on the stock where it cuts (`build_with`, `Workpiece::top_in`),
  rounded up to 0.01 so that the first pass starts in the air. For a facing that is not
  the first part of its file, the parts before it are run on a copy of the stock first,
  each from its own file. The facing's own file keeps the inlays' numbers: it is made
  without the stock.
- **Only what changed is done again** (`timeline::Cache`, held by the wasm module). A
  step's outcome hangs on everything that is not a step and on every step up to it, a
  glue-up or sawing also on its inlay; that chain is hashed into one key per step. What
  is kept per key: the step's problems (lines counted from where it begins, since a tool
  added later in the same file moves them), warnings, seat, snapshot, and for the last
  24 steps the stock after it. A new pass finds the first step whose key is unknown,
  goes back to the nearest kept stock, and goes on from there. Builds and plugs are kept
  by what they hang on. The files are joined every time: their names and tool lists hang
  on the whole list, and joining is cheap beside cutting.
- **Glued-in wood as a body of its own in 3D.** A snapshot also has, per cell in such
  wood, its underside and the surface it was put on. The board is drawn as what lies
  under the wood; the wood's top is drawn over it, level to its edge where it stands off
  what is beside it, with a wall down to its underside, and running on into the board
  where it sits in it. So the saw gap shows under a backer, and a V-carved plug sawn off
  above the surface shows the wedge under its rim.
- Checked by test: sawing, before and after its glue-up and twice; a facing's start on a
  plug that lies 2 mm high, and after a facing before it in the same file; a second pass
  with nothing changed, the last step changed, a step added, the inlay changed and the
  stock changed, each against a pass from nothing. In the app: glue-up, sawing and trim
  stepped through and turned.

Three more of them (2026-11-18).

- **A trim's margin follows its inlay** (`marginAuto`, `build::facing_margin`): the widest
  plug margin of the inlays the facing's shapes belong to, in place of a copy made when
  the trim was added. The trim an inlay adds has it switched on. Such a facing hangs on
  those inlays, so they are in its key, and it is done again when they change.
- **A facing's own file starts on the stock too.** `previewPart` asks
  `timeline::starts_above`, which takes the stock through the list from what the cache
  holds, and builds the file for that height. The first time that costs what the whole
  list costs; after it, and after "Stock, step by step" has been opened, next to nothing.
  The panel still shows the number the inlays give, which needs no simulation.
- **The underside of glued-in wood** is drawn, a shade darker, and its walls end on it
  corner by corner in place of the lowest point of the square.

### Text that explained (2026-11-18)

The roadmap's item on the blocks of text in the panels. Counted before: 144 blocks of
hint, muted or warning text in the components, about 1,870 words, 1,040 of them in
`DesignPanel.tsx`. Read one by one they were seven things in one grey style: what a word
means, what the numbers give, why an option exists, how the order of the list works,
where something is on screen, something said before, and something wrong. Each has its
own cure, so there are four of them and not one.

- **Cut.** Pointers to what is on screen and repeats are gone, and what was left is a
  sentence each. The rule kept since: a line that is always on screen reports something
  (a number worked out, a warning, a thing to do), and never explains.
- **Help on demand** (`HelpTip`, `help.tsx`). A "?" beside a label opens a card: a
  title, a line or two, and a small picture where one says more. It shows while pointed
  at or focused, stays on a click, and goes on Escape, a click elsewhere or scrolling.
  The entries are in one file, keyed as the setup's fields are where they are a setup's,
  so the "Toolpath defaults" page of the Settings reads its lines from them too. The column
  headings of Materials and Profiles use it in place of a `title`. `NumberField` takes
  `help` for what explains and keeps `hint` for what the number gives; it is a `div`
  with a `label` for its input now, so that the mark is not part of the field's name.
  A strip at the foot of the panel showing the help of the focused field was mocked up
  too and not built: nothing on a field says it has help, and there is no foot outside
  the panel.
- **Drawn.** A chamfer is a section through the edge with the bit against it, to scale
  (`ChamferDiagram`, with `edge_cut`'s numbers): width and height of the bevel, the
  tip's clearance and depth, the room beside the edge, the wood that must be gone dashed;
  a corner-rounding bit with its radius. The field being typed in marks its numbers
  (`onFocusChange`), and the inlay's cross-section does the same.
- **Said by the screen.** "After the cut" in an inlay's panel is a row for each step that
  follows (glue-up, sawing the backer off, the trim), each in the list or offered, in
  place of three paragraphs round a button.
- **Before cutting, and notes.** A file's "things to know before cutting" were two kinds
  in one list. The core now keeps them apart (`Built.before`, `Built.warnings`): what
  to do before the file is run, each line one thing to do and said first (a spoilboard,
  tape, clamps, the size of board, a test piece in a material other than wood), and
  notes on what it cuts, which ask for nothing. The panel shows the first and keeps the
  second closed. The texts are shorter; none was dropped.
- Not built: an "Explain" switch that hides every explanation, which hides the wall and
  leaves it the explanation.
- Checked: 277 core tests, 89 UI tests. In the app: the tips on an inlay's panel and the
  Materials page, the rows, the marked dimension, and a chamfer with a 60° V-bit. The
  two lists of a file were looked at with made-up lines only, not on a generated file.

The rest of it, the same day.

- **Less, not more.** Tips and hints that said what a label already says are gone: the
  material, the wood's colour, the order of end mills, which bit bevels and which
  rounds, the cut past the bottom, the board round a cut-out plug, and the Makera, Note
  and Rows headings of the Settings tables. A tip is for what a label cannot say.
- **Facing in section** (`FacingDiagram`): the wood above the surface, what comes off
  and the margin, with the field being typed in marked. Heights follow the numbers,
  widths are a sketch. It takes the place of two lines of text.
- **Steps done by hand** have one line, "By hand, with no file", and a "?" for what
  their place in the list means. A step in the wrong place still says so.
- The mark follows the last word of a label that takes two lines, and fields side by
  side keep their boxes on one line.
- Notes for after the cut (tabs to cut, a plug to glue in face down) stay with the notes
  on a file: a third list was weighed and not made, for two kinds of line.
- Put off: the Tools tab. On the roadmap.
- Checked in the app with made-up tools: every picture card, the Profiles headings, a
  chamfer with a corner-rounding bit, the facing drawing, the glue-up and sawing panels,
  and both lists on generated files, in an operation's panel and in the list of files.

### The starter set, offered (2026-11-18)

- "Add the starter set" on the empty Tools tab and under "Import and export"
  (`starterLibrary` in the wrapper, `addStarter` in `model.ts`). It adds a tool only
  when the list has none of its id or name, and a material or group only when the list
  has none of its key: nothing that is there is changed, and a second click adds nothing.
- Each added tool carries a line saying its cutting settings are a starting point,
  untested here, unless it had a line of its own.
- The two profiles are left out: no starter tool has a row on one.
- The app does not name the maker of the bits in what it says about the set. Ten
  remarks in `starter-tools.json` that did were reworded; the product pages the tools
  link to are as they were.
- Filling an empty list by itself was weighed and not done: the list would then claim
  tools its owner may not have.
- Checked: 2 UI tests of `addStarter`; in the app, 50 tools added to an empty list and
  none on a second click.

### Chamfers in passes the row is set for (2026-11-18)

- **What was wrong.** A chamfer went down in equal steps of the row's stepdown on one
  track. A V-bit's row is sized for a full groove one stepdown deep (`slot_area` in the
  feeds model), but a chamfer's pass takes a strip as wide as the bevel already is, so
  the last passes took 1.5 to 3 times that: 2.9 times on the last of six passes of a
  2.5 mm bevel with a Ø6 90° bit at 0.5 mm. And a bevel wider than the flank was refused.
- **Planned in section** (`ops/chamfer.rs`). The edge is cut in a section square to the
  outline, column by column, and every plan is run there: what each pass takes, and
  whether the bit's uncut part above its cutting edges would meet wood. Above the
  flutes the bit keeps its shape: a V-bit's cone goes on to its diameter, a
  corner-rounding bit's quarter circle to its top. Two limits, both the row's: no pass
  more than a stepdown deeper, and none taking more than the groove
  (`feeds::groove_area`). Equal steps were not kept as an option: the choice would be
  between within the row and up to three times over it.
- **One track** where the bit can: full stepdowns while the edge is narrow, then
  shallower, as evenly loaded as that number of passes allows, so that the last is not a
  sliver. The same for corner-rounding bits, whose groove is the quarter-round corner.
- **Layers** where it cannot: a bevel wider than the flank, or than short flutes reach.
  Layers of equal depth, at most a stepdown; in each, tracks from the one whose flank
  lies on the bevel out to the one beside the edge, close enough that the ridges they
  leave stay below the next layer's uncut part. The layer depth is the deepest at which
  every pass fits, found by trying. About 1.5 to 1.8 times the fewest passes the wood
  would allow, so the file and the panel name a V-bit of the same angle in the list that
  would cut it from one track. A corner-rounding bit whose flutes stop short of its
  radius is refused.
- **Shown.** The chamfer's drawing has a band for the wood each pass takes, from the
  core's plan (`chamferPlan` in the wrapper); the caption says how many passes and how
  far they go down, or how many layers, with a "?" for the rule. The error that a bit
  is too narrow is gone.
- **Paths.** `follow_depths` in `ops/profile.rs` runs the planned depths round each
  track, straight down at the start of each round; between tracks the bit lifts.
- Checked: 8 core tests of the plan (both limits, the uncut part clear, the bevel or the
  rounding to 0.02 mm, short flutes, layers), 2 of the files (the steps from the G-code;
  a 6 mm bevel in layers, against the simulated stock); 91 UI tests; the drawing and
  the picture card rendered for a one-track bevel, a layered one and a rounding. Not
  yet cut on the machine, and not looked at in the running app.
- **After a browser test and a review, the same day.**
  - The simulation refused every layered bevel deeper than the bit's flutes: it held
    the tip's depth against the flutes. For V-bits and corner-rounding bits it now
    asks what the planner asks, whether the part of the bit above its flutes would
    have to take wood (`HeightMap::rubbed`), allowing a cell's width up the flank. End
    mills keep the plain check. A V-bit plunged past its flutes into solid wood is
    still reported; a chamfer run on its own over a fresh block, with wood beside the
    edge where the cut is meant to have been, is reported too, rightly.
  - The groove follows the kind of bit (`feeds::groove_area`), not its shape: a V-bit
    with a 1 mm flat was taken for a corner rounder and given a tenth of its groove.
  - Layered bevels take the layer depth with the fewest passes that fits, not the
    first. Where a layer's tracks leave ridges, a pass over one cuts deeper than a
    stepdown in that column; it takes a sliver there, within the groove, and was left
    so: holding every column to the stepdown put a pointed bit's tracks 0.17 mm apart.
    The rule is that each layer is at most a stepdown below the last.
  - A larger bit is named from its geometry alone (`one_track_width`), without
    planning it; the panel plans again only when the chamfer's task, wood, rows or bit
    change, and shows no plan for numbers it was not made for.
  - A corner-rounding bit's groove is that of a 90° cone of its height, flat tip and
    all, as the feeds model reads the bit, not the quarter-round corner: held to that
    corner, an R3 bit on a 1 mm stepdown took 10 passes and an R6 one on 0.2 mm 894,
    against 3 and 30 in equal steps. Now 3, and about the stepdown's count where the
    stepdown is shallow, with the load spread over them.

### The starter set from the start page (2026-11-18)

- The first step of the start page, "List your tools", has "Use the starter tools"
  beside "Add tools" while the list is empty. It adds the set as the Tools tab does
  (`addStarterSetHere` in `files.ts`) but stays on the start page, where the step is
  then ticked and the next one, the drawing, is the one marked to do.
- Checked in the browser: on a fresh start the button adds 50 tools and the step is
  ticked; with tools in the list the button is gone and "Open tool list" is as before.

### A server (2026-11-18)

Phase 4 of joining with the tooling library, whose workbench was a Python server with the
tool list in a `tools.yaml` on it. Here the app stays what it is, static files that work
from any web host, and a server is something the same build can be served by.

- **The server** (`crates/inlay-server`). A small Rust program on the core: it serves
  `web/dist` and keeps `tools.json` in a data folder. Rust, so that the file is checked,
  the libraries for other programs written and the feeds model asked by the same code the
  page runs as WebAssembly; nothing of them is written twice. Threads and no async
  runtime: the load is one household. HTTP was `tiny_http` at first and is now the
  server's own `http.rs`, see the review below.
- **The file is the app's own tool file**, the text that "Export a tool file" writes and
  that browser storage held. No new format, and the page needs no second way to read or
  write its list. The Python workbench edited the lines of a YAML file in place to keep its
  comments and layout; a JSON file written whole by one writer has neither to keep, so a
  write here is: read, change the tool list, check, write.
- **The page finds the server** by asking `api/health` at start. With the server's answer,
  everything is read from and written to the server in place of browser storage; on a
  static host the question gets a 404 and nothing changes.
- **One or the other, never a mix.** First built with only the tool list on the server,
  as the roadmap had it, and projects, machine and defaults left in the browser. The user
  asked for no such hybrid, the same day: where things are kept is one answer for all of
  them. `storage/home.ts` is that answer, asked once, and the one way to storage for the
  store, the header and the file actions: `db.ts` under it in a browser, `server.ts` on a
  server. Projects are project files in `projects/`, by id; the machine, the inlay
  defaults and the last open project are texts in `settings.json`, as they were in the
  browser's store. What the screens remember (the tool list's sort and chips, where a
  suggestion was left) was in local storage from three places: it goes through
  `storage/view.ts`, and on a server is one more setting, read at start. Checked in two
  browsers that share nothing: the second opens the project the first renamed, with the
  first's sort order, and neither has anything in its own storage.
- **Projects are not checked by a token.** The last write is kept, as between two tabs of
  one browser before. A project saves itself three times a second while it is worked on,
  and a refused save would have to be merged or dropped in the middle of drawing; the
  tool list is where two writers are expected, since agents write to it. A project
  deleted is moved to `backups/`, since "this cannot be undone" is harder to stand behind
  on a server others use.
- **Writes are checked by a token**: the SHA-256 of the file. A write names the token of
  the file it changed, and is refused with `409` when the file is no longer that one. This
  is the tooling library's rule. The page, refused, reads the list again and says that its
  last change was not kept; it also looks for a newer list when it is come back to, and
  once a minute, so that this is rare.
- **The API** (`api.rs`, [../api.md](../api.md)). For the page: the whole file, read and
  replaced. For agents and scripts: a compact tool list with a word search, one tool, a
  patch of one tool, add and delete, a row's log entry, the feeds model's numbers for a
  row, what needs attention, and the libraries for the other programs made on the spot.
  Every write takes a dry run and answers a diff of the file on request, since the agent
  brief's rule is that the owner approves the exact diff. A patch is a JSON merge patch of
  the tool as the file holds it, with cutting rows by key; a key the model does not have is
  refused (`serde_ignored`), because a misspelt key would otherwise vanish in silence.
  The tooling library's `/check` routes, its `generate` with a `build/` folder, its import
  routes and its patch grammar of `op`s are not here: a dry run flag, libraries on demand,
  the app's own import, and the merge patch take their places.
- **Backups.** The file as it was, before every write that changes it. The page saves on
  every change, so "the last 20" of the tooling library would be gone in an afternoon: the
  newest 30 are kept, and of older ones the last of each day, for 60 days. Putting one
  back is a `GET` of it and a `PUT` of the file.
- **No login**, like the workbench, with its guards: only `localhost` is answered unless
  told otherwise, and a write needs a header that another site's page cannot send.
- `Dockerfile` and `compose.yaml` build and run it with the data folder as a volume.
  [../agent-brief.md](../agent-brief.md) is the workbench's agent prompt for this API,
  and [../server.md](../server.md) shows how the server works, with diagrams.
- **Reviewed and tested by three other agents the same day**, one reading the server, one
  the page, one sending the running server whatever might break it. What they found and
  what was done:
  - A `Content-Length` of 99999999999 ended the process, whatever else the request was:
    `tiny_http` allocates what a request claims when it lets an unread body go. It also
    has no time limit on a read and no limit on a header. So HTTP is now `http.rs`, some
    two hundred lines over the standard library: one request on a connection, a body by
    `Content-Length` up to its route's limit, thirty seconds for any read or write, a
    thread for each connection up to 512. With 200 clients stopped in the middle of a body
    the server answers as before.
  - A tool file that could not be read could not be replaced through the API either,
    which is how a backup is put back. `PUT /api/library` now goes over it, by the token
    of its bytes. Settings that cannot be read are moved to `backups/`.
  - A `?dryRun=1` on a route that reads `dryRun` from the body was passed over, and the
    write made. A query parameter a route does not read is now refused.
  - The page wrote the default machine and inlay defaults to the server when its read of
    them at start had failed. Nothing read at start is written back until it is changed.
  - A change waiting behind a refused one was written over the list just taken from the
    server, undoing someone else's change without a word; a list asked for before a save
    and arriving after it put the older list on screen. Both are now let go.
  - What the screens remember was written whole from one browser's copy. Each write is
    now this page's choices over what the server has at that moment.
  - Smaller: a backup is never thinned in the write that made it, whatever the clock
    says; a deleted project's file is named to the millisecond; `Host` is compared without
    regard to case.
  - Not found: a way out of the data or web folder, a way in for a page of another site,
    a write that loses the race and is kept all the same (30 at once: one kept, 29
    refused).
- Checked by test: 37 in the server, on the routes as functions over a folder with the
  starter set (reads, patch, misspelt keys, conflict, dry run, backup and putting it back,
  log, add and delete, suggestions against the core, the exports against the core, the
  guards, projects, settings, an unreadable file put right) and on the store (backup names, thinning, UTC dates) and on `http.rs` (lengths, refusals). In a browser against the
  running server: the starter set added in the page and found on the server; a tool
  renamed through the API shown in the page when it is come back to; a change made in the
  page over a list changed meanwhile refused, said, and the next one kept.
- Known limits: deleted projects in `backups/` have no route and are never thinned; a
  material whose key has an `@` in it cannot be given a new row by a patch; a project's
  32 MB are read before the write is checked for where it comes from; nothing moves what a browser holds to a server but files, by hand; a
  project open in two browsers is the last one saved; saving a project reads it back from
  the server first, to tell a change from none; a refused change is dropped, not merged, though two changes to different
  tools could both be kept; materials, profiles and groups are changed through the API
  only by replacing the whole file; the server's suggestions are for a Carvera Air's
  spindle, since the machine is a browser's setting; the page does not say when the
  server is out of reach until something is saved; the Docker image was built once and not
  run behind a proxy.

### Later the same day, from the commits (2026-11-18)

Written afterwards from the commit log, for work this file did not record at the time.
What each does is in its commit message and in [../guide.md](../guide.md); the reasons
are not written down.

- **A contour can start below the surface**, and its side is chosen from pictures. A
  project's copies of tools are matched to the tool list by their details.
- **A project keeps a number for each of its tools** (`toolNumbers`), shown on a Tools
  tab of the panel with each bit drawn. Every file calls for a tool by that number, names
  a bit once, and leaves it in the spindle from one step to the next.
- **The Files tab is Export.** What to cut is ticked line by line, and the ticks on one
  board come to one file; a project's files are numbered in the order they are cut. This
  is the roadmap's "a line left out of its file".
- **A pocket and a chamfer can start below the surface**: a start depth beside the
  pocket's depth, an edge depth beside the chamfer's width.
- **Outlines that cross or touch each other import whole**, one lying on the other; only
  an outline wholly inside another is cut out of it.

### The stock's material, and a profile and numbers for each bit (2026-11-18)

The user asked for a profile chosen for each operation, for the material to be said once
for the stock, and for a tool's settings to be changed for one operation. Three roadmap
items, built together after mockups: of three ways to change the numbers the user took
"a line of numbers, and fields on Edit"; of the ways to choose a profile, first a word in
that line, then, once it was on screen and did not read as a control, a labelled list,
and last a button for each profile.

- **The material is the stock's** (`base.material`). Every step had one, which let two
  operations on one board disagree. A step's `material` is kept for one thing, the wood
  of an inlay's plug or insert, since that is cut from another board.
  `Project::cut_material` is the one place that says what a cut is in: the stock's
  material, except for a plug, and for a facing that starts above the surface over an
  inlay's shapes, which trims that inlay's plug and is in its wood. That rule takes the
  place of the copy of the material a trim was given when it was added. `stepMaterial`
  in `model.ts` says the same for the page.
- **The project file is version 3.** A meaning changed, so the version did. A version 2
  file gives the stock the material of its first pocket, contour, chamfer or facing of
  the stock itself, else of its first inlay, whose pocket was cut in it. Where two
  operations of an old file were in different materials, one of them changes: the file
  could not have meant both.
- **A step changes numbers of a bit's row** (`cutOverrides`, by tool id): any of speed,
  feed, plunge, stepover and stepdown. A number left out is the row's, so tuning the row
  in the tool list still reaches the step. `Context::tool` in `build/context.rs` hands on the row
  with the changes worked in, and refuses a speed over the machine's top and a stepover
  wider than the bit, as it does for a row. The cut that frees a plug runs the plain row
  untouched: it is a full-width slot, and a change meant for clearing must not reach it.
- **A profile for each bit** was there already, as `rowProfiles`, behind a list that only
  appeared for a bit with such rows. It is now on every bit's card.
- **A bit starts on the profile for its operation** when it is chosen
  (`withDefaultProfile`), where it has such a row for the material. The profiles are the
  user's own, with names of their choosing, so the match is by words in the key or name:
  "face" or "facing" for a facing, and so on, and "Full width" for a contour. The page
  does this and writes the choice into the step; the core never guesses, and a bit
  chosen earlier is left alone. Never an adaptive profile.
- **The card** (`BitCut.tsx`): a button for each profile when there is more than the
  plain row, the row's numbers on one line with those the step changes in blue, and
  "Edit" for a field per number. Under a single tool's list, and across the full width
  under each line of a list of end mills.
- Two mistakes on the way, for whoever edits here next. The card's class was first
  `bit-cut`, which the tool drawings already use; it is `bit-card`. And two writes to one
  file a moment apart left the dev server on the first: the page then showed no cards at
  all though the file was right.
- Checked by test: in the core, the version 2 and 3 fixtures, the stock's material taken
  from old files, a pocket in the stock's material and a plug in the inlay's, and a file
  cut at the numbers a step changes; in the page, what a step is cut in, the profile a
  bit starts on for each use, and changes taken along when a tool's copy is linked to the
  list. In the browser: the card on a pocket, a changed feed reaching the generated
  file, the reset, and the stock's material field.
- Known limits: the profile buttons were seen with made-up profiles only; an inlay's
  pocket and plug share one set of changes; changes for a bit no longer in a step stay
  in the file; a changed number is not put to the feeds model; a pocket cut into a
  glued-in plug takes the stock's material.

### Layers of the drawing (2026-11-20)

- **The model**: `Design.layers` (top first: id, name, `hidden`, `locked`, `color`) and
  `DesignRegion.layer`. Both have defaults and are left out of a file when they say
  nothing, so a drawing without layers is one layer with the id 0, old files read as
  they are, and opening one does not change it. No new file version.
- **Holes are within a layer** (asked for). In the page, `links` and `openHoles` of
  `arrange.ts` only pair shapes of one layer, and `addShape` takes the layer drawn on. In
  the core, both importers join and nest outlines layer by layer. The build goes by
  region ids and needed nothing.
- **`moveToLayer`** closes the holes the shapes filled, then opens holes on the new
  layer both ways: the moved shapes into what is around them, and what was there into
  the moved shapes. A shape that comes between another and its hole is left lying on
  top, as `addShape` and a drag leave it.
- **The screens**: `Layers.tsx` holds the list over the drawing's corner, the menu a
  right click opens (the canvas's first), and the toolbar's "Move to layer".
  `shapeActions.ts` holds what the toolbar, the keys and the menu all do. Layer changes
  go through `editDrawing`, so undo covers them, hiding and locking included. The store
  drops from the selection what is on a hidden layer, or on a locked one while editing.
- **Colours**: seven, by the layer's id unless one is chosen; the line is the colour
  darkened on light wood and lightened on dark wood, by the theme beside the stock. With
  one layer the lines stay the ink they were. The blue dashes of a shape an open
  operation uses stay blue.
- **Importing**: DXF layers by name; Inkscape layers by label, found with a second parse
  since the SVG reader keeps a group's id only. "Add drawing…" puts a file without layers
  on a layer named after it.
- Two things done otherwise than first said: the menu lists the layers themselves under
  a heading, not in a submenu, and the toolbar's groups stand 5 px closer so that the
  first row still fits with one more button.
- Checked by test: in the core, layers in the project file and their validation, and
  both importers; in the page, 18 tests of holes, moving, the list and "Add drawing".
  In the browser, on the sample drawing: a new layer named, a shape moved by right
  click, the colours on maple and on walnut, selecting a layer, hiding one, and the
  project saved. Not tried in the browser: a file with layers imported, dragging the
  list into another order, lock, the colour choice, the toolbar's menu, delete.
- **Tried by four testers** in the browser, each on a part: the list, moving, importing,
  and layers with inlays. Found and mended: the arrow keys in an open menu also nudged
  the selection; an SVG layer whose lines did not close came in empty; lines too faint
  on woods of middling lightness, for which the shade is now worked out against the wood
  itself (`edgeOn`, 3.5 to 1 at least on the eight woods); the list over the zoom buttons
  in a narrow window. Then the smaller things: the list is dragged by its heading, the
  focus stays where it was after a rename, a move or a menu, the colours close on
  Escape, a name another layer has gets a number, a step says how many of its shapes are
  hidden, and an Inkscape layer that is hidden is named after the import. Last, the
  editing toolbar in a narrow window, which took five rows at 820 px wide before layers
  too: the panel beside the drawing gives way while the drawing is edited, turning by an
  angle and scaling by a percentage wait behind a "more" button, and the number boxes
  shrink. Three rows at 820 px, two at 1000 px, and at 1280 px it is as it was.

### The server in use (2026-11-21)

The server took the tooling library's workbench's place, and the Python repository was
retired. Its four known gaps were then closed.

- **Two changes to the tool list are both kept.** A write the server refused, because the
  list changed there since the page read it, used to be dropped. Now the page merges three
  ways (`web/src/state/merge.ts`): the version it last held, its own list, and the
  server's. Items are told apart by id or key, and so are a tool's cutting rows; a list
  that both sides added to at the end, as a log is added to, keeps both sides' entries.
  Where both changed one value, the server's is kept and the page names the tool, since
  the page cannot know which of the two was meant, and the server's may be a cut that was
  logged. Merged on the page rather than on the server: the page already sends the whole
  file, and the server keeps no history of versions to merge from but its backups.
- **A project open in two places.** The page keeps each project as it last read or wrote
  it (`bases` in `store.tsx`). A save over something else stops, and a bar asks: keep
  both, use the other, keep mine. The server gives a project an `ETag` and takes
  `If-Match`, so two saves at the same moment are told apart too; without `If-Match` it
  keeps the last write as before, for scripts. The check is on the page, so it works
  between two tabs of one browser as well.
- **Materials, profiles and groups one at a time** through the API
  (`crates/inlay-server/src/api/lists.rs`), through the same write as a tool, with token,
  dry run, diff and backup. A material or profile that a tool names is not deleted; the
  answer lists those tools. Hardwood and softwood need no entry, so theirs may go.
- **The server out of reach** is said at the top of the page, in place of where things
  are saved. Every request notes whether the server answered; out of reach, it is asked
  again every 2 seconds, doubling up to 30, and when it answers the project, the tool
  list, the machine and the inlay defaults are saved again. Closing the page asks first.
- Checked by test: 5 new tests of the server's routes; 9 of the merge. In the browser,
  against a running server: a change to one tool made through the API and another made in
  the tool sheet were both kept, and the same field changed in both named the tool; two
  browsers on one project, where the second showed the first's change when it was come
  back to, asked when both had changed it, and kept both, then its own; the server
  stopped and started, with a change made meanwhile saved when it came back.

### An agent writes to the tool list (2026-11-21)

- **`tool_log_cut` and `tool_row_set`** (`web/src/agent/commands.ts`), the two writes a
  person makes to a tool after a cut. Both name a row as the server's API does, `material`
  or `material@profile`, refuse a key they do not take, check the tool with the core's
  `validateTool` and the whole list as a saved file is checked, and take `dryRun`. A row
  change is checked against the machine's top speed, answers the feeds model's check of
  the new numbers, and is made only once the user allows it in a dialog that shows the
  change and the model's warnings. Logging does not ask: it adds to a history and changes
  no number the user runs. Each is one `setTools`, so on a server it is saved, and merged
  with changes made elsewhere, as an edit in the tool sheet is. A tool that only a
  project carries is not changed: it is not in the list.
- **The command list ships with the relay** as `mcp/src/commands.json`, so that the first
  start lists the page's tools before any page has connected. A test in the page,
  `agent/commands.test.ts`, holds the file to what the page says (a file snapshot;
  `vitest -u` writes it). A list the relay remembers from a page goes before it.
- Checked through the relay with a page on a running server: a dry run, a cut logged,
  a row and a key that do not exist, a speed over the machine's, a change declined and
  one allowed, which reached the server with the log entry.

### The tool list's leftovers, and DXF blocks, binary DXF and wider gaps (2026-11-21)

- **A tool's sheet while read.** The suggestion shows for the row whose numbers were
  opened, as it does while editing; "Use suggestion" starts editing with the values in.
  A name typed by hand is checked, a moment after typing stops, by the core's
  `naming::cam_name_problem`, the check the suggested name had, and only for a tool that
  goes to Makera CAM. A corner-rounding bit whose radius is not half its body less its
  tip is warned about (`radiusMismatch` in `model.ts`), since a `tools.yaml` keeps the
  diameters and would give the other radius back.
- **Fusion 360 by group is one `.zip`** (`web/src/util/zip.ts`), stored without
  compression, so no library is needed, with UTF-8 names. Names are folded with NFKC in
  the page (`String.normalize`), which the core would need a crate for; what folding
  makes unfit for a file name becomes `_`, and two names that are one whatever the case
  get a number. Checked with Python's `zipfile`.
- **A `.tlslibrary` dropped on the window** opens the same dialog as the menu; the
  dialog moved into the store so that a drop on any tab can open it.
- **DXF blocks** are placed by their `INSERT`s, with the full affine of position, scale,
  rotation and rows and columns, nested to 16 deep, and the layer-0 rule of AutoCAD.
  **Binary DXF** is read into the text form's pairs (`import/dxf_binary.rs`), the type of
  each value from its group code as ezdxf's table gives it, so one reader serves both.
  A DXF is now handed to the core as bytes. The test drawings gained one of blocks and
  two binary files, R2000 and R12, written by `tools/make_test_drawings.py`. They were
  not opened in another program: a check with ezdxf was not run.
- **Wider gaps.** When outlines were left open, the import tries 0.02 to 2 mm, stopping at
  the first that closes them all, on drawings of up to 4000 pieces, and the report offers
  that gap with how many it closes. Taking it brings the one file in again with the gap,
  in place of what it gave: offered only when the file set or replaced the drawing, or
  gave no shapes, so that shapes added beside others are never taken back. An agent
  passes `joinGap` to `drawing_import`, and the relay sends a file that is not UTF-8 as
  base64.
- Checked in a browser against a running server: a binary DXF with blocks, the gap offer
  and its join, the `.zip`, a Makera CAM export dropped back, the suggestion while read
  and the name check.

### Tried by testers, and what was mended (2026-11-21)

Three agents each drove the page and a server of their own, and one read the docs
against the code. What they found and was mended:

- An agent's `tool_row_set` and `tool_log_cut` read the list first, wait for it to be
  written, and answer `failed` when a change made elsewhere at the same moment was kept
  in place of theirs, or the row changed while the user was asked. Before, the answer said
  the change was made. Numbers they take have bounds, and a feed over the machine's rapid
  speed, a stepover wider than the tool or a stepdown deeper than its flutes is refused.
- "Use the other" and "Keep both" read the project again: it may have been saved there
  again since the bar came up.
- The server refuses a material key with `@`, a `feedsAs` that is the material or one the
  feeds model does not know, odd group paths, a token and `If-Match` that differ, and
  answers `HEAD` and `OPTIONS` with 405.
- A DXF's curves are flattened to 0.01 mm whatever its unit: a circle in metres was a
  polygon. Blocks are placed to a budget, block names match whatever the case, and a
  missing block is named also when nothing else is drawn.
- A gap of exactly the distance asked closes: an SVG's points are single precision.
- The `.zip`'s names are checked after folding for names Windows keeps and for length.

### Folders for projects, and a Projects tab (2026-11-22)

- **Projects are filed in folders**, up to four deep, a folder being its path
  (`Gifts/Christmas`). On a server a folder of the app is a folder under `projects/`, and
  filing a project renames its file: there is no index to fall out of step with the
  files, a move does not touch the project's text, token or time of writing, and the data
  folder can be read and rearranged by hand. A project is still named by its id alone;
  the store finds its file by walking the folders. In a browser the folder is kept beside
  the project's text, and the list of folders is a setting, so empty folders stay.
- **The rules for names are the same in `store.rs` and `state/folders.ts`**: names every
  file system takes, and two that differ only in case are one folder. The page's rules
  are pure functions over a list of folders, tested without a browser; the server's are
  tested on a real folder.
- **The API**: `GET /api/projects` also answers `folders` and each project's `folder` and
  `steps`; `PUT /api/projects/<id>?folder=` places a new project; `PATCH
  /api/projects/<id>` files one; `/api/folders` makes, renames, moves and takes away.
- **The Projects tab** takes the place of the "Projects…" dialog and of the header's
  buttons: folders on the left with counts, the projects of the one shown on the right,
  search, order, a menu per row, several at once, and rows dragged onto a folder. The
  open project's folder is shown before its name.
- **An agent** reads folders with `projects_list` and files a project with
  `project_move`.
- Left out: pictures of the drawings in the list, which would need every project read or
  a picture kept beside each; and a bin for projects deleted in a browser.
- Tried by a tester and read by a reviewer, two agents apart from the one that built it.
  What they found and was mended: an id that differs only in case from a kept one is
  refused, since on Windows its file went over the other's; a folder that cannot be read,
  a name that is not UTF-8 or a link no longer fails the whole list, and nothing is put
  through a link; lists and single projects are read under the lock that moves hold; a
  folder with a file of someone else's is refused before anything in it is moved, and
  what a system leaves by itself goes with the folder; names a device has under Windows
  with a space or a superscript digit, and characters that are not seen, are refused in
  both sets of rules; a project started in a folder follows that folder when it is
  renamed or deleted before the first save; the selection bar acts on the rows shown;
  the name field no longer takes a half-typed name when another window is turned to; and
  the header's folder link works while the tab is shown.
- Known and left: names are compared by case, not by Unicode normal form, so a folder
  typed on Linux beside one copied from an old macOS disk can look the same; two folders
  made by hand on Linux that differ only in case show as one; a menu near the bottom of a
  long list of folders needs scrolling to; and in a browser two tabs changing folders at
  the same moment can bring a deleted folder's name back.

### 3D: a model's areas at a height (2026-11-29)

The first piece of [the 3D plan](3d-plan.md), from its stage 0: the one part of the trial
that needs no reader of STEP.

- **`model.rs` takes a model as triangles** and says what it leaves at a height, seen
  from above. `Model::areas_at` gives the areas at or below a height, each inside the
  walls that rise above it: the shape a pocket needs, where a face of the model is not.
  `floors_at` gives the flat faces at a height that can be seen, `flat_heights` the
  heights that have any, `outline` what a contour runs along, and `shadow` what rises
  above a height.
- **It is made of the 2D shapes that were there**: every triangle's part above the height
  is laid flat and the lot is merged (`geom/boolean.rs`), and the result is cut from the
  model's ground. Nothing is sampled on a grid, so an upright wall is where its triangles
  put it.
- **Open areas are carried into the waste from their open edges only.** An area is grown
  by a hundredth of a millimetre; where that leaves the model's ground it is open, and
  the waste is grown from those strips by the margin. Grown from the whole area, as it
  first was, the waste came out past a wall thinner than the margin and ran along its
  far side.
- **Nothing depends on which way triangles are wound.** A floor is a level face that can
  be seen from above: an underside has the model over it. A model exported inside out
  gives the same as one exported right.
- **One tolerance for heights, 0.0001 mm**, wide enough for a model kept in single
  precision. A floor's height is that of its highest corner, so that all of it counts as
  at its height.
- **Time**, in a release build on this PC, for a hill of 500,000 triangles: 0.2 s to
  make the model, 0.06 s for the areas at one height, 1.3 s at twenty heights. The
  tester's plate of 10,000 pockets in 2 million triangles took 1.9 s for one height,
  before the model's ground was worked out once and kept. So the plan's
  question, whether the core's 2D shapes do this for a whole part in good time, is
  answered for a native build. In the browser it was not measured.
- **To decide, and so in the 3D plan**: a hole right through the part is counted as floor
  below any height, so that a counterbore over it is a whole disc and the cut that makes
  the hole may start from the counterbore's floor. Over a wide window, a picture frame's,
  that clears more than is needed. A slot open to the side is waste, and an area runs
  into it by its margin only.
- Tried by a tester and read by a reviewer. What they found and was mended: the waste
  round a thin wall, above; a floor whose corners were a little off its height lost part
  of its area, and a model kept in single precision lost the floor from the list; an
  inside-out model gave its undersides as floors; a floor under a shelf was listed
  though nothing of it can be cut; a margin without end made the shapes' library panic
  and is now held to a metre; a triangle with a corner that is not a number is left
  out; the footprint was worked out again at every height; and a pocket whose corner
  just reaches the model's edge is closed, not open.
- Known and left: the flat end of a finely made dome is taken for a floor, since only
  the kind of a face tells it from a small one, and triangles do not carry kinds; what
  rises above a height is merged anew at each height, which a sweep of many levels
  could do once; triangles have no face numbers yet; and a part put kilometres from the
  origin loses exactness in the shapes' library.

### 3D: the trial read of STEP (2026-11-29)

Stage 0 of [the 3D plan](3d-plan.md), as far as it goes outside a browser. What it found
is listed there; here is how it was done and what it changed.

- **The reader was occt-wasm 5.18.6**, OpenCASCADE 8 compiled to WebAssembly, fetched
  from npm without its scripts being run, and run under Node from a folder outside the
  repository. Its module is 21.4 MB as it comes, before it is compressed to be served.
- **The scripts are kept**, in `tools/step-trial`, though the plan first said nothing of
  the trial would be: `make-part.mjs` makes the test part with the reader's own
  modelling calls and writes it as STEP, in millimetres, in inches and with a second
  body; `read-part.mjs` reads any STEP file and lists its faces, its edges and its
  features; and `areas` runs `model.rs` on the triangles. The reader itself is not in
  the repository, and nor is any file read.
- **Six parts were read**: the test part, and five of the owner's, which stay where they
  lie and are not in the repository: two knife scales, the back of a wallet, the bottom
  of a coin box and a mounting plate for a chuck. Between them: pockets at several
  depths with rounded inner corners, blind holes, counterbores, holes right through, a
  wide window, drafted and sloping edges, and faces that one setup does not reach.
- **The areas agree with the reader.** Hole by hole and floor by floor, the area the
  core finds at a height is the one the reader's numbers give: a hole of diameter 5 is
  19.6 mm², the coin box's five slots are 256.8 mm² each, and the chuck plate's
  counterbores, with the plate turned over, are whole discs of 83.3 mm² over their
  through holes.
- **`model.rs` drops slivers.** What of an area is narrower than 0.02 mm is no area, and
  no floor. It is found by opening an area, which alone would round every corner, so
  what the opening keeps is grown again and the area is cut to that. Before, the foot of
  a bevel, a tenth of a micron wide, opened the whole edge it ran along into the waste
  and joined areas that had nothing to do with each other. Each area is looked at by
  itself: looked at together, a sliver was kept for lying beside a wide area, and it
  took ten times as long.
- **What that costs a corner**: none down to about 30 degrees. A sharper one loses its
  tip where the tip is narrower than 0.03 mm, 0.02 mm of it at 20 degrees and 0.08 mm at
  10, where no tool reaches.
- **`model.rs` leaves out triangles that stand upright but for the rounding of their
  numbers.** Upright was first told by what a triangle covers from above, a millionth of
  a millionth of a square millimetre: a wall 50 mm long that leans by a micron covers
  far more. Such slivers, lying across one another by the hundred, made the wallet back
  stood on its edge take minutes. Upright is now told by how a triangle leans. Merging
  the pieces in batches was tried for the same trouble and taken out again: it was not
  what cured it, and on a large model it gave other areas.
- **Time for the areas**, in a release build on this PC: on the real parts 0.2 to 51 ms
  at one height. The hill of 500,000 triangles takes 0.09 s at one height and 1.7 s at
  twenty, where it took 0.06 s and 1.3 s before slivers were dropped.
- Tried by a tester and read by a reviewer, twice. What they found and was mended, beside
  what is above: the script called a hole through that is closed above and opens
  downward, and did not know a hole that runs out into a wider one; it counted edges
  by kind where the plan asked for each edge's numbers and faces, and took the file's
  unit from the part's size where it now reads it from the file; a hole whose wall is
  written as two halves would have been taken for two round corners; the plan's
  checklist had three lines ticked for what was done only in part; and "features on both
  sides" was said of faces of which some are edges that lean or are bevelled.
- Known and left: a neck narrower than 0.02 mm and shorter than 0.06 mm still joins two
  areas; a slot from 0.02 to 0.1 mm wide that reaches the model's edge is taken as
  closed; a ramp flatter than 0.3 degrees has a foot wide enough to be an area; the
  tester's own model of 500,000 triangles with 100 pockets took 1 to 1.5 s at a height
  with slivers dropped all together, and was not timed again since each area is looked
  at by itself; and the trial's `areas` program is built without the workspace's
  settings, so its times are a little above the core's own.

### 3D: the trial in a browser, and the reader chosen (2026-11-29)

The rest of stage 0 of [the 3D plan](3d-plan.md).

- **The owner decided for the reader**: OpenCASCADE as occt-wasm, used as a file of its
  own. It is LGPL-2.1, and what that asks is in the plan under "To decide". It is now
  among the web app's development dependencies, held to version 5.18.6, since only the
  trial's page asks for it; stage 1 moves it to the app's own. Nothing of it is in the
  repository, and the app as it is built today does not contain it.
- **A page for the trial**, `web/step-trial.html`, which the dev server serves and the
  build leaves out. It reads a STEP file in a worker, `src/trial/readerWorker.ts`, and
  works out the core's areas on the triangles. The worker is what stage 1's importer
  grows out of: it fetches the reader's module by its address, turns the part so that
  up is +Z and stands it on z = 0.
- **The core's areas reach the page** as `ModelAreas` in `inlay-wasm`: a model made from
  triangles as nine numbers each, its flat heights, and the areas at a height as a
  short account of each. It is there for the trial; stage 3 gives it its lasting form.
  It adds 24 KB to the core's module of 3.2 MB, which every user fetches.
- **Turning the part** so that up is +Z and standing it on z = 0 is `src/trial/turn.ts`,
  apart from the worker so that it is tested: each of the six turns sends its side to
  +Z and mirrors nothing.
- **What was run**: the test part, the file of two bodies, and two of the owner's parts,
  which were put in a folder git does not see and taken out again. The areas are those
  of the native build, number for number.
- **Times in the browser**, on this PC: the reader starts in 80 ms; it reads the test
  part in 0.23 s and the wallet back, 378 KB, in 0.42 s, and makes their triangles in
  0.08 and 0.28 s. The core's areas on the wallet back take 29 to 106 ms at a height,
  where the native build takes 24 to 51 ms; on the hill of 500,000 triangles 0.1 s at
  one height and 1.6 s at twenty, as the native build does.
- **The size of the reader as it is sent** was worked out from its module with the
  compressions a server uses: 20.4 MB as it is, 6.5 MB with gzip, 4.4 MB with brotli at
  its widest window. The dev server sends it as it is, and the server of this app
  compresses nothing today.
- **That the module is a file of its own when built** was seen by building the trial's
  page with a Vite configuration made for the purpose and thrown away, since the app's
  own leaves the page out: `assets/occt-wasm-….wasm`, beside a loader of 67 KB and the
  worker of 55 KB. The tester ran that built page, and it gives what the dev page gives.
- **The times above are of a second or later read.** The first start of the reader took
  0.1 to 0.5 s on the dev server, and a first read up to twice the figures given.
- Tried by a tester and read by a reviewer. What they found and was mended: a second
  file chosen while the first was being read was shown under its own name with the
  first's numbers, twice over, once because answers were taken by whoever asked last and
  once because two runs wrote to one page; `up=+z` in an address reached the page as a
  space and a z, and failed with words that said nothing; a deflection that is no
  number hung the reader, and one too fine ran for minutes, so it is now held between
  0.001 and 10 mm; a wrong address, which the dev server answers with the app's own
  page, was taken for a bad STEP file; nothing was let go of when a read failed, and a
  reader that failed to start was kept; and the plan still said in three places that
  the reader was not chosen.
- Known and left: the reader's memory is given as the size of its store, which starts
  at 128 MB, so it shows nothing of a small leak; a hill in single precision has a level
  triangle somewhere, which is taken for a floor, as the flat end of a dome is; and
  until stage 1 a replacement for the reader's module must take the name the build
  gave it, which has a hash of its contents in it.

### 3D: a model in the project file, and a store for models (2026-11-29)

The first of stage 1 of [the 3D plan](3d-plan.md): what a project, a browser and a file
need before a STEP file can be imported. Nothing of it shows in the app yet.

- **The owner decided** that models are kept in a store beside the projects, that a
  project written to a file carries them inside it, and that a model's features are
  shapes in the drawing. The plan says each under "To decide".
- **Project files are version 5.** A drawing may hold `models`: for each, the fingerprint
  of its file, the file's name, which body, which side is up, how far it is turned, where
  it lies, how far it is lifted off the stock's bottom, and its size. As with open lines
  the version is raised by a migration that changes nothing, so that an older app
  refuses a file with a model in it.
- **The fingerprint is the SHA-256 of the file's bytes**, worked out by the core, in the
  browser as on a server, with the library the server had already. A browser can work it
  out itself only on a page it trusts, which one reached on a home network by plain
  http is not.
- **A part's size is kept in the project**, though it follows from the model, so that a
  project whose model is not at hand still says how large its part is, and the core can
  say of it without the model: higher than the stock is thick, past the edge of the
  board, lifted. It refuses none of that when a file is read; `model_checks` says it,
  for the app to show.
- **In the browser** the app's database is at version 2, with a store of models beside
  that of the projects. A model is written once: the same fingerprint again changes
  nothing. A project kept says which models it uses, beside its text as its count of
  steps and its picture are, so that a model nothing uses is found without reading the
  projects.
- **A model is not taken away when its project is deleted**, since deleting can be
  undone. `sweepModels` takes away those no kept project uses, but for the ones it is
  told an open project still wants; it is for when the app starts.
- **A project file with its models inside** is the file as the core wrote it, to the
  letter, with a section of models put in before its end. The core takes no notice of
  the section. Taking the models out, checking each against its fingerprint and telling
  which a project lacks are functions of their own, free of the window.
- **Which side is up means one turn each**, which the core has as `Up::stand` and the
  formats say in a table: a side alone leaves open how the part lies about the upright
  axis, and two programs could differ by half a turn.
- **A part's place is in the stock's millimetres**, whatever the drawing's old `scale`
  and `mirror`, and trimming the board moves the models with the shapes.
- Tried by a tester and read by a reviewer. What they found and was mended: with the app
  open in another tab in an older version, raising the database waited without a word,
  and now says to close that tab; the sweep took a model whose project had been kept
  without saying which models it uses, as every keeping of a project in the app does
  today, so which models a project uses is now worked out from its text; a model's bytes
  were copied when the browser got to them and not when they were given; a turn of
  10^300 degrees, a size of 10^-300 mm and a name of any length were taken, and are now
  held to limits; a lift too small to be said was said as "lifted 0 mm"; a project file
  that says nothing at all got a comma before its models; a section of models that is
  `null` was refused where the core takes it for none; base64 with line breaks was
  refused; a model given twice in a file came out twice; and a test of the copy would
  have passed without the copy.
- Known and left: the box round a turned part is that of its own box, so a part that is
  not a box may be said to reach past an edge it does not cross, until the model is at
  hand to tell; the sweep knows only of projects kept in the browser, and is told of the
  rest; a model is kept a moment before the project that uses it, so a sweep in that
  moment would take it, which is why it runs when the app starts; listing the models
  reads their bytes to tell their size; and a build of the app from before this cannot
  open the database once this one has raised it.
- Not done, and so not ticked in the plan: none of it is called by the app yet. That
  comes with the importer.

### 3D: a STEP file comes into the app (2026-11-29)

More of stage 1 of [the 3D plan](3d-plan.md): a STEP file dropped on the page or picked
under "Add drawing" is read, kept and placed, and its part is drawn on the stock.
Nothing can be cut from it yet.

- **The reader runs in a worker of its own**, started when the first STEP file is
  brought in or the first project with a model is drawn: an app that never sees a model
  never loads it. The page talks to it through `createReader`, which is free of the
  worker and tested: each read has a number, so answers cannot be crossed, and a worker
  that fails is dropped and started anew for the next read.
- **A part as the reader hands it on** is triangles in the file's own axes, in
  millimetres, with the size of the box round them, the number of bodies and the kinds
  of faces. Which side is up is not the reader's: the same triangles serve every way the
  part may be stood.
- **The core places the triangles**, `PlacedModel::place`: stood with the side that is
  up, turned, and moved so that the corner of the box round the turned part is where
  the project says and its lowest point the lift above the stock's bottom. The outline
  the drawing shows is the core's, of the placed triangles.
- **When a part is imported** it is stood on its thinnest side, which for a flat part is
  how it lies on the table, and put in the middle of the page. A project without a
  drawing gets its page from the part, with 5 mm round it. The notice says the part's
  size, that a file has more than one body, and what the core says of how it sits.
- **The model is kept before the part is placed**, so that a project never names a
  model that is nowhere. Placing is one step of the drawing's undo; the model stays
  kept when the step is taken back, as bringing it forward again wants it.
- **The outline is worked out once** for a model, a side up and a turn, and moved to
  where the part lies, so that moving a part will cost nothing. Which body is in what it
  is kept under, for when a body can be chosen; today the bodies of a file are taken
  together. A part whose model is not kept in the browser, or cannot be read, is drawn
  as the box its size gives, dashed, with why beside its name; that it could not be had
  is taken as known for ten seconds, and then tried again when the drawing next asks.
- **A project file is written with its models inside**, from the Projects tab and by an
  agent's `project_save`, and several at once are a zip of such files. A model the
  browser does not keep is left out and named. **A file that is opened** has its models
  checked against their fingerprints and kept before the project is shown; one that is
  not the file the project names is left out and named, as is one the project uses and
  nobody has. None of that stops the project from opening.
- **A STEP file brought to a project that was waiting for it**, a part placed whose
  model the browser does not keep, is kept and the part drawn: it is not placed a second
  time.
- **Reading takes a while, so the project is looked at when the file has been read**,
  not as it was when the file came: the part goes into the project as it then is, and
  if another project was opened meanwhile it is kept and placed nowhere, which is said.
  Bringing a model is a function of its own, `bringModel`, given the reader, the store
  and the core, and tested without them.
- **Files brought together are taken in one order**, dropped or picked: what is neither
  drawing nor model, then the drawings, which make the stock, then the models, which
  are placed on it.
- **Replacing the drawing leaves the parts where they lie**: they are not of the
  drawing that goes.
- **A part that is flat, or beyond 100 m, is refused when it is brought**: the core
  takes no such part in a project, so one placed would have left a project that could
  not be written.
- **The reader's module has a name of its own in the built app**,
  `assets/occt-wasm-<version>.wasm`, and so has the code that loads it,
  `assets/occt-wasm-<version>.js`, where a build would name them after their contents.
  The version is that which `web/package.json` holds the reader to, and a build fails if
  that is a range. The reader is now among the web app's dependencies, as the app
  itself asks for it. The README says under which licences it comes and where its source
  is.
- Tried in a browser: the test part and one of the owner's parts, which was read and
  drawn in 2 s; a reload, which reads the part from the store; a file written, the store
  emptied, and the file opened; the store emptied and the STEP file dropped again; undo.
- Tried by a tester and read by a reviewer. What they found and was mended: replacing
  the drawing took the placed parts with it, and undo could not bring them back; a STEP
  file dropped together with a drawing was placed first, so the page came from the part
  and the drawing was laid on it, while the same files picked went the other way; a
  flat part was placed and the project could then not be saved; an outline that could
  not be had once was not asked for again in the visit; the project a part went into,
  and whether a part was waiting for the file, were judged by the project as it was
  before the file was read; a part asked for by the drawing a moment before its file
  was dropped could be said to be unreadable; a file brought while it was being looked
  for could still be said to be missing; a reader whose answer could not be taken in,
  or could not be sent, left the read waiting for ever; the reader's own function name
  stood in what was said of a file it could not read; a STEP file was made into text as
  well as bytes; the core's size of a stood model was asked for by nothing, and is gone;
  the README named comlink, which the built app has none of; and the plan said the
  outline was worked out for a body, which it is not yet.
- Known and left: a part brought a second time is placed exactly on the first, as
  there is nothing yet to move it with; several files brought at once each say their
  piece in the same notice, and the last is what stays; a first drawing added to a
  project that has only a part is laid on the part's page, as a drawing added to any
  stock is; every part read is kept for the visit, 36 bytes a triangle, and the core
  copies it to work out an outline; a project kept in a folder or on a server has its
  models in this browser only, which stage 2 mended; an agent's `project_get` and the
  pictures say nothing of models yet, and a project file with large models may pass the
  relay's 64 MB; and a project whose model is missing, opened from the list, says so
  beside the part and not in a notice.
- Not done, and so not ticked in the plan: moving and turning a part, choosing the body
  and the side that is up, the part in the 3D view and in the project list's picture,
  the sweep at start, the notices in the built app with the LGPL's text, the server
  sending the reader compressed, and an agent bringing a model.

### 3D: a part is moved, turned and seen (2026-11-29)

More of stage 1 of [the 3D plan](3d-plan.md): a part that is placed can be put where it
belongs, and looked at in the stock.

- **A section "3D models" in the panel**, one card to a part: where the corner of its
  box lies from the stock's left and front, how far it is off the bottom, which side is
  up, how far it is turned, and buttons to turn it over, turn it a quarter, put it in
  the middle and take it away. It is there while the drawing is edited too. Each change
  is one step of the drawing's undo, and one that changes nothing is none.
- **Turning a part, and standing it on another side, is about the middle of its box**,
  which stays where it was: what is kept is the corner of the box, which would
  otherwise jump. Standing it anew says its size anew. The size along the file's axes
  is had from the size as it stands, since each of the six turns only exchanges axes
  and is undone by being made again.
- **The sides are named as a CAD program names its views**: top (+Z), bottom, front
  (−Y), back, right (+X), left.
- **A turn is kept within half a turn either way**, and no turn and no lift are not
  written, as the file's format has them.
- **What the core says of how a part sits** is under its card, asked again whenever the
  parts, the page or the stock's thickness change. The card says it in a word or two,
  "Higher than the stock", "Past the stock's edge", "Underside not cut", and the core's
  sentence is there for whoever points at it: the panel is a list of parts, and a list
  has no room for sentences. For that the core says of each check which it is. A part
  whose model is not kept or not read is marked the same way.
- **A part's place is held to what the core takes**: no further than 100 m from the
  stock's corner, also when turning it or standing it anew would carry its corner past
  that. What is no number changes nothing.
- **While the drawing is edited a part is dragged** by its outline or by its name. What
  is taken hold of is a wide stroke along the outline that is not seen, as with open
  lines, so that the shapes inside the part are still clicked. The part moves with the
  pointer and the project changes when it is let go: one step. Outside Edit a part is
  not to be clicked, so that picking shapes for an operation is as it was.
- **"3D" above the drawing** shows the stock as a block that can be seen through, with
  the parts solid in it, z up from the stock's bottom. A part that reaches out of the
  stock, sideways or above it, is all in view. The triangles are the core's, placed as
  the outline's are (`modelMesh`), worked out once for a model, a side up and a turn and
  moved to where the part lies, and kept as the outlines are.
- **An agent** is told of the parts by `project_get`, brings a STEP file in with
  `model_import`, places a part with `model_place` and takes it away with
  `model_remove`. The relay hands a STEP file over as its bytes and not as text: its
  fingerprint is of the bytes, and made into text it would lose the mark some programs
  write at its start, and be another model to the app than the same file dropped on
  the page.
- **"Fit the stock to the shapes"** can be pressed when the stock has parts and no
  shapes.
- Tried by a tester and read by a reviewer. The tester found nothing broken. What the
  reviewer found and was mended: a part at the very limit of what the core takes, turned
  in the panel, had its corner carried past the limit, and the project could then not
  be written; a part being dragged stayed where it was let go of the pointer, shown
  moved and never placed, when Edit was left or the pointer was taken away in the
  middle of it; the 3D look was framed by the stock's width and depth alone, so a part
  stood tall on a small stock was looked at from inside it; a part blinked out of the
  3D look while it was worked out anew after a turn, and was then said not to be
  showable; the place a browser draws 3D in was not given back at once when the look
  was made anew; the checks were asked with the whole project, shapes and steps and
  all; two clicks on a part's outline showed the whole board; "3D" stayed pressed with
  the last part gone, and came back unasked with the next; the panel printed the core's
  sentences under each part, against the rule that a list has no walls of text; bytes
  that are not base64 were refused in the browser's own words; and a turn typed as 270
  stood in its field though -90 was kept.
- Known and left: a part brought twice still lies on itself until one is moved; the
  triangles of every side and turn a part has been shown in are kept for the visit;
  the 3D look is made anew with every change to a part, which a large part will show;
  it is not kept across tabs or a reload, and stays on while the drawing is edited,
  where the drawing under it still takes the keys; the wide stroke a part is taken by
  takes the press meant for a shape whose edge runs along the part's outline, in Edit
  only; and a part is not shown in the view of the simulated stock.

### 3D: what stage 1 still lacked, behind the screens (2026-11-29)

More of stage 1 of [the 3D plan](3d-plan.md): the keeping and the giving out, none of
which is seen but for a link.

- **The models nothing uses are swept when the app starts.** Kept are those of every
  project kept in the browser, those of the project that is open, and whatever was kept
  within the last day, which may be on its way into a project in this tab or another.
  For that the models are listed by when they were kept, so that the old ones are found
  without their bytes being read. **It sweeps only where the browser is the one place
  projects are kept in**: no server, no folder known, neither chosen, and neither ever
  used from this browser, which it remembers for good once it has found a server or
  been given a folder. Projects kept in a folder or on a server have their models in
  this browser, and its database does not know they are used; and a server that does
  not answer at one start is still where its projects are. A model that is kept already
  and brought again is noted as brought now, so that the day's grace is from when it
  was last wanted. Stage 2 keeps their models with them, and the sweep of that place
  goes by what it uses. It is not waited for at the start, and says nothing when it
  fails.
- **What the reader makes of a model is kept beside it**, in a store of its own, one
  part to a model, under the model's fingerprint with the reader's name and version,
  how finely it read, and a number for how the app holds a part. A project opened on a
  later visit has its part from there: the model is not read again and the reader, 21 MB
  of it, is not fetched. It goes with its model, can be thrown away at any time, and is
  read anew when what is kept is not a part as this version holds one. A part of more
  than 64 MB is not kept. The browser's database is at version 3.
- **The core is given a part once.** It holds the triangles by the model's fingerprint,
  six parts at most, and is asked for an outline or for the placed triangles by that
  fingerprint. Asked about a part it does not hold, as after its worker was started
  anew, it says so, and the page asks again with the part, which the core then keeps.
  The part goes with the question, and not before it, so that nothing can come between
  the giving and the asking. Before, the triangles went with every question.
- **The built app's large files lie ready compressed** beside themselves, as `.br` and
  `.gz`, made after the build by a script of plain JavaScript. The app's server sends
  one in the file's place to a browser that takes it, with the type of the file asked
  for, never for a file that is not itself there, and never one older than the file it
  lies beside: whoever puts a build of their own in the reader's place gets that build.
  For the same reason a browser keeps the reader for a day and not for good, since it is
  named by its version and not by its content. The reader is 5.4 MB so, and the
  core 1 MB. Brotli at 9 of 11: the last two steps make the reader a tenth smaller and
  take half a minute of every build. The server has no library for it and needs none.
- **The notices are files of the built app**, `licences/NOTICES.txt` with the LGPL's
  text beside it, linked from Settings. They say whose the reader is, under which
  licence, that a build of one's own can take its place and how, and where the source of
  the version given out is. They name React, three.js and the typeface too, each with
  the licence text it comes with. A test holds the notice to the reader's version in
  `web/package.json`, since nothing writes the notice anew when that is raised, and
  fails for a library added to the app and not to the notices. The LGPL's text is the
  one that came with a Rust package on the machine this was written on; nothing was
  fetched for it.
- **A project builds the same with a part placed as without**, also a part whose model
  is nowhere: the core never has the models, and a test says so of the file it writes.
- **Making an old drawing anew**, one with a scale or a mirror, leaves the parts where
  they lie: their place is in the stock's millimetres. Nothing but fitting the stock
  moves a whole drawing, and that takes the parts with it.
- Tried in a browser: the database raised from version 2 with its models in it; a part
  read, kept, and after a reload drawn in a third of a second with no reader started;
  and the built app under its own server, which sent the reader as `.br` and the two
  notices as they are.
- Tried by a tester and read by a reviewer. What they found and was mended: with more
  than six different models in a project, some were said to be unreadable after a
  reload, since the core let go of a part between being given it and being asked about
  it; a server that did not answer at one start, or was the place chosen, was taken for
  no server, and the sweep would then have taken the models of the projects kept on it;
  a model kept long ago and brought again kept its old date, so that a sweep in the
  moment before its project was saved could take it; a build of one's own put in the
  reader's place was never sent, the old one compressed being sent for it, and a
  browser kept the old one for a year; the build's script wrote nothing, without a
  word, when its folder was reached through a link; a part was kept under a key that
  did not name the angle it was read to; the notice named a release that was not
  checked to be one; and a comment in the core's tests stood over the wrong test.
- Known and left: the sweep knows nothing of a project open in another tab whose undo
  could bring back a part of a model kept more than a day ago and since taken out of
  every kept project; a model kept before models were listed by when they were kept,
  if it lacks its date, is never swept; parts kept are not counted against what the
  browser has room for, and are thrown away only with their models; the core copies a
  part's triangles into its own memory for each question; a browser that asks for gzip
  rather than brotli gets brotli if it takes both; the notice points to where the
  reader's source is published and does not carry it, and says nothing of the small
  libraries inside the reader's own module; and a tab of the app from before this
  cannot keep anything once this one has raised the database, until it is reloaded.

### 3D: one body of several, and the part where the stock is shown (2026-11-29)

The last of stage 1 of [the 3D plan](3d-plan.md).

- **A file with several bodies is read body by body.** The part says at which triangle
  each body begins, and a placed part is of all of them, as it comes in, or of one,
  chosen in its card or by an agent. What of such a file is in no body is left out. The
  core is asked about a body by which of the part's triangles are its, and holds the
  part once whichever body is asked about.
- **A body chosen stays where it lay among the others.** A part's place is the corner of
  its own box, so a part made to be of one body is moved by where that body's box lies
  in the box of all of them, as the part stands and is turned; made to be of all again,
  it is where it was. Its size is said anew. It is not lifted to where the body stood in
  the assembly: it stands on the stock's bottom as before.
- **At import nothing is asked.** A part comes in as all of its bodies, on its thinnest
  side, and the notice says its size in millimetres, whatever unit the file is drawn in,
  and that a body can be chosen. Which body and which side are then changed beside the
  part, with the drawing and the 3D look to see what was chosen. A question before the
  part is seen would be answered blind.
- **The simulated stock shows the parts in it**, in a step's 3D view and in the stock
  step by step, with a tick box. A part is drawn over the wood whatever is in front of
  it, since the wood is not seen through: it is where the part lies in the stock, not a
  judgement of what was cut. That is stage 4. A plug's board shows none.
- **The picture in the list of projects has the parts in it.** The core draws a part as
  the box round it, a line, since it has no models; the page, which has worked the
  outline out for a drawing that was on screen, hands the core the outline as a shape
  in the part's place. A project kept before this has its old picture until it is kept
  again.
- **Both 3D views take the parts from one place**, which keeps the list the same for as
  long as nothing of it changes, so that neither view is made anew for nothing. A
  part's triangles as placed are megabytes, worked out for each side and turn: they are
  asked for only while a 3D view is what is looked at.
- Stage 1 is done for a browser that keeps its own projects. What it leaves to stage 2:
  models kept in a folder and on a server, and the sweep there.
- Tried by a tester and read by a reviewer. The tester found nothing wrong in it, and
  that the core's module in the working copy had not been built since the picture was
  changed, so that the box round a part could not be seen in a browser: it was built and
  seen. What the reviewer found and was mended: the part seen through the wood was drawn
  with one side of its triangles only, where which way a triangle is wound says nothing;
  a part whose model was missing and was then brought got its outline and not its
  choice of bodies, until the page was loaded anew; a body the reader makes no triangle
  of could be chosen, and was then a part without a size, which the core does not take,
  so such a body is now left out by the reader and refused when it is met in a part
  kept before; the one body of a file with one could be named and was then written; a
  part whose outline came to nothing was left out of the picture, where its box is now
  drawn; the triangles of every part were worked out as soon as a project with models
  was open, whichever view was looked at; and the core was handed a range of triangles
  without its being held to the part.
- Known and left: a part of one body that is turned, or stood anew, and then made to be
  of all the bodies again has the others arranged round that body as it now lies, which
  may be off the stock; a chosen body stands on the stock's bottom, not as high as it
  stood among the others; the stock step by step shows the parts as they lay when it was
  worked out, as it shows everything else, and says that the project has changed since;
  the server draws a part as its box in its pictures, having no models; a project kept
  before this has its old picture until it is kept again; and `project_get` says which
  body a part is of and not how many its file has.

### 3D: models in every place (2026-11-29)

Stage 2 of [the 3D plan](3d-plan.md): a project kept in a folder or on a server has its
models kept there too.

- **A project kept in a place has its models kept in that place**, unless no place has
  them. The browser's store stays what the page reads models from: with a folder or a
  server it is a copy, filled from the place when a model is wanted and not there. A
  model so fetched is checked against its fingerprint, kept in the browser, and named by
  the part that places it, since the place keeps no name.
- **A model is a file of its own**, in a picked folder and in the server's data folder
  alike: `models/<fingerprint>.step`, the STEP file's bytes as they are, written once. One
  that a sweep takes goes to `backups/` as `model-<stamp>-<fingerprint>.step`, and is
  dropped from there after 60 days. A model's age is its file's modified time.
- **The server has five routes for models**: the list, one model's bytes, a model put, the
  sweep, and one that says which of some fingerprints it lacks. The answer to a project's
  PUT says which of its models the server lacks. The routes are in [api.md](../api.md).
- **Kept means the bytes are right.** On the server and in a folder a model's file is
  checked against its name, and one with wrong or no bytes is lacking, so that a good copy
  is put over it. The check is remembered for as long as the file's size and modified time
  stay the same: a model is hashed once, not at every save. The list of models stays a
  cheap list of the files as they are named. In a folder the core does the hashing, out of
  the folder's turn, so that a save does not wait behind it.
- **A model is put after the project is**, from the browser's store, and the project's own
  save and its token are not undone by what becomes of its models. A folder is asked which
  it lacks, and a server says so in its answer. This runs also when a project is opened
  from the place, so that a project kept before stage 2 gets its models there.
- **A model that could not be put is owed, and tried again** when the project is next
  saved and when the server is reached again, not within a minute of failing. A refusal in
  the server's own words, any 4xx and 507, would be the same again: it is final for the
  visit, and said once. A model over 64 MiB is never sent.
- **Syncing two places copies the models a project needs**, from the other place or else
  from the browser's store, and says which could not be copied.
- **The place in use is swept when the app starts**, keeping the open project's models,
  and what was written within a day. A model that no project in the place names is moved
  to `backups/`. The sweep counts every project file under `projects/`, also one the list
  of projects leaves out, and takes nothing when it cannot look into or read one. The
  server takes the time before which a sweep takes as no later than a day before its own
  clock, so that a client with a wrong clock cannot take what was put a moment ago. The
  browser's own sweep is as it was, and only where it is the one place.
- **One model may be 64 MiB**, on the server and at import on the page. The server reads
  a body whole into memory, and 256 MiB was the limit first chosen; all models together
  may be 4 GiB, over which a model is refused with 507.
- **A project written to a file when the place cannot answer for a model** names the model
  as lacking and writes the project. What an agent is told, and what the page says when a
  file is opened or written, names the place the projects are kept in and not the browser.
- Tried by a tester and read by a reviewer. What they found and was mended: the sweep, on
  the server and in a folder, took models of projects it had not seen: a folder under
  `projects/` that could not be listed, a second file with the same id in another folder,
  a folder too deep or with an odd name, so that it now counts every project file and
  takes nothing where it cannot look; a model file on the server with wrong or no bytes
  counted as kept, so a good copy was never put over it, so that kept now means the bytes
  are right and the page asks a route of its own which models are lacking; a model the
  place could not take was put again in full at every save and every time the server came
  back into reach; writing a project to a file failed whole when the place could not
  answer for a model; the folder's queue was held while the core hashed a model, so a
  save waited behind it; the time before which a sweep takes was the client's alone; and
  what agents are told still said models are kept in this browser. The server's limit of
  256 MiB for one model was made 64 MiB, and the page refuses a larger file at import.
- Known and left: copies of models in the browser are not swept while a folder or a server
  is in use, since they would be fetched and read again; two tabs on one folder can race
  a sweep against a save, as a folder has no lock, and a model taken is in `backups/` for
  60 days and is put again when its project is next opened in a browser that has it; the
  server holds its lock while a model is written and while a sweep reads the projects; the
  server allocates a body before it checks who sent it, as it does for projects; model
  backups are not counted in the limit for all models; a model in `backups/` is not put
  back by the app and is copied back by hand; a model has no name in a folder or on a
  server, so one fetched there is named by the part that places it; an outline whose model
  could not be fetched because the server is out of reach says it could not be read; and
  the test of a sweep past a link is skipped where the process may not make one, as on
  Windows without the right.

### 3D: the file for a model's shapes, and the files of drawn shapes held (2026-11-30)

Slices 3.0 and 3.1 of stage 3 of [the 3D plan](3d-plan.md), built side by side by two
agents, each in a checkout of its own, and brought together.

- **The files of drawn shapes are held by hashes.** A test builds 184 steps and joined
  files on drawn shapes, of every operation and every inlay, their refusals among them,
  and holds what each gives by a SHA-256: the G-code, what is said before, the warnings,
  the notes, the simulation's problems, and what the page is told of the stock and the
  board. The slices that follow rewrite how a step is cleared, and this says when a file
  of a drawn shape changes by it. It names which builds are meant to be refused, so that
  a build refused by a slip in its own project does not pass for one that is held. The
  hashes were taken from the code as it was before any of the 3D work, and held when
  that work and this slice were laid over it.
- **The project file is version 6.** A shape may be a model's (`feature`: which part, a
  key, a kind, its top and its floor from the stock's bottom, and what a hole or an edge
  is), a layer may be a part's (`model`), and a pocket, a contour, a chamfer and a
  drilling may take their heights from the model (`fromModel`: what is left above the
  floors, whether the tool passes a part's open edges, and what was cut when it was last
  generated). An older app refuses the file. A project of version 5 written anew
  differs in its version alone. The format is meant to be whole for stage 3.
- **One function says from where to where each shape is cut**, `shape_cuts`: the step's
  own numbers for drawn shapes, and for a step tied to the model each shape's heights,
  turned into depths from the stock's top. It refuses in words what cannot be cut:
  drawn shapes in a tied step, a shape lost from its model's file, a part higher than
  the stock or no longer there, a kind of shape the operation does not cut, and a
  model's shape in an inlay, which is for drawn shapes.
- **Nothing is cut to the model yet.** The build refuses a step tied to the model, in
  words, where it would have cut its typed numbers. Slice 3.2a puts the cutting in its
  place.
- **What is only untidy does not lock a project.** The core checks a project at every
  call and a server at every save, so a rule that an edit on the page can break would
  leave a project that can be neither opened nor kept. A layer whose part is gone, a
  drawn shape on a part's layer, a shape whose part is gone and a scaled drawing with a
  model's shapes are read as they are, and a step that would cut wrongly by it is
  refused.
- Tried by a tester and read by a reviewer. The tester made 37 small changes to the
  building code, one at a time, of which the guard caught 31, and put some 400 broken
  files through the reader. What they found and was mended: a step tied to the model
  was built to its typed numbers without a word; rules of the file that edits the page
  already has could break, as above; a cut right through that began at the stock's
  bottom was taken, and would have been recorded as a pair the file refuses; a chamfer
  was refused for what is left above floors, which it does not use; a tied drilling
  took any area and now takes round holes; a shape named twice in a step was cut twice;
  a branch of the clearing where the finishing tool only just fits, and six rarer ones,
  were reached by no build of the guard, which has builds for them now; and nothing
  said which builds are meant to be refused.
- Known and left: the hashes were written on Windows, and the checks on a push run on
  Linux, where a sine may differ in its last digit: what is hashed is rounded, and if a
  hash differs there the texts of both are to be compared before anything is decided;
  two branches no project reaches are not held, a finishing tool keeping an earlier
  number and a margin of 0.02 mm that changes no path; thresholds shifted by a hair are
  not noticed where no build sits on them; the time and the count of lines are not
  hashed, since they follow from the G-code; a surface has only a top and a floor in
  the file, and what stage 5 needs of it may raise the version once more; unknown keys
  in the new parts of a file are dropped when it is read, as everywhere in it; and a
  hand-made version 6 file was not opened in a browser.

### 3D: a pocket and a contour cut to the model, and a part's shapes found (2026-11-30)

Slices 3.2a and 3.3a of stage 3 of [the 3D plan](3d-plan.md), built side by side and
brought together.

- **A pocket or a contour tied to the model is built.** Each shape is cut from its own
  top to its own floor: a shape inside another after the one round it, cuts right
  through last, and of those the ones that run inside before the ones that run outside,
  so that a window is out before the part is cut free. A chamfer and a drilling tied to
  the model stay refused until slice 3.2b.
- **The clearing goes tool by tool and level by level.** What cleared a pocket for one
  depth clears a list of levels, each with its start and its depth: for each tool where
  it goes in every level is worked out first, then it is loaded once and clears level
  by level, and the walls are finished last, level by level. A step on drawn shapes and
  every inlay is one level, and comes out as it did: the 184 hashes hold, and 1300
  projects made at random were built on the code before and after with no difference.
- **Where a shape starts is one number**, said by `shape_cuts` for the build, the panel
  and what is remembered alike. It is raised by what is left above floors, the most that
  this step or any other tied step leaves on the shape round it, since a start that is
  too high cuts air and one that is too low goes into wood.
- **The core finds a part's shapes**, `features`: the area at each flat height with what
  is deeper inside it, islands kept, open areas carried into the waste, each way through
  as a shape of its own with its floor at the part's bottom and a round one marked with
  its diameter, and the outline. Each has a key in the file's own axes that a move, a
  turn and a lift leave as it is. A hundred pockets at ten depths with a hole in each
  take two thirds of a second.
- **The outline is the outer edge alone.** It was first written with its ways through
  as holes, and a contour of it then cut every window too. What is selected is what is
  cut, by the owner's rule of decision 8.
- **An open area keeps off other parts and within the stock.** Every shape of a part
  but its outline is cut within the stock, so that the bands of a step all end at its
  edge alike.
- **A contour could bite into its shape, and no longer does.** Older than this work,
  and found by it: the path a tool's middle follows round a shape could keep a spike of
  no width back to a point of the shape that lies on a straight side, and a ramp went
  out along it, a tool's radius into the wall at every depth, unseen by the simulation.
  Parts turned at an angle have such points as a matter of course. The spike is taken
  out where the path is made, only where the path truly turns back on itself, and a
  hole that growing closes leaves no ring behind. On 3000 shapes made at random the old
  code bit in 675 builds, by up to 1.6 mm, and this bites in none. Of 1300 ordinary
  projects 10 come out otherwise than before, each of them one that had such a spike.
- Tried twice by a tester and read by a reviewer on the stronger model. What they found
  and was mended, besides the above: a neighbouring part was cut into by an open area;
  a hole no tool fitted was left uncut with only the word about corners; a core could
  come loose with no word to hold it; every end mill was held to the deepest shape of
  the step, also one it never cuts; a step was refused whole for one shape with nothing
  to cut; an inner level's roughing could reach the allowance left on the outer level's
  wall; a part hanging over the stock's edge got a rapid move into wood, which the first
  round of mends had made worse; and the first mend of the spike moved files that had
  none.
- Known and left: the last round of mends was checked by its own tests and by the
  implementer's count of which files differ and why, not by a third pass of the tester;
  a level facet on a finely curved face can be taken for a floor, which is safe and is
  no feature; a round hole of fewer than 23 sides is not taken for round; two older
  faults are on the [roadmap](../roadmap.md) and not mended, a rest pass that goes down
  further than its tool's stepdown and a V-carve that can fail on an outline that is
  nearly degenerate; the hashes are still unproven on Linux; and nothing on the page
  makes a model's shapes yet, which is slice 3.3b.

### 3D: a part's shapes in the drawing, and a drilling and a chamfer cut to the model (2026-11-30)

Slices 3.2b and 3.3b of stage 3 of [the 3D plan](3d-plan.md), built side by side, the one
in the core and the other on the page.

- **A placed part shows its shapes**, on a locked layer of its own named after it: the
  flat areas with how deep their floors lie, open ones said to be open, each way through
  as a shape of its own, and the outline. They are written when the part is placed, in
  the same step of the drawing.
- **The shapes are carried with the part** when it is moved, turned or lifted: the same
  motion, at once, without the core. For another side or another body they are worked
  out anew by the core, and a shape keeps its number where its key is found again, so
  that a step keeps its shapes. One that a step uses and that is not found again stays,
  marked lost.
- **A late answer does not fight what was done meanwhile.** Shapes that come back from
  the core after the part was moved are carried to where it now lies; after another side
  or body was chosen, or the part taken away, they are dropped, and the card says that
  the side was not changed.
- **Nothing but its part changes a part's shapes.** Moving, turning, scaling, mirroring,
  deleting, duplicating, nesting and moving to a layer leave them out; a part's layer is
  neither unlocked, renamed nor deleted; an agent's commands on shapes refuse them in
  words. A shape whose part is gone is a drawn one again, so that it can be taken away.
- **Nothing is written by itself.** Shapes were first written when a project from
  before this was opened: that could act on the project open before it, be undone for
  good, and keep a project that had only been looked at. A part without shapes says so
  on its card, with a button, and writing them is one step of the drawing.
- **A drilling tied to the model drills each hole as it ends.** Right through; to its
  point, and no further than a drill blunter than the hole can go without cutting its
  sides wider; to a flat floor, with its tip at the floor and a word that it leaves a
  point. Holes on one centre are one hole where they are of one width, and holes of
  their own, the shallowest first, where they are not.
- **A chamfer tied to the model shapes each edge from its own height, width and side**,
  with one plan to a width. It refuses an edge whose angle or radius its bit does not
  fit, a tip that would run below the floor beside the edge anywhere along it, and a bit
  whose body would reach a wall of the same part or another part, each with what would
  help.
- **What is left above floors is for floors.** It is not taken off the outline or a way
  through, whose floor is the part's own bottom, also where the part is lifted.
- Tried by a tester and read by two reviewers, the one for the cutting on the stronger
  model. The tester built 1200 drawn drillings and chamfers on the code before and
  after with no difference, some 630 tied ones made at random with nothing cut below a
  floor or wider than a hole, and thousands of moves, turns and lifts with the shapes
  carried as the core would find them. What was found and mended, besides the above: a
  counterbore and the hole through it, chosen into one drilling, came out as one plain
  hole; the tip was held against the floor at one point of an edge only; a chamfer came
  down into wood that another step had left above its floor; a hole through a lifted
  part stopped short; counts and hints took a part's shapes for drawn ones; drawn
  shapes took layers' colours in any project with a part; the picture of a project drew
  a part's outline twice.
- Tried in the running app: a part brought and placed with its shapes, moved, turned
  over, undone and redone, and a project from before this opened with its part saying
  that it has no shapes until they are written.
- Known and left: the mends were checked by their own tests, with each cutting mend
  undone to see its test fail, not by a second pass of the tester; a part's place is
  carried by the size the project holds, where the core goes by the triangles, and
  writing the shapes anew puts a stale one right; fitting the stock leaves 5 mm round a
  part, less than an open area runs; a step cannot yet be made on a part's shapes from
  the panel in the way meant, which is slice 3.4a; and only in Edit does Ctrl+Z undo a
  change of the drawing, a part's move among them, as before.

### 3D: a step takes its heights from the model (2026-11-30)

Slices 3.4a and 3.4b of stage 3 of [the 3D plan](3d-plan.md). With them a part can be
taken from its STEP file to files for the machine.

- **Choosing a part's shapes into a pocket, a contour, a chamfer or a drilling ties the
  step to the model.** The panel shows no depth and no start: it shows each shape with
  where it is cut from and to, "through" where it goes through, and what a hole or an
  edge is. What a depth was for is "Leave above the floors", and for a pocket and a
  contour the choice of where the tool may go at the part's open edges.
- **One step holds a part's shapes or drawn ones, not both**, and an inlay holds drawn
  ones only: the other kind is refused when it is clicked, with a word. A step whose
  shapes are a part's is not untied: its shapes are taken out to make it a step on drawn
  shapes.
- **The rows come from the core**, asked again whenever the project changes, and are
  dimmed while the answer for the present project is awaited. Where the core refuses,
  its words are shown, and the rows say only what each shape is.
- **A step is not ready while the core would refuse it for what the page knows**: a
  shape lost from its part, a shape whose part is gone, a V-bit on a contour that cuts
  right through, which is offered end mills only.
- **Agents see and set the same**: each shape of a part with where its wood begins and
  ends below the surface, each tied step with its cuts or the core's refusal, a step
  made tied by naming a part's shapes, what is left above floors and the open edges.
- **A shape is named by its number everywhere**: the drawing's label showed the number
  plus one, and now shows the number the panel's rows, the core's words and agents use,
  so the first shape is Shape 0.
- Tried in the running app from a STEP file: the part brought, three of its shapes
  chosen into a pocket and its outline into a contour, a tool whose cutting edges were
  too short refused in words, files made with another, and the stock taken through the
  list, which marked the step whose hole began under wood that no step had cut.
- Tried by a tester and read by a reviewer. The tester's 12000 clicks at random broke
  none of the tie's rules, and 612 tied steps agreed with the core. What they found and
  was mended: an agent could give a tied step a kept depth the core refuses, after which
  the project could be neither built nor kept; a V-bit on a contour right through was
  refused with a word about a depth that such a step has no field for; rows stayed as
  they were beside changed numbers; a step counted as ready with a lost shape; the
  filter of tools by reach judged every tool by the step's deepest shape; an agent could
  untie a step on a part's shapes and have them cut to typed numbers; a number after a
  comma in the core's words was taken for a shape; and sentences that drawn steps
  already said had moved under a new heading.
- Known and left: the mends were checked by their own tests, not by a second pass; a
  tied chamfer has nothing to take from a real part until edges are found, nor a
  drilling a hole that ends in a point, which are slices 3.5 and 3.6; a row shows the
  model's heights, and where a drill blunter than its hole stops is said in a note once
  the file is made; one end mill too wide for every shape is said of the step and names
  no shape; and the first part on the machine is the owner's to cut and measure.

### 3D: a part's faces, and holes told apart by how they end (2026-11-30)

Slices 3.5a and 3.5b of stage 3 of [the 3D plan](3d-plan.md), built side by side, the one
on the page and the other in the core.

- **The reader hands on each face of a part**: what it is, a plane, a cylinder, a cone, a
  torus or a sphere, its run of triangles, which way it looks, the surface's numbers in
  the file's axes and millimetres, how far round its axis it goes, and the faces it
  meets. They are kept with the part and handed to the core, cut to one body of a file
  with several. A part kept before is read once more. Reading them takes 7 ms of 60 and
  adds a twenty-fifth to what is kept.
- **Which way a face looks is told from the mesh.** The reader's own word for it is
  right for a mirrored copy of a part, wrong for a mirrored solid, and right again once
  either is written to a STEP file and read back; the mesh's own normals look out of
  the part in every case that was measured, and the reader's word is used only where
  they say nothing.
- **A round hole says how it ends.** Right through, with the cylinder's own diameter
  where the triangles' was a hair off; flat, on the area that is its circle; or in a
  point, as a shape of its own with the point's angle and depth. A point is a cone that
  begins at the hole's own width at the wall's bottom, narrows downward and comes to
  the axis, each held against the cone's own triangles.
- **A hole is told from a pin by the triangles**, by whether the part lies just inside
  and just outside the wall, and never by the face's word alone: that is held against
  the triangles, and where the two disagree the triangles are believed and the card
  says so. Where it cannot be told, no hole is given.
- **What is found and cannot be given is named**: a hole that opens downward, lies
  closed inside, is covered above in part or stands at a slant, each once, on the
  part's card as a mark of a few words with the sentence behind it. They are worked out
  with the shapes, kept for the visit, carried with the part when it is moved, and are
  not in the project's file.
- **A part is used without its faces where they do not fit.** Faces that do not cover
  the triangles, or say what their own triangles do not, are set aside, the holes come
  from the triangles alone, and the card says so. No shape is given that the project's
  file would refuse.
- **Shapes written before this keep their numbers.** A key is the same with and without
  faces, so that a step keeps its shapes when they are written anew, and the card of a
  part whose shapes are from before says "Holes not told apart".
- Tried by a tester and read by a reviewer on the stronger model. The tester made some
  45 parts with OpenCASCADE itself, read them with the reader and put them through the
  core on every side, turned and lifted, and through some 3000 drillings: no pin was
  given as a hole, and no tool went below a hole's bottom or wider than it. What they
  found and was mended: any cone under a hole was taken for its point, so that a hole
  over a bell-shaped hollow was given with its top below its floor, which the project's
  file refuses, and a wide hole over a shoulder was given a point and drilled short;
  holes of one width on one axis with wood between were taken for one, and the upper
  one lost; a hole through with a bevelled way out was given rightly and said on the
  card to have no bottom; a pointed hole was given on the faces' word alone; a part of
  400 holes took five seconds, where finding the holes now takes 66 ms; faces that did
  not cover a body stopped the body from being shown at all; and the page let through
  faces that the core refuses.
- Tried in the running app: a plate with a hole ending in a point of 118 degrees and one
  with a counterbore, each read as it is.
- Known and left: the mends were checked by their own tests, not by a second pass; all
  of a part's shapes for 400 holes still take two and a half seconds, nearly all of it
  finding the areas; a hole tilted by less than half a degree counts as upright; a
  grooved or threaded hole is given through at its smallest bore; a drill's point that
  ends on a smaller bore or a flat is not a point; and the faces of a hole that are
  splines throughout were not tried.

### 3D: edges, what is not reached, and a part's file made anew (2026-11-30)

Slices 3.6 and 3.7 of stage 3 of [the 3D plan](3d-plan.md), each with a side in the core
and one on the page.

- **A bevel or a rounding that goes all the way round a level edge is a shape**, of the
  side it is on, with its width, its angle off upright or its radius, its top and its
  foot, which a chamfer tied to the model shapes. A wall with draft is none: a face
  steeper than ten degrees off upright is a wall. The label and the row name the bit, a
  V-bit of twice that angle, since that is what is read at the machine.
- **What a chamfer cannot do is named on the part's card**: a bevel or rounding along
  part of an edge only, how many square millimetres are not reached from above, and how
  many faces are sloped or curved and wait for the cutting to the model.
- **A chamfer's bit is held against everything of the part within its reach**, all along
  its tracks: where the part stands higher than the bit's surface there, the step is
  refused with the width of bit that would pass. A chamfer says what a round bit leaves
  in a corner, as a pocket and a contour say what they leave.
- **A new version of a part's file is brought from its card**, and by an agent. The part
  stays where its file's origin lay in the stock, standing and turned as it was. Its
  shapes are matched to the old: by key where one old and one new shape of one sort
  carry it, else by how much the outlines overlap, holes by centre and width. A shape
  found again keeps its number and takes its new outline and heights; one that a step
  uses and is not found stays, marked lost, and the step is not ready; one that nothing
  uses goes. It is one step of the drawing.
- **The notice says what changed**: the part's size or place where they did, how many
  shapes changed, how many of those are in steps and changed in what is cut of them, how
  many are new, lost or gone.
- Tried in the running app: a plate with a hole in a drilling given another plate's
  file, with the numbers kept, the hole lost and said so.
- Tried by a tester and read by a reviewer on the stronger model. The tester made the
  parts with OpenCASCADE and simulated a chamfer on every edge given, on four sides,
  three turns and two lifts, and 24 changed files, with no cut gone wrong and no shape
  matched silently to another. What they found and was mended: a chamfer on an outside
  edge could cut into a higher tier of the same part on the wood's side; two features
  could change places between steps, since keys made unlike by a number were trusted
  and the outer of two bevels gone gave its key to the inner; every outside rounding
  was refused for the bit that fits it, so that none had been taken through to a cut; a
  rounded mouth of a hole was missed at the reader's own fineness and called an edge in
  part; a countersink over a pointed hole was refused falsely; a hole at the limit was
  matched or lost by a float's last digit; and a refit that failed for any reason said
  that the old file was not there and placed the new one by its corner.
- Known and left: the mends were checked by their own tests, each seen to fail with its
  mend taken out, and a rounding by a sweep of the bit along the G-code of the
  implementer's own, not by a second pass of the tester nor by the app's simulation;
  what counts as the same feature has limits that are marked and not silent, a pocket
  moved by more than a ninth of its length is lost, and so is the outline of a part
  grown on every side; a matched shape's depth follows the model with only the count
  said until slice 3.8; a body is kept by its number in the file; a part that grew at
  its bottom rises in the stock; the panel does not yet say before a file is made that
  no bit of the tool list fits an edge, the build says it; and a real part's bevels as
  another CAD writes them were not tried.

### 3D: a step says what changed since it was last generated (2026-11-30)

Slice 3.8, the last of stage 3 of [the 3D plan](3d-plan.md).

- **What a step tied to the model cut is remembered each time its files are asked for**,
  in the project, in the step: each shape's start and end, and the stock's thickness
  they were cut in. Where a shape now cuts otherwise, its row says what it was, the
  step is marked in the list, and the Export tab says it beside the file. Generating
  again clears it, as the owner decided, and that build says once among its notes what
  had changed, the stock's thickness first where that did.
- **Only asking for files counts**: Generate, a step's file from its menu, a download,
  and an agent's build. The stock step by step and the Export tab work the stock out by
  themselves when they are shown, and that records nothing, so that a mark is not
  cleared by a look.
- **Writing it does not make fresh files look out of date.** Files are out of date when
  the project is another than the one they were made from, and the record changes the
  project: it is written in one action that takes the made files along. A record of a
  build that began before the latest one is not taken.
- **A record leaves with its shape**, when the shape leaves the step or the drawing,
  since a number is given again to another shape.
- **A chamfer's rows say when no bit fits an edge**: no V-bit of the tool list for a
  bevel's angle, no bit for a rounding's radius, or that another bit of the list would,
  judged as the core judges.
- Tried in the running app: a pocket generated, then given half a millimetre to leave,
  read what it was beside what it is, and after another Generate said it once and no
  more, with its files not out of date.
- Tried by a tester and read by a reviewer. The G-code of every tied step was the same
  with a record, without one and with another. What they found and was mended: a cut
  right through was kept as the stock's thickness with nothing to say that it went
  through, so that a thicker stock made it "now goes right through" and a thinner one
  made a blind cut "no longer" do so; an older build that finished late recorded over a
  newer one; a record outlived its shape and spoke for the next one given its number;
  the stock was cut again from the first tied step after every record, 609 ms where it
  had been 8, since a kept step was known by its whole text; opening a view cleared the
  mark and threw the note away unseen; every step was asked of the core at every change
  of the project; and a chamfer's row said "1.5 wide, was 5".
- Known and left: the mends were checked by their own tests, not by a second pass; a
  shape that had nothing to cut when the step was last generated and has a cut now is
  not marked, as one added since is not; every Generate that changes what was cut keeps
  the project, so that two windows on one project can meet the question of which to
  keep; and a step that undo brings back comes with its older record.

With this stage 3 is built. Its thirteen slices each went through a tester and a reviewer,
the cutting ones on the stronger model, and the files of drawn shapes were held by hashes
throughout, on Windows and on Linux. What stage 3 leaves: the first part on the machine;
the cutting to the model's surface, the ball end mill and the check against the model,
which are stages 4 to 7; and what the roadmap names beside them.

### A finishing pass is taken deep only while it is light (2026-11-30)

Found while the 3D work was tried, and decided by the owner.

- **What was found.** A tester saw a small end mill go down 1 mm at once where its row
  says 0.5, and took it for a fault of the passes that clear what a larger tool left.
  It was traced on 108 builds, each move replayed on a block of wood: those passes take
  no more than the stepdown, and the deep moves in them go down through air. What goes
  deeper is the pass that finishes a pocket's walls, which steps by its tool's width,
  on purpose, and a contour's and an insert's, which take the wall's whole height.
- **What was decided.** Such a pass is a light cut taken deep, and nothing held it to be
  light. It may go down by its tool's width, a contour's the whole wall, only while what
  it takes off the walls is at most a tenth of the tool's diameter. Above that it goes
  down by the row's stepdown, never more than the tool is wide, and the build says so in
  a note where that takes more passes. With the 0.1 mm that is left by default, every
  tool of 1 mm and wider cuts as it did, and the 184 hashes hold.
- Tried by a tester and read by a reviewer: 400 projects made at random and a grid of
  some 3000 pockets, contours and flat inlays came out the same within a tenth, byte for
  byte, and every held pass kept to its step and ended at its floor. What they found and
  was mended: the note was said also where the held pass came to as many passes as
  before.
- Decided by the owner on 2026-11-30: within a tenth a contour's and an insert's
  finishing pass stays as it is, the whole wall at once, however thin its tool. Holding
  it to the tool's width, as a pocket's is, would have changed the file of every contour
  and insert there is.
- Known and left: below the tabs' top a
  contour's last lap goes down by the stepdown also where that is more than its tool is
  wide, as roughing does.

### A V-carve is the same file every time, and keeps to its shape (2026-12-01)

Found while the 3D work was tried, older than it, and built at the owner's word.

- **What was found.** A tester's shapes made at random stopped a test build inside the
  library that finds the middle line of a shape, on some runs and not on others. In the
  app nothing stops, since the check that stopped it is in test builds only. The app
  gave a different file from one run to the next instead: one pocket came out seven ways
  in twelve tries, and of one shape nine runs in a hundred cut outside the outline, at
  worst 1.76 mm too deep.
- **The cause.** An outline is rounded to a thousandth of a millimetre before its middle
  line is worked out. Rounding can lay two sides on each other, fold a spike flat, put a
  corner inside a side, or make two sides cross, and the library allows none of these.
  Given one, its answer went by the random levels of a skip list it keeps. Apart from
  that, the library's own arithmetic fails on some sound clusters of very fine detail,
  according to where on the grid they lie.
- **The rounded outline is checked, and mended where rounding broke it.** Sides that lie
  near each other are compared exactly. A sound outline goes on as it was, so that the
  184 hashes hold. A broken one is mended: a wall or a gap under a thousandth becomes
  none, a hair goes whole, and a piece that no disc wider than the grid fits in is left
  out. An outline that crosses itself by more than rounding can account for is refused,
  with the place. A step all of whose shapes are narrower than the grid says that there
  is nothing to carve.
- **Every answer is held against the outline.** Each point of the middle line that is
  handed on, and the middle of each straight stretch, must have the room it claims,
  measured to the mended outline. Where one has not, the middle line is asked for again
  with the outline moved by whole steps of the grid, at up to four fixed places. If none
  gives a sound answer the shape is refused with the place, and the message says to
  simplify the outline there.
- **The skip list's levels come from a fixed seed**, in a copy of `cpp_map` 0.2.0 kept
  under `vendor/` and used in place of the published one. `vendor/README.md` says what
  was changed. The settings for random numbers in the page's core went with their use.
- **Decided on the way, and the owner's to overrule.** A mend says nothing to the user. A
  piece narrower than about a thousandth of a millimetre is left out without a note.
- Decided by the owner on 2026-12-01: a step whose plug cannot be carved gives its
  pocket's file, as before, and shows the plug's error.
- Tried by a tester in five passes and read by a reviewer in six. Some 2,800 awkward
  projects gave the same file on every run, in the test build, the app's build and the
  page's core. Of 2,342 parts held against their shapes, 25 still cut a hairline outside,
  at most 0.031 mm², where the code before cut up to 28 mm² outside. Of 886 drawings made
  to provoke a refusal none was refused at the third round; the last build was run over
  the first 466 of their parts and gave the same.
- What they found and was mended:
  - The first mend moved points one at a time. It refused shapes that nearly touch, let a
    pocket and its plug disagree, and took time that grew faster than the square of the
    outline. One pass of the overlay library took its place.
  - A plug's error was swallowed.
  - The overlay kept a folded hair as a ring one step wide, and edges were kept by the
    outline as drawn, so that a V-bit went down outside the shape, by up to 6 mm².
  - An outline of 1,500 hairs showed the library's own fault on sound input. The check of
    every answer is for that.
  - The second try repeated the first for an outline that begins at the stock's corner.
  - A refusal named the outline's first point.
  - A straight stretch was held to its room at its ends only.
  - The inside test took 1.6 GB for a comb of 20,000 tall teeth. Its first cure, with the
    check of every point, made fine combs 20 to 40 times slower. Both the inside test and
    the search for the nearest side are trees now, and such a comb is faster than before
    the round: some 10 s against 26 to 36 s for 20,000 teeth.
  - Moving an outline that lies at the end of the grid overflowed.
- Known and left:
  - A hairline cut across a slit or a spike about a thousandth wide: the 25 parts above,
    and up to 0.059 mm² in one mixed set.
  - An outline of thousands of long hairs takes one to two minutes a part to build or to
    be refused.
  - The check sees a middle line that claims too much room. It does not see one with
    stretches missing, which would leave wood uncut.
  - Whether a very fine cluster is refused can go by its place on the grid, its scale
    and its mirroring. One such shape is known.
  - The test build can name the middle of the outline where the app's build names the
    place of the trouble, and it prints the library's caught failures.
  - A circle of 50,000 points takes about 3 s where it took 1.6 s before every point was
    checked. Before this work it took 5 to 7 s.
  - A comb of 20,000 teeth takes about 6 GB while its paths are made, 7.6 GB before: the
    middle line is worked out several times for a part and each is held.
  - Strips 5 to 12 µm wide are not carved and are marked too narrow, as before.
  - The kept copy's own tests are not run with the workspace.
  - A failure inside the library other than a wrong answer is caught in the server and in
    the tests, not in the page's core, which cannot catch one, as before.
  - A step whose areas all fold to nothing and which has open lines gets two errors.
  - Where a point that is not a number is placed is tested by itself, not where it is
    called from, since no outline is known that makes the library give one.

### 3D: a piece cut free is a check (2026-12-01)

Slice 4.0 of stage 4 of [the 3D plan](3d-plan.md), as the owner decided under (c).

- **A loose piece is found on the simulated stock**, and needs no model. After a cut, the
  wood not cut right through is taken as pieces that hang together, cell beside cell;
  two that touch corner to corner only are two. A tab and a skin at the bottom join.
- **The board is the piece with the most cells on the stock's edge**, where a board is
  held; where none reaches the edge, or two reach it as far, the largest. The plan had
  the largest, which named the frame round a part larger than it as what was cut free,
  and plug and insert boards are cut close to their parts. Every other piece that was
  part of the board before the cut is cut free by it, the board after the cut being
  chosen by the same rule among those only: a piece that was loose already is neither
  said again when it is cut into nor taken for the board, so that a cut into the board
  beside a large loose half does not make what is left of the board loose.
- **A hair-thin sliver is not said**: a piece nowhere two cells wide both ways, which is
  0.1 to some 0.4 mm on a usual board, the cell being 0.05 to about 0.2 mm.
- **It is a check, the app's ▲, and the file is still given**: how many pieces, and of
  the largest about its width and height and the middle of its box, in the drawing's
  millimetres, or a plug's or insert's board's own. "About", since the box is the cells',
  a cell or so off on a large stock. Every piece is said, also where the
  step is set to cut loose, as the owner decided. "Hold … down with tape" stays among
  what to do before cutting, from the step's shapes, as it was.
- **Where it is said.** In the stock step by step, among the warnings of the line that
  cut it free, which the list's "!", the line's marks in Export and an agent's
  `timeline_build` already show; so two lines that close a loop between them have it on
  the second. Where a file is simulated alone, in a new list of the simulation's checks
  beside its problems, which the file's card counts and shows after the file's own
  warnings, and an agent's `step_build` gives among them. A plug's or the inserts' file
  in the list carries the same, shown on its line in Export. A file an agent exports
  carries what its steps cut free, each once, and nothing else of how they went. Where a
  core older than the field gives none, the page shows none and does not fail.
- **The file's own warnings do not have it**, so that what `build` gives of a file is as
  it was and the 184 hashes of drawn shapes hold.
- **Looked for only where a move goes down to the stock's bottom**, so that most lines
  cost nothing, and the wood before the cut is searched only where the wood after it has
  a piece besides the board. On a full board of 1.85 million cells cut into 484 pieces
  one search takes some 13 ms and the whole, before and after, some 34 ms.
- **A glued-in plug hangs on the board** where it touches the wood round it, as a plug
  in its pocket does; one cut out round with the stock under it is a piece like any
  other. Steps done by hand free nothing: a glue-up adds wood, and a sawing takes off
  only what stands above the surface.

### 3D: the model's map (2026-12-01)

Slice 4.1 of stage 4 of [the 3D plan](3d-plan.md).

- **A placed part on the stock's own grid**, in the new `against.rs`: at each cell's
  centre the top of the part, the highest of its triangles over that point, kept only
  over the part's box. It is made triangle by triangle over the centres each covers:
  500,000 triangles on a full board take some 0.12 s, and a map costs 13 bytes a cell,
  24 MB over a full board.
- **Heights are the simulation's**: 0 at the stock's top and negative below, the
  thickness taken off once when the map is made, so that the comparison holds one
  number against another of the same kind at every cell. A level floor is exact.
- **With each cell**: the highest and the lowest of it and its eight neighbours, the
  model moved a cell to every side; whether its top is level or sloped, by the
  triangle's own height span, `model.rs`'s rule for a floor, so that a face tilted by
  microns can go either way with how finely it is cut into triangles; and whether it is
  a way through, an empty cell walled in by the part. Outside the part's box everything
  is nothing, and the lowest of nine is nothing wherever a neighbour is off the part.
- **Ways through are found by a flood from the box's edge**, side to side only. A
  slanted slot about a cell wide, open to the side, is taken for one, and a hole whose
  wall is thinner than a cell is not one: limits, held by a test.
- **A span is widened by a hair**, a billionth of a millimetre, since where a
  neighbour's corner splits an edge the two triangles can put that edge a rounding
  apart, and a centre right on it fell in neither. A case found by search holds it.
- **A part with a corner that is not a number has no map**, and is refused with a
  sentence, as is a placed part the project would refuse. A part merely off the stock,
  or with nothing to be seen from above, has a true map of no cells.
- **The grid is worked out in one place**, `Grid::of`, for the timeline and the builds
  to call in 4.2, so that the map's grid and the simulation's cannot differ.
- **A map is kept by a key** that is the text of what it hangs on: the model's
  fingerprint, the body, the part's whole place, the grid and the thickness. The wasm
  keeps up to 8 maps and 128 MB beside the timeline's cache, the newest always, and the
  page can ask by key before it sends triangles.
- **A tester and a reviewer** found one fault: one bad triangle emptied the whole map,
  which was kept as if it were good. Against a brute-force answer of the tester's own
  the map was right on some 700 made-up parts. Mended with it: the gap at a split edge,
  heights that overflow, an array of triangles cut short. Left: the limits above.

### 3D: the stock compared with the parts as the list is gone through (2026-12-01)

Slice 4.2 of stage 4 of [the 3D plan](3d-plan.md), after the model's map of 4.1, with the
owner's decisions (a), (b) and (f).

- **The grid is worked out in one place.** `against::Grid::of_stock` gives the cell and the
  count of cells for a stock; the list of steps, a file simulated by itself and a part's
  map are all on it, and the count of cells is `sim::cells_along`, which `HeightMap::new`
  uses as well. A test holds the three to the same grid for stocks of several sizes, a
  drawing scaled and one mirrored.
- **The smallest difference said is a setting of the project**, `check.smallest`: 0.05 mm
  unless the project says otherwise, left out of the file while it is that, and refused
  under 0.01 mm, which is how finely a part's curved faces are read, and over 1 mm, where
  a millimetre of wood left would go unsaid. No new file version: `Project` passes over
  a field it does not know, so an older app reads such a file and drops the setting.
- **The comparison.** At each cell that holds the part, wood is left by the stock's
  height less the highest of the part's nine cells, and the part is cut into by the lowest
  of the nine less the stock, where that is something. So a wall that falls between two
  cells, or a cell off, gives nothing, and at the part's edge nothing counts as cut into.
  Each is said from the setting up. For one part at one point of the list: the most left
  over level faces, the most left over sloped or curved ones, and the most cut into, each
  with the place of its first such cell, the area it is on and the count of cells. Ways
  through are not compared: 4.3 judges them by the wood beside them.
- **While the list is gone through**, each part whose map is at hand is compared after
  every entry: what the stock holds over it, and what this entry cut into it, the cells
  it lowered itself that now lie below the part by the setting or more. A byte a cell
  beside the stock says whether a drawn step or a tied one cut into the part there, a
  tied one for good once it has; it is kept and taken up again with the stock.
- **Only a step tied to the model is held to it**, as the owner decided: one that cuts into
  any part says so among its warnings, a check, with the part's name, how deep at most,
  where and over how much; the file is still given. What a drawn step cuts into a part is
  carried as data, for the card to say plainly. Wood left is never a warning.
- **At the end of the list** each of the drawing's models has the numbers, the worst cut
  into it by a tied step and by a drawn one with their steps, how many cells hold it, or
  that it is unchecked, its map not being at hand.
- **Each snapshot carries the difference thinned as the heights are**, the worst of each
  block, a cut into a part before wood left and then the larger, NaN off the parts and
  where nothing is said, and a byte that says whether the block is on a part, whether that
  difference is on a sloped face, and which kind of step made a cut. Without a part
  checked a snapshot carries neither.
- **The cache.** The steps' outcomes hang on the keys of the maps at hand besides the
  project, so that what was checked against a map is never kept past it; a part moved
  does everything again, as its place is in the project.
- **The page gives the maps first.** Before the stock is asked for, the core's worker gives
  the core the map of every part it lacks. Where it does not hold a part's triangles the
  page is asked for them, as for any other question about a part, and a part whose file is
  not here is left unchecked while the stock is worked out.
- **What it costs.** On a full board of 1.85 million cells and one part over all of it,
  in a release build: the comparison 25 ms, what a step cut into it 27 ms, the thinned
  difference 9 ms. An entry that changes nothing over a part takes over what it had,
  and the thinned difference is made again only over what an entry can have touched. A
  list of 30 pockets with 4 parts on such a board takes 0.52 s from a fresh start where
  it takes 0.12 s unchecked, and 18 ms resumed after its last step is edited, 7 ms
  unchecked. A snapshot of 600 by 400 cells weighs 3.7 MB with the difference, of which
  it is 1.0 MB; the 24 stocks kept take 267 MB, a byte a cell of them for who cut.
- Tried by a tester and read by a reviewer. What they found and was mended:
  - The store of maps let go of maps in use, by the order they were made: of ten parts
    the first two came out unchecked and every working out made all ten again. The maps
    the project in hand needs are now held, looking one up counts as use, and the store
    is bounded by bytes only, 256 MB, ten maps of a part over a whole board: a part
    whose map does not fit beside the others is unchecked and says so.
  - Every unchecked part said its file was not at hand. It now says the true reason:
    the file is not here, the map could not be made, with the core's sentence, there
    was no room, or the part is higher than the stock is thick, which was read as cut
    into by the fresh stock.
  - One missing file made the page read and send every part on every working out. The
    core now says which maps it lacks; the page reads and sends those only, and what it
    could not read is not read again in the visit until the file is brought.
  - The stock and the files hung on the check: a change of the setting built every
    file again, and a preview between two workings out took the list without the maps.
    What the stock and the files are now hangs on nothing of the check; a step's check
    is kept beside it with a key of its own, and only the stock's own working out wants
    it, so that a file or a preview does nothing again for it.
  - A step was said to cut the whole depth of a cut it only deepened, and a cut right
    through was said deeper than the part is thick. A step's cut is what it took, from
    where the stock stood before it or the part's lowest down to where it stands, held
    at the part's bottom.
  - The mark of who cut a cell outlived a glued insert that filled it, and a glue-up
    marked what it settled as a drawn step's. A cell no longer cut into forgets its
    mark, and entries done by hand mark nothing. The worst cut a step made stays named
    though filled again, and says so.
  - The place of the most was the first of many equal cells, a corner of a flat cut; it
    is now the cell nearest their middle. Numbers handed on are rounded, and the
    sentence says areas as whole square millimetres from 10 up.

### 3D: what is named of a part at the end of the list (2026-12-01)

Slice 4.3 of stage 4 of [the 3D plan](3d-plan.md), after the comparison of 4.2, with the
owner's decisions (c), (d) and (g).

- **All of it is said of the end of the list**, part by part, from the stock as the last
  entry leaves it, and is kept beside the check's key: a list taken through again
  without change does not work it out again.
- **Places.** Wood left on level cells that hangs together, side to side, is one place,
  with its area, its most and the cell nearest its middle. The largest twelve are
  handed on, the largest first, with how many there are and their area together. A
  corner a round bit leaves is such a place, and corners are not told apart. Wood on
  sloped faces is the one number 4.2 has.
- **Shapes**, of each of the part's shapes in the drawing that is not lost: cut, cut in
  part or not cut, with the share of the cells it is judged by that wood stands on, and
  the most.
  - An area by its own floor: the cells inside it where the part is level at its
    height and nothing higher is among their nine, so neither the deeper shapes inside
    it nor the ring along its walls, where the nine-cell rule says nothing.
  - A blind hole by its bottom, a flat one as an area, one ending in a point by the
    cells of its cone; a bevel, a rounding and a sloped face by their own cells.
  - The outline, a way through and a hole right through by the wood beside the wall on
    its open side, the second and third cell out: free where it is all down to the part's
    bottom, the part's lift for a lifted part; held in so many places, with the length
    held and the wall's; or not cut. What a round bit leaves in a corner of a way through
    holds nothing where the rest of the wall is free. A way through too narrow for such
    cells is judged by its own: down or not. A part past the stock's edge is judged where
    the stock is.
  - Cut is where wood is left on no more than 2 % of the cells farther than 2 mm from the
    shape's outline, so that a pocket rightly cut, with nothing but its round corners
    left, reads as cut; not cut is where it is left on three quarters of its cells or
    more; between, in part. A shape with no cell of its own on the grid says so.
- **Parts that overlap**: for each pair of checked parts that hold cells together, the
  area and where, on the timeline. It hangs on their maps alone.
- **The thinned picture**: among cuts in a block, one by a tied step or by no step known
  now wins over one by a drawn step whatever their depths, as the page's own thinning
  does.
- **What it costs.** In a release build, on a full board: a part of 400 ways through and
  its outline, 401 shapes, in 9 ms; the end of a list of 30 steps with 4 parts of 145 by
  95 mm, an outline and a top each, in some 100 ms together, so that the list resumed
  after its last step is edited takes 126 ms where it took 18.
- Tried by a tester and read by a reviewer. What they found and was mended:
  - The rule for corners was wrong both ways: it wiped every held stretch near a corner,
    losing real tabs, and missed corners rounded in fine pieces and those of islands. It
    is gone. Wood beside a wall now holds the part only where the standing wood it belongs
    to reaches farther from the part than 2 mm, across the cut to the wood beyond: a
    corner's wood, which reaches 0.29 of the bit's radius, under 2 mm for a bit up to some
    13.8 mm, a sliver left by a cut a tenth too far out, and a speck hold nothing.
  - A wall's length was counted along a ring of cells, a third too long round a circle. It
    is now its shape's outline, the part of it on the stock, and the length held is the
    held share of that. How high the wood stands where it holds, and the middle of each
    place, are handed on, so that a skin of 2 mm is told from a wall never cut.
  - A small or narrow shape rightly cut read as cut in part: with no cell farther than 2 mm
    from its outline, it is now cut where wood is left on no more than a quarter of it, a
    square pocket as wide as its bit keeping 21.5 % in its corners.
  - A pocket cut to half a millimetre above its floor read as not cut. Not cut now needs
    wood at 90 % of the height there was to cut, on three quarters of its cells; the most
    away from its outline is handed on beside the most.
  - A place now says the shape whose floor it lies on.
  - Overlaps are kept with the maps' key.
  - Found with the project's test part in the page: a hole 5 mm across right through a
    counterbore's floor, never cut, read as cut. No wood in a way through under some 5.6
    mm across could reach 2 mm from its wall, measured along rows and columns, so
    nothing in it held. The distance is now a straight one, and a way through with no
    cell farther than 2 mm from its wall, and the part of one that runs on narrower than
    that past 2 mm from its wide part, as a slot from a window, are judged by their own
    cells: cut where the stock stands on a quarter of them or less, not cut on three
    quarters or more, in part between. A wide way's corners stay with its wide part.
    Holes of 2 to 8 mm and a slot 3 wide are tested untouched, cut and half cut.
- Known and left, as limits: an overlap is of parts seen from above, whatever their
  heights; a wall is judged only where the stock is, and another part's wood beside it
  holds it like any other wood; the ring of cells along a floor's walls is in no place, so
  that a place's area is short by it, 276.6 of a floor's 280 mm²; an area whose floor is
  the part's bottom and that is open to the side would have no cells, and the app writes
  none (`features.rs` leaves out every floor at the part's bottom, and its ways through
  are closed all round).
- What it costs now, in a release build on a full board: a round part of 5,000 points
  and 50 shapes in 26 ms, its outline's mask 3 ms of it and the wood beside its wall 18 ms.

### 3D: the difference in colours (2026-12-02)

Slice 4.5 of stage 4 of [the 3D plan](3d-plan.md), with the owner's decisions (a), (d) and
(e).

- **A tick box "Against the model"** in the stock's 3D view, step by step, colours the
  wood of each part by the difference at the line shown: wood left on level faces blue,
  stronger with more; wood left on sloped or curved faces violet, since nothing cuts those
  before stage 5; a cut into the part by a step tied to the model, or by no step known,
  red, the colour of a fault; a cut by a drawn step yellow, what the user drew. Where
  nothing is said, and off the parts, the wood is as it was drawn. The see-through parts
  of "Show the model" work with it.
- **The colours are held by measured distances**, not by eye. Each colour is blended into
  the wood in linear light, as the scene does it, at a weakest strength of 0.7 and a full
  one of 1, from the smallest difference said up to 0.5 mm (twice the smallest where that
  is more). A test holds each of the four, at both strengths, 30 or more in Lab from the
  wood and from the deepest of the wood the view draws, and 20 or more from each other
  kind, with the yellow and the red apart in lightness as well as hue, and the violet and
  the blue likewise, so that a colour-blind user tells them apart. The same function
  draws the picture an agent gets, so that the two agree.
- **The view thins the map as the heights are thinned**: the worst of a block, a cut into
  a part winning over wood left, and among cuts one by a tied or unknown step winning over
  one by a drawn step whatever their depths, then the deeper. The scene and the map share
  one display step. A legend names the colours and the scale, and the number under the
  pointer ("left 0.30 mm", "cut into 0.20 mm by a drawn step", "no difference") works
  without the dimensions being shown.
- **The tick is part of the page's address**, `…/stock/<n>/against`, so that a reload, Back
  and a bookmark come to it. Ticking does not make a new entry of the history, and
  stepping through the list with it on does not either. An address with the tick on a
  project where no part is checked loads, shows no tick box and is written without it.
  What the address needs of the difference lives in `model/againstSeen.ts`, so that the
  state does not hang on components.
- **Found by a tester and a reviewer, and mended**: the amber was nearly the tan of the
  wood and blue and violet were told apart by hue alone; glued-in wood was not coloured,
  though the core says a difference over it and the pointer read a number there, so its
  top is coloured by the same function now; the box showed where a part was said to be
  checked though no snapshot carried the numbers, so it shows only where one does, and the
  legend only where the map for the point shown was made; the legend's ramp began at plain
  wood, not at the weakest colour; a smallest difference that was missing, zero or
  negative gave "NaN to NaN mm", so it is taken as 0.05 everywhere; a difference rounding
  to 0.00 read "left 0.00 mm" and now reads "under 0.01 mm"; which snapshot's arrays reach
  the view, the reducer's action and the shared display step have tests.
- **Left as they are**, on purpose: colours fade between neighbouring cells; the number
  under the pointer has no keyboard route; ticking makes the scene again, as stepping does;
  the tick is remembered while a project is open and not after.
- **Left: a cut into a part right through the stock has no colour in the 3D view.** The
  view leaves out the cells that are cut right through, so there is no surface to
  colour; the card, the step's check and an agent's picture from above say it. Found
  with slice 4.6 and left, since a floor drawn at the stock's bottom for such cells was
  not tried in a browser.

### 3D: the part's card says what the list came to (2026-12-02)

Slice 4.4 of stage 4, with the owner's decisions (a), (b), (d) and (g).

- **A pure function made from the timeline, the project and the part** says what the card
  shows, in `model/partCard.ts`: that the stock is not worked out yet, was called off, could
  not be worked out (the first error on hover) or is of another project than the one now,
  each with the button that works it out; why a part is not checked; and of a checked part
  at most eight short lines, each only where there is something to say. Numbers of an older
  stock are never given as current.
- **The eight lines**: a cut by a step tied to the model, a ▲ check with the step's name; a
  cut by a drawn step, plainly, as a drawn step's; a cut no step accounts for; wood left,
  the most and in how many places; wood on sloped or curved faces; one line for the
  outline ("Outline not cut", "Outline still held in 4 places"); one for all other shapes
  together, ways through among them ("3 shapes not cut, 1 partly cut"), the kinds on hover;
  one for the parts that overlap, a check on both cards. Where there is nothing to say, one
  quiet line, "The stock is as the model has it". The words are in the voice of the card's
  neighbours, millimetres to one decimal and two under a tenth, and a long name is cut with
  an ellipsis and whole on hover. The longer sentences are on hover, in the past tense where
  they tell what a step took, since the worst a step ever took may have been filled again.
- **A click leads to the picture.** A line about a cut or wood left sets the stage to the
  stock, the point to the step named (or the end) and turns "Against the model" on where
  the list has colours. A click on a shapes line leaves the drawing's editing, closes a step
  that is open and selects the shapes, which the drawing already shows as selected: a
  part's shapes lie on a locked layer, which a selection drops while the drawing is edited,
  so that the first form of the click could light nothing. Where the part's layer is
  hidden the line is no button and its hover says so. No marker was built in the 3D view
  for a place: opening it at the right point with the colours on is enough.
- **The setting.** One field, "Smallest difference said", in mm, from 0.01 to 1 as the core
  takes it, written to the project as `check.smallest` through the drawing's own change, so
  that Undo and Redo take it back and the usual 0.05 is left out. A number stored outside
  the range, or an empty `check`, is cleaned out when the field is next committed.
- **The marks in the list** already worked through the channels there were: a tied step's
  cut is a warning of the step, so it has its "!" and note in the list, a check on its line
  in Export and a place in the file's count; a drawn step's cut has none. Tests hold it.
- **Found by a tester and a reviewer, and mended**: the shapes click above; the card was
  eleven lines and more for each overlapping part, now eight; "Left: up to 0.3 mm" did not
  say it was wood; the tied and the drawn line read as different kinds of thing; "held"
  alone read like good news; a cut standing at the end that no named step accounts for was
  hidden behind them; a run that failed or was called off read "not worked out yet"; a step
  gone from the list led nowhere sound; the field gave no range; Undo left a `check` key
  holding nothing; every card was a live region.
- **Left as they are**, on purpose: meaning carried in hover titles, as the app's other
  marks have it; every write to the project makes the card out of date, as the stock's own
  view has it; "Work it out" from a card moves the stock's point to the end.

### 3D: agents get the check (2026-12-02)

Slice 4.6 of stage 4, the last, with the owner's decisions (a) and (e).

- **`timeline_build` and `stock_render` tell, for each placed part,** what the check found,
  in `againstModels` (a name that cannot be taken for the plug and insert files, which
  `parts` already is): whether it is checked and why not; the wood left on level and on
  sloped faces, the most and where; the places, the largest five with where and on which
  shape; the cut into it by a step tied to the model and by a drawn step, each with the step;
  the shapes not cut or partly cut with their kind and what backs them (the share, the most,
  where an outline or a way through is held, how high and where), the cut ones counted; and
  the parts that overlap. `againstMeaning` says once how to read it: a cut by a tied step
  is a FAULT to be reported, a cut by a drawn step is what the user drew, wood left is no
  error by itself, sloped and curved faces are not cut smooth by any step yet (a pocket down to the part leaves stairs, slice 5.8). `stock_render` at a point also
  says what the stock holds over each part there (`heldAtThisPoint`).
- **`stock_render` takes `against`** and draws the difference over the relief from above
  with the page's own colour function, and says what each colour means and the scale. Where
  no part is checked at that point it says so and draws as before; for a step's own board it
  is drawn without.
- **`project_get`** says `stockCheck` (not worked out, up to date or out of date, and the
  smallest difference said) and for each part `lastCheck`, a line, prefixed "out of date:"
  where the project has changed since.
- **`check_set`**, a new small command, sets the smallest difference said. The core is
  asked first with the number as given, so that it refuses in its own words what it would
  not write; the change goes through the page's own `withSmallestSaid`, so that Undo and
  the default-left-out rule hold.
- The commands' descriptions, the copy of them the relay is shipped with
  (`mcp/src/commands.json`) and the relay's instructions say so: the stock's working-out
  says how the stock differs from each 3D part, and a cut by a step tied to the model is to
  be reported to the user. The guide, the roadmap and the checklist say stage 4 is built.
  Where a core is older than the fields, the answers leave them out.
- **Found by a tester and a reviewer, and mended.** What a step took was said in the
  present though it is the most the step ever took and may have been filled again: it is
  said in the past now ("a step tied to the model took up to 0.2 mm out of the part"), in
  fields that say so (`tookOutByStepTiedToTheModel`, `tookOutByDrawnStep`), with
  `cutIntoAtTheEnd` for what stands there now. A cut at the end that no step named
  accounts for, which the card says and the legend paints red, was not said to an agent: it
  is `cutIntoWithNoStepKnown`, a fault, by the card's own function (`unaccountedCut`).
  A picture of a middle point came with the numbers of the end of the list: the full
  block, said to be of the end, comes only with `timeline_build` and `stock_render` at
  the end, and a picture of another point gets `heldAtThisPoint`, with a line for each
  part, and a note where the rest is. "No part is checked" was said where parts were
  checked and nothing differed: the picture now says one of four true sentences and draws
  no legend where nothing is drawn. The answer had no bound (300 shapes made 28 KB, 300
  walls held 86 KB): the worst 20 shapes are told, not cut first, with the counts by kind,
  of those cut and of those with no cells; a wall's places to three, overlaps to ten; four
  parts of 300 shapes come to under 30 KB. Names were made to read by themselves
  (`heldInPlaces`, `heldLengthMm`, `wallLengthMm`, `woodStandsMmAboveBottom`,
  `mostWoodLeftMm`), a wall's states are its own (`stillHeld`, `notCut` for held all
  along), the core's kind is kept with what the shape is judged by, and `againstMeaning`
  says what held means and that heights of wood are up from the part's bottom. `project_get`
  says a run that failed, with its first error, and a core that gives no check;
  `check_set` says when nothing changed, and answers the core's refusal of a project it
  will not write. A cell cut right through was drawn clear whatever its colour, hiding a
  fault there, and smoothing washed single cells into the wood in a picture smaller than
  the grid: the difference is laid over the finished picture, thinned as the 3D view thins
  its own (the worst of a block, a cut winning), and is opaque where it is said. The
  descriptions were cut short, the answer's `againstMeaning` carrying the rest. The guide's
  sentences about walls and narrow ribs now say what the core does.
- **Known and left**: the 3D view has the same gap as the picture had: a cell cut right
  through is left out of the surface (`openSurface`), so a difference there is not
  coloured; `check_set` is a command of its own and does not ask the user, as `stock_set`
  does not; an agent gets the largest five places, with the count of all.
- `docs/api.md` names none of these calls and needed no change.

### 3D: a part cut loose says so (2026-12-02)

From a review of the 3D work. A part cut right through all round with no tabs is the most
dangerous thing a step can do, and its card could read as all clear, since a free outline
is no news. Where the parts are checked, a piece a step cuts free is that part when it
holds more than half the cells that hold the part: a part cut loose with a strip of waste
still joined to it is so, and the slug of a window in it is not. The step's sentence then
names the part, `The part "x" is cut free, about … : it is loose once cut and can be thrown
by the tool.`, and says any other pieces after it; and the part, at the end of the list,
says which step cut it loose, where and how large (`cutLoose`). A step simulated alone has
no maps, and its sentence is as it was.

### 3D: what a review of how it reads found (2026-12-02)

A review of the 3D work from the side of a hobbyist woodworker with a STEP file, who has
used the app once or twice for inlays, found that the way in spoke only of drawings, that
one thing had several names, and that the result of the check against the part was hard to
find. Mended in words, and in where the verdict shows.

- **Words.** One vocabulary in what a user reads: *part* for the thing in the stock and
  *STEP file* for its file ("3D models" stays as the section's heading); *stock*, not
  *board*; *depths from the part* for an operation that follows the model (not "heights
  from", "tied", "from the model"); *compare with the part* for the comparison.
  - The way in: "From a drawing or a 3D part to G-code", "Bring in a drawing or a part",
    "Import drawing or part…", "Add drawing or part…" with its hover, step 4 on files, the
    empty states, and "Add a part…" in the 3D models section. "No drawn shapes. The part's
    shapes are under 3D models." where the project has a part.
  - The stock view: "Compare with the part", "Show the part", the legend "Wood left", "Wood
    left on slopes", "Cut into the part", "Cut as drawn", its scale a grey ramp so that it
    is not read as the blue of wood left, the number under the pointer in the legend's
    words, "Hide the stock", "Whole stock", and `Step 1 of 1: after "Pocket".`
  - A step's panel: `Depths from "part.step".`, the column "mm below the top", "depths from
    the part" in the list, "Take the depths from the part", and the help entry.
  - The card: "Outline not cut yet", "Outline held in 4 places" with "If these are your
    tabs, this is as meant." on hover, the four ways a part is not checked ("STEP file
    missing" with **Bring the file…**, "the model could not be read", "too much to
    compare", "higher than the stock"), the marks "5 sloped faces: not cut by this app
    yet" and "2 bevels along part of an edge: not cut" with hovers that no longer say
    "later" as if a later step did it, **Write the shapes anew** among the buttons,
    "Ignore differences under" behind **More**, and the quoted name in "Remove".
- **Where the verdict shows.**
  - The card is rows, faults first (cut loose, cut into by an operation with depths from
    the part, a cut no step accounts for, overlap), then what is still to cut as one line
    ("To cut: the outline and 8 shapes"), then the plain facts; still eight at most. A part
    cut loose is the worst there is and comes first: the core says it (`cutLoose`), and the
    mark "Cut free" matches the new sentences of a part and of parts cut free together.
  - Above the stock view, and under "The stock" in Export, one line for each part from the
    card's own function, with **Details**, which shows the card. Where there is a part, 3D
    models stands above Stock and drawings.
  - The comparison is on by itself where a part was checked, the part seen through the wood
    is grey while it is on, and what the address says is now the exception: `…/stock/<n>/plain`
    where it is unticked. An address of before, `/against`, still comes to the stock, with
    the comparison on.
  - In Export a cut into a part and a piece cut free are written out as lines, as a step's
    card does; the other checks stay marks. The cards' lines and marks use the same tip as
    Export's, which can be tapped, and a tap on the stock's 3D view shows the number there.
  - After a part is in: the hint says to click the part's shapes, and the inlay buttons are
    greyed, with why, while only a part's shapes are selected. A click on a part's shape in
    Edit says once that the shape is the part's. A step's own card says it is not checked
    against the part: see Stock, step by step.
  - A rapid move through the stock begins its box with "Do not run this file: the tool
    moves fast through wood." and, for a step with depths from a part whose top is below
    the stock's and no Facing before it, says how far and what to do.
- **Left as it is.** The app's name and the default project's name: the owner's to decide.
  A step's own file is not checked against the part: that is later work in the core. Names
  for the part's shapes. The cause of a rapid move is said for the one case only. The
  stock view's line for a part is of the end of the list, whichever point is shown.

### One Edit for shapes and parts (2026-12-02)

A part was placed from its card in **3D models**, with fields and six buttons of its own,
and dragged in the drawing by its name; a drawn shape was placed under **Edit**. Now a part
is placed under Edit too, with the same tools, and the card only says what it is.

- **Built.**
  - Selecting: a part is selected as a whole, by any of its shapes, its outline or its name,
    and beside drawn shapes (`selectedParts` in the store, beside `selection`); Shift, a
    dragged box (a part whose whole box lies inside), Ctrl+A and the part's row in Layers
    take it too; a part on a hidden layer takes no press. Its name is its one Tab stop.
  - Moving: drag and arrow keys for the whole selection as one step; X and Y of the 3 by 3
    reference point, and Z of a reference point of its own (top, middle or bottom), 0 at the
    stock's top; W, H and Tall read only.
  - Turning: about Z, parts and drawn shapes as one; about X and Y, one part alone, its
    shapes written anew through the core (`partTurnedInPlace`, `model/turnAbout.ts`).
  - Aligning: the centre buttons, and *Flush with the stock's top* and *Sit on the stock's
    bottom*, greyed "Already so" where they hold.
  - Copy beside: the same STEP file placed again, its shapes copied and carried, on a
    layer of its own, without the core; Delete with the confirm of before, once for a mixed
    selection, refused only where nothing would be left on the stock.
  - *Its file ▾*: a new version of the file, writing the shapes, the body.
  - The card: name and size, where it lies in one line (`partWhere`), *Select it in the
    drawing*, which shows a hidden part's layer first, its marks and the comparison's lines.
    The Layers row of a part is the part, and its name selects it the same way.
  - The writing of a part's shapes is known to the whole page (`model/writing.ts`), by
    project and part.
- **Decided.**
  - What stays put when a selection holding a part turns: the chosen point of its box, and
    for X and Y the chosen point of the part's height, except that a part standing on the
    stock's bottom stands on it after, so that four quarter turns come back to the start.
  - About X or Y of a part turned by an angle that is no quarter: about its own level edge
    nearest the stock's axis; its turn is split 90k + r, r more than −45° and no more than
    45°, and the quarter turn made between the two.
  - Turning about X or Y is for one part alone: the core writes its shapes anew, whose keys
    go with the side up, so a step's shapes come back lost, and a notice says so.
  - Z starts at the part's top. Several parts move by one amount, held between the stock's
    bottom and the furthest the core takes; flush and sit are each part's own.
  - A selection stops as one at the furthest a part may lie, moved or turned, so that what
    is drawn over a part stays on it.
  - A change that changes nothing, such as a Z the part cannot go to, is no step to undo.
  - No new version of the project file: `up`, `turn`, `at`, `lift` and `size` hold it all.
- **Left.** A copy has its original's name; a copy may land on another part, or at the
  furthest the core takes; a part on a hidden layer is still drawn; X and Y typed at that
  furthest keep the typed value.

### A tab put where it is wanted (2026-12-04)

Tabs were worked out: three or more where an outline has room, evenly along it from where
the tool comes in. One could land on an edge a slider runs on, and a user could not put one
where the part wanted holding, or keep an edge clear. Now a contour and a flat inlay of
loose inserts take tabs placed by hand and edges kept free of tabs.

- **Built.**
  - `tabsAt` (`{shape, at}`) and `tabsFree` (`{shape, from, to}`) on the task of a contour
    and of a flat inlay, beside `tabs`; both do nothing while `tabs` is false.
  - The planner (`plan_tabs`, `plan_ring` in `ops/profile.rs`) takes them per outline ring;
    `Built.tabs` gives each tab left, with its true shape, its middle and whether it was
    placed. `project_get` and `step_build` give them to an agent.
  - On the page, under the tabs checkbox: a report with Clear, and two modes of the
    drawing, "Place a tab" and "Keep an edge free" (`TabPlaces.tsx`, `state/tabPlaces.ts`).
  - Agent: `tabsAt` and `tabsFree` in `step_add` and `step_update`, as places or as
    `{x, y}` in mm, snapped to the nearest outline within 5 mm; `project_get` gives `x, y`
    and `tabsLeft` while the last build is current.
- **Decided: how a place is stored.** As an edge and a fraction along it, on the shape's
  stored outer outline: 3.25 is a quarter of the way along the fourth edge.
  - Every move, scale, stretch or turn of a shape rewrites its points one by one and keeps
    their order, so the place stays on the same spot of the same edge and nothing has to
    be kept in step. A point in mm would have to be moved by every command that moves
    shapes; a distance, or a fraction of the whole outline, shifts when the shape is
    stretched one way.
  - Mirroring reverses a ring's points (`state/arrange.ts`), so the page rewrites the places
    of mirrored shapes (at becomes (n - 1 - at) mod n, and a stretch's ends swap).
  - A model's shapes written anew keep their places where the new ring is the old one
    moved, else the places are dropped and the page says so. A place is never kept on a
    ring that changed under it.
  - "An edge" for a click is corner to corner, so a smooth curve is one edge.
- **Decided: how the planner treats them.**
  - Nothing placed and nothing free: exactly as before; the G-code does not change.
  - A placed tab always stands, on a free stretch too and on an outline too short for
    worked-out tabs. Two tabs with less than the tool's diameter between them are one wide
    tab: the tool would only plunge into the slot between them and out again. The one
    exception: where the tabs of an outline leave the tool no room at all between them,
    the outline gets none, and the build says so.
  - An open line takes no tabs, and the page and the agent refuse a place on one.
  - A tab that the cut beside it takes away, as round a sharp corner or between two parts
    close together, is drawn as what is left of it; with less than half left the build
    warns, and with nothing left it is not counted.
  - A worked-out tab nearer a placed one than half the even gap gives way.
  - A worked-out tab on a free stretch moves to just past its nearer end, or is left out
    where it cannot stand.
  - The tool never comes in on a tab: its start moves to the next point clear of every tab,
    or to the middle of the widest gap.
  - A place on no shape of the step, past the end of an outline, or too far from every
    outline of the cut is left out and the build says so; a part held by one tab, and an
    outline with no room for the tool between its tabs, are said too.
  - The drawing shows each tab in its true shape: the tab width is the narrowest, in the
    middle of the cut, and at the walls it is wider by the tool's diameter.
- **Version.** The project file is version 12 (10 on the branch, before main took 10 and 11), an identity migration (`placed_tabs`): an
  older file opens unchanged. The version was raised so that an older app refuses a file
  rather than drop the places and cut without them.
- **Found by the tester and the reviewer, and mended.** A tab could be put on an open
  line, which the core then left out with words that were untrue. Undoing an earlier change
  to the drawing emptied the places an agent had set since: undo now puts back only the
  places the undone change itself rewrote. A tab beside a sharp corner was cut into by the
  next pass without a word. Two tabs could stand closer than the tool is wide. An outline
  kept free all round was said to be too short for tabs. One tab was "1 tabs". The drawing
  showed the tabs of a build made before the step changed.
- **Left as it is.** The tool's start moves only when it lies on a tab: a tab just behind
  the start leaves a short ramp, as a worked-out tab already could.
- **Left.** The cut that frees a plug's blank (V-carve inlays, flat inlays on a backer) is
  a rectangle worked out from a margin and keeps worked-out tabs only. The roadmap has it.
- **Changed (2026-12-04): one way or the other.** The owner placed 3 tabs and got 5: the
  placed ones were added to those worked out. The two ways are now one or the other.
  - `tabsBy` on the task, beside `tabs`: `"spacing"` (the default, left out of the file)
    works the tabs out and keeps them off `tabsFree`; `"hand"` leaves only the tabs of
    `tabsAt`, and an outline with none placed has none, which the build says ("No tabs are
    placed: nothing holds what the cut frees."). Each way keeps the other's list in the
    file, unused, so switching loses nothing. No new version: the version of placed tabs is new on the
    same branch, and the field joins it.
  - The rule "a worked-out tab near a placed one gives way" could no longer happen, and is
    gone with its tests. The G-code of every golden file is as it was.
  - On the page, one Tabs section: three pictures, None, Evenly, By hand, with under them
    only what the one chosen needs. The tab width, thickness and spacing moved there from
    "Clearances and tabs", now "Clearances". By hand has "Start from the even ones": the
    core builds the step evenly, and each tab it leaves is placed at the nearest point of an
    outline. Where By hand cannot be (a plug's blank) the section has None and Evenly. A
    contour tied to the model has all three: its shapes are shapes of the drawing, and the
    places follow them when they are written anew. A contour cut with a V-bit, which leaves
    no tabs, has None and Evenly only, with no fields, so that tabs left on can be turned off.
  - Agent: `tabsBy` in `step_add`, `step_update`, `step_settings` and `project_get`; tabs
    placed unless by hand, and edges kept free by hand, are refused, saying what to set.
- **Changed (2026-12-05): tabs on an inner outline.** The owner could not place a tab on
  the inner outline of a shape inside another. What stopped it:
  - A place named the shape's outer outline only (`stored_outline`): a hole had no place.
  - The core left tabs on the outer ring of each track only, and took a placed tab to the
    nearest outer ring: one near a hole was lost ("too far from the cut"), or went to the
    outline where that was within the tool's diameter and a millimetre. Evenly leaves no
    tabs on holes, and still does.
  - The page looked for the nearest outer outline of the step's shapes: a click by a hole
    did nothing, or put the tab on the outline when that was within ten pixels.
  - A shape of the step standing in another's hole is a part of its own, and was placeable
    already. A drawn shape inside another has a hole cut for it; with both in the step the
    union fills the hole, so neither the hole nor the inner outline is cut, and the page
    still put a tab on the inner shape, which the build then lost.
  - Now: `ring` on `TabAt` and `TabFree` (0, left out, the outer outline; k the k-th hole).
    The project file is version 13, an identity migration (`hole_tabs`), its fixtures and
    one test standing alone so that they can be renumbered. A place on a hole goes to the
    nearest ring of the tracks, a hole's first where as near, and stands there by hand; its
    tabs hold what is in the hole and are counted apart from the part's (`hole_tabs`). One on
    a hole the step does not cut, as another of its shapes fills it, is left nowhere and said
    (`Placed::cut_by`), not put on the outline round it. A free stretch on a hole changes
    nothing, and the page does not set one. Places on the outer outline are found as before,
    and the G-code of every golden file is as it was.
  - The page and the agent's { x, y } find the nearest place on any ring the step cuts: for
    a drawn contour and loose inserts, an edge with the shapes' area on one side of it only.
    A click by an outline that is not cut sets nothing and says "That outline is not cut by
    this step." and the agent is refused, naming the hole; a click on a tab or free stretch
    put there before still takes it away. A tied contour takes every ring of its shapes.
    A drawn shape's holes are cut anew, at the end of its list, when what fills them moves:
    a place on one follows it by what fills it, or, for a hole nothing fills, by its count
    among those, and mirroring rewrites it as the hole goes, mirrored with what fills it (or
    with the shape, for one nothing fills) or left where it was; one whose hole is closed is
    dropped, said as a model's are. A model's holes written anew are followed to wherever the same hole
    is. "Start from the even ones" puts a tab round a hole on the hole.

### A shape offset by a distance (2026-12-04)

From the job in brass: the agent worked a tool's path out outside the app, since the core's
`geom/offset.rs` offset shapes and nothing offered it. Now the page's Offset and an agent's
`shapes_offset` do.

- **Built.**
  - The core's `offset_each`: each region offset on its own by `offset`, so that two
    shapes that grow into each other, or touch, are not made one. The page reaches it
    through `offsetShapes` of the wasm and the worker.
  - `addOffsets` in `state/arrange.ts` adds the pieces as new shapes, outlines
    counter-clockwise and holes clockwise, and names the shapes nothing was left of;
    `state/offset.ts` holds what the page and the agent share: the areas asked for, the
    distance in the drawing's millimetres, the layer, and the line said.
  - The page: an Offset button under Edit, beside W and H, with an icon of a shape and a
    dashed outline round it. It opens a small form: **Offset by** in mm, 2 to start, with a
    "?" and a picture; **Outwards** or **Inwards**; and **Offset**. The new shapes are
    selected after. Greyed with why for a selection holding an open line.
  - `shapes_offset`: `ids` and `distance`, mm on the stock, positive outwards, negative
    inwards, at most 1000 mm. It answers the new shapes, each with `from`, the layer they
    went on, `vanished` and `notOffset`. One undo step.
- **Decided.**
  - The originals stay, and the new shapes lie over what is there: no hole is cut for
    them or in them. The drawing keeps its areas between outlines, so joining them as a
    drawn outline joins would make a shape shrunk inwards a hole in its original, and a
    step on the original would then cut only the ring left.
  - A shape is offset as a filled area: outwards its outline grows and its holes shrink, a
    hole that closes is gone; inwards the reverse. The holes are those the shape has, so a
    plate's hole that a disc fills shrinks with the plate.
  - Inwards, a shape that splits gives a shape for each piece; one of which nothing is left
    gives none. The page says it in one line, "Nothing is left of the shape 2 mm in.";
    the agent's answer names it in `vanished`. When nothing comes of any, nothing changes,
    and the agent is refused. An open line is refused: it has no inside. A distance of 0
    is refused.
  - The new shapes go on the layer drawn on, the page's active layer, for the page and
    the agent alike, whatever layer the original is on, by the owner's word. A hidden or
    locked layer is refused in the words the drawing tools use.
  - A model's shape may be offset by an agent: the original is not touched, and the new
    shape is a drawn one that does not follow the part. Under Edit a part is selected as a
    whole and its shapes are not, so the page offsets drawn shapes.
  - Corners are round, as `offset.rs` makes them: where the outline moves away from a
    corner, the corner of the new shape is an arc of the distance's radius, the outer
    corners going outwards and the inner going inwards; the others stay sharp. An arc is
    straight pieces within 0.005 mm of the true one.
  - The distance is on the stock: a drawing scaled is offset by the distance over its scale.
  - No new version of the project file: the new shapes are shapes like any other.
- **What a tester and a reviewer found**, mended:
  - Moving the original dug a hole into its offset: a circle grown 2 mm, the circle nudged
    1 mm, and the new shape was a frame round it; so too an offset inwards moved inside its
    original. Now a move, turn, resize or mirror cuts no hole into a shape the moved one
    lay over whole, with no hole for it, before the edit (`lyingOver` in `arrange.ts`): an
    offset and its original stay as they are while one moves about inside the other. Moved
    out and back in, or a plain shape moved into another, the hole is cut as before.
  - The page read the drawing, waited for the core and wrote: a shape moved or deleted
    meanwhile was offset as it had been, and the ids selected came from the old drawing.
    Now what came back is held against the drawing as it is (`offsetOutcome`): where a
    shape is gone or its outline or holes differ, nothing changes and a line says so, for
    the page and the agent. The page's update is made again against the drawing it is
    given and writes only where its new shapes are those it selects (`offsetSelection`,
    tried without the page).
  - No upper limit: a distance of 1e200 made the core panic. The page and the agent take
    at most 1000 mm either way, in the field, the command's schema and its description;
    the core's `offset_each` refuses in words a distance past 100 000 mm, a point past
    1 000 000 mm from the origin or a number that is none, which reaches the page as an
    error, not a trap.
  - A bowtie grown came to nothing, and the agent was told nothing was left of it, which
    is untrue of growing. A shape that came to nothing is now told apart: nothing left
    inwards (`vanished`), its outline crossing itself (looked for only then), or nothing
    came of it; the agent's answer names the last two in `notOffset` with why, and the
    page's line says it.
  - The page's "Nothing is left…" stayed up after a later offset that came to something.
    That offset now takes away the line an offset said, and no other: lines stay until
    dismissed, as all of them do.
  - The page's Offset was not tested: its flow, the form's start (2 mm, outwards), the sign
    and the limit are in `state/offset.ts` and tried there.
  - The agent's answer names the layer the new shapes went on, `layer`: with no layer
    chosen that is the first that can be drawn on.
- **Left.** `docs/api.md` is the server's and names no command of the page: it needed no
  change.

### An agent's files go where it said before (2026-12-04)

- **Done.** A folder an agent gives to `gcode_export` or `project_save` is kept for the open
  project by the MCP server, and later calls with no folder write there.
  - Order: the call's folder, the project's kept folder, `--out`, the folder the server was
    started in. A folder is kept only when at least one file was saved into it.
  - `inlay_status` answers `outputFolder` as before and `outputFolderFrom` (`project`,
    `--out` or `start folder`), with the open project's id and name when a page is connected.
  - `output_folder_set`, a tool of the server's own, sets the open project's folder (made on
    the first write, not when it is set) or clears it with no folder or `null`, and answers
    what `inlay_status` does.
  - `gcode_export` and `project_save` answer `project: { id, name }`, so that the server knows
    which project a call belongs to without a second question to the page. The page's
    `projects_list` (its `open`) serves `inlay_status` and `output_folder_set`, and an older
    page's export.
- **Decided.**
  - Kept by the server, in its config folder beside the pairing token, in
    `output-folders.json`: a project's id and an absolute folder, with the project's name and
    when it was last used. Not in the project file: that is shared between computers and
    people, and the path of one computer is wrong on another; and the page runs in a browser,
    which has no folders. So no change to the project file's format.
  - A project copied or renamed keeps its id and so its folder; a new project has none.
    Entries of projects that no longer exist are not removed; the file keeps 300, the ones
    used longest ago dropped.
  - A kept folder that cannot be written to fails the call, naming the folder and saying to
    give another or clear it. It is not replaced by `--out`: files in another place than the
    agent was told would be worse than a failure.
  - Keeping the folder never fails a call: if it cannot be kept, or the project is not known
    (no page answered), the files are written and the answer says the folder was not
    remembered.
  - With no page, `inlay_status` and a call with no folder fall back to `--out` or the start
    folder; `output_folder_set` is refused, for lack of a project to set it for.
- **What a tester and a reviewer found.**
  - `inlay_status` waited on the page, which runs one command at a time, so a long build held
    it. The project lookup now waits 3 s; then the answer says the page is busy and takes the
    project last seen (from an export or an earlier lookup), else `--out` or the start
    folder. `output_folder_set` is refused with a word to try again. Opening another project
    meanwhile would make the project last seen wrong, which the note says.
  - A record that could not be read was silently written over: it is set aside as
    `output-folders.json.bad` and the answer says so.
  - A folder of only spaces made a folder of spaces: it is none given, and clears in
    `output_folder_set`. Names with spaces stay as given.
  - Tests added for a project with an empty name, a `..` in a folder, an absolute path and a
    folder that is a file.
  - Two servers writing at once: left. The record is read again just before each write, which
    narrows the loss to the moment between read and rename; no lock. The README says a
    folder may have to be given again.
- **Left.** Two servers (several agents sharing one page) each read and write the file when
  they need it; a write by one between another's read and write may be lost, which costs a
  folder given again. The page shows nothing of the folder.

### Where a facing's tool stops (2026-12-04)

From the job in brass: a facing's tool ran its centre to the edge of the area, so it cut a
radius beyond it, and nothing could keep it in.

- **Built.**
  - The facing's task has `stop`, `inside`, `edge` or `past`, and `stopPast`, mm, used with
    `past`. Inside, the tool's area is the area itself, its centre one radius in; on the
    edge, the area grown by the radius, as before; past, the rectangle grown by `stopPast`
    and then by the radius. Raster and rings alike: both clear the centres they are given.
  - The notes follow it: on the edge as before; past, "goes 1 mm past the edge of the area,
    so it cuts up to 4 mm beyond it"; inside, that nothing beyond is cut and the corners are
    left round to the tool's radius. Of the whole stock, the clamps line gives how far the
    tool runs out, and inside there is none, but a note that the stock's corners are left.
    Over wood above the surface, inside says in one line that the blank is left in the
    corners and wherever it reaches beyond the area. The page files these notes as "Inside
    the area".
  - `facing_start`'s rectangle, which the list reads for what stands where a facing cuts
    (`aboveAuto`, and what an earlier facing took down), is grown by `stopPast` past the
    edge. The simulation's wood taken as gone, for a facing that starts below the surface,
    is the reach of the tool's centres plus its radius.
  - The page: "The tool stops", three pictures seen from above (the area dashed, what is cut
    pale, the tool at the end of a pass with its centre marked), each with a tooltip of what
    it does and what it is for; `PictureOption` has a `tip` beside `off`, which wins while
    an option is greyed. Past the edge brings **Past by**, 1 mm to start, with a "?". One
    line under it says how far beyond the area it cuts, and the section above follows it.
    The step's line in the list says the stop when it is not on the edge.
  - The agent: `step_settings` names `stop` and `stopPast` with their values, unit, limits
    and default; `step_add` and `step_update` take them in `task`, `past` without a distance
    getting 1, `edge` left out; `project_get` shows them as the task has them.
- **Decided.**
  - The names are the task's, `stop` and `stopPast`, as the roadmap put them: `side` is a
    contour's word for which side of an outline, and a facing's area has no outline.
  - On the edge is the default, and neither field is written then: a file without them cuts
    the same G-code, which the golden builds hold. The project file is version 11 (see
    below).
  - `stopPast` is more than 0 and at most 50 mm with `past`; 50 is far more than a clean
    edge needs and keeps a typo from sending the tool out over the machine. With the other
    stops it is not used, and taken if 0 or more; the page drops it on leaving past, and an
    agent's is kept until it gives null.
  - Inside an area the tool does not fit in is an error of the build, naming the tool, its
    width and the area's, and saying to let it stop on the edge or choose a smaller end mill.
  - Inside over a glued-in plug's blank is allowed: the blank's wall is left, and said.
- **What a tester and a reviewer found**, mended:
  - The project file is version 11 after all (main took 10 for the levels of an outline before this was merged), by the rule in `formats.md`: an older app
    would read a facing inside or past the edge without the fields and cut it on the edge, a
    radius beyond the area. The migration from 9 changes nothing; the raise is the constant,
    one migration, the four `project-v10*.json` fixtures, one paragraph of `formats.md` and
    one test, so that it is renumbered easily if another branch takes 10 first.
  - A facing inside its area was taken by the list, reasoned about without the stock, to
    take down the whole of a blank it reached: a later facing taking its height from the
    list then started below the wood left in the corners and beyond the area. Now a facing
    inside lowers nothing there, and the later one starts higher, in the air, until the
    timeline gives it what stands on the stock.
  - `pocket`, what of the area a facing cuts, was the whole rectangle inside it too: it is
    the area less its corners, round to the tool's radius. Nothing reports a fault from it
    (the simulation's problems come from the moves); the drawing's dimensions read its
    extent, which is the same.
  - The agent stored `stopPast` 0 and then refused `stop` past, which was said to get 1; and
    it kept a distance with another stop where the page drops it. Now past gets 1 when it has
    no distance above 0, a distance given with another stop is refused, and one held is
    dropped when the stop leaves past.
  - A tool exactly as wide as the area was refused as too wide: within 0.001 mm it now cuts
    one pass down the middle, its edge on the area's.
  - Tests added: inside and past through the timeline, with what stands after, a facing
    typed in too low after one inside, which is said, and a pocket in a faced floor; a
    margin taken from the inlay with a stop; what each stop cuts of its area, with shapes
    and of the whole stock, with no problem reported.
  - Left: a facing past the edge is not checked against the machine's travel, as one on
    the edge was not; the clamps line gives how far the tool runs out.
- **Left.** Inside leaves the corners round; a pass round them with a smaller tool is not
  offered. The section drawing is not to scale, so past and on the edge differ there only
  in the number of the caption.

### tools.yaml is no longer read or written (2026-12-05)

The owner: the tooling library, the old app, is phased out, so nothing reads the file any
more.

- **Removed.**
  - The reader and writer `import/tools_yaml.rs` with its tests, and the `serde_yaml_ng`
    dependency.
  - The two wasm calls, `importToolsYaml` and `libraryToToolsYaml`.
  - The page's two menu items, the button of the empty tool list, and the drop of a .yaml,
    which now gets the answer for a file the app does not read.
  - The server's `/api/export/tools.yaml`, and its entry in `/api/export`.
  - The section of `formats.md`.
- **Kept, and why.**
  - The byte-for-byte fixtures of the Makera and Fusion libraries. They never needed the
    reader: only the way to make them again went, and with it the test's switch that wrote
    the YAML. They stay as what the tooling library's generators wrote.
  - The starter set's ignored test that made `starter-tools.json` from a YAML is gone; the
    JSON is edited itself now.
  - The `tp_` rule for profile keys, since keys in files in use have it.
  - The warning for a corner-rounding bit's radius, reworded, since the Makera and Fusion
    libraries are written from the diameters.
  - The tool file, its format version unchanged.
- **For a user with a `tools.yaml`**: the guide says to build the app as it was at commit
  `8302a5e`, import it there, export a tool file and import that here.
- **What a tester and a reviewer found.** No bug, and no test of the removed file that
  held what stays: each rule it touched in `tools.rs` and the export has a test of its own.
  - Mended: the guide said the starter set's materials are tied to the Makera apps'. Bakelite
    has no material in Makera CAM, and a material the list had before keeps its own entry
    when the set is added: the guide says so now.
  - Mended: the guide named the image of that commit, which nobody checked is kept. It
    names the commit alone.
  - Left: the line under a tool's settings still says the app cannot write the libraries of
    other programs yet, which was wrong before this; the Tools tab's texts are another
    change's. Only its words about a `tools.yaml` went.
  - Left: the starter set's JSON and the export fixtures cannot be made again from a YAML.
    The JSON is the source now, and the fixtures are a record of the tooling library's bytes.
  - Not tried: the page in a browser. The menu and the drop were read in the source, and
    the page builds.

### The Tools tab's texts report, and its help explains (2026-12-05)

The Design tab and the Settings had been gone through; the tool sheet had not. The rule: a
line that is always on screen reports something, and never explains.

- **Built.**
  - Cut, as repeating or pointing at the screen: the hint beside "Add a row", "Yours
    alone…" under Stock and source, the line beside "Delete this tool…", "Or type your
    own" under a new tool's name, the sentence after "None yet." of the cutting settings,
    "…is listed below, with why" of the export report, the foot of the Profiles page, and
    from "Also kept, for other programs" where the tool goes and its Fusion 360 type,
    which Tool settings shows.
  - Moved to a "?": For (`rowFor`), How hard (`howHard`, with a picture of the scale),
    Stock and source (`stockAndSource`), Number and Goes to under Tool settings
    (`toolNumber`, `toolGoesTo`), "Start with the tools you own" on an empty list
    (`toolsYouOwn`), and the Makera columns of the Materials (`materialMakera`).
  - A V-bit's Stepover has its own card (`stepoverV`), with a picture: the bit over a flat
    floor in section, the grooves its tip leaves, the stepover between two and the ridge
    that stands there. Every other tool keeps the plain card.
  - Shortened to what they report: a kind no operation cuts with reads "Kept, not cut with
    here."; an empty pane "No tool picked."; a new tool with no name offered "No suggested
    name yet. One needs the sizes (the flute length too)." (or what its kind needs); no profiles "None:
    plain settings only."; the first screen names the starter set in one line. The note
    field's grey text is "Note".
  - `toolsTabTexts.test.ts` reads the components' sources: the cut lines are gone, each
    moved one has its mark, and the cards hold what the lines said. What depends on the
    kind of tool is in `toolSheetTexts.ts`, and tested there by kind.
  - Found by a tester and a reviewer, and mended: the line under a new tool's name said
    what "it needs", which is false while the core is asked and when the name is taken, and
    left out the sizes, so it says what a suggestion needs; a corner rounder's no longer
    names an angle, which its name never uses; the ridge's measure in the V-bit's picture
    lay on wood in the colour for the air.
- **Left as it is.**
  - The remarks field's grey text and the paragraph under Tool settings name `tools.yaml`,
    which is being taken out of the app elsewhere. The paragraph is also out of date: the
    app does write the Makera and Fusion 360 libraries. It should go whole.
  - The feeds model's lines under a row, the row's status and its log: they report, or
    belong to the log's display, which is being worked on elsewhere.
  - The page heads of Materials and Profiles, which the Settings pass kept, and the hints
    of the "Import and export" menu, which a menu shows only when opened.
  - That a project's tool can be told to run a profile's row was said at the foot of the
    Profiles page, and is now said only in the guide: the Design tab's row choice shows it.
  - The ▲ line of the Materials about feeds proven only in wood: a warning.

### Clearing what an earlier step left (2026-12-05)

From the job in brass: a 1 mm tool as a step of its own took 468 minutes over a whole part
for some 10 mm² of slots, and 16 minutes as a pocket on the slots alone. The roadmap said
the cause was a step knowing nothing of the steps before it, and that this was not tried.

- **Reproduced first**, as a test of the core: a pocket 30 x 20 mm and 2 mm deep.
  - A 6 mm tool: 1.49 minutes, takes 1185 mm3.
  - A 1 mm tool as a step of its own after it: 9.99 minutes for 14 mm3, and the same 9.99
    minutes on fresh stock. Its file is the same whatever stands above it.
  - The same tool as the second tool of one pocket: 0.95 minutes.
  - So the reading holds: the cost is the step's own file, which goes over material that is gone.
- **Built.**
  - A pocket setting, `rest`, shown as "Only what is left". The pocket clears only what
    the stock still holds over its shapes, down to its depth, when the list gets to it. It
    is worked out from the simulated stock at the step's place, as a facing that takes its
    height from the list is, and made anew when anything above it changes. First in the
    list it clears everything, with the moves of a plain pocket. It works on a pocket tied
    to a model, level by level.
  - Material counts as left where it stands more than 0.02 mm above the floor. Material thinner
    than about two cells of the simulation is not seen: 0.1 mm on a small stock, about
    0.7 mm on a large one, where the cell is 0.35 mm.
  - Nothing left: the step cuts nothing, says "Nothing of its shapes is left to clear when
    the list gets here, so it cuts nothing.", and its file is still made. A step above
    that could not be made is left out of the stock, and the pocket says so and names it;
    `restWithout` gives the names to an agent. Built outside the list, the stock at its
    place is not known, and the pocket clears all its shapes and says so.
  - A warning for a step that runs mostly in the air. As the timeline runs each step on
    the stock as it stands, it measures the minutes of the step's moves at a feed and the
    minutes of those that removed nothing. At 5 minutes or more in the air and 60 % or more
    of the step's time at a feed, the step says how many of its minutes of cutting run
    where the material is gone already, and on a pocket not set to `rest`, to set it. Each step
    of the timeline gives `feedMinutes` and `airMinutes`.
  - The agent: `step_settings` names `rest`; `step_add` and `step_update` take `task.rest`
    (`true`; `false` or `null` takes it away; refused for other types); `project_get` shows
    it; `timeline_build` gives `feedMinutes`, `airMinutes` and `restWithout` per step.
- **Decided.**
  - A setting on a pocket and not a step type of its own. Shapes, depth, tools and pattern
    are all a pocket's, and the core already cleared "what the tools before left" within
    one pocket. A chosen area is what a pocket's shapes already are.
  - The warning's measure is time in the air at a feed, not material against minutes, which
    would need a rate for every tool and material. 60 % because the case measures 84 %
    (8.27 of 9.88 minutes in the fine step) and no ordinary step comes near: over the
    fixtures and test projects only one step trips it, a pocket that goes over the same
    shape a second time (93.8 %), and the highest share among ordinary steps of 5 minutes
    or more is 15 %. 5 minutes keeps it from speaking of a short step, whose waste costs
    little.
  - The project file stays version 12: `rest` has a default and is not written when
    `false`, and an older app clears the whole pocket, the same material.
  - Only "at the floor or not" is known of the stock. Material an earlier step cut partway is
    cleared over its whole area, the first pass starting at the highest material the tool can
    reach.
  - The finishing pass goes only along the walls where the step clears material; roughing
    leaves its allowance there as in a plain pocket. Where an earlier step cut to the wall
    there is none.
  - Its file says how thin material goes unseen on the stock at hand, twice the cell.
- **Measured.** The fine step of the case, 9.99 minutes, takes 0.83 with `rest`, its
  corners finished. A pocket tied to a model that went over a part a second time took 20.61
  minutes and takes 1.48, the stock after it the same. On a 600 x 400 mm stock a tester's
  large pocket took 0.76 minutes for 998. The brass job itself could not be run: its file is the
  owner's and is not in the repo.
- **The page**, after the owner looked at a mockup and asked for "material" in place of
  "wood" in its words, the app cutting brass and aluminium too: a tick "Only what is left"
  on the pocket's panel under its depths, with a "?" card and its picture; in the list a
  mark "9 of 10 min in the air" on a step that says so, and "worked out without" with the
  step's name on a pocket whose step above could not be made; the pocket's line ends
  "only what is left". The words this change adds say material; the rest of the app's are
  as they were.
- **What a tester and a reviewer found**, mended with a test each: one small cut inside the
  shapes had taken the finishing pass from the whole pocket; the single-step picture took
  material for gone in corners no tool enters; a build lost from the cache while its
  outcome was kept could be made on a later stock, for such a facing too. Left as they
  are: a move that nicks one cell counts wholly as cutting, so the air is only ever said
  too low; the list is slower to work out with such a pocket in a file, the steps above
  it being simulated twice; a file keeps its old number in the cache after a reorder, as
  before.
- **Left.**
  - The brass job's own time measured with the setting.
  - Material an earlier step cut partway is not told from material untouched.
  - A spring pass and the like are as they were.

### A run logged with the rows that cut it (2026-12-05)

Once a step's files have run, each cutting row of the tool list that cut in them gets an
entry in its field log: how long it ran, at what numbers, and which files it came from.

- **Built.**
  - A log entry (`CutResult`) may hold `minutes`, more than 0 and at most 10000, and `run`:
    the project's, the step's and the files' names. A run's entry may have an empty note. An
    entry without them is written as before, in the tool library file and in tools.yaml.
  - `runLog.ts`, free of the window: from a step, its files as made and the tool list, the
    rows that ran in each file, per tool, as the core picks them (the file's material, the
    step's profile and its numbers worked in, the end mill that cuts a plug out on its plain
    row), with simulated minutes, the numbers cut at and what the step changed; one entry
    per row and numbers, the same row in both files of an inlay being one with its minutes
    summed; the tool list with the entries added. `ToolStats` in the core has `toolId`, so
    that a file's minutes are told by tool and not by a T number.
  - `step_log_run`: `id`, `files`, `minutes` (the user's, per tool and row), `outcome`,
    `text`, `date`, `dryRun`. It makes the files when those shown are missing or not of the
    project as it is (a log alone does not count), refuses a part that could not be made or
    whose simulation found problems unless only the other part is named, a step done by hand
    and a suppressed one, and skips a tool only in the project or a row the list lacks, with
    why; nothing left to log is refused. It answers each row with its tool, row, entry, the
    minutes logged and simulated, and the numbers the step changed. `tool_log_cut` corrects
    `minutes`; `run` stays.
  - A row's log on the tool sheet shows a run as "11.5 min · Rose, Chessboard · note".
- **Decided.**
  - The tool library file is version 3: an older app reads it and would write the runs back
    without minutes or where they came from. The migration from 2 changes nothing. tools.yaml
    stays `format_version` 1: an older app refuses an entry with the new keys, as it refuses
    any key it does not know. The project file is not raised: it carries no logs.
  - The end mill that cuts a plug out runs its plain row as it is. Where the step clears with
    it on another row or at other numbers, that is a second entry, without minutes: one T
    number's time cannot be split between them.
  - Minutes are kept to a tenth, never under a tenth. They are the simulated running time,
    moves between cuts included.
  - The files shown are taken when they are the step's, of the project as it is but for the
    logs, and not being made; else they are made again, a dry run too.
- **What a tester and a reviewer found**, mended:
  - A run with no outcome, the default, became the row's result at its numbers and hid an
    earlier failure. A run without an outcome no longer counts as the row's result, in the
    core and on the page; a note without one counts as before.
  - "Time in cut" was the running time, rapids included: it is called that everywhere.
  - The same run logged twice on one day: a save elsewhere that kept the list without the
    second was taken for done, the first entry being found. Now there must be one more.
  - A dry run makes the files when needed: the description, the guide and the README say so.
  - `COMMANDS` had lost its `export` in an edit: restored.
  - Tests added: `toolId` in the core's stats, alone, with two end mills, and the same bit
    under two ids (the first id's line has the time of both); tools.yaml refusing minutes 0
    or over 10000, empty files and an empty note without a run, and minutes without a run;
    awkward names of a run through both files; a facing that trims a plug.
  - Left: an invalid date such as 2026-02-31 is refused by the core's check, which the
    command tests stub. Two ids of the same bit in one step log only the first.
- **The page** (after the owner approved a mockup).
  - The step's menu has **Log a run…** under "Export its G-code", in its block: none for a
    step done by hand, off while files are made and for a suppressed step, with Export's
    title. When the files on screen are not the step's as the project is now, it opens the
    step and makes them as Generate does, as the command does: the files a run is logged
    from are then the ones shown. The menu's own task (`GCODE`, "Making the files of …")
    keeps the menu's other work off meanwhile; the list's line under it is gone with the
    list while the step is open, so what shows is the step's own progress.
  - What decides and builds is the command's, moved to `state/stepRun.ts`: `shownFor`,
    `filesMissing`, `makeStepFiles`, `stepRun`, `refusedSaid` and `writeRun`; the command
    and the page call the same. A part that cannot be made or has problems refuses the whole
    run, as the command does when no part is named: one notice, "The run of "Rose" was not
    logged. …", and no form.
  - The form (`LogRunDialog.tsx`, the app's dialog with Escape): each file ticked, with its
    simulated minutes; one line per tool with its material and profile as tags, "step's own
    numbers" where the step changed them, and a field of minutes, or the short reason a row
    is not logged; how it went (only the run to start), what happened and the date; the
    count of entries beside the buttons. Its state is plain data in `state/runForm.ts`: the
    files unticked, the minutes typed by row, what is logged (`formRun`) and whether it can
    be. Minutes not typed in stay the simulated ones, unrounded, so that the page logs what
    the command logs; the field shows them to a tenth, and the entry has the sum kept to a
    tenth. Typed minutes are 0.1 to 10000, as are the command's `minutes` and
    `tool_log_cut`'s: a smaller one is refused, not raised to a tenth; only simulated
    minutes keep the floor of a tenth.
  - Logging writes the tool list as the command does (`writeRun`): the tool list's own
    `setTools`, as the tool sheet's log saves at once, after the list is read fresh on a
    server, then waits for it to be written and checks that every entry is there. A notice
    in one line says how many entries, or that it was not kept.
  - A row whose time is counted with another (the cut-out's plain row beside its clearing
    row) has no field: "time with the row above".
  - The tool sheet's Correct button was off for a run's entry with an empty note, though
    the form took it: it takes it now.
  - Tried in the page, three things mended: the step's panel said its files were out of
    date once a run was logged (logs are in the project's tool copies): mended at the root
    since, below; a run's entry
    had its numbers' keys in another order than the core's, and the row's log took it for
    one at other numbers: entries are now matched to the row's numbers key by key
    (`atRowNumbers`), and a run's are written in the core's order; and two parts not made
    for the same reasons said them twice.
  - After a tester and a reviewer, mended:
    - Logging a run replaced the project, since the store copies the tool list's tools into
      the project's: the drawing lost its tab markers, the stock card said the project had
      changed and `check_set` took the timeline for out of date; the tool sheet's own log
      writes and `tool_log_cut` did the same. At the root: the store keeps the project's
      copies, and so the project, when the tools differ only in their rows' logs
      (`sameToolsButLogs`; the copies' logs are never read: a project file leaves them out
      and the tool list's tool is the one looked up). Every comparison by identity
      (`freshTabs`, the output panel's, the stock card's, `check_set`'s, the step menu's)
      stays as it was. `sameButLogs`, identity per key and only the tools looked into, is
      left for `shownFor` and the form's `formStays`.
    - A tool or row taken from the list while the form is open, or between the command's
      reading and its write, made "0 entries": `writeRun` and the command refuse first
      (`runRefused`) and write nothing, saying which.
    - The form follows the project: it closes, its state with it, when another project is
      opened, the step is gone, or the project is no longer the same but for logs as when
      the form opened (not as when the files were made: making a tied step's files records
      what it cut in the project at once).
    - A row's minutes over both files over 10000 stop the form, both fields marked, and are
      refused by the command.
    - The tool sheet's Correct says "only the run" for a run's entry and changes its
      minutes, with the form's checks.
    - At phone width the date wraps under "What happened"; a press begun in a field and let
      go on the backdrop no longer closes the form; the cover "Making the files of …" shows
      only when files are made; a refusal said before goes when the form opens.
- **Left.** A run of the export tab's joined files is not covered. Hours run per row and wear build on these
  entries later. `runLog.ts` mirrors the core's choice of rows by hand; a change there, such
  as rest clearing, has to change it too.

### 3D models go into Layers (2026-12-06)

Each part was listed twice: as a card in the panel's **3D models**, and as its row in the
Layers list over the drawing. The owner chose one list: the section went, and its row in
Layers says what the card said.

- **Built.**
  - A part's row has a chevron before its swatch, which opens it on its size, where it lies
    (`partWhere`), the marks of its shapes, what the core says of how it sits, the unread
    mark, and the card's rows with their links, or "Not checked" with **Bring the file…**.
    Facts and marks only: the sentences are on hover. Several rows may be open; a part that
    comes to be the one selected has its row opened (`openOnSelect`, `model/partRow.ts`).
  - Closed, a row with warnings has a dot of the warning colour, named by how many
    (`partWarnings`); folded, the Layers button has one for all of them, and for a stock that
    could not be worked out.
  - The state of the stock, the same for every part, is said once at the foot of the list,
    where the drawing has parts (`stockSaid`): "Stock not worked out", "Working out
    cancelled", "Working out failed" and "Stock out of date", with the card's button and the
    sentence behind. **Ignore differences under** moved there, behind **More**.
  - The heading's **+** adds a part, and while the drawing is edited holds **New layer** too,
    in a small menu. *Select it in the drawing* went: with no step open, a click on a part's
    name opens Edit with the part selected, as the link did.
  - **Details** on a part's line in the stock view and Export shows the drawing and asks the
    list for the part (`partAsk`): it unfolds, opens the row and brings it into view, once it
    is drawn. A part whose shapes were never written has a row of its own under the layers.
- **Decided.**
  - A row's dot counts only what its opened row shows: the state of the stock is the foot's.
  - The list is drawn only over the drawing. Where the stage shows a step's pocket or plug in
    3D, the fit or the stock step by step, the parts' rows are not to be seen; the stock view
    and Export keep a line for each part, with **Details**.
- **What a tester and a reviewer found, mended.** A long row of the card was centred, its "?"
  on a line alone; where a part lies was cut short. The folded list's dot counts every
  warning of every row (`foldSaid`). The "+" menu takes the keyboard as it opens, and its
  arrows never reach the drawing (`menuButtonKey`). The chevron is named for what it does. An
  ask from Details is dropped where its part is gone or no list took it within two seconds,
  and opens the list without changing the owner's kept choice. "Writing shapes…" shows on a
  closed row's count. A part selected alone has its row brought into view within the list.
  The core's two sentences that sent the owner to the part's card name **Its file** in Edit.
  What is said of the parts is worked out again only when what it reads changes.

### A helix into pockets (2026-12-12)

The roadmap had "A helix into pockets and holes": an end mill ramped into an area it
clears along a line, back and forth where the line was short. The owner approved a helix
as a setting of the setup, off unless asked for.

- **Built.**
  - The setup's `helix`, off by default. With it on, an end mill that goes down into an
    area it clears goes down round a helix, at the slope of the ramp (the material's ramp
    angle, as before), where there is room for one. The circle its centre goes round is 0.9
    of the tool across where that fits, else 0.8, 0.7, 0.6 or 0.5; under the tool's width,
    so that no core stands in the middle of the hole it opens. It fits where it lies in the
    area the tool's centre may go, its islands kept clear, never taking the centre out; its
    centre is looked for every 5° round the point it passes through, and of those that fit
    the one with the most room is taken.
  - The helix ends where the tool was to arrive, at the pass's depth, after as many turns as
    the drop takes at that slope, counter-clockwise and never turning back. Where no circle
    passes through that point, it may end up to a tool's width back along the way the tool
    came by, and the tool goes on at depth to the point over what it cuts there anyway. That
    is so in a corner, where side-to-side passes begin, and a corner is where every pass of
    side-to-side clearing would have missed the helix without it.
  - A tool coming from above comes down to the helix's start as onto a ramp, at the plunge
    feed through the clearance; a tool already down at the point, as between the depths of a
    pocket, goes across to it on the floor it is on. Round the helix the feed is the ramp's.
  - It is worked out as short even pieces, which the file writes as `G2`/`G3` arcs with a
    `Z`, no more than 4 rad each: about two lines to a turn. Where the longest arcs leave one
    or two pieces at the foot, those are written as straight cuts at the same slope.
  - A helix takes at most 100 turns; one that would take more, at a ramp angle a hair over
    0, counts as not fitting.
  - Where no circle fits, the tool goes down exactly as without the helix: it ramps along
    its path, or plunges where its way in is shorter than 0.5 mm, as before. The file's
    notes say in one line in how many of the places it went down, and whether it ramped
    or plunged there. With a ramp angle of 0 a helix has no slope: the tool
    goes straight down, and the notes say that instead.
  - Pockets drawn and tied to a model, the pockets and flat floors of inlays, the clearing
    round a plug or insert and facings take it, in rings and side to side. Contours,
    cut-outs, the pass that finishes walls, chamfers, V-bits and drilling do not.
  - In the core: `ClearParams::helix`, and `go_down` in `ops/clear.rs` where area clearing
    called `ramp_in`. A level-by-level driver that calls `centres` and `clear_centres` gets
    the helix by setting the field; the places are counted on the `PathBuilder`
    (`helices()`), which `clear_levels` and the facing read for the file's note.
- **Decided.**
  - No new file version: `helix` is not written while false, and a file without it reads as
    without it. Every project built before builds byte for byte as before; the stored hashes
    of the files of drawn shapes hold that.
  - The premise is the ramp's: everything the tool reaches in its area was cut down to the
    pass's top by the pass before, or is gone above the step's start, and the whole area is
    cut at the pass's depth by the pass that follows, so the helix needs no level turn at its
    foot. It holds for rest clearing, where the tool's area is what it can reach of what is
    left; for nested levels, cleared in order by each tool; and for the islands rings leave
    with a wide stepover, which are within the area. Side to side without the pass round the
    edge, as in a facing, the rows leave scallops at a slanted edge that a helix touching the
    edge may cut into on its way down: at the ramp's slope, as a ramp would.
- **Checked** by the core's tests: the slope of the arcs is the ramp's, the helix ends where
  the tool arrives, at its depth, the tool's centre stays in its area, nothing plunges
  deeper than the clearance, it turns one way only; a slot a hair wider than the tool and a
  round hole 1.2 tools wide give the moves they gave without it, counted; a round hole two
  tools wide takes a helix in each of three passes; side to side, islands, rest clearing
  and a wide stepover; a pocket's file with it simulates without problems, has its time,
  and says nothing where every helix fitted; a file without `helix` and one with it false
  build the same. 1108 core tests pass, the stored hashes among them unchanged.
- **What a tester and a reviewer found, mended** with a test each: the helix let the tool's
  centre go 0.02 mm out of its area, which cut a press-fit hole 4.76 or 5 mm wide under a
  3.175 mm tool up to 0.01 mm oversize; it now never leaves the area, and such a hole's
  simulated stock is the same with the helix as without. A ramp angle a hair over 0 made a
  helix of tens of thousands of moves; it now takes at most 100 turns. Added: a step's own
  setup against the project's, the note over two tools and over an inlay's two files, the
  material's ramp angle round the helix, a helix ending back along a way in of several
  pieces, and a pocket tied to a model. Left: a ramp along the path at such an angle still
  goes back and forth as many times as it takes, as before the helix.
- **Known limits.**
  - Not cut on the machine. That the firmware runs an arc with a `Z` as a helix is taken
    from its source, `Robot::append_arc`, as for ramps round curves.
  - A drilling with an end mill still plunges; holes wider than the tool are a pocket's.
  - The direction is always counter-clockwise, whatever way the rings after it run.

### The holder and the Z travel (2026-12-12)

Stage 8 of [3d-plan.md](3d-plan.md). A tool's stick-out is not kept: a bit is seated in the
collet anew at every tool change, so the same bit is a different length out each time.
What a file can say is the range each of its bits must stick out of the holder.

- **Built.**
  - The machine gains `travelZ` (130 mm, the Carvera Air's), `holderAboveBed`,
    `holderDiameter`, `holderHeight`, `spindleDiameter` and `minGrip`, each over 0 and
    under a limit the core gives the screens (`machine.holding` in `core-values.json`).
    Optional ones are written only when set; a machine from before reads as it was.
    Since 2026-12-26 the machine has neither `travelZ` nor `holderAboveBed`.
  - `stick_out.rs` and `sim/holder.rs`: once the holder's width or its height over the bed
    is set, each file has for each bit a least (the holder and a wider spindle kept 1 mm off
    the wood, as the simulation finds it over every move, rapids too; the tip able to reach
    the lowest point with Z down) and a most (the tip able to be lifted to the highest point
    with Z up; the bit's length less what the holder grips). It is a line among what to do
    before a run, a comment in the header, and `stickOut` in the file's `Built`.
  - Where no seating works: a file whose heights alone show it is refused; one the
    simulation shows has a problem at the move that asks the most; a file of some steps of
    the list warns.
  - The page: Settings, Machine has the Z travel, the holder over the bed, the holder's size,
    the spindle and the least grip, each optional one to be emptied again, none filled in by
    "Fill in for". The line has a mark of its own among what to do before cutting. Agents are
    given `stickOut` by `step_build`, `timeline_build` and `gcode_export`.
- **Decided.**
  - No real machine's holder is written into the app: the numbers are the owner's to measure.
  - A holder is a cylinder, and so is a spindle wider than it. Clamps, and anything under
    the stock, such as a spoilboard, are not known.
  - The stock the holder is kept off is the stock as the simulation has it when each move
    begins, so a file of the list is worked out on what the steps before left.
- **Measured.** A full board, 773,442 moves, release build: 12.4 s without a holder, 14.2 s
  with one (+15%), 14.4 s with a wider spindle. Later reruns were disturbed by other jobs.
  A tool low beside untouched full-height stock is measured on every move, and was not
  timed.

### A chamfer along part of an outline (2026-12-12)

A bevel or a rounding that the model has along some of a rim, and not all the way round,
is now a shape a chamfer tied to the model picks and cuts. Decision (e) of
[3d-plan.md](3d-plan.md) says how it is found.

- **Built.**
  - An edge gains `along: { from, to }` (project version 17): the stretch of its outer
    ring it runs along, placed as a tab is. Without it the edge goes all round. A file of
    version 16 is read as it was.
  - `edges.rs` finds a band that is one even strip as such an edge, however the part is
    turned, and where two meet at a corner, mitred or not. A band that is no even strip is
    still named on the card and not cut.
  - Only a chamfer cuts it. A contour, a pocket and a drilling with depths from the part
    refuse it in words.
  - The path runs along the stretch and no further, ramped in along itself. The check of
    the stock against the part takes the stretch's band alone.
  - The page draws the stretch as a line with a tick at each end, picks it with a click in
    the drawing and in 3D, and gives its length in the step's row. `step_add`,
    `step_update` and `project_get` carry it.
- **Decided.**
  - By the owner: the bit never cuts into the part past an end of the stretch. Where air
    is beyond the end the path runs to it; where the part goes on, sharp or higher or
    bevelled otherwise, the path stops short and a warning says how much is left. Where it
    could run nowhere the step is refused, with the widest bit that would pass, or that
    none does.
  - The shape is still a closed area, the whole rim, so that everything that takes shapes
    takes it. Two bevels on one rim are two shapes on the same ring.
  - A plain (sharp) edge along part of a rim is no shape: it has nothing to tell it by.
  - A chamfer all round a rim still plunges straight, as before.
- **Measured.** A part 520 x 60 mm with 301 areas and a stretch of 500 mm, release build:
  the whole build 0.17 s with a V-bit of 6 mm, 0.96 s with one of 60 mm; finding where to
  stop short at most 0.25 s where no place is clean. A fine scan of a rounding cut along a
  stretch between square corners is within 0.0001 mm of the part.
- **Not tried.** Nothing of it has been cut on the machine.

### A pocket down to the part (2026-12-12)

Stage 5 of [3d-plan.md](3d-plan.md), slices 5.1 to 5.7. The owner agreed its proposal,
points (a) to (g), on 2026-12-12.

- **Built.**
  - A pocket on a part's outline chooses between "Its flat levels" and "Down to the
    part". Down to the part is `fromModel.toModel` in the project file, version 18, with
    `allowance` ("Leave on the part"), `start` ("Start at") and `deepest` ("No deeper
    than").
  - Each tool goes down level by level: a level at every flat height of the part less
    the allowance, and even levels between them no further apart than its stepdown. No
    level lies below `deepest`, and none nearer the stock's bottom than the step's tab
    thickness: the part is never cut loose.
  - At each level the tool clears what the part leaves free there, out to "Clear round
    the part", less what the tools before it in the step cleared at that depth or
    deeper. Hollow by hollow, from the top down, each tool loaded once. No pass along the
    walls: it is a roughing cut.
  - An area's cut starts from the deepest level above it where everything the tool
    stands over is known to be cleared, else from the start.
  - The setup's helix is taken, as in any pocket.
  - The core is handed the placed parts it needs while it builds; the page keeps at most
    4 parts and 1,000,000 triangles for that, and says which limit a part met.
  - The simulation reports a shank wider than the tool cuts where it meets material,
    once for a tool in a file, for every file and not this pocket's alone.
  - Flutes are checked against each tool's own deepest level, before a file is made.
  - Progress reads "Working out the paths: level 14 of 46", a level counted once it is
    cut.
  - Agents set and read it with `step_add`, `step_update` and `project_get`.
- **Chosen.**
  - "Only what is left" was refused for such a pocket at first, in words, on the panel,
    for an agent and at Generate, until what other steps left could be worked out level
    by level. It is built now: see "Only what is left, for a pocket down to the part"
    below.
  - A floor counts as cleared for a later step only where a level reached it: below the
    start, no deeper than `deepest`, and no nearer the bottom than the tab thickness.
  - A start with material still above it is not refused: the list reports "a rapid move
    goes through the stock" for it.
  - Switching back to "Its flat levels" keeps the flat levels' own numbers and lets the
    three numbers of down to the part go.
- **Measured**, on parts made by hand, 75 by 65 mm of stock, 0.05 mm cells, debug build.
  - Nothing cut into a part, and no problem in the simulation, alone or in the list.
  - With 0.4 mm asked to be left, the least left is 0.40 mm.
  - Most left above the part: 1.7 mm with one tool at a stepdown of 2 mm, 0.77 mm with
    two tools.
  - A second tool cuts 7 to 12 % of what it would cut alone.
  - A preview takes 0.15 to 0.3 s on flat parts and 0.85 to 1.6 s on a hill. Cutting is
    the slow part, 50 to 550 ms a tool; the areas take 1 to 100 ms.
  - In a browser, the test part's file of 1510 lines was made in a few seconds.
- **Found by testers and reviewers, and mended.**
  - A floor was believed cleared that no level reached, above the start or within the
    tab thickness of the bottom, and a later step would have started on it.
  - The step's own preview took 0.2 mm too much as gone above a start, and could cut up
    to 0.33 mm into a part standing there.
  - A part was taken for the right one by its corner alone; its whole extent is compared
    now.
  - The levels could pass the stock's bottom, and a huge allowance or a zero stepdown
    broke them.
  - The shank check missed shanks a little wider than the tool, and its slack was 0.37 mm
    where 0.05 was meant.
  - The panel offered "Only what is left" though the build refused it, and "Start at"
    had no upper limit. (The build takes it now.)
  - A part too large to keep was refused as "not read here", and so was a part whose
    size in the project had gone stale. Each has its own sentence now.
  - A stepdown of 0.01 mm made thousands of levels and looked like a hang: 98 s at
    0.05 mm on a hill. A tool is refused beyond 500 levels, in under 2 s, with words that
    say to give it a larger stepdown.
- **Left as it is.**
  - Stairs on slopes: stages 6 and 7 finish them.
  - A sliver under about 0.04 mm that a tool skips may stand above a later tool's level.
    The simulation has not reported one.
  - An edit of a step is not undone in the app, of this pocket as of any other.
  - A flat end mill leaves its rounding in a corner of the stock: 1.9 mm² after a 6 mm
    tool, 0.5 mm² after a 3.175 mm tool as well.
  - The row of a part whose surface runs down to its bottom may show a last level up to
    0.1 mm deeper than is cut. Floors are exact.
  - ~~Slice 5.8, sloped and curved faces as shapes of the part.~~ Built, see below.
- **Only what is left, for a pocket down to the part.** Built after the slices above.
  - At each of its levels the pocket cuts only what the stock, as the steps before it in
    the list left it, still holds there. A second step with a small tool no longer
    clears the whole part again after a first step with a large tool.
  - It works as for an ordinary pocket. The list gives the build the stock as it stands at
    the step's place. Built by itself, with the stock not known, it clears everything and
    warns "The stock as it stands at this step's place in the list is not known here, so
    the whole of its shapes is cleared."
  - Each level starts no higher than the material that really stands over where the tool
    goes, measured on the stock.
  - Material thinner than two cells of the stock's grid along a wall an earlier step cut
    is not seen, and is left: the same limit and note as an ordinary pocket's.
  - When the earlier steps took everything, no tool is loaded and the file has no moves,
    with the warning that begins "Nothing of its shapes is left to clear when the list
    gets here, so it cuts nothing." and goes on to the thin material not seen.
  - A file that is right only because of earlier steps names them: "Run this after "X" is
    done: it takes away material this file counts on being gone."
  - Each tool's cutting edges are still checked against its own deepest level where it
    really cuts. The shank and holder checks of the simulation hold as for every file.
  - The panel's tick is usable for it, an agent may set `task.rest` with
    `task.fromModel.toModel`, and nothing is refused at Generate. The project file does
    not change: version 19, and `toModel` as from version 18.
  - Measured in the tests, on test parts in 12 mm stock, a 6 mm end mill's step first and
    a 3.175 mm one's after it, with the tick and without. The fillet part: 1.4 against
    12.9 minutes with the offset pattern, 2.8 against 14.5 with straight passes. The
    drafted pocket: 1.9 against 13.4, and 4.6 against 15.2. The hill: 1.9 against 38.8,
    and 6.1 against 46.5. A test holds it under half.
  - Still through air with the tick: about half of the small tool's time at feed, in
    ramps and on the way between patches of what is left. The owner's brass job was not
    measured again.
- **Sloped and curved faces as shapes, slice 5.8.** Built last (2026-12-13).
  - The core finds a part's sloped and curved faces as shapes of kind `surface`: one for
    each group that hangs together (corners within 2 µm) and can be seen from above. Its
    outline is what is seen from above (a ring keeps its hole), `top` its highest point,
    `floor` its lowest, key `surface@x,y,z`. Only for a part read with faces. A face under
    an overhang is none, a bevel a chamfer cuts is not found twice, and a group smaller
    than the least floor area is none.
  - A pocket down to the part may hold surfaces in place of the outline. It clears level
    by level only over them and as far beside them as the width of the widest end mill of
    the step (the owner's choice on 2026-12-13, in place of a typed margin), no deeper
    than their lowest point less the allowance, never into the part. All the surfaces of
    one part are one clearing; with the outline of the same part in the step the file is
    the outline's, byte for byte. "Only what is left", the start and the greatest depth
    hold for it. It counts as clearing no floor for the steps after it.
  - A pocket not down to the part, and every other step, refuse a surface in words.
  - The project file stays at version 19: the kind was in the format and nothing new is
    written. An older app refuses such a pocket in words.
  - The page calls such a shape a "Slope", draws it hatched, and has a row for it in the
    pocket's depth table; the part's row says "Slopes: 2". The card says "Sloped or
    curved: 12 faces, as 3 shapes a pocket down to the part can be held to."
  - The agent's commands tell of the kind, of `toModel` on surfaces, and of the refusals;
    the check's words no longer say "cannot be cut yet" of wood on slopes.
  - Measured on the test fillet, in `cargo test`: a 6 mm bit held to the fillet 0.54 min
    against 1.05 min on the outline; 6 mm then 3.175 mm 1.94 against 2.45 min; the narrow
    bit held to the fillet after a wide outline step with "Only what is left" 1.40 min
    against 4.13 min clearing everything. A build takes 81 to 194 ms natively.
  - Limits. A dome given as flat facets, each its own face, reads as rings of bevels and
    splits. Wood above the part further than a bit's width from the slope is not cleared
    by such a pocket; the file names the steps it counts on. Stairs a level high stay on
    the slope until a ball end mill follows (stages 6 and 7).
- **Not verified.** Nothing was cut on the machine. Times on a large real part in a
  browser were not measured.

### Ball end mills (2026-12-13)

Stage 6 of [3d-plan.md](3d-plan.md), for the ball end mill alone: the owner put the
tapered ball off on 2026-12-13. The core's part and what the page's rules need. How the
tool list shows a ball is the screen work, and is not written here.

- **Built.**
  - A ball end mill is a ball of half its diameter and nothing more; its stored
    `tipAngle` is what the Makera apps keep on every end mill, and means nothing for its
    shape. The tool list's file stays at version 3: a ball end mill was always a kind it
    could hold.
  - The simulation cuts with a ball end mill as it is, a ball, where it was a cylinder.
    The lowest point over a cell is found outright, as the underside is convex, and the
    result is held against a brute-force sweep to 0.002 mm.
  - A contour takes a ball end mill: a round-bottomed groove along the line to the depth
    typed, as a V-bit engraves, as wide at each depth as the ball makes it. Not through
    the stock, no tabs, no ramp, no wall pass, a stepdown a pass. It is held to its flute
    length as an end mill is, lap by lap against the wood beside its groove. Every other
    operation refuses it in a sentence that says why: a pocket, a facing and an inlay
    leave no flat floor, a chamfer cuts no bevel, a drilling takes a drill or a flat end
    mill, a plug is cut out with a flat end mill.
  - Feeds are suggested and judged from the width the bit cuts at its depth. A ball end
    mill was a flat end mill of its whole width. The feed per tooth is raised, by at most
    twofold, for the chip that the ball's curve thins. The stepover is suggested from the
    ridge it leaves, 0.01 mm. The core gives the page the ridge a stepover leaves and the
    stepover for a ridge: `scallopHeight` and `stepoverForScallop`. The width cut at a
    depth stays in the core, which feeds and contours use; the page works it out itself.
  - A G-code file's header names a ball end mill a `ball end mill` with `CR` its radius,
    as before; its stored angle is not written.
  - On the page, with no look of its own: `ball` in the profile a build gives for each
    tool, the two calls, the rules of a contour (depth and no tabs for a V-bit and a
    ball end mill, the words of a refusal, the default depth), the page's own sums of a
    groove's width, depth and reach for a ball, and the agents' commands, which take a
    ball end mill for a contour and say so.
- **Chosen.**
  - The project file's version did not move. A project that holds a ball end mill in a
    contour is read by an older app, which then refuses to build the contour, as it
    refused any ball end mill.
  - A ball end mill's stored angle is not read as anything, so that a list from the
    Makera apps keeps meaning what it meant.
  - The stepover for a ball is a ridge, not a share of its diameter, since a ball's ridge
    is what the passes leave.
- **Not verified.**
  - Nothing was cut on the machine with a ball end mill, and the feeds for one are the
    model's, not tried.
  - Time and memory on a full board: the simulation's cost for a ball was not measured.
    A ball is worked out outright for each cell a move covers, as a V-bit is, but how
    long that takes over a full board, and with a fine pass of many short moves, is not
    known.
