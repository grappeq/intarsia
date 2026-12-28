# A bar on the 4th axis with no height measured: the plan

Plan of 2026-12-25 · 4 of 6 done

- [x] W023 A file takes the tool over the bar only at its height of travel (was slice 1) · 2026-12-25 · 1783a7ba
- [x] W024 A bar is cut with no height of the axis typed (was slice 2) · 2026-12-26 · bf1905e8
- [x] W025 The page, an agent's texts and the docs say so (was slice 3) · 2026-12-26 · 4499602a
- [x] W026 A try file for the new order of the moves (was slice 4) · dropped
- [ ] W027 The wording of the 4th axis's settings card and of the Soft Limits line, from their mockup · waits for the owner
- [ ] W028 A try at the machine: the Soft Limits stop, the new order, what stands behind the module · waits for the owner

See "As built". Designed 2026-12-25. This is open point 33 of
`setups-plan.md` ("Open, for the owner"),
which the owner decided against the number on 2026-12-25: "we should start work on
eliminating requirement for this number."

The number is `machine.axis.axisBelowTop`: how far the 4th axis lies below the flat
bottom of the collet with Z fully up. It has no default, it is hard to measure, and
today no step is cut on the axis until it is typed.

## Decided by the owner on 2026-12-25

1. **The file's order is changed** as "The file's order" below has it: after a change the
   height of travel is named behind the module, before the tool comes forward. The owner
   holds that a tool on its way back has been cutting and is short enough: it goes back
   at the height of travel it cut at, and is lifted behind the module.
2. **The number goes altogether**, the row in the settings with it: not kept as optional.
   Checks 2 and 3 are then the machine's limit alone. Where "The number afterwards"
   below says "proposed", this stands in its place: the key `axis.axisBelowTop` is still
   read from a file that has it, and is not written.
3. **Check 6 is dropped**, the bar and the jaws against the bed (`axis/over_bed.rs`),
   put to the owner beside a picture: it is off today unless both heights are typed, and
   no new number is wanted for it. Nothing then warns of jaws that would reach the bed:
   the operator sees it setting the jaws and turning the bar by hand. The warning for a
   bar wider than `widestBar` stays. Slice 2 removes the check with the number.

## What the number does today

It sets no depth. Z0 of a file is the axis, put there by the Controller's Z probe on the
module, and the machine measures each tool. `docs/4th-axis-sizes.md` and the settings
card say "it sets every depth": that is wrong today, whatever is decided here.

It is read in five checks. A bit's stick-out, how far it stands out of the collet, is
not known to the app: each file says the range it must lie in, and the operator seats it.

| | The check, and where | What it guards against | From the tool's length and a Z the file names? |
|---|---|---|---|
| 1 | The gate: no step with the number missing (`axis/refused.rs`, `axis/places.rs`) | Nothing itself: it keeps 2 to 5 from being skipped | Goes once 2 to 5 are answered |
| 2 | The most a bit may stick out for the machine to lift its tip to the file's highest Z (`stick_out.rs`, `Cap::Room`) | A Z past the top of the machine's travel. No crash by itself: the machine's limit stops the run | No: the app does not know the stick-out, the machine does. The machine's Z limit answers it, at the first Z the file names with that tool |
| 3 | The least a bit must stick out for its tip to reach the file's lowest Z with Z fully down (`stick_out.rs`, `Why::Reach`) | A Z past the bottom of travel. No crash: the limit stops the run, part-way through a cut | The same: the machine's limit, as on the bed while `holderAboveBed` is not typed |
| 4 | The most a bit may stick out to pass over the bar where it goes across at the machine's top, to the back and out from it (`stick_out/on_axis.rs`, `Cap::Change`) | **The tool into the bar** on the way out after a change, and on the way back | **No, as the file is ordered today.** These two moves are at the machine's height, not at a Z the file names, and on the way out no Z has been named yet with the new tool: the limit has had nothing to stop |
| 5 | The housing over a chuck or a tailstock on those same two moves (`axis/at_the_top.rs`) | **The housing into the jaws or the tailstock** | **No, as the file is ordered today**, for the same reason. On every other move the housing's height follows from the Z named and the least stick-out said (`OnAxis::keep_off`), with no number |
| 6 | The bar or a chuck against the bed as it turns, with `machine.holderAboveBed` (`axis/over_bed.rs`) | **The bar or the jaws into the bed** | No: it is how high the axis stands over the bed, which no tool's length says. Asked only where both numbers are typed, so for most machines it is off today |

So the owner's reasoning holds for 2 and 3, and for every move at a Z the file names. It
does not reach 4 and 5: there the number is the only guard today, and reasoning alone
does not take its place. What does is below.

