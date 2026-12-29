# Known limits

Looked at, and left for the reason given. None is waiting to be built.

- W192 **Finishing to the model**, as built on 2026-12-26:
  - A slot only just wider than the ball (3.05 mm for a ball of 3 mm) gets no pass down
    into it, by the report of the session's tester. The step says of material left
    where the ball does not get in only when more than three quarters of the ball's
    radius stays (`CORNER` in `build/finish.rs`); less than that is left to the end check.
  - A corner tighter than the ball, and the foot of an upright wall, keep their
    material. The end check names the place where the most is left; the others show by
    their colour in the 3D view.
  - With "Flat floors and upright walls too" ticked the check is slow on deep walls:
    about 14 s for a comb-shaped part of 26 by 40 mm.
  - Where a curve of the part is made of large flat facets, more passes are laid to hold
    the ridge: on a test hill the path grew from 27 m to 44 m.

- W193 **A part's place, as the build checks it.** A part handed to a build is turned back
  by its placing's turn, and its own box must then have the size and the place the
  project keeps, each to 0.01 mm, so a part may lie about 0.02 mm off. A box cannot tell
  a half turn, or a round part turned otherwise; the page keeps each part by its turn,
  so it does not hand over the wrong one. A turn that is not a number is answered as a
  part not brought; whether validation stops such a turn first was not checked.
- W194 **How deep a finishing pass goes**, by the owner's decision of 2026-11-30:
  - With a finishing allowance of at most a tenth of the tool's diameter, a light cut is
    taken deep. A pocket's walls are finished in steps as deep as the tool is wide, and a
    contour's or a flat inlay's insert's down the wall's whole height at once, or to the
    tabs' top where there are tabs. With the default allowance of 0.1 mm that is every
    end mill of 1 mm and wider.
  - Above that allowance it goes down by the stepdown of the tool's row, never deeper
    than the tool is wide, and the build says so in a note where that takes more passes.
  - Below the tabs' top a contour's last lap goes down by the stepdown, as roughing does,
    also where that is deeper than the tool is wide: the one place a finishing lap can.
  - A lathe profile, of the whole bar or on picked faces, may take a strip in one go too,
    by the owner's decision of 2026-12-28: one at most a tenth of the mill's diameter wide,
    0.6 mm with a mill of 6. The width is measured in from the mill's rim, across the way it
    goes. This does not cover a wider strip.
  - On picked faces less than that is used: strips from about 0.13 mm wide are taken by the
    stepdown or noted, but for some at walls that lean by about 0.1 mm, where one 0.24 mm
    wide was seen to take 1.2 mm at a stepdown of 1 with no note.
  - With more left for the finish than the row's depth, a lathe profile of the whole bar can
    take more than that at once beside a step of the part of 0.1 mm or less: 0.8 mm at a row
    of 0.3 was measured. The build warns wherever that much is left, by the owner's decision
    of 2026-12-28.
  - On two shapes it takes a little more also with the default 0.2 mm left, and nothing is
    said, by the owner's decision of 2026-12-29. A cone of 12 mm that comes to a point over
    10 mm takes 0.36 at a row of 0.3 with a mill of 6, and 0.39 to 0.44 with a ridge on slopes
    of 0.1 to 0.2. A neck 1.2 to 2 mm thick takes up to 0.38 at a row of 0.3 with a mill of 10,
    0.59 at 0.5 and 0.18 at 0.1.
- W195 **A V-carve on an outline that rounding to a thousandth of a millimetre breaks** is,
  since 2026-12-01, mended or refused with its place, and a build is the same every time.
  It was seen on shapes made at random, not on a drawing. Left of it:
  - A hairline cut, at most some 0.06 mm², across a slit or a spike about a thousandth
    wide.
  - Minutes of work on an outline of thousands of long hairs.
  - A middle line with stretches missing, which would leave material uncut, is not seen by
    the check.
  - Whether a very fine cluster is refused can go by its place on the grid.
- W196 **A ramp angle near nothing.** The plain ramp has no most to its legs: a slope of
  a billionth built a path of 12 GB in a test. A helix has a most to its turns.
- W197 **A helix**: a hole about one and a half tools wide or narrower gets none; one or two
  straight moves are made at a helix's foot; it always runs counter-clockwise, whatever
  way the rings after it run.
- W198 **The holder is a cylinder**, and so is a spindle wider than it; no real machine's
  holder is written into the app.
- W199 **A pocket down to the part**, more of it in [design/plan.md](design/plan.md):
  - A start with material above it is reported as a rapid move through the stock, not
    refused.
  - Going back to "Its flat levels" drops the three numbers of "Down to the part"; the
    flat levels' own are kept.
  - A tool is refused beyond 500 levels, and told to take a larger stepdown.
  - A flat end mill leaves its rounding in a corner of the stock.
- W200 **"Only what is left" for a pocket down to the part**:
  - Fins about two cells of the stock wide can stay along walls.
