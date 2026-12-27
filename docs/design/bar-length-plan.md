# A bar's length, and its clearances in 3D

Plan of 2026-12-26 · 7 of 14 done

- [x] W029 One place in the core says where the jaws' tips are (was slice 1) · 2026-12-27 · PR 11
- [x] W030 X 0 is the jaws' tips, and the project file's new version (was slice 2) · 2026-12-27 · PR 11
- [x] W031 One length of a bar in both panels of the page (was slice 3) · 2026-12-27 · PR 11
- [x] W032 What an agent says of a bar, and the docs (was slice 4) · 2026-12-27 · PR 11
- [x] W033 Where a bit never cuts and where a part fits (was slice 5) · 2026-12-27 · PR 12
- [x] W034 The drawing's 3D view shows how a bar is held (was slice 6) · 2026-12-27 · PR 12
- [x] W035 The Clearances layer and its switch (was slice 7) · 2026-12-27 · PR 12
- [ ] W036 Tests of cuts at the jaws have the bar at 0° only · to build
- [ ] W037 Tests on a part's shapes would miss a jaw limit a millimetre or two off · to build
- [ ] W038 In "Stock, step by step" the Clearances layer shows the last worked-out project until "Work it out again" · to build
- [ ] W039 On a phone the "a part fits" label can overlap "tailstock" · to build
- [ ] W040 A step's panel has a section also called "Clearances" that means something else · to build
- [ ] W041 After turning the jaws the page does not warn that the typed length may now be too long for a second chuck (the owner chose to keep the number) · to build
- [ ] W042 The page can change how the jaws hold a new bar by itself and keeps the typed length · to build

Two changes to a bar on the 4th axis, asked for by the owner on 2026-12-26:

1. A bar's stock is the material between the jaws: one length, the same in both panels,
   and nothing counts what the jaws hold.
2. The clearances of a bar are shown as a layer in 3D, switched on and off, in the view
   and while editing alike.

Both were held until slice 8b (turning) was on main. Found on `962e45a3`; line numbers
are of that commit, and 8b's of its branch as it stood that day.