Since 2026-12-26 the machine has no `holderAboveBed` either, on the bed or on the axis.

## The moves at the machine's height, and what guards each

| The move | Today | With the number gone |
|---|---|---|
| The lift before the way back, `G53 G0 Z-3.000`, over the bar | Up from the last Z named, or down by at most 3 mm where the tool is long | See "The file's order" |
| The way back, `G53 G0 Y<backY>`, over the bar | At the machine's top. Checks 4 and 5 | See "The file's order" |
| The change itself, `M6` | The firmware's: at the machine's top, behind the module, as the first try showed | The same. Nothing of the bar or the chucks is behind the module. The operator's two lines before a run stay |
| After a change: along the back in X | At the machine's top, behind the module | The same |
| After a change: out in Y, over the bar | At the machine's top, **before any Z is named**. Checks 4 and 5 | See "The file's order" |
| `G28` at the end | From the back: up, then across behind the module | The same |
| The start of a job, a homing, a reset | The firmware's, from wherever the spindle stands. The operator's line: the spindle at the back first | The same: the operator |
| The first `M6` of a file | The tool that is in is not known. The operator's line | The same: the operator |

## The file's order: over the bar only at a height the file names

Proposed, and the first choice put to the owner.

- **After a change**, behind the module: along the back in X as today, then **`G0 Z` to
  the height of travel, still at the back**, then out in Y at that height, then on.
- **Before a change and at the end**: at the height of travel, straight back in Y at that
  height, and only behind the module `G53 G0 Z-3.000`, then `M6` or `G28`.
- The two moves over the bar are then moves like every other: the tip is the height of
  travel over the axis by the machine's own measuring, so it clears the circle the bar
  sweeps by the safe height (check 4 is true by how the file is built), and the housing
  is asked by the least stick-out as on every move (check 5 becomes `keep_off`, with no
  number). The X of each is where the file has just cut or cuts next, so the housing was
  asked there at that height already: nothing new is refused.
- **A bit that sticks out too far to be lifted to the height of travel** is met by the
  machine's Z limit at that first `G0 Z`, behind the module, before it comes out.
- What is new at the machine: after a change the tool goes **down** to the height of
  travel behind the module, where today it stays at the top. With a thin bar that is
  low. What stands behind the module at that height is the try's to show.

If the order stays as it is, nothing of the app holds a bit that sticks out too far off
the bar on the way out after a change, nor the housing off a chuck there: the operator
alone. The owner holds that it is no real case. The design does not show it safe.

## What the machine's Z limit does

Read on 2026-12-25 by a helper in the community firmware at the tag `2.3.1c` (commit
`c72dba5`) and the Controller at `v2.3.0` (`8dc7f14`), the owner's versions. **Read, not
tried.** The owner's word was that a tool too long trips the limit; the reading says
more than one thing can happen:

- **The limit by reckoning ("soft limit") is switched off for the Air as shipped**:
  `config2.default` has `soft_endstop.enable false`, and the Controller's setting "Soft
  Limits" is off by default. The machine's own `config.txt` or `M211 S1` switches it on.
- **Switched on, it stops the machine before the move**, for a line of Z alone
  (`Robot::append_milestone`): `ERROR: Soft Endstop Z was exceeded`, a halt, no motion.
  It is reckoned after the tool's measured length and the work origin, so a longer tool
  meets it sooner, and a `G53` line is asked too. The top is machine Z -1, the bottom
  -121. Only with `soft_endstop.halt` true, which is the code's default: set false, the
  move is dropped and **the job goes on**, at the wrong height.
- **Switched off, what is left is the switch at the top of Z** (`gamma_limit_enable
  true`): the tool is driven up until the switch stops the machine. That it does is
  inferred from the config, not read to the end. At the bottom no switch was found: what
  a Z below the travel does there is not known.
- Nothing bounds a measured tool's length, and the Controller checks no Z before a run.
- After `M6` on the Air the spindle is at machine Z -3 over where it stood before, as
  the plan had it.

So "the machine's limit stops it" is sure only with the soft limit switched on and
halting. The line before a run says to switch it on, and the try shows which the
owner's machine does. With the file's order changed, either stop is behind the module.

## The number afterwards

Written before the owner decided: "Decided by the owner on 2026-12-25" stands in its place.

Proposed, and the second choice: **kept, and optional**, as "Collet over the bed" is for
the bed today ("Until it is set, files are not checked against the travel in Z").

- Not typed: steps are cut. Checks 2, 3 and 6 are not asked, and the machine's limit
  stands for 2 and 3. One line more before a run says so.
- Typed: checks 2 and 3 say before the run how far a bit may stick out, and 6 holds the
  bar and the chucks against the bed where `holderAboveBed` is typed too.
- Checks 1, 4 and 5 are gone either way, by the file's order.