- W201 **A thread's hole, as the stock shows it.** A hole's width is measured on the stock's
  grid, so on a coarse grid a hole slightly too narrow can pass.
- W202 **A part's slopes**:
  - A dome given as flat facets is several slopes, not one.
  - A pocket held to slopes clears over them and as far beside them as its widest end
    mill is wide; wood further off is not cleared by it.
  - The side view leaves slopes out.
  - The box that picks shapes leaves slopes out of a pocket that holds other shapes.
  - A part read before slopes were found says "No slopes yet" until its file is read
    again.
  - Taking the last slope out of a pocket takes "Down to the part" off it, since an
    empty step with it set was refused.
  - With a start typed above 0 the list reports a rapid move on the step, as it does for
    one on the outline.
  - "…too wide to fit inside any of the selected shapes" is said of a pocket on slopes
    too, where it reads oddly.
- W203 **From and To, and a bit's reach**:
  - A drilling takes a start, and its bit's reach is measured from the stock's surface, as
    before: only a pocket and a contour are measured from the wood that stands.
  - Wood within 0.5 mm of a bit counts as beside it, though it does not touch: a contour whose
    waste stands a finishing allowance away from the bit is refused, where the simulation finds
    nothing.
  - A pocket down to the part is measured from the surface too.
  - Where a glue-up above could not be done, the reach is measured from the surface, and the
    pocket's or contour's file may be refused or run on wood that is gone by hand.
  - No one number leaves material over all the floors of a step any more: a finishing
    step on a part types a To for each shape or level, or a group of them. A project that
    had "Leave above the floors" opens with each end typed so; only an outline whose areas
    have no keys (from before version 10) keeps the number, until the part's file is read.
  - Wood glued in that stands above the stock's surface is not counted where the bit goes
    no deeper than its cutting edges are long: its shank may rub there, and nothing says so.
  - A step that is refused still counts as having cleared its levels: one after it starts on
    their floors. Its file is marked "Do not run this" where that is in standing wood, and
    is right once the refused step is mended.
  - Undo is the drawing's alone: a depth typed is taken back by the part's number under its
    row, not by Undo.
  - The side view cuts one line across the middle of the picked row's first shape, and
    shows no more of the part than that.
- W204 **More than one setup**, more of it in [design/setups-plan.md](design/setups-plan.md):
  - After a turn on a material whose size is not a whole number of cells, a file that
    reads the stock moves by a part of a cell (one rest pocket by 0.247 mm): it is the
    file of a whole size, moved by the difference in size. A test holds it to within a
    quarter of a cell of that (`build/tests/turned/shifted.rs`).
  - 1 to 14 edge cells differ at round edges; `leftBetween` and `stillJoined` differ in
    two corner cases.
  - Between views at right angles the stock is rounded to a cell towards more material.
  - A hole into an edge inside the thickness is not seen from above; it is kept in the
    edge's view.
  - Refused in words: a drawn step on an edge (until slice 7), glue-up, sawing and inlay
    on an edge or after a cut on an edge, and locating holes after a quarter turn.
  - The check from an edge: the step named may be the wrong one where another side's cut
    shows; a depth counts a hollow (a pocket from underneath made before the edge comes
    up is said from the edge as deep as the hollow); an edge's check is no second look at
    a face's cut. Material left seen from an edge is said only where more than a cell is
    left: the owner's choice of 2026-12-21.
  - The edge drilling on the test plate reads "Do not run": right, it is a rapid through
    material.
- W205 **A sliver under about 0.04 mm** that a tool clearing down to the part skips may stand
  above a later tool's level.
- W206 **A bevel along part of a rim**:
  - Only a chamfer cuts it; a contour, a pocket and a drilling with depths from the part
    refuse it in words.
  - A band that is no even strip is still named on the part's card and not cut.
  - A sharp edge along part of a rim is no shape, there being nothing to tell it by.
  - How even the strip must be is judged more loosely on very short stretches, where no
    case of it going wrong was found.
- W207 **A step whose plug cannot be carved** gives its pocket's file and shows the plug's
  error, by the owner's decision of 2026-12-01. Holding the pocket back would have
  stopped exports that work today.
- W208 **The reach's bands on a bar**:
  - The marks of a pocket, a contour and a facing come from a shape's outer box, so a ring
    or a turned shape near a jaw may be marked though its file builds. A drilling is asked
    at its holes.
  - A drilling's hole is asked as cut from the top of the bar: one that starts below it
    may be marked for its cutting edges where its step is cut.
  - Chamfers, threads, inlays, pockets past a part's open edge, a pocket down to the part
    and the bar at 90 and 270 degrees are not marked, and the page says so: the page
    cannot tell what those cut, and an unmarked shape must not read as one that fits.
- W209 **The reach in the bar's picture and in the bands** counts for the step last open, with
  the bit as far out as a file lets it, since a step has no stick-out of its own.