Mockups: [One bar, one length](https://claude.ai/artifact/NxnKQ8xsw8NWTt3ftmkow3) and
[Clearances on the bar in 3D](https://claude.ai/artifact/78BvzL3VdfyjNamBpQtxcR).

**The owner took all eight picks on 2026-12-26.**

## The choices

| No. | Question | The owner's answer | Not taken |
|---|---|---|---|
| 1 | Bar projects saved today | A: every cut stays where it was, X 43.4 is shown as 30 | B: the typed numbers stay, cuts land 13.4 mm further |
| 2 | The material inside the jaws | A: a grey end, no number | B: not drawn |
| 3 | "Fit stock to shapes" on a bar | A: the margin or what the widest bit needs at a jaw, whichever is more | B: the margin only. C: no Fit on a bar |
| 4 | The length with a free far end | A: to the bar's real end | B: to where cutting ends |
| 5 | A board just switched to the 4th axis | A: the length is empty and asked for first | B: the board's width is taken |
| 6 | Whose clearances the layer shows | A: the open step's bit, with a list to look at another | B: the bar alone, one ring for every bit |
| 7 | The layer with no step yet | A: only the ring that holds for every bit | B: the project's widest bit. C: nothing |
| 8 | Its colours beside "Compare with the part" | A: orange hatch and green rings, both layers on at once | B: red as in the drawing today, one layer at a time |

Put to the owner as decided unless they object, and not objected to:

- The field is called "Between the jaws", "Jaws to tailstock" or "Out of the jaws", the
  same in both panels.
- Changing how the jaws hold the bar no longer moves the cuts.
- A file's header gives the length between the jaws and nothing of what they hold.
- An old project says once, as it opens, that its length is now counted between the jaws.
- The layer's switch is called "Clearances" everywhere, takes the place of "Reach" in the
  flat drawing, and is one switch: on in one view, on in the other.
- While editing a bar, 3D is there even with no part, and it shows the chucks.
- On a rectangular bar the ends hold at every angle; the depth is for the side that is up.
- The layer only shows. It adds no refusal and takes none away.

## What was found: the length

A bar that shows 150 mm between two chucks, held the usual way:

| Thing | Where it is measured from today |
|---|---|
| The project | Keeps the whole bar in `design.width` (176.8), `base.inChuck` (13.4) and `base.inFarChuck` (13.4) |
| The bar's panel | Asks for jaw tip to jaw tip (150) and works the three out: `web/src/state/barBetween.ts` |
| "Length (X)" in the drawing's panel | The whole bar, 176.8. Typing 150 there leaves 123.2 between the jaws |
| What the jaws let in | From how they hold it: 13.4 usual, 10.1 reversed inner, 4.9 reversed outer (`holdDepth`) |
| The stock's X 0 | The bar's end inside the first chuck. Shapes, parts and reach all count from it |
| The file's X 0 | The point by the headstock, `jawsFace` before the jaws' tips: it is counted from the tips already (`axis/in_file.rs`) |
| "Fit stock to shapes" | Refused on a round bar. On a rectangular one the margin counts from inside the chuck, so shapes can land in the jaws |
| The walls no tool goes past | The jaws' tips: `in_chuck` and `long - in_far_chuck` (`axis/places.rs`, `axis/wall.rs`) |
| The reach's stretches | From tip to tip, given in the stock's X (`axis/reach.rs`) |
| Facing all of the bar | From tip to tip (`axis/free_stretch.rs`) |
| The least stick-out of a tool | By the housing over the jaws, from the tips (`axis/housing_over.rs`); the simulation counts the held stock too |
| A second chuck | `inFarChuck` from the far end of the whole bar (`axis/far_end.rs`) |
| A tailstock | The far end of `design.width`, with nothing held there |
| A free far end | The far end of `design.width`; a tool may go to it |
| The 3D view | Draws the whole bar, a mark over what is held, the jaws at the tips (`axisView.ts`, `axisJawBlocks.ts`, `axisScene.ts`) |
| A file's header | "176.8 mm long", "13.4 mm of it in the chuck", "150 mm between the jaws" (`axis/words.rs`) |
| The lines before a run | "The bar sticks N mm out of the jaws" (`Export.tsx`, `BeforeRun.tsx`) |
| An agent | Gives `sticksOut` and `inFarChuck` (`web/src/agent/axisStock.ts`, `mcp/`) |

What was tried on the built core, with a script outside the tree:

- The moves of a pocket and of a facing, today and with everything counted from the tips
  and nothing held: identical with two chucks, a tailstock and a free end, six files in
  all. Only header lines differ.
- The reach of a Ø10 and a Ø40 bar with a 3 mm and a 6 mm bit: the same stretches, moved
  by exactly 13.4.
- Today, with 150 kept, another way of holding moves the cut along the bar: by 3.3 mm
  reversed inner and by 8.5 mm reversed outer.
- Square bars of 40 to 64 mm turned 45 degrees, faced 12 deep: no problem found either way.

### What guards a real cut today, and what keeps it

| Guard | What keeps it |
|---|---|
| No tool or collet goes past the jaws' tips | Stays: it is a wall at the tips. They become X 0 and the length |
| The gripped material is never cut | Stays: it lies behind the same wall |
| The housing is kept above the jaws | Stays: it is measured from the tips |
| The housing over a square bar's own corners inside the jaws, on a bar over about 45 mm turned to a slant | Today by the held stock in the simulation. At least 2 mm of uncut bar always stands beside each jaw, and the housing passes over that first. This is reasoned, not proved: slice 2 has a test of it and stops if it fails |
| No step is cut while what the jaws hold is not said (a board switched to the axis) | A mark in `base` that the length is not said yet. The core refuses the steps while it stands; typing the length clears it |
| A bar in two chucks is refused when the machine has no second one | The bar keeps what its far end was set up on, in place of `tailstock` and `inFarChuck` |
| The longest bar, 200 mm, counts what is held | The core adds what the jaws let in, from the jaws. With no jaws typed it cannot, and says the length between the jaws only |
| More is said to be in the jaws than they let in | Not needed: nothing is said of it |
| Enough of the bar is gripped | Never was checked: 0 mm in the jaws is allowed today |

The "length not said" mark is set for a board as it is switched to the axis (5A), and for
an old project that lacks what the jaws hold.

## What was found: the clearances

| Known today | Of the bar alone, or of a tool |
|---|---|
| The jaws' tips, the jaws' steps and radii, the tailstock's body | The bar |
| 2 mm kept between the collet and the jaws, the collet's width (16) | The bar and the machine: a tool's middle stays 10 mm from a jaw |
| Where a bit never cuts: up to 10 less half the bit (7 for a 6 mm bit) | The bit |
| Where a part whose ends are cut round can start: 10 and half the bit (13 for 6 mm) | The bit |
| How deep a bit gets, by its edges, its stick-out and the housing (`reachOnBar`) | The bit, its stick-out, the side that is up |
| A second chuck and a tailstock | The same 10 mm at the far end |
| A free far end | Nothing in the way: a tool's middle goes to the bar's end |

- On a Ø10 bar 150 mm between the jaws, a 6 mm bit leaves 124 mm for a part, 13 to 137.
- A 3 mm bit with 12 mm edges gets 12 deep in a Ø40 bar: a core of Ø16 is not reached.
- `reachOnBar` gives where the middle of a tool can stand, not where its edge cuts nor
  where a part fits. The core is to answer those two, so that the page works out nothing.
- Shown today only flat: "Reach" on the drawing (`ReachBands.tsx`) and under the bar's
  side picture (`ReachRow.tsx`). `reachBit.ts` keeps the bit looked at.
- There are two 3D views. `Viewer3D.tsx` (stock and steps) draws the chucks.
  `Parts3D.tsx` (while editing) does not, and is offered only when there is a part.

## The project file

It takes `formatVersion` **32**, given out by the orchestrating session. Main is at 31;
slice 8c takes 33.

The migration of a bar's project, by answer 1A:

- `design.width` becomes the width less `inChuck` and `inFarChuck`.
- Everything that holds an X along the bar moves by `-inChuck`: the outlines and holes of
  `design.regions`, those of `feature.areas`, and `models[].at[0]`. Outlines are in the
  drawing's units (`design.scale`, `design.mirror`), parts in mm.
- `lathe` and tabs hold lengths, or places along an outline: nothing to do. What 8b adds
  (`lathe`, `part_off`) counts from the part's low end: nothing to do either.
- A part that then starts below 0 lay in the jaws. "Past the edge" says so and does not
  refuse it: that stays.
- `inChuck` missing, or `inFarChuck` missing on a bar in two chucks, sets the mark
  "length not said".
- `inChuck`, `inFarChuck` and `tailstock` go; what the far end was set up on comes.
- A board, not on the axis, is left exactly as it is.

The migration goes in a file of its own: `project.rs` is on the list of files that may not
grow, and only its line in `MIGRATIONS` and the fields themselves go there.

## The slices

In this order, one builder each. Slices 1 to 4 are merged together: between them the page
and the core do not agree. Slices 5 to 7 come after.

### 1. Core: one place that says where the tips are

No change in what is cut. All that reads `in_chuck`, `in_far_chuck` or `tailstock` asks
one small file in `axis/` for the first tips, the far tips, the bar's far end and what is
gripped.

- **Files:** a new `axis/tips.rs`; in `axis/`, `places`, `wall`, `free_stretch`, `reach`,
  `refused`, `far_end`, `jaws_words`, `words`, `held` and `in_file`; 8b's places below.
- **Done:** outside `axis/tips.rs`, `project.rs` and the migrations nothing reads the three
  fields.
- **Tests that must fail on a wrong place:** the G-code of a pocket, a facing, a turning
  and a parting, with two chucks, a tailstock and a free end, is the same byte for byte as
  before the slice.

### 2. Core: X 0 is the jaws' tips, and the file's new version

- **Files:** `axis/tips.rs`, the new migration's file, the fields in `project.rs`,
  `axis/{refused,far_end,jaws_words,words}.rs`, `crates/inlay-wasm/src/axis.rs`.
- **Done:** the stock is the material between the jaws; the guards above hold; messages say
  "from the jaws' tips"; the 3D view's data gives the grey ends (2A) as a drawing, not as
  stock.
- **Tests that must fail on a wrong place:**
  - A saved project of each far end and each way of holding, before and after the
    migration: every move of its G-code the same, header lines apart.
  - The same with a drawing scaled by 2, a mirrored one, a shape with a hole, and a part.
  - A pocket 30 mm from the tips is cut at 30 from the tips in the file, for each way of
    holding, and changing the way of holding moves no cut.
  - A tool's middle at 9.9 from a jaw is refused and at 10 is not, at both ends.
  - A 50 and a 64 mm square bar turned 45 degrees: the housing over the bar's corners by
    the jaws is found, or cannot come there, against the core as it was.
  - "Length not said" refuses a step; two chucks on a machine with none are refused; a bar
    of 200 between the jaws is said to be too long where the jaws take in more.
  - A board's project comes through the migration unchanged.

### 3. Page: one length in both panels

- **Files:** `state/barBetween.ts` (goes, or keeps the words only), `BarFields.tsx`,
  `ArrangePanel.tsx`, `JawFaces.tsx`, `state/{axis,axisFarEnd,axisFit,barStale}.ts`,
  `useFit.ts`, `model/{axisView,axisJawBlocks}.ts`, `barPicture.ts`, `jawPictures.ts`, `axisScene.ts`,
  `Export.tsx`, `BeforeRun.tsx`.
- **Done:** the same field with the same name and number in both panels; X 0 drawn at the
  first jaw's tip; the held ends grey, with no number; Fit leaves at a jaw the margin
  or what the widest bit needs, whichever is more; the length empty and asked for first on
  a board just switched; the free end's length to the bar's real end; the note as an old
  project opens.
- **Tests that must fail on a wrong place:** a length typed in either panel is
  `design.width` and is read back the same in the other; another way of holding leaves
  shapes, width and typed length as they were, whatever holds the far end (the owner's choice; the length is to be measured again by hand); Fit leaves 13 mm at each jaw for a 6 mm bit and 5 mm
  margin, 20 with a margin of 20, and the margin alone at a free end; the picture's X 0 and
  the 3D view's lie at the tips for each far end.

### 4. Page and MCP: what an agent says of a bar, and the docs

- **Files:** `agent/{axisStock,barReach,axis}.ts`, `agent/commands.ts` (on the size list:
  words only), `mcp/src/mcp.js`, `commands.json`, `docs/{formats,guide,agent-brief}.md`.
- **Done:** an agent gives one length; a call that still gives what the jaws hold is
  answered with what to give; places along the bar are said from the jaws' tips.
- **Tests:** a bar made by an agent and one made by hand with the same numbers are the same
  project; the old names are answered and change nothing.

### 5. Core: where a bit never cuts and where a part fits

- **Files:** a new `axis/clearances.rs` with its tests beside it, one call in
  `crates/inlay-wasm`.
- **Done:** for a bar and a bit, or a bar alone: the stretches never cut, the stretch where
  a part whose ends are cut round fits, and how deep, all from the walls and `reach.rs` and
  not worked out a second time.
- **Tests that must fail on a wrong place:** 6 mm bit, 150 between two chucks: 0 to 7, 143
  to 150, a part 13 to 137; 3 mm: 8.5 and 11.5; the same near end with a tailstock and a
  free one, whose free end has nothing never cut; the edge of a real cut at the outermost
  place allowed is at 7 in the simulated stock; another collet's width moves all of them;
  a Ø40 bar with 12 mm edges gives 12 deep.

### 6. Page: the drawing's 3D shows how a bar is held

- **Files:** `Parts3D.tsx`, the lines of `DesignCanvas.tsx` that offer 3D, `axisScene.ts`.
- **Done:** 3D is offered for a bar with no part; chucks, jaws and tailstock are drawn by
  the same code as in the stock view. A board's 3D is as it was.
- **Tests:** what is drawn, as data free of the window, is the same for the two views; a
  board gets no chucks and no 3D without a part.

### 7. Page: the Clearances layer and its switch

- **Files:** new files for the layer's data and its scene; the switch and legend in
  `Viewer3D.tsx`, `Parts3D.tsx`, `ReachBands.tsx`, `ReachRow.tsx`, `reachBit.ts`.
- **Done:** as in the mockup: orange hatch and green rings, for the open step's bit, with a
  list to look at another, and beside Compare; with no bit only the ring that holds for
  every bit, and "Pick a bit to see where a part fits"; one switch for all the views; it
  turns with the view and holds round the bar; the legend is at most three short entries.
- **Tests that must fail on a wrong place:** the sleeves and rings lie at the core's
  numbers in the view's own X, for each far end; the bit is the open step's, then the one
  looked at, and with neither only the 10 mm rings are drawn; on in one view is on in the other; with Compare on, no
  colour of the layer is one of Compare's.

Three are in the core (1, 2, 5) and four in the page (3, 4, 6, 7).

## Where they meet slice 8b

8b is on main (`1c82386f`) and this is mended by its hand-over note. The bar begins at X 0,
its end in the chuck, in all of it; the length is `views::size_of(project)[0]`. Slice 8c
builds beside this on 8b's functions: they are changed in place and keep their names, and
8c takes version 33.

| Slice | 8b's files |
|---|---|
| 1 | `build/lathe/standing.rs` 97-107 and `lathe/on_the_bar.rs` 85 read `in_chuck` themselves; `axis/near_an_end.rs` asks whether the far end is held. The others have the length from `size_of` or the walls from `Places`, and need nothing |
| 2 | The words "from the bar's end in the chuck": `build/driven.rs`, `build/driven/stems.rs`, `build/lathe.rs`, `build/part_off.rs`, `timeline/cut_through.rs`; `jaws` of `turnedOutline` (`inlay-wasm/src/turned.rs`). Places along the bar with the length and X 0 of the stock: `build/lathe/limits.rs`, `around/mod.rs::uncut`, `between/round_maps.rs`, `timeline/lying.rs`. `lathe` and `part_off` steps save no X along the bar: `from` and `to` count from the part's low end |
| 3 | `model/axisView.ts`, `model/turningPanel.ts` and `components/TurningPictures.tsx` (the picture from `bar.jaws`), `model/roundBar.ts` and `components/roundStock.ts` (the bar cut at 0 and `length`), `components/TurningFields.tsx` |
| 4 | What its commands say of places along the bar |
| 5 | None |
| 6 | `components/axisScene.ts`, `components/roundStock.ts` |
| 7 | `Viewer3D.tsx`: its switches (Tool, Compare with the part) and its legend |

What the layer shows is for a bit that mills. A lathe profile's own limits (how near a mill
comes to either end, `axis/near_an_end.rs`) are read before slice 7, and the layer must not
say that a part fits where that step then refuses it.