The other way, the field gone altogether: check 6 then goes too, or reads a new number,
how high the axis stands over the bed. A check against a crash is not dropped for
tidiness, so that way needs the new number, and with it a change of the screen and of
the stored form.

Since 2026-12-26 the field is gone altogether, and `travelZ` with it, with no new number.

**The stored form.** Kept optional, nothing changes: the key `axis.axisBelowTop` stays,
in the project file and in the machine the page keeps, and no version number is needed.
Gone, the reader would still take a file that has the key and write it back without, and
a new number for check 6 would be a new optional key: ask the orchestrating session then.

**What is said.** The settings card: the row stays, with "optional" in the place of
"measure it", and says what it is for. The refusal `AXIS_BELOW_TOP` goes, and the page's
question for its line (`axisProbe.ts`). An agent's texts (`web/src/agent/machine.ts`,
`axis.ts`, `mcp/src/commands.json`, `mcp.js`), `docs/4th-axis-sizes.md` (the line "It
sets every depth", and "What happens while a number is missing"), `docs/guide.md`,
`docs/formats.md`, and in `setups-plan.md` the tries' step 7 and row 4, which become
optional. The lock stayed shut in this plan; it was taken out on 2026-12-27.

## What the owner's try must show

**No try in air of the new order is needed, by the owner's word of 2026-12-26.** Soft Limits
is on in their Controller (their word of that day). What follows was written before: none of
it has been seen on the machine.

In air, the module on, no bar, a hand on the stop:

1. **The limit stops the machine.** A bit seated to stick out far, and a file that names
   a Z it cannot be lifted to, behind the module: the machine stops with an alarm and
   has not moved. The same with a Z below the bottom of travel.
2. **The new order.** A change of tool, then down to the height of travel of a thin bar
   behind the module, out, back and the end: nothing of the module is met, the housing
   least of all, and the way back is straight.
3. Whether "Soft Limits" is on in the Controller, and try 1 both ways: on, an alarm and
   no move; off, what the machine does at the top and at the bottom of Z.

Until 1 is seen, "the machine's limit stops it" is read, not tried, and the lock was the
guard, until it was taken out on 2026-12-27.

## The slices

Written before the owner decided: "Decided by the owner on 2026-12-25" stands in its place.

1. **The file's order** (core, `builder-core`). The post writes the order above; the
   reader holds it and gives the two moves over the bar as moves at the height of
   travel; `AtTop`, `too_near_at_top` and `Cap::Change` go. Tests: the order is refused
   any other way; a housing over a chuck too low on the way back is refused by the
   stick-out; files on the bed byte for byte. **It is in the files of the session at
   work on the turning cut** (`gcode.rs`, `gcode/back.rs`, `post/carvera.rs`,
   `post/back.rs`) **and touches `axis/reach.rs`**: it waits for those to be on main.
2. **The number optional** (core, `builder-core`), after 1 and never before it: the gate
   goes, `Places::top` is asked only where typed, the line before a run. Tests: a bar is
   built with no number; with it the stick-out's range is as today; a move that would
   bring the housing over a chuck is still refused.
3. **The page, an agent's texts and the docs** (`builder`), after 2.
4. **The try file**, by the session that makes the try files.

## As built

Where it differs from the plan above:

- A move over the bar is a record of its own, `Crossing { x, z, tool, line }`, not a segment. It
  is asked over the axis by the walls and by the housing's keep-off (`axis/crossings.rs`).
- The tip crosses the bar clear by the safe height.
- Before the first tool of a file, and with a tool that has moved nowhere, the old order holds:
  lifted, then taken back.
- The line before a run that says to switch **Soft Limits** on in the Controller stands right
  after the one of the Z probe, in the file's header and on the page. The guide says it too.
- The 4th axis's lock has since been opened for cuts at locked angles, so files with the new
  order are given out with no try in air, where the plan counted on the lock; the owner has
  since said that none is needed. The lock was taken out altogether on 2026-12-27.

## Left open, as the roadmap had it on 2026-12-27

- **A bar on the 4th axis with no height measured, what is left.** Built 2026-12-26
  ([design/axis-height-plan.md](axis-height-plan.md)): no height of the axis is
  typed or checked.
  - The owner has not answered the mockup of the 4th axis's settings card and of the line
    before a run about Soft Limits: the wording is theirs to change.
  - That line says the machine "then stops before a height it cannot reach": read in the
    firmware's code, not tried.
  - Soft Limits is on in the owner's Controller (the owner, 2026-12-26). Not tried on the
    machine: that the limit stops a bit too long or too short, the new order of the moves,
    and what stands behind the module at the height of travel. No try in air of the new
    order is needed, by the owner's word of 2026-12-26.