- W210 **The 4th axis's jaws and the machine's settings** (2026-12-25):
  - Nothing in the app catches jaw sizes typed wrong, jaws that stand out further than
    typed, or jaws mounted another way than said (most likely a reversed face said, with
    the jaws really the usual way in). The owner was told this and chose to have no check.
  - A bar outside the jaws' typed travel is warned of, not refused.
  - On the card of where the caliper is held, a typed jaw with steps very close together
    could set the numbers on one another, and in a window so low that the card fits
    neither under nor over its "?" it lies over it.
  - Undo does not cover the machine's settings. "Put back the jaws' steps" returns typed
    jaws only while Settings are open.
  - An old project with a typed sweep, opened in a browser with no stored machine, takes
    the default jaw and the tips at 39.4 mm: the page uses the browser's machine in place
    of a project file's.
- W211 **The 4th axis and the height** (the owner's decisions, built 2026-12-26):
  - A file on the axis is not held against the machine's travel in Z, up or down: the
    machine's own limit alone. The community firmware has it off for the Carvera Air as
    shipped (read, not tried), so a file asks for Soft Limits to be switched on.
  - Nothing asks whether the bar or a chuck's jaws clear the bed as they turn, nor whether
    the bar fits under the spindle. A bar wider than the widest is still warned of.
  - A file on the bed is not held against the machine's travel in Z either: Soft Limits alone
    stops it, not tried on the machine. With the collet's width empty, nothing is checked of
    the grip or of the cutting edges on the bed.
- W212 **A cut while the bar turns** (8a and 8b):
  - A file stopped inside a turning step leaves the machine in `G93`, and what starting
    again from a line does is not known.
  - After a turning cut off the axis, or through a short part of a turn, later flat views
    read fuller than the truth, by up to 10 mm (a tool at Y 5, the view at 90 degrees):
    the careful side.
  - A corner that cuts have made reads up to half a cell low between lines, and the
    holder's reach up to half a cell short there. A rectangular bar's own corners are
    exact within 0.007 mm.
  - Rapids shallower than the slack are not said: from 0.02 mm on an uncut face, or
    with a pointed tool the larger of 0.02 mm and a quarter of a cell; the larger of
    0.02 mm and half a cell elsewhere.
  - A hollow part counts to the axis.
  - The length a feed is counted over leaves out the hand of turning where the tool moves
    in Y while the bar turns.
  - A tip exactly on the axis with A alone turning is refused. A tip at or past the axis
    is the problem `to-axis`, unless the step means it.
  - A turned cut in a list with quarter angles only, not laid from the axis, says an
    internal error.
  - Each turning cut is taken twice: from the stock and from the round stock's own copy.
  - Who cut (`cut_by`) is not kept for a turning step; it is named by `cut_round` and by
    the summary's `tiedRound` and `drawnRound`.
- W213 **A profile turned** (8b):
  - A hexagon whose corners reach 1.5 mm or less counts as round.
  - A groove narrower than the narrowest mill is left. Undercuts and hollows are not cut.
  - The size turned hangs on Z0, twice its error on the diameter. No field corrects it after
    measuring.
  - How far a thin bar bends under the cut is not worked out. A stretch sticking out more
    than five times its thickness with a free end is said, but for a part alone on its neck.
  - Between two rings of a part's triangles a dome may be cut 0.005 mm small.
- W231 **Grooves.** The list of grooves may not be complete:
  - Very wide or very shallow grooves that go a little slower round the bar than along it are not
    offered, and nothing says so.
  - A steep groove with upright walls may be offered in pieces.
  - The flats of a hexagon twisted a turn in 30 mm or less are offered as grooves.
  - At the foot of a wall up to 0.07 mm, on a slanted one 0.11 mm, stays without a word, as do the
    corners a flat mill as wide as its groove leaves on a round floor.
  - A part 0.05 mm or more off the axis may have its grooves broken into more kinds, or none
    offered.
- W214 **Numbers kept in two places**, and those left fixed for now with the reason for each,
  are listed in [design/fixed-numbers.md](design/fixed-numbers.md).
- W142 **Holes.** An end mill plunged for a hole is not checked for cutting at its centre: the
  tool list does not say. No operation bores a hole wider than its tool but a pocket or
  an inside contour.
- W143 **Inserts packed to save material.** They are not.
- W144 **A finer simulation.** It uses one grid of about 2 million cells. Tiles, and a finer
  pass over a chosen region, were planned and not built.
- W220 **A file saved for some steps only**, left by the owner's decision of 2026-12-28. On
  the bed, or below a step cut with the bar held still, it can come down fast into
  material that a step left out would have cut away, and nothing says so: the step was
  checked as if the steps above it had been cut. Only below a step that turns the bar is
  it said.
- W237 **A part with very many triangles.** A step takes at most 1,000,000. A body with more is
  read again with a coarser angle, as near its true surface as before; one still over at the
  coarsest, 0.2 rad, is refused. So are several bodies that fit alone and not together.
  So is a body that would fit lying on another side, its upright triangles not counted there:
  it is left as it is, for a project that has it so. One that fits only tilted off the file's
  axes is read coarser all the same: how it is placed is not known when it is read.
