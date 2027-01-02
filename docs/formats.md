# File formats

The app writes two kinds of file of its own, both JSON. It reads SVG and DXF drawings.

Lengths are millimetres, angles are degrees, feeds are mm/min.

The definitions in code are `crates/inlay-core/src/tools.rs` and `project.rs`. The project format
is at version 36 and the tool library format at version 4. They may still change until the
first release; from then on the compatibility rule below applies.

## Common envelope

Every file is a JSON object that starts with three fields:

```json
{
  "app": "wooden-inlays",
  "kind": "project",
  "formatVersion": 1
}
```

| Field | Meaning |
|---|---|
| `app` | Always `wooden-inlays`. Anything else is rejected with the message "This is not an Intarsia file." The marker keeps its old name so that old files are still read. |
| `kind` | `project` or `tool-library`. |
| `formatVersion` | Whole number, starting at 1. Each kind has its own counter. |

Version 1 of both kinds is frozen: `tests/fixtures/project-v1.json` and
`tool-library-v1.json` in `crates/inlay-core` are files written by the app, and the tests
require every later version of the app to read them back unchanged.
`project-v1-early.json` is a project written before the later fields existed, and
`tool-library-v1-full.json` a version 1 tool library that uses every field version 1
came to hold. `tool-library-v2.json` and `tool-library-v2-full.json` are the same as
version 2 writes them, the second with a material's `rampAngle`; `tool-library-v3.json`
and `tool-library-v3-full.json` as version 3 does, the second with two runs in a row's log;
`tool-library-v4.json` and `tool-library-v4-full.json` as version 4 does, the second with a
thread mill that gives its rows of teeth, the flat on its tooth and its neck.

### Compatibility rule

A file written by any released version of the app opens in every later version.

- Adding a field that has a default does not change `formatVersion`. Old files simply lack
  the field and get the default.
- A field whose loss would lose what the file holds raises `formatVersion` all the same,
  though it has a default: an older app would read the file without it and write it back
  without it. Open lines, models, and a model's shapes with steps tied to them were added so.
- Any other change (renaming, removing, changing meaning or units) raises `formatVersion`
  and adds a migration that rewrites the old JSON into the new shape. Loading runs every
  migration between the file's version and the current one, in order.
- A file with a higher `formatVersion` than the app knows is refused with a message saying
  it comes from a newer version. The app never guesses.
- The test suite keeps one fixture file per released version
  (`crates/inlay-core/tests/fixtures/`), and every one of them must keep loading.
- Projects kept in browser storage are stored as this same file text, so they go through
  the same migrations. So is the tool list. On a server ([api.md](api.md)) both are kept as
  the same file text: `tools.json`, and one file per project.

## Tool library (`kind: "tool-library"`)

Exported from the Tools page as `tools.inlay-tools.json`. It holds the tools and the
materials, toolpath profiles and groups they refer to. It is the owner's own list, so it
also holds where each tool was bought, what it cost and what was logged about it.

```json
{
  "app": "wooden-inlays",
  "kind": "tool-library",
  "formatVersion": 4,
  "materials": [
    { "key": "aluminum", "rampAngle": 2.0, "cam": { "id": "{71a0…}", "name": "Aluminum" } },
    { "key": "oak", "label": "Oak, quarter-sawn" }
  ],
  "profiles": [
    { "key": "face_finish", "label": "Face finish", "note": "One shallow pass at a small stepover." }
  ],
  "groups": [
    { "path": "End mills", "ids": { "cam": "{f0ec…}" } }
  ],
  "tools": [
    {
      "id": "0a6c…",
      "name": "Ø6×18 3F",
      "kind": "flat_end",
      "diameter": 6.0,
      "fluteLength": 18.0,
      "shankDiameter": 6.0,
      "length": 50.0,
      "flutes": 3,
      "cutting": [
        { "material": "hardwood", "rpm": 12000, "feed": 2000.0, "plunge": 180.0, "stepover": 2.4, "stepoverUnit": "percent", "stepdown": 1.75 },
        { "material": "hardwood", "profile": "face_finish", "rpm": 12000, "feed": 700.0, "plunge": 180.0, "stepover": 1.0, "stepdown": 0.2 }
      ]
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `materials` | The materials cutting settings can be given for, in the order they are shown. May be missing. |
| `profiles` | The toolpath profiles a cutting row can belong to. May be missing. |
| `groups` | Groups whose ids in the Makera apps are pinned. May be missing. |
| `tools` | The tools. |

A file is refused when a tool refers to a material or a profile the file does not hold.
`hardwood` and `softwood` are always known and need no entry under `materials`.

A file written before the fields below marked "later" existed lacks them and reads the same
as ever; a tool that uses none of them is written exactly as it was then, but for its
`formatVersion`.

**Version 2** lets a material say its `rampAngle`. Nothing in a version 1 file changes on
reading, and it is written back as version 2. The version is raised so that an older app,
which would read the library without its ramp angles and write it back so, refuses it
instead.

**Version 3** lets a log entry hold a run: its `minutes` and its
`run` (see the log entry below). Nothing in a version 2 file changes on reading, and it is
written back as version 3. The version is raised for the same reason: an older app would
read the log without them and write it back so. A library without a run is written as
before, but for its `formatVersion`.

**Version 4** is the current one. It lets a thread mill say its `teethRows`, its `tipFlat` and
its `neckDiameter` (see the tool below). Nothing in a version 3 file changes on reading, and it
is written back as version 4. The version is raised for the same reason: an older app would read
the tool without them and write it back so. A tool that gives none of them is written as before,
but for its `formatVersion`; a missing field is never written as a default.

### Tool

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Unique within the list. Steps refer to tools by it. Not shown to the user. |
| `name` | yes | Not empty. |
| `kind` | yes | `flat_end`, `v_bit`, `corner_round` (a corner-rounding, or fillet, bit), `drill` or `ball_end`: the kinds the app's operations cut with. A contour cuts with a flat end mill, a ball end mill or a V-bit; no other operation takes a ball end mill (see the contour's `task` below). `thread_mill`: a thread step cuts with it, and nothing else does (see the thread's `task` below). |
| `diameter` | yes | Cutting diameter. For a V-bit, the diameter at the top of the cone; for a corner-rounding bit, that of its body. A ball end mill is a ball as wide as this, and has no other measure of its shape. Greater than 0. |
| `tipDiameter` | no | V-bit: diameter of the flat at the tip; missing or 0 means a perfect point; must be smaller than `diameter`. Corner-rounding bit: diameter across the tip, below the rounded edge; missing means 0. Other kinds: kept for the Makera apps, which store a value here. |
| `cornerRadius` | corner-rounding bit | Radius of the rounded edge the bit cuts. Greater than 0. `tipDiameter` plus twice this must not exceed `diameter`. |
| `tipAngle` | V-bit and drill | Included angle between the two cutting edges, or of the drill point, between 0 and 180. Of a thread mill, the angle of its teeth: a thread step refuses one that is more than 0 and not 60; missing or 0 is taken as 60. On other kinds, a ball end mill's among them, it means nothing to this app and is kept for the Makera apps, which store 60 on end mills. |
| `fluteLength` | no | Length of the cutting edges along the axis: the deepest the tool can cut. Missing means unknown. |
| `shoulderLength` | no, later | From the tip to where the body widens to the shank. At least `fluteLength`. Missing means it is the flute length. |
| `shankDiameter` | yes | Greater than 0. |
| `length` | no | Overall length. Missing means unknown. |
| `flutes` | no | Number of cutting edges. |
| `threadDiameter`, `pitch`, `drillDiameter` | no, later | Thread mill: the thread's diameter, its pitch, and the hole drilled before threading. The last two are smaller than the first. |
| `teethRows`, `tipFlat`, `neckDiameter` | no, later | Thread mill: the rows of teeth (a whole number, at least 1; missing means 1, a single-form cutter), the width of the flat on a tooth's tip (0 or more, and where the tool has a `pitch`, at most an eighth of it), and the width of the neck above the teeth (greater than 0 and smaller than `diameter`), which a thread step checks against the hole (see the thread task). Missing means not given. |
| `studioUnknown1` | no, later | A value Makera Studio stores and does not show. Kept as it was. |
| `group` | no, later | Where the tool is filed, with `/` between nested groups. |
| `number` | no, later | The tool number other CAM programs list it under. |
| `coating`, `style` | no, later | The coating, and a word or two that sets the tool apart from others of its size. |
| `note` | no, later | One line about the whole tool. |
| `description` | no, later | Longer remarks, of any number of lines. |
| `recommendedFor` | no, later | Keys of the materials the tool suits. Each once. |
| `apps` | no, later | The Makera libraries the tool goes into: `cam`, `studio`, both or none. Missing means both. |
| `fusionType` | no, later | `chamfer_mill` or `radius_mill`: the Fusion 360 tool type of a V-bit, when it was chosen by hand. |
| `ids` | no, later | `{ "cam": …, "studio": … }`: the tool's pinned ids in the Makera apps. |
| `source` | no, later | Where the tool came from: `url`, `invoice`, `sizeNote`, each optional. |
| `inventory` | no, later | `quantity` on hand, `price` per piece with its `currency` (three capital letters; the two come together), `purchased` (a date), and `log`: cutters that broke or wore out, each with a `date`, a `kind` (`broken` or `worn`) and optionally a `material` and a `note`. |
| `verify` | no, later | Things still to check, each a `field` (once per tool) and an optional `note`. |
| `cutting` | no | List of cutting rows, at most one per material and profile. |

Dates are written `YYYY-MM-DD` and must exist in the calendar.

### Cutting row

A tool has at most one **plain** row per material: values safe for any toolpath, a
full-width slot included. It can have one more row per material for each toolpath profile.

| Field | Meaning |
|---|---|
| `material` | The key of a material: `hardwood`, `softwood`, or one under `materials`. |
| `profile` | Later. The key of a profile under `profiles`. Missing for the plain row. |
| `rpm` | Spindle speed, whole number greater than 0. |
| `feed` | Feed rate while cutting sideways, mm/min. |
| `plunge` | Feed rate while cutting straight down, mm/min. |
| `stepover` | Sideways distance between passes, mm. Not larger than `diameter`. For a V-bit it spaces the passes over a flat floor, and the app uses less when this would leave ridges over 0.1 mm. |
| `stepoverUnit` | Later. `mm` or `percent`: the unit the stepover was entered in and is shown in. The value in `stepover` is mm either way. Missing means `mm`. |
| `stepdown` | Depth per pass, mm. |
| `passes` | Thread mill: passes in the radius to cut the thread, which a thread step takes where it gives none of its own. |
| `log` | Later. What happened when the row was used, in the order written: see below. |
| `ids`, `camFlag`, `camExtra`, `modified` | Later. What the Makera apps store with the setting. Kept as they were. |

A **log entry** has a `date`, a `text`, optionally an `outcome` (`ok`, `provisional` for
"worked, still to confirm", or `failed`), and `at`: the row's numbers for that cut (`rpm`,
`feed`, `plunge`, `stepover`, `stepoverUnit`, `stepdown`, `passes`). An entry counts for the
row only while `at` equals the row's present numbers; the newest such entry (of one date,
the one written last) is the row's current result. Change the row's numbers and it is
untested again.

Version 3 on, an entry can be a **run**: a step's files run on the machine, logged with
each row that cut in them. It then has two more fields:

| Field | Meaning |
|---|---|
| `minutes` | How long the row ran, in minutes: more than 0 and at most 10000. The simulated running time of the row's tool in the files, moves between cuts included, or the time the user gave. Kept to a tenth, and never under a tenth, when the app logs it. May be on any entry. |
| `run` | Where the run came from: `project`, the project's name, `step`, the step's name, and `files`, the names of the files that ran (at least one, none empty). Names, not ids, as they were when it was logged: they are read by people. |

A run's `at` is the numbers the step really cut at: the row's, with the numbers the step
changes for itself worked in. A run at changed numbers is history, like any entry at other
numbers. A run may have an empty `text`, when the user had nothing to say; any other entry
needs one. An entry without the two fields is written exactly as before.

### Material

| Field | Meaning |
|---|---|
| `key` | How tools and steps refer to it. Unique. Never changes. |
| `label` | What it is called. Missing: its name in Makera CAM or Makera Studio is shown, else the key. |
| `feedsAs` | The key of the material whose suggested feeds and speeds this one takes, for a material the feeds model does not know by its own key. It changes nothing else. May be missing: no suggestions then. |
| `rampAngle` | Version 2 on. How steeply an end mill goes down into it, in degrees from level, 0 to 45. Only what the user set is held here. A material the app knows by its key has a built-in angle where it has none (softwood, hardwood, epoxy_tooling and plastic 5; bakelite 4; pcb, carbon_fiber and synthetic_stone 3; aluminum, brass and copper 2; titanium 1), which is never written, so that the table can change. A project that cuts the material keeps a copy (its `rampAngles`). The material's presets in a Fusion 360 library ramp at it, else at the built-in angle, else at 2. May be missing, and is not written then: a project made with the built-in angles uses those, an older project and a material of the user's own with none use the project's own ramp angle. Hardwood and softwood are given one by an entry of their own. |
| `cam` | Its record in Makera CAM: `id`, `name`. |
| `studio` | Its records in Makera Studio, which splits some materials into several: each `id`, `categoryId`, `name`, and optionally `builtin` and `modified`. |

A material added in the app has a `key` made from its name and no record in either Makera
app.

### Profile

A kind of toolpath a tool can keep a second row for, such as a finishing pass on a faced
surface.

| Field | Meaning |
|---|---|
| `key` | 1 to 40 lowercase letters, digits or `_`. Unique. Never changes. |
| `label` | What is shown. Unique, ignoring case. |
| `note` | Optional. |
| `level` | Optional: `gentle`, `slot_safe`, `standard`, `firm` or `aggressive`. Where the tooling library's suggestions for the profile's rows start. Not used by this app. |
| `ramping`, `lubricated`, `slot` | Optional, default false. Further hints for those suggestions. Not used by this app. |
| `adaptive` | Optional. The rows are for adaptive clearing: a light sideways cut taken deep, which breaks the tool when run as a full-width slot. Missing means true for the key `adaptive` and false for any other. This app has no adaptive toolpath and refuses to cut with such a row. |

### Importing a tool file

A tool with the same name as one already in the list replaces it and keeps the existing id;
other tools are added. Materials, profiles and groups are merged the same way, by key or
path.

## Project (`kind: "project"`)

Exported from the header as `<project name>.inlay.json`.

```json
{
  "app": "wooden-inlays",
  "kind": "project",
  "formatVersion": 18,
  "project": {
    "id": "5f0e…",
    "name": "Coaster",
    "design": { "…": "see below" },
    "steps": [],
    "tools": [],
    "base": { "thickness": 18.0, "material": "hardwood" }
  }
}
```

**Version 36** is the current one. A step may cut an outside thread on a round peg of a part while
the bar turns (`task.type` `bar_thread`, below). Nothing in an older file changes: it has no such
step. The version is raised so that an older app says the file is from a newer version, in place of
a fault in it.

**Version 35.** A lathe profile has no `neck` any more: where something holds
the bar's far end it leaves a stem past the part there, by the rule of the part's low end, and a
parting off cuts that end where one is wanted (`end` of its `task`, below). As an older file is read
the `neck` of every `lathe` task is dropped, and nothing else changes: that of a `part_off` stays.
The version is raised so that an older app does not cut a neck of its default where none is said.

**Version 34.** A step may cut picked grooves of a part while the bar turns
(`task.type` `grooves`, below). Nothing in an older file changes: it has no such step. The version
is raised so that an older app says the file is from a newer version, in place of a fault in it.

**Version 33.** A lathe profile may be of picked faces alone (`faces` of its
`task`, below). Nothing in an older file changes: its profiles have none, and turn the part all
round. The version is raised so that an older app does not leave the faces out and turn the part
all round.

**Version 32.** A bar on the 4th axis is said by one length, the material
between the jaws: `design.width` is from the first chuck's jaws' tips, at X 0, to the second
chuck's jaws' tips, to the bar's end on the tailstock, or to its free end, and nothing says what
the jaws hold. `base.inChuck`, `base.inFarChuck` and `base.tailstock` went; `base.farEnd` and
`base.lengthNotSaid` came (see [How the stock is held](#how-the-stock-is-held)). A file with a bar
is migrated as it is read, so that every cut stays where it was on the bar:

- `design.width` loses what was in the chuck and in the second chuck.
- Everything that holds an X along the bar moves by what was in the first chuck: the outlines and
  holes of `design.regions`, those of `feature.areas`, and each model's `at`. A mirrored drawing's
  outlines move by what was in the second chuck, being counted from the far side.
- `lathe`, `part_off` and tabs hold lengths, or places along an outline: nothing changes.
- `inChuck` missing, `inFarChuck` missing on a bar in two chucks, or anything said that could not
  be, sets `lengthNotSaid`: the length is asked for, and no step cuts until it is typed.

A stock on the bed is left as it is.

**Version 31.** A step may turn the bar while it cuts: a lathe profile
(`task.type` `lathe`) or a parting off (`part_off`), see their `task` below. Nothing in an older
file changes. The version is raised so that an older app says the file is from a newer version
("This file was written by a newer version of the app (format 31; this version reads up to
30)."), in place of stopping on a type of step it does not know.

Version 30: a step may finish a part's slopes and curves with a ball end
mill (`task` `finish`). Nothing in an older file changes: it holds no such step. The version is
raised so that an older app says the file is from a newer one.

Version 29: what the 4th axis is taken as where its sizes are left out
is another: `axis.jaws` left out is now the Carvera Air's own jaws and no longer a chuck with
none, which is said as `"none"`; `jawsFace` is 39.4 and was 44; `tailstockDiameter` is 47 and was
70; and `axis.backY`, and on the axis `holderDiameter` and `holderHeight`, which had no default,
have one (all below). An older file keeps what it meant. No step on the axis was cut from it with
neither the jaws nor what the chuck sweeps typed, so where its `axis` says one of `jaws`,
`chuckDiameter` and `farChuckDiameter`, what it leaves out is written in as it was read: `jaws` as
`"none"`, `jawsFace` 44 and `tailstockDiameter` 70. It then builds as it did, and what it left out
that had no default is now taken as below, in place of a refusal. Every other older file cut
nothing on the axis, is left as it is and takes the defaults.

Version 28: the machine may say its chucks' jaws step by step
(`axis.jaws`, `jawsFrom`, `jawsTo`), and a bar on the 4th axis which face of them holds it and
what a caliper read across them (`base.heldOn`, `jawsChecked`; the latter is no longer kept, see
[How the stock is held](#how-the-stock-is-held)). Nothing in an older file
changes: it says no jaws, and is written back without them. The version is raised so that an
older app does not leave the jaws out and take the chuck as narrower than it is.

Version 27: a placed part may be of another size than in its file: it
then has a `scale` (see Model below). Nothing in an older file changes: none of its parts has
one. The version is raised so that an older app does not leave the scale out and cut the part
at the wrong size.

Version 26: a placed part may be turned by any angle: it then has a
`tilt` (see Model below). Nothing in an older file changes: none of its parts has one. The
version is raised so that an older app does not leave the tilt out and cut the part as it is
not.

Version 25: the stock may be a bar on the machine's 4th axis
(`base.held`, with `bar`, `inChuck`, `tailstock` and `inFarChuck`, as it was said until version 32), a turn may be to an angle there (`to`,
see the turn's `task` below), and the machine may say its 4th-axis module's sizes (`axis`).
Nothing in an older file changes: its stock is held on the bed, where none of these is
written. The version is raised so that an older app does not take a bar on the axis for a
stock on the bed.

Version 24: a turn by hand may be about `z`, and by 90 or 270
degrees as well as 180: the material stood on an edge or spun on the bed (see the turn's
`task` below). One turn may hold more than one move (`moves`), to any of the 24 ways the
material can lie; a turn of one move is written as before. Nothing in an older file changes.
The version is raised so that an older app says the file is from a newer version in place
of refusing its turns one by one.

Version 23: a part's shape may be one seen from the face of the
material first underneath, as the side after a turn over sees the part: `bottom:` before its
key and before the keys of the levels it keeps, its heights above the bottom the material
lies on with that face up (see the shape's `key` below). Nothing in an older file changes.
The version is raised so that an older app refuses such a shape in place of taking it for
one of the face first up.

Version 22: a step may cut locating holes (`task.type` `locate`),
and a turn may measure the files after it from one of them (its `origin`), see their `task`
below. Nothing in an older file changes. The version is raised so that an older app refuses
a file with a step it does not know.

Version 21: a step may turn the material over by hand
(`task.type` `turn`, see its `task` below). Nothing in an older file changes. The version is
raised so that an older app refuses a file with a step it does not know.

Version 20: a step may mill a screw thread in holes already there
(`task.type` `thread`, see its `task` below). Nothing in an older file changes. The version is
raised so that an older app refuses a file with a step it does not know.

Version 19: a pocket, a contour or a drilling that takes its numbers from
the part may have a start typed for a shape (`fromModel.starts`), and a pocket on a part's outline a
start and an end typed for each level it clears (`fromModel.levelCuts`); what each level was cut as
is kept in `fromModel.builtLevels`. What was left above the floors, one number for the whole step
(`fromModel.leave`), is said by those ends from now on: reading a version 18 file gives each shape
and level the step cut to a floor the part's end less `leave`, to the thousandth of a mm, where no end was
typed for it, and `leave` goes, so that the step cuts as it did. `leave` stays, and is honoured as it was, only in a pocket
on an outline with areas that have no `key` (from before version 10), whose ends cannot be kept by level.
A step that clears down to the part, and a chamfer, lose it. The version is raised so that an older app
refuses a file whose starts and levels it would cut as the part has them.

Version 18: a pocket that takes its numbers from the part, on a
part's outline, may clear down to the part (`fromModel.toModel`), level by level, in place
of its flat levels alone, with material left on the part, where the levels start and how
deep they go at the most: see "A step tied to the model" below. Nothing in an older file changes: every pocket in it clears
its flat levels, as one without `toModel` does. The version is raised so that an older app
refuses a file whose pocket it would cut as its flat levels, with no material left on the
part.

Version 17: a part's edge may be a bevel or a rounding along part
of its rim only: an `edge` with a stretch of its shape's outer ring (`along`), which a
chamfer cuts along that stretch and no further: see "A model's part" and "A step tied to
the model" below. Nothing in an older file changes: every edge in it goes all the way
round, as an edge without a stretch does. The version is raised so that an older app
refuses a file whose chamfer it would cut all the way round.

Version 16: a chamfer that takes its numbers from the part may
hold a plain edge of the part, sharp in the model (an `edge` with a `width` of 0 and
neither an angle nor a radius), and bevel it to the width typed for it (`fromModel.widths`)
or else to its own `width`: see "A step tied to the model" below. No other step cuts a
plain edge. An older file's chamfer holds none, as its build refused one; its pocket or
contour that takes its numbers from the part may, if it was written while a contour took
one. Such a step lets go of its plain edges as the file is read, with its entries for them
in `fromModel` (`depths`, `levels`, `widths`, `built`) and its tabs on them (`tabsAt`,
`tabsFree`), and cuts as it did. Nothing else changes. The version is raised so that an
older app refuses a file whose chamfer it would refuse.

Version 15: a chamfer that takes its numbers from the part may
have a bevel's width typed for an edge (`fromModel.widths`), and a drilling a depth typed
for a hole (`fromModel.depths`): see "A step tied to the model" below. An older file is
cut as it was: every bevel in it is as wide as the part has it, and every hole drilled to
the part's depth. Depths a drilling holds in an older file, which only a file edited by
hand or by an agent has and which the build then refused, are dropped when it is read, so
that its holes are drilled as the part has them and not to those depths. The version is
raised so that an older app refuses a file whose bevels and holes it would cut as the part
has them and not as typed.

Version 14: a pocket or a contour that takes its depths from the
part may have a depth typed for a shape (`fromModel.depths`), where the shape's cut ends in
place of where the part has it end. Nothing in an
older file changes: every shape in it is cut to the part's depth, as a shape without an
entry is. The version is raised so that an older app refuses a file whose shapes it would
cut to the part's depth and not the one typed.

Version 13: a tab placed (`tabsAt`) and a stretch kept free
(`tabsFree`) may be on a hole of a shape as well as on its outer outline: each says which
ring it is on with `ring`, 0 for the outer outline and left out of the file then, k for the
shape's k-th hole, counted from 1 in the order of its `holes`; its places are on that
ring's own points. Nothing in an older file changes: every place in it is on the outer
outline, as one without `ring` is. The version is raised so that an older app refuses a
file whose tabs on a hole it would put on the outer outline. A tab on a hole holds what is
in the hole (the waste of a cut outside, the island of a cut inside) to the shape round it.
Tabs are worked out on outer outlines only, as before: a stretch of a hole kept free
changes nothing. A `ring` the shape has no hole for is kept as it is, left out of the files
and said by the build, as a place past the end of an outline is; so is a place on a hole the
step does not cut, as one another of its shapes fills, said apart.

Version 12: a contour and a flat inlay may put tabs where they are
wanted on their shapes' outlines (`tabsAt`), or keep stretches of outline free of the tabs
worked out (`tabsFree`); `tabsBy` says which: `"spacing"`, the tabs worked out, which is
left out of the file, or `"hand"`, only those placed. Nothing in an older file changes: it is read as it is, and the version is
raised so that an older app refuses a file whose tabs it would put elsewhere, rather than
drop the places and cut without them.

`rest` of a pocket came without a new version: it is a field with a default, not written
when `false`, and an older app reads the file, ignores it and clears the whole pocket,
which takes the same material and only takes longer.

`helix` of a setup came without a new version, in the same way: not written when `false`,
and an older app reads the file, ignores it and goes down along its path, which cuts the
same pocket.

A place is an edge and a fraction, not a point in millimetres, so that it stays on the same
spot of the same edge when its shape is moved, scaled, stretched or turned: each of those
rewrites the points one by one and keeps their order. Mirroring reverses the order of a
ring's points, and the app rewrites the places of mirrored shapes. A file is refused only
where a place is not a number or is less than 0. A place on a shape the step no longer
cuts, or past the end of its outline, is kept as it is and left out of the files, and the
build says so in a warning.

Version 11: a facing says where its tool stops (`stop`,
`stopPast`). Nothing in an older file changes on reading: every facing in it stops on
the edge, the default. The version is raised so that an older app refuses a facing that
stops inside or past the edge, which it would cut on the edge, a radius beyond the area.

Version 10 gave each area an outline keeps a `key`, which says which
level of the part it is as a shape's `key` says which feature it is, and a tied pocket on an
outline may clear only some of its levels (`fromModel.levels`). Nothing in a version 9 file
changes on reading: its steps name no levels, and clear every level as they did. Its areas
are left without keys, as a key is a point in the axes of the model's file, which the
project file does not hold. The app gives them keys once it has read the part's STEP file
after opening the project: each area takes the key of the level the file has at the same
height with the same box, within 0.05 mm, and nothing else of the drawing changes. An area
that matches none, and every area of a part whose file is not at hand, stays without a key,
and no level of that outline can be picked until its shapes are worked out anew. The version is raised so that an older app
refuses a pocket on some levels, which it would take for one on all of them.

Version 9 let a setup ramp each file at the angle of the material
it cuts (`rampByMaterial`), from the project's `rampAngles`, which it does unless it says
otherwise. A version 8 file ramped everything at its setup's `rampAngle`: on reading, its
setup and every step's own setup are given `rampByMaterial` `false`, a setup the file left
out included, so that it cuts as it did. The version was raised so that an older app
refuses a file whose files ramp at angles it would not use.

A project may also say `rampDefaults` `true`: it was made with the built-in ramp angles in
force, and the page keeps in its `rampAngles` an angle for each material it cuts that has
one, the library's own or else the built-in one. Without it, as in every file written before,
a material the library gives no angle ramps at the setup's `rampAngle`, as it did. The core
cuts from `rampAngles` alone, and a built-in table that changes later changes no project
already made. The version stays 9: an older app reads such a file with the same angles.

Version 8 made a part's areas at flat heights no longer shapes of
their own: its outline keeps them (a `feature`'s `areas`), and a pocket on the outline
clears them all, with a ring of `fromModel.margin` mm round it, where `openEdges` was. A
version 7 file is changed on reading:

- each outline is given the areas of its part at flat heights that lie in it, cut to it,
  each `open` where the area was;
- in a tied pocket, each such area is replaced by the outline it lies in, named once, where
  the first of them stood; ways through and round holes stay; an area that no outline
  takes, of a part without one, stays. So a pocket that held only some of a part's levels
  is a pocket on the whole outline, and clears every level above the part; a second such
  pocket on the same part, after it, finds nothing left to cut there;
- such an area no step but a tied pocket names is taken out of the drawing; one a contour
  or another step names stays, with its other shapes;
- a tied pocket's `openEdges` `inside` becomes `margin` 0, and `outside` the most that its
  own open areas ran into the waste, at most 1000, or 0 where it held none open: a pocket
  that cut no ring is given none. A tied contour on an area open to the side is given its
  margin by the same rule; other steps are given none;
- what an area was cut as when the step was last made (`built`) is kept for its outline,
  from the highest start to the deepest end; entries for shapes no longer in the step go.

The version is raised so that an older app refuses a pocket on an outline, which it would
cut through the part.

Version 7 let the stock say where its files' work origin is
(`base.origin`). Nothing in a version 6 file changes on reading: its origin is the
bottom-left corner with Z0 on the top face, as it always was, and a version 6 file written
again differs only in its `formatVersion`. The version is raised so that an older app
refuses a file whose origin may be moved instead of cutting it measured from the wrong
point.

Version 6 let a drawing hold a model's shapes with their
heights (a region's `feature`), each part's on a layer of its own (a layer's `model`), and
let a pocket, contour, chamfer or drilling take its heights from the model (a task's
`fromModel`). Nothing in a version 5 file changes on reading, and a version 5 file written
again differs only in its `formatVersion`: the version was raised so that an older app
refuses a file with a step tied to the model instead of cutting the depth typed into it.

Version 5 let a drawing hold 3D models placed in the stock (`models`). Nothing in a
version 4 file changes on reading: the version was raised so that an older app refuses a
file that may hold a model instead of opening it without its part.

Version 4 let a region of the drawing be an open line (`open`). Nothing in a version 3
file changes on reading: the version was raised so that an older app refuses a file that
may hold lines instead of closing them into areas.

In version 2 every step said what it was cut in, under
its `material`. The stock is one piece, so version 3 says it once, under `base`, and a
step's `material` is left for the material of an inlay's plug or insert. A version 2 file is
read by giving the stock the `material` of its first pocket, contour, chamfer or facing
that does not start above the surface, or without one, of its first inlay.

In version 1 the list was `jobs`, and what a step does was kept under `inlay`, from when
the app made inlays only; everything else was as in version 2. A version 1 file is read
by renaming the two. Older files are written back as the current version, and a version of the app
from before a version refuses its files as written by a newer one.

| Field | Meaning |
|---|---|
| `id` | Identifies the project in browser storage. |
| `name` | Shown in the header; used for the export file name. |
| `design` | The imported drawing, or `null`. |
| `steps` | The inlays, the plain operations on the stock and the steps done by hand, in the order they are listed and done. The steps from one step done by hand to the next are cut by one file for the stock. |
| `tools` | Copies of every tool the steps refer to, in the tool format above. They let the project open correctly in a browser with a different tool list. While a tool with the same id exists in the user's list, the list's version is used and the copy is refreshed from it. A project file is made to be passed on, so a copy leaves out what belongs to the owner's own list: `description`, `source`, `inventory`, `verify`, `ids`, and each cutting row's `log`, `ids`, `camFlag`, `camExtra` and `modified`. So a run logged with a row (tool library version 3) never reaches a project file, which keeps its version. |
| `toolNumbers` | An object from tool id to the number the tool goes by in every file made from the project: each from 1 to 999, no two the same. A tool listed here stays among `tools` while no step uses it. A tool a file uses that has no number takes the lowest one free, from the machine's `firstTool`. May be missing: the tools of a file are then numbered from `firstTool` in the order the file uses them. |
| `profiles` | Copies of the profiles the steps' `rowProfiles` name, in the profile format above. May be missing. |
| `base` | The stock, the piece of material the pockets and other operations are cut into: `{ "thickness": 18.0, "material": "hardwood" }`. Default thickness 18. `material` is the key of what it is made of, which says which cutting rows of each tool are used wherever the stock is cut: `hardwood` (the default), `softwood`, or any other key the tools have rows for. Its outline is the design's page after scaling. Optional `color`: the colour of the stock in the app's pictures; without it the stock is shown in a colour that fits its material, as `#rrggbb`. Optional `origin`: the work origin, below. Optional `held`, `bar`, `farEnd`, `lengthNotSaid` and `heldOn`: how it is held, below. |

#### How the stock is held

Since version 25 the stock may be a bar on the machine's 4th axis in place of a board on the
bed: `{ "thickness": 20.0, "material": "hardwood", "held": "axis", "farEnd": "tailstock" }`.
The bar lies along X, the axis through the middle of its section, held at its low end by the first chuck.
The stock is the material between the jaws: the design's page's width, after scaling, is from the
first chuck's jaws' tips, at X 0, to the second chuck's jaws' tips, to the bar's end on the
tailstock, or to its free end. Nothing is said of what the jaws hold.

| Key | Meaning |
|---|---|
| `held` | `axis`: a bar on the 4th axis. Missing (or `bed`): on the bed, and not written. |
| `bar` | `round`: a round bar, its diameter the `thickness`, its page as deep. Missing (or `rectangular`): as deep as the page and as thick as `thickness`, and not written. |
| `farEnd` | What the bar's far end was set up on when its length was said: `tailstock` or `chuck` (a second one). Missing: it is free. Where the machine's `axis.farEnd` (below) has something else there now, the project is read and no step that cuts is built, also where the machine has a second chuck and the bar is not set up in it. |
| `lengthNotSaid` | `true`: how long the bar is has not been said, as of a board just put on the axis, and the page's width is the page's alone: the project is read and no step that cuts is built. Missing means `false`, said, and `false` is not written. |
| `heldOn` | Which face of the chucks' jaws holds the bar, both chucks alike, where the machine's `axis.jaws` are not `"none"`: `inner`, `outer` or `outermost`, the jaws reversed and the bar on a riser between two steps, `inner` the one nearest the jaw's short end, `outer` the next one out and `outermost` the one after that, which only a jaw of four steps has. Missing (or `tip`): the long end, the usual way in, and not written. A face the jaw does not have: the project is read and no step that cuts is built. |

The app marks a length `lengthNotSaid` again when something changes it that says no length (a
drawing replaced or scaled, the stock made larger), when a second chuck comes or goes, when a free end is put on the tailstock, and when a fit of the stock to the shapes would need it longer than it was said, or shortens it at a free far end.

A file of version 28 or later may also have `base.jawsChecked`, a tick on a caliper's readings that no step
waits on any more. It is read and dropped without a word, and is not written back; the format
number was not raised for it.

Refused as the file is read, in words: `bar`, `farEnd`, `lengthNotSaid` or `heldOn` on the
bed; another word in `farEnd` or `heldOn`; a bar longer than the module takes (the machine's `axis`, below; how wide the
bar is refuses nothing here, see `widestBar`); a round
bar whose page is not as deep as its diameter; a turn by hand on the axis, and a turn to an angle on the bed (see the turn's
`task`), a suppressed one too. A glue-up, a sawing off, an inlay and locating holes are read
on the axis, and refused, in words, where they are built.

#### Work origin

`base.origin` is the point every G-code file's coordinates are measured from:
`{ "x": "right", "y": "top", "z": "bed" }`.

| Key | Values |
|---|---|
| `x` | `left` (default), `middle` or `right` of the stock. |
| `y` | `bottom` (default), `middle` or `top` of the stock. |
| `z` | `top` (default): Z0 is the stock's top face. `bed`: Z0 is the bed under the stock, its bottom face, and every height in the file is greater by the stock's thickness. |

Each key may be missing and takes its default; a key at its default is not written, and
`origin` is not written at all when every key is. Other values are refused.

Each board takes the same point of its own: the stock, a plug blank (the larger board a
plug is cut out of, when it is), the board loose inserts or a backer plug are cut from.
"Top right" is the top-right corner of that board, and `bed` its bottom face, so `bed`
counts on the stock being as thick as the project says: a file with Z0 on the bed has
one more thing to do before it is run, to check that thickness. Where a file gives its
board's size only as one to use at least, or to trim to afterwards (a plug blank, the
board a plug is cut out of), or works it out from the shapes (the board loose inserts are
cut from), a point other than the bottom-left corner lies where that
board ends: the file then also asks for the board cut to exactly that size.

Only the file moves. Its X is less the point's X, its Y less its Y, and with `bed` its Z,
travel heights included, more by the thickness; I and J, which are from an arc's start,
stay as they are. The point is taken to the micrometre, and each point of the file is
rounded where it would be with the origin at the corner, so that the file reads back to
the very same moves. Everything else stays measured from the stock's bottom-left corner
and its top face: the drawing, the steps' numbers, depths in messages, the pictures and
toolpaths shown, and the simulation, which reads the file back into that frame. The file
has no `G10` or `G92`: the controller is zeroed on the point by hand, as always. The
header says where that point is, in a comment of its own after the program name and the
tool comments, such as `(Z0 = top of the stock, X0 Y0 = left bottom corner of the stock)`;
with the machine's holder known, a comment for each bit follows it (see Machine, below).
Z0 is `top of the stock` or `bed under the stock`; X0 Y0 is one of `left bottom corner`,
`middle of the bottom edge`, `right bottom corner`, `middle of the left edge`, `centre`,
`middle of the right edge`, `left top corner`, `middle of the top edge` and `right top
corner`, each followed by ` of the stock`; in a plug's or insert's file, which is cut on a board of its own, it says `board` where it says `stock`. With Z0 on the bed the build also says among
what to do before a run, once for a file and beside the note on the stock's thickness, to set
Z0 on the bed by hand or turn the automatic Z probe off, since the Carvera's probe sets Z0 on
the top of the stock. It is a thing to do, not a warning: a project meant to have Z0 on the
bed stays clean.
| `machine` | The machine the files are checked against, below. Default: the Carvera Air. The app overwrites it with the machine set in the browser whenever the project is open. |
| `setup` | Clearances and tabs, below, for steps that have none of their own: those written before each step had them. Default: the values in the table. |
| `rampAngles` | An object from a material's key to the angle an end mill ramps down into it at, in degrees from level, each 0 to 45: copies of the tool library's material `rampAngle`s, for the materials the project cuts, so that it is cut the same wherever it is opened. While the project is open, a copy is replaced by the library's angle only while the library has one for that material; where it has none, the project's copy stays, so a file opened elsewhere cuts as it did. Clearing a material's angle in the Materials view drops it from the open project, and the copy of a material the project no longer cuts is dropped. Used by a setup with `rampByMaterial`; a material it does not name ramps at the setup's `rampAngle`. With `rampDefaults`, a material without an angle of the user's has its built-in one here, and clearing the user's angle puts that back. May be missing, and is not written while empty. |
| `rampDefaults` | `true`: the built-in ramp angles are in force for this project, as above. New projects are made so. Missing means `false`, and `false` is not written. |
| `check` | How the stock is checked against the parts of the 3D models placed in it: `{ "smallest": 0.05 }`. `smallest` is the smallest difference between the stock and a part that is said, mm: material left on the part, or cut into it, less than this is not. 0.01 to 1; default 0.05. Not written while it is the default; an app older than it reads the file and passes it over. |

### Machine

| Field | Meaning |
|---|---|
| `name` | Used in messages. Not empty. Default `Carvera Air`. |
| `minRpm` | Lowest spindle speed the feeds model suggests. 1 or more. Default 5000. One above `maxRpm` is read as `maxRpm`. |
| `maxRpm` | Top spindle speed. A tool set to run faster is refused, and the feeds model runs woods and plastics at it. Default 13000. |
| `rapidRate` | Rapid speed in mm/min, for time estimates only. Default 2000. |
| `toolChangeSeconds` | Time one tool change takes, for time estimates only. 0 to 3600. Default 0, which leaves tool changes out of the estimate; not written when it is 0. |
| `travel` | `[x, y]`: how far the tool can move. Default `[300, 200]`. |
| `firstTool` | Number of the first tool in a file, 1 to 99. Default 1. |
| `holderDiameter` | The collet and what is round it, taken as a cylinder this wide: over 0 and at most 200. Until it is set, no stick-out is worked out from the stock on the bed. On the 4th axis it is then 16, as measured on one Carvera Air. Not written when unset. |
| `holderHeight` | That cylinder's height, over 0 and at most 500: how far the collet's flat bottom stands below the underside of the spindle's housing. Until it is set it is 20 on the 4th axis, as measured on one Carvera Air, and not known on the bed. On the bed it is used only with `spindleDiameter`. Not written when unset. |
| `spindleDiameter` | What is above the holder, the spindle's housing, taken as a cylinder this wide, twice the furthest its underside reaches sideways from the tool's middle: over 0 and at most 500. Needs `holderHeight`: a machine with it and without that is refused, "the spindle's diameter needs the holder's height, which says how far above the holder's underside the spindle begins". Used only where it is wider than the holder; otherwise the spindle is taken as wide as the holder, and only the holder counts. Not written when unset. |
| `spindleLeft`, `spindleRight` | How far the spindle's housing reaches from the tool's middle along X, seen from the front of the machine, mm: to the left, towards the first chuck, and to the right, towards the bar's far end. Each over 0 and at most 250, any other refused. Used on the 4th axis alone, below. Each missing is half of `spindleDiameter` where that is set, and otherwise the Carvera Air's housing as measured on one machine: 35 to the left and 45 to the right. Not written when unset. |
| `minGrip` | The least of a bit that must be inside the collet, over 0 and at most 100. Unset, a bit may stick out its whole length. Not written when unset. |
| `axis` | The sizes of the machine's 4th-axis module, below. Not written when unset. |

An older project or stored machine may hold `travelZ` or `holderAboveBed`, which nothing reads
any more: it opens, whatever they hold, and neither is written. No version number changed for
that.

`axis` holds the module's sizes, since version 25: `{ "jawsFace": 43.5, "backY": -25.0 }`.
Each may be missing, is then not written, and has its default: that of the Carvera Air's
module, as a machine with no `axis` has them all. Those of
`jawsFace`, `tailstockDiameter`, `jaws` and `backY` were measured on one Carvera Air and that of
`aSign` seen on it; the others
are not measured: they are the Controller's drawing and the maker's own limits.
A key that is none of these is passed over and not written: an older project or machine may have
`axisBelowTop`, which nothing reads any more. No version number changed for that.

| Field | Meaning |
|---|---|
| `jawsFace` | How far the face of the chuck's jaws stands from X0, the Controller's own point by the headstock, mm. Default 39.4, as measured on one Carvera Air. |
| `chuckDiameter` | How wide the circle is that the chuck sweeps as it turns, with its jaws set on the bar, mm. The jaws stand out past the chuck's body, so it is more than the body's width. Default 50, not measured: the width of the body alone. Where `jaws` is `"none"` no step that cuts is built on the axis until this is typed. With jaws it is what stands behind them. |
| `tailstockDiameter` | How wide the tailstock's body is, mm. Default 47, as measured on one Carvera Air. |
| `farEnd` | What the module has at the bar's far end, away from the headstock: `tailstock`, `chuck` (a second one like the first) or `none`. Missing: a tailstock. |
| `farChuckDiameter` | How wide the second chuck sweeps, as `chuckDiameter` is of the first, mm. Used only with `farEnd` `chuck`. It has no default of its own: missing, it is taken as the first's, typed or default, and is not measured. Where `jaws` is `"none"` no step that cuts is built on a bar in a second chuck until this is typed. |
| `jaws` | The jaws of the chuck, and of a second one alike, as a staircase: `{ "steps": [{ "wide": 6.0, "out": 20.0 }, { "wide": 7.0, "out": 12.0 }, { "wide": 9.0, "out": 5.0 }], "thick": 10.0 }`. Two to four steps, told from the jaw's long end, the end that stands furthest out of the chuck's face: `wide` along the jaw, which is towards the axis as it is mounted, `out` how far the step stands out of the chuck's face, less for each than for the one before; and `thick`, across the jaw. All mm. Missing (or `null`): three steps, 9.2 wide and 13.4 out, 8.4 and 8.5, 8.9 and 3.3, and 10 thick, as measured on one Carvera Air. `"none"`: the chucks have no such jaws, and each is one cylinder as wide as it sweeps, which is then to be typed. |
| `jawsFrom`, `jawsTo` | The nearest and the furthest a jaw's inner end comes to the axis, whichever way in it is, mm. The inner end is the long one the usual way in and the short one reversed, so the two give what each face can hold. A bar outside that is warned of and cut. No default: with one missing that side is not asked. |
| `longestBar` | The longest bar the module takes, mm. Default 200, not measured. |
| `widestBar` | The widest circle a bar may sweep as it turns, mm: a round bar's diameter, a rectangular bar's diagonal. Default 92, the maker's, who does not say what it bounds. A bar that sweeps more is read and cut: each step that cuts warns of it, a joined file once, in words that say the swing and the limit and that one goes on at one's own measure. |
| `clearance` | How much is kept between the tool, its holder or the spindle and the chuck, the tailstock or the second chuck, mm. Default 2, a choice and not measured. |
| `aSign` | The sign of the A that brings the back face up: `1` where that is `A90`, `-1` where it is `A-90`. Default 1, seen on one Carvera Air. |
| `turnRate` | How fast A turns, degrees a minute. Default 1800, not measured. |
| `backY` | Where the back is: the machine's own Y behind the module, as the Controller shows it, mm, -1000 to 0. A file takes the tool straight there before each change of tool and at its end. Default -21, as measured on one Carvera Air. |

Each length but `backY` is over 0 and at most 1000, `jawsFrom` may be 0 and is no more than `jawsTo`, and `turnRate` over 0 and at most 100000; any other
is refused.

A bit is seated in the collet anew at every tool change, so no stick-out is kept with a tool.
Once `holderDiameter` is set, each file says instead how far each of its bits must stick out,
as a range, and is refused, or has a problem, only where no seating can work.

- **At least**, the greatest of: with `holderDiameter`, what keeps the holder 1 mm off the
  material over every move of the bit, rapids as well, before the move cuts: material within the
  holder's radius of the bit's axis anywhere along the move asks its height less the
  lowest the tip gets on that move, and 1 mm; with a spindle wider than the holder, material
  within the spindle's radius asks that less `holderHeight`. The holder is taken at least
  as wide as the bit's shank, which it grips, and both radii are widened by a cell of the
  simulation's map and 0.005 mm, as the map knows a wall only to a cell and an arc is cut
  along chords up to 0.005 mm off it. The material is the stock as the
  simulation has it when the move begins, so a file of the list is worked out on the stock
  as the steps before it left it, and a step's own file on its board as it is simulated
  alone. And the bit's `fluteLength`, or its `shoulderLength` where that is longer, which keeps
  its cutting edges and neck out of the collet.
- **At most**: with the bit's `length` known, that length less `minGrip`.

No height of a file bounds a bit, on the bed or on the 4th axis: a Z past the machine's travel
is the machine's own limit to stop. On the 4th axis, of the bounds above, these hold: what keeps
the holder and the spindle off the material, the bit's flutes, and its `length` less `minGrip`.
Beside them:

- At least, what keeps the spindle's housing (its underside
  `holderHeight` over the holder's) `clearance` off the chuck and the tailstock, or the
  second chuck, on every move that has it over one, rapids as well. The holder is asked the
  same, but the wall below keeps it from ever being over one. The housing reaches
  `spindleLeft` towards the first chuck and `spindleRight` towards the far end. A side that is
  half of `spindleDiameter` is round about the tool. A side of its own, typed or the default,
  is taken as an edge straight across the bar, so that the housing counts as over the middle of
  what holds the bar wherever across the bar the tool stands. A side that reaches no further
  than the holder counts as none. Where one round housing stands for both sides, in the
  simulation, it is as wide as the wider.
- Unless `jaws` is `"none"` the housing is asked of the jaws stretch by stretch, in place of one
  cylinder. The bar's gripped side stands `g` from the axis: half a round bar's diameter, half
  the larger side of a rectangular one, whichever side is up, and no less than `jawsFrom` lets
  the face come. The usual way in the jaw climbs from its tips back towards the chuck. With `U`
  the width of its steps summed from the long end up to one of them, that stretch reaches
  `hypot(g + U, thick / 2)` from the axis, to the jaw's corner, and is as long as the step stands
  out past the next one. Reversed, the jaws reach one such circle from their tips to the chuck,
  with the steps on the long end's side of the riser summed. Behind the jaws everything counts as
  tall as the tallest of them and of the chuck (`chuckDiameter`, `farChuckDiameter`), without
  end. The housing's side that faces the chuck, and no other, counts as over a stretch from
  `clearance` before it along the bar, wherever across the bar the tool stands, and is then
  `clearance` above it, on the way to the back too.
- What a caliper reads across the jaws is flat, without the corner: `2 (g + U)` for each stretch.
- Reversed, the bar's end is on the step behind the riser: it goes into the jaws by as much as
  the long end stands out past that step. That is worked out from the jaws; nothing of it is said.
- The way to the back and out from it goes over the bar at the height of travel (below), so the
  tip passes over the circle the bar sweeps by the safe height. The walls and the housing are
  asked of it as of every other move, over the axis.

Nothing asks whether the bar or a chuck's jaws clear the bed as they turn. A bar wider than
`widestBar` is still warned of.

The second chuck is taken from its jaws' tips, at the end of the bar's length, outward, as wide as `farChuckDiameter`; the stretch it holds is kept as the first's is.

A tool that would hit the chuck, the tailstock or the second chuck itself, or pass nearer than
`clearance`, a cut past the jaws' tips, and a rapid that takes the tool below the
bar's surface there, give no file, however far the bit sticks out; nor does a bit that
cannot stick out far enough for the spindle's housing to keep off them: the step says that the
housing would hit, or pass nearer than what is kept, and how far the bit must stick out.

What holds the bar at an end is a wall along the bar as well, and no move of a file goes within
it, a cut or a rapid, at any height, at any angle and however far to the side. The chuck's goes
from its jaws' tips, at X 0, outward without end; at the far end, where the bar
is held there, the second chuck's from its jaws' tips and the tailstock's from the bar's end. A
free far end has none. The bit at its widest and its holder (`holderDiameter`, and no narrower than
the shank; the lines call it the collet) are each kept `clearance` off it: the bit's middle
stays half the wider of them and `clearance` from it. A step that comes nearer gives no file and
says which of the two it is, and how far off its middle is to stay. The spindle's housing does not
count at the wall: it may stand over a chuck or the tailstock where it is high enough, as above.
So a cut past either jaws' tips is refused.

A file on the axis travels `safeHeight` over the circle the bar sweeps, however wide what
holds the bar is. A change of tool and the end of a file go in one slant from wherever the tool
stands, which from over the bar could cross a chuck. So before each `M6` and before the `G28` at
the end the file takes the tool back behind the module, X as it was, with two lines in the
machine's coordinates. With a tool that has moved, the file is at its height of travel and goes
straight back at that height, and is lifted only behind the module:

```
G53 G0 Y<backY>
G53 G0 Z-3.000
```

Before the first tool of a file, and with a tool that has moved nowhere, nothing says how high it
stands: it is lifted first and then taken back, the two lines the other way round.

After a change the bar is turned with the tool still at the back. The tool then goes along the back
in X alone, to the height of travel in Z alone while still behind the module, out in Y alone, and
on from there. So a tool crosses over the bar at the height of travel alone, and a file with
another order or another height is refused. Those moves in Y are held against the walls as
every other is, and the housing, over what holds the bar there, is to pass over it by `clearance`.
They are not drawn, nor counted in the time. No file steers how the machine gets to its first line
or homes: the lines before a run ask for the spindle to be at the back.

A facing without shapes, of all of the bar, is laid between the walls: along the bar the bit's
middle ends that far off each, and at a free far end it goes as far as `stop` says. What it
leaves uncut beside a wall stands as it did, with a straight side, for which `raster` passes end
with one round the edge here; the step warns of how much is left. Where less than 0.01 mm is left
for the bit's middle there is no file, and the step says how long the free stretch is and how
long it must be. Every other step is refused where it reaches a wall.

A file says among what to do before a run one line for each bit it can say something of, such
as `"Ø1 end mill" must stick out 14 to 46 mm.`, `... at least 14 mm.` or `... at most 46 mm.`
(two bits of one name each have a line of their own, in the order of the file's tools):
the least rounded up and the most down, to whole millimetres, or to tenths or hundredths
where whole ones would cross. A least no more than the bit's `fluteLength`, which any
seating that leaves the cutting edges (and neck) out of the collet gives, is not said, nor
one of 0 to the hundredth.
No seating works where, to the hundredth of a millimetre, the least rounded up is over
the most rounded down, or the most rounded down is 0 or less: the bit could stick out
nothing. No least is said below the true one, nor a most above it. Where no seating works,
nothing is said of the range there; instead, where it is known before the simulation (from the
bit's own lengths, or on the 4th axis from what holds the bar), the file is refused saying why;
where only the simulation shows it, the bit has a problem at the line of the move that asks the
most of it, of the step's own preview and, in the list, of the step and of its file, which is
then not one to run; a file of some steps of the list, whose lines are not those of the list's
file, warns of it instead. The numbers go with the file as `stickOut`, one entry for each of
its tools in the order of its tools, while `holderDiameter` is set, and in every file of a bar
on the 4th axis: `{ "number", "toolId", "name", "least", "most", "said", "fits" }`, `least` and
`most` in mm to a hundredth (the least rounded up, the most down) or `null` where nothing sets
them, `said` the line among what to do before a run or `null`, `fits` false where no seating
works. A file of some steps of the list finds what each step asked of a bit by the bit (its
tool id, or else the tool of the same name and dimensions), not by the number the list's file
called it. On the bed nothing of this changes how a file is written or read while
`holderDiameter` is not set.

The G-code's header then has one more comment for each bit, after the one that says where
the work origin is, in the order of the tool comments: `(T1 stick out 14 to 46 mm)`, `(T1
stick out at least 14 mm)` or `(T1 stick out at most 46 mm)`, as said before a run;
`(T1 stick out: no limit found)` where nothing is said, and `(T1 stick out: no seating
fits)` where no seating works. The lines are written with the file, so that its lines are
counted with them before it is simulated, and what they say is put in once the file has
been simulated, line for line, so that the lines of its problems and moves stay those of
the file. A file of the list says there what its steps asked on the stock as the list had
it, and a step's own file what it asked of its board alone, as each says before a run.

### Setup

Clearances and tabs. Every field has the default given, so any may be left out.

| Field | Meaning |
|---|---|
| `safeHeight` | Height above the stock at which the tool travels between cuts. 1 to 50. Default 5. |
| `plungeClearance` | Height above material already cut at which the plunge feed takes over. 0.1 up to `safeHeight`. Default 1. |
| `throughCut` | How far past the bottom of its board a part is cut out. 0 to 2. Default 0.2. |
| `tabWidth` | 0.5 to 50. Default 4. |
| `tabSpacing` | An outline gets a tab about every this far, and at least three. 5 to 1000. Default 40. |
| `tabThickness` | 0.1 to 20, and never more than half the stock. Default 1. |
| `cutOutBorder` | Board left around a plug that is cut out of it, beyond the width of the cut. 0 to 100. Default 5. |
| `insertFitExtra` | Loose inserts that a longer end mill than the pocket's smallest has to cut out: how much further than the pocket is deep the shorter end mills cut the end that goes into it. 0 to 10. Default 0.5. Held to what those end mills reach and, with tabs, to the board above the tabs; never less than the pocket's depth. |
| `rampAngle` | How steeply an end mill goes down into the material along its path, in degrees from level. 0 to 45; 0 plunges straight down. Default 5. With `rampByMaterial`, the angle of a material the project's `rampAngles` does not name. |
| `rampByMaterial` | `true`: each file ramps at the angle of the material it cuts, from the project's `rampAngles`. That is the stock's material for a pocket and every operation on the stock, the step's own `material` for an inlay's plug or insert, and the plug's for a facing that trims a glued-in plug: the material whose cutting rows the file uses. `false`: `rampAngle` everywhere. Default `true`; a file from before version 9 is read as `false`. |
| `helix` | `true`: an end mill that goes down into an area it clears (a pocket drawn or tied to a model, an inlay's pocket or floor, the clearing round a plug or insert, a facing) goes down round a helix where there is room, at the slope of the ramp, instead of along its path. The circle its centre goes round is 0.9 of the tool across where that fits, else down to 0.5, and never takes the tool's centre outside the area it may go; it ends where the tool was to arrive, or up to a tool's width back along its way there, and takes at most 100 turns. Where no circle fits, the tool goes down as with `false`: it ramps along its path, or plunges where its way in is shorter than 0.5 mm, and the file says in how many places. Contours, cut-outs, wall finishing, chamfers, V-bits and drilling never take it. Default `false`, and not written while `false`. A step with a setup of its own that does not name `helix` has it off, even where the project's setup has it on. |
| `finishAllowance` | Material left on walls while a flat pocket is cleared or a part is cut out, and taken off in one pass at the end. 0 to 1; 0 leaves none. Default 0.1. |

### Design

| Field | Meaning |
|---|---|
| `sourceName` | File names the shapes were imported from, separated by `, `. Empty for a stock started without a drawing. |
| `width`, `height` | Size of the page, which is the stock, before `scale`. Both greater than 0. The first drawing sets them; the user can change them. |
| `scale` | Uniform scale applied when the regions are used. Default 1. The app now writes 1: on opening a project it works any other scale into the regions and the page size. |
| `mirror` | Flip the whole design left to right. Default false. The app now writes false: on opening a project it works a mirrored design into the regions. |
| `regions` | The shapes of the drawing: filled areas, and open lines. |
| `layers` | The drawing's layers, the top one first. May be missing: a drawing without layers is one layer, with the id 0, and is written without them. |
| `models` | The 3D models placed in the stock, each a part to be cut from it: see Model. May be missing, and is not written when there are none. |

### Layer

Shapes that are named, shown, locked and coloured together. An outline that lies wholly
inside another is a hole in it only when both are on the same layer: shapes on different
layers lie on top of each other whole.

| Field | Meaning |
|---|---|
| `id` | Whole number, unique within the design. |
| `name` | Its name. Not blank. |
| `hidden` | `true`: not drawn on the screens. Its shapes are cut all the same by the steps that use them. Default false; not written when false. |
| `locked` | `true`: its shapes are not moved, resized or deleted on the screens. Default false; not written when false. |
| `color` | The colour of its shapes' lines on the screens, as `#rrggbb`. May be missing: the screens then choose one by the layer's id. |
| `model` | The layer of a part's shapes: the `id` of the model whose shapes are on it. The app makes it locked, named after the part, with the part's shapes, and takes it away with them, so that a model has one such layer and it holds that model's shapes alone. A file where that does not hold, or whose `model` names no model, is read all the same: see "A model's shape" below. May be missing, for a layer of drawn shapes, and is not written then. |

### Model

A 3D model placed in the stock: a part to be cut from it. The model itself, a STEP file,
is not in the project. It is kept beside the projects under its fingerprint, and put into
a project file that is written to be passed on: see "A project file with its models"
below. What is here is which model it is and how the part sits.

| Field | Required | Meaning |
|---|---|---|
| `id` | yes | Unique within the design. |
| `fingerprint` | yes | The SHA-256 of the STEP file's bytes, as 64 digits of 0 to 9 and a to f. The same file is the same model wherever it is met; a file that has changed is another. |
| `name` | yes | The name of the file it was read from. Not empty, not spaces alone, and at most 255 characters. |
| `body` | no | Which body of the file, counted from 0 in the file's order. Missing for all of its bodies together. `at` and `size` are then of that body alone. |
| `up` | yes | Which side of the model is up in the stock, by the axes of its file: `+z`, `-z`, `+y`, `-y`, `+x` or `-x`. A STEP file does not say. Each side has its one turn: see below. |
| `tilt` | no | `[x, y]`: how far the part is turned about the stock's X and then about Y once it stands `up`, before `turn`, degrees, each from -360 to 360. Only of a part with none of its sides squarely up, with `up` `+z`: see below. Missing for none. |
| `scale` | no | How many times the size in its file the part is, the same in every direction, from 0.1 to 10. Missing for 1. The part is scaled where its file is read, and everything else, `size` and the shapes' keys and heights too, is of the part so scaled. |
| `turn` | no | How far the part is turned about the upright axis once it stands, degrees, counter-clockwise seen from above, from -360 to 360. Default 0; not written when 0. |
| `at` | yes | Where the part lies: the lower left corner of the box round the part's own box, turned as the part is, in mm from the stock's lower left corner, each within 100000 mm of it. It is in the stock's millimetres as they are: the design's `scale` and `mirror` are of its regions alone. |
| `lift` | no | How far the part's bottom is above the stock's bottom, mm, from 0 to 100000. Default 0, a part that stands on the stock's bottom, which a cut right through the stock frees at its true size; not written when 0. |
| `size` | yes | The size of the box round the part's triangles, scaled by `scale`, as it stands with `up` up and tilted by `tilt`, before it is turned by `turn`: along x, along y, and its height, mm, each from 0.001 to 100000. It follows from the model, `body`, `scale`, `up` and `tilt`, and whoever changes one of them writes it anew. Kept so that the project says how large its part is where the model is not at hand. |

A field of a model that is not in this table is not kept. `models` may be missing, but
not `null`.

A side alone does not say how the part lies about the upright axis once it is up, so
each side has its one turn, a turn and never a mirror. A point (x, y, z) of the file
stands at:

| `up` | The point stands at | Which is |
|---|---|---|
| `+z` | (x, y, z) | as it is in the file |
| `-z` | (x, -y, -z) | turned over about the file's x axis |
| `+y` | (x, -z, y) | a quarter turn about the file's x axis |
| `-y` | (x, z, -y) | a quarter turn the other way about it |
| `+x` | (-z, y, x) | a quarter turn about the file's y axis |
| `-x` | (z, y, -x) | a quarter turn the other way about it |

A part turned by any angle says its turn from the file's axes to the stock's as three
angles: about the stock's X, then its Y, then its Z, right-handed; as matrices,
`R = Rz(z) · Ry(y) · Rx(x)`. `x` and `y` are its `tilt` and `z` its `turn`. A point of the
file is stood by `up`, then turned about X by `tilt[0]`, about Y by `tilt[1]`, and about Z
by `turn`.

Each placing is written one way. A turn that stands one of the six sides squarely up (to
within 0.000001 degrees) is written with `up` and `turn` and no `tilt`, as before there was a
tilt. Any other is written with `up` `+z`, `tilt` and `turn`. A `tilt` with another `up`, or
one that comes to a side squarely up, is refused.

The part is then moved so that the box round it has its lower left corner at `at`, once
turned by `turn`, and its bottom `lift` above the stock's bottom. The box round it is that of
`size`, turned by `turn`.

How a part sits in the stock is not refused when a file is read. The core says of it,
for the app to show: a part that with its `lift` is higher than the stock is thick does
not fit in the stock, and cannot be cut; one whose box reaches past the edge of the
stock is cut only where it lies on it; and one that is lifted has that much left under it
by a cut through the stock, and an underside that is not cut. The box is that of `size`
turned by `turn`: a part that is not itself a box, turned off the square, lies inside it
without filling it, and may be said to reach past an edge that only its box crosses.

#### A STEP file the app writes itself

A cuboid or a cylinder of typed size is a model like any other: the app writes its STEP file
(`web/src/model/madeStep.ts`), AP214 in millimetres, one solid, and keeps it under its
fingerprint. The project says nothing of it beyond the fields above, with a `name` such as
`Cuboid 1`, which has no ending. The file's origin is in the middle of the base, which lies at
z = 0: a cuboid's width is along x, its height along y; a cylinder's axis is z. Every size is
from 0.1 to 5000 mm, to 0.001.

The same sizes give the same bytes, and so the same fingerprint: no date of writing is in the
header. The header's description names the shape and its sizes, as in
`FILE_DESCRIPTION(('Intarsia cuboid 40 x 30 x 20 mm'),'2;1');` or
`'Intarsia cylinder 20 x 30 mm'` (diameter, then height). A file is taken for one the app wrote
only if writing those sizes again gives it to the byte; a file changed in any way is an
ordinary STEP file. A part of such a file can have its sizes typed again, which writes a new
file and drops the part's `scale`.

#### A model's part

What the reader of STEP files makes of a model, and what everything that works with the
model is given. It is not written in any file: it follows from the model, and is made
anew whenever it is wanted and not at hand. For a placed part with a `scale` the file is read at
0.01 mm divided by the scale, and every length is then multiplied by it, areas by its square:
what follows is of the part so scaled, which is as fine as one drawn at that size.

| Field | Meaning |
|---|---|
| `triangles` | The model's surface as triangles, nine numbers each: the x, y and z of three corners, mm, in the axes of the file. As 32-bit numbers. Which way a triangle is wound says nothing. No further off the true surface than 0.01 mm. From one to the next the surface turns at most 0.1 rad, but for a body in `coarser`. |
| `size` | The size of the box round the triangles along the file's x, y and z, mm. |
| `bodies` | How many bodies the file holds that have a surface: those that can be placed. |
| `starts` | For a file with more than one such body: at which triangle each body begins, the first at 0, each later than the one before. The triangles are then body by body, in the file's order, and what of the file is in no body is left out. Missing for a file with one body or none, which is read whole. |
| `coarser` | The bodies that had more than 1,000,000 triangles, the most a step takes, not counting those upright with one of the axes of the file up, and fit when read again with the surface let turn further from one triangle to the next, 0.2 rad at the most: `body`, counted as a placed model's is, and the `angle`, radians. The 0.01 mm holds for them too. A body that does not fit even so is read as the others are, and is not listed. Missing where none was. |
| `kinds` | How many faces of each kind the file has: `plane`, `cylinder` and so on, as the reader names them. |
| `faces` | The faces the triangles are of, in the order of the triangles: see below. Missing for a part made before the reader gave faces, and for one whose faces were set aside. |
| `facesSetAside` | True for a part whose faces were made and are not what is written below, as when the reader's face groups are not as it takes them: the part is used without them, its holes told from its triangles, and its card says so. Missing for false. |

**The faces.** A list, in the order of the triangles, of one entry to each face the reader
made triangles of. Every triangle is of exactly one face: the faces' runs follow each other
without a gap, the first beginning at triangle 0 and the last ending at the last triangle,
and a body of a file with several begins where a face does, so that no face is of two
bodies. A face of the file that has no triangle is not in the list: every face has one
triangle or more. The bodies' `starts` are each later than the one before, the first at 0.
Faces that are not so are not a part's faces: a part whose faces are not so is used without
them, and the core sets aside faces it is given that are not so. Numbers are in the
file's own axes and in millimetres, as the triangles are, whatever unit the file is drawn
in; angles are in radians.

| Field | Of | Meaning |
|---|---|---|
| `kind` | every face | `plane`, `cylinder`, `cone`, `torus`, `sphere`, or `other` for any other surface (a spline, a surface of revolution, an offset surface) and for a face the reader gives triangles of and no surface. |
| `first` | every face | The face's first triangle among the part's, counted from 0. |
| `count` | every face | How many triangles it has, from `first` on. |
| `reversed` | every face | True where the face's outward side, the side away from the part's material, is against its surface's own normal. A plane's surface normal is `normal`; a cylinder's and a cone's looks away from its axis, a torus's away from the middle of its tube (the circle of its large radius round its axis), a sphere's away from its centre. So the wall of a hole, which looks in towards its axis, is `true`, and the wall of a boss, a rounded outside edge or the outside of a part is `false`; a floor's fillet, which is hollow, is `true`. It means this whatever the surface's frame in the file, also for a part mirrored by its placing, where the face's own orientation alone would say the other way: the reader tells it from the way the mesh looks out of the part. |
| `normal` | plane | `[x, y, z]`: the surface's own normal, of length 1, whichever way the face looks: the face looks the other way where it is `reversed`. |
| `axis` | cylinder, cone, torus | `[x, y, z]`: the direction of its axis, of length 1. |
| `at` | cylinder, cone, torus, sphere | `[x, y, z]`: a point on the axis, the surface's own origin; of a sphere, its centre. |
| `radius` | cylinder, cone, torus, sphere | A cylinder's and a sphere's radius; a cone's radius in the plane through `at` across its axis, 0 where `at` is its apex; a torus's large radius, from its axis to the middle of its tube. |
| `semiAngle` | cone | The angle between the cone's side and its axis: half its point's angle, so 59° for a drill's point of 118°. |
| `minor` | torus | The radius of its tube. |
| `sweep` | cylinder, cone, torus | How far round its axis the face goes: 2π for a wall all round, less for a part of one, such as a hole's wall that comes as two faces, or a rounded edge. |
| `area` | every face | The face's area, mm², from its surface, not its triangles. 0 for a face of which no more is known. |
| `meets` | every face | The places in this list of the faces it shares an edge with, smallest first. Never itself, though a cylinder's seam lies on it twice; of the same body only; and each face it names names it back. |

The triangles of a face are as the reader makes them: which way one is wound says nothing,
as for all the triangles. A part of one body of a file with several is given the faces of
that body alone, `first` counted from its first triangle and `meets` among its faces.

The file's unit is the reader's to know: whatever the file is drawn in, the part is in
millimetres. Which side is up, how far the part is turned and where it lies are not of the
part: the same triangles serve every way the part may be placed, and the core places
them (`PlacedModel::place`).

A browser keeps the part beside the model, so that the model need not be read again, nor
the reader fetched, each time a project that uses it is opened. It is kept under the
model's fingerprint and the part's scale, where it has one, with the reader's name and version, the 0.01 mm and the angle it was
asked to keep to, and a number for how the app makes and holds a part, so that a part
made otherwise is never taken for it: 4 since a body with too many triangles is read coarser,
so that a part kept before is read once more. One part is kept to a model. It goes with its model, and may be thrown away
at any time. A part whose triangles are more than 64 MB is not kept.

The core holds the parts it was given, their triangles and their faces, by their models'
fingerprints and their scales, six at most, and
lets go of the one it was asked about longest ago. It is asked about a part by those two, and says so when it does not hold it, as after its worker was started anew:
it is then asked again with the part, which it keeps.

#### A project file with its models

A project that is kept, in a browser, a folder or on a server, holds only the
fingerprints of its models. A project file that is written to be passed on carries the
models themselves, in a section beside `project`:

```json
{
  "app": "wooden-inlays",
  "kind": "project",
  "formatVersion": 15,
  "project": { "…": "as above" },
  "models": [
    { "fingerprint": "9f86d0…", "name": "bracket.step", "step": "SVNPLTEwMzAzLTIxOw…" }
  ]
}
```

| Field | Meaning |
|---|---|
| `fingerprint` | As in the project's `models`. |
| `name` | The name of the file. |
| `step` | The STEP file's bytes in base64, with `+` and `/`. Spaces and line breaks in it are passed over. |

A model that is in the section twice is taken once. A section that is `null` is none.

When such a file is opened, each model's bytes are to be checked against its
fingerprint, and the models kept beside the projects unless they are there already. One
whose bytes are not what its fingerprint says is not kept, and is named. The project is
then kept without the section. So what is kept and what is written to a file are the same
text only for a project without a model: for one with a model, the one is the other with
its models put in. The core takes no notice of the section. A file without it, for a
project that has models, opens all the same: the app is to ask for the STEP files it
lacks.

The app writes and opens such files: the workings are in `web/src/storage/modelFile.ts`.

#### Models in a folder and on a server

A folder the app was given and the server's data folder keep models the same way, beside
`projects/`:

```
models/<fingerprint>.step                  a STEP file's bytes, exactly as they are
backups/model-<stamp>-<fingerprint>.step   a model that a sweep took away
```

- `<fingerprint>` is the 64 digits of the project's `fingerprint`, and `<stamp>` is that of
  the other backups, `YYYYMMDD-HHMMSS-mmm`, UTC.
- A model has no name there: the name of a part is in the project that places it.
- A model is written once. Putting one that is there changes nothing, unless its file is
  not what its name says, which is written over.
- A model is taken as kept only when its bytes hash to its fingerprint. Bytes read from a
  folder or a server are checked before they are trusted, since anything can change a file
  in a folder.
- A sweep moves to `backups/` the models that no project under `projects/` names and that
  the caller did not ask to keep, and whose file was last written before the time it
  gave. It takes nothing when a project file there cannot be looked into or read. Model
  backups older than 60 days are dropped when a sweep runs. Projects in `backups/` do
  not count as using a model.
- One model may be 64 MiB (67108864 bytes), and all models on a server 4 GiB.

The server's routes for models are in [api.md](api.md).

### Region

One shape, the unit the user selects: a filled area, or an open line.

| Field | Meaning |
|---|---|
| `id` | Whole number, unique within the design. |
| `color` | Fill colour in the drawing as `#rrggbb`, when it was a plain colour. |
| `layer` | The id of the layer it is on, which must be in the design's `layers`. Default 0; not written when 0. Without `layers` it must be 0. |
| `outer` | Outer boundary: a list of `[x, y]` points, counter-clockwise. The closing segment is implied. Of an open line, its points from one end to the other, two or more: nothing joins the last to the first. |
| `holes` | Holes, each a list of points, clockwise. None for an open line. |
| `open` | `true` for an open line, which has no area: only a contour runs along it, on the line, and any other step leaves it out. Default `false`; not written when `false`. |
| `feature` | A shape of a model's part, below. May be missing, for a drawn shape, and is not written then. |

Coordinates are unscaled millimetres with Y pointing up and the origin at the page's
bottom-left corner. Curves have already been replaced by straight segments no further than
0.01 mm from the original curve.

#### A model's shape

The app writes a part's shapes into the drawing from the model, on the part's layer, and
writes them anew when the part is placed otherwise or its file changes. They are not
changed by hand. Such a shape is an area, never an open line. Its shapes, like its part,
are in the stock's own millimetres.

What a shape says of itself is checked when a file is read, and a file is refused for it:
the numbers and the fields below, and that it is not an open line. How it stands to its
part, its layer and the drawing is not: the app's own edits can leave that untidy, and a
rule they could break would make a project that can be neither opened nor saved. So a
file is read as it is where a layer's `model` names no model, two layers name one model, a
drawn shape lies on a part's layer or a part's shape on another layer, a shape's `model`
names no model, or a drawing with a part's shapes has a `scale` other than 1 or `mirror`
set. A step that such a file would cut wrongly is refused when its file is made instead:
see "A step tied to the model" below.

Heights are mm above the stock's bottom, not depths, so that a change of the stock's
thickness changes none of them. Each is from 0 to 100000.

| Field | Required | Meaning |
|---|---|---|
| `model` | yes | The `id` of the model it is a shape of. A shape whose model is not in the design's `models` is read, and no step cuts it. |
| `key` | yes | Which feature of the part it is, in the axes of the model's file, so that it is known again after the part is moved, turned or lifted, or its file is exported again. Not blank, and at most 255 characters. A shape seen from the face of the material first underneath, as the side after a turn over sees the part, has `bottom:` before its key, and so has each level it keeps: `bottom:area@…`. Its outline is kept as the material first lay, as every shape's is; its heights are above the bottom the material lies on with that face up. A key with no face before it is of the face first up, as every key written before. A step holds shapes of one face, and is refused where that face is not up; shapes of two faces are never matched to one another. Since version 23. A shape seen from an edge of the material, as the side that stands the material on that edge sees the part, has the edge before its key in the same way: `front:`, `back:`, `left:` or `right:`, the edge as the material first lay. Since version 24. A shape seen with a bar on the 4th axis turned to an angle has the angle before its key, `a` and the angle to a thousandth of a degree with no zeros that say nothing: `a30:`, `a22.5:`. It lies on the page of that angle: the bar seen from above once it is turned there, X along the bar from 0, Y from the bar's edge as it is seen, its heights above the lowest the bar reaches there. At a slant the key ends with how the part stood when the shape was found, after a `/`: the side up, its turn in its place and the lowest corner of its box, as `a30:area@13.00,7.00,3.50/up+z,0,0,4.5,-7.794`; a step on it is refused where the part or the bar has changed since, until the shapes are written anew. A step at a slant is refused too where its part stands wholly outside the bar, and where its tool, its shank and its neck as well as its edges, could go into another part of the drawing that stands in its way as the bar is seen there. Such a shape is of no face, is matched to none of a face or of another angle, and a step on it is refused wherever the bar is not at that angle. Read by version 25 as written; no file written before holds one. |
| `kind` | yes | `area`: a flat floor seen from above, with whatever is deeper inside it. `outline`: the part's outline seen from above, with the ways right through it as holes. `hole`: a round hole ending in a point, which has no flat floor. `edge`: a bevel or a rounding that goes all round a level edge, or along part of one (since version 17, with `edge.along`), or a plain edge: a sharp level line all round a ring at one height, where a level top that looks up meets an upright wall that goes down from it, as the top rim of a hole, a pocket or the part. A plain edge is a chamfer's alone (since version 16): a contour, a pocket and a drilling refuse it. `surface`: a group of the part's faces sloped or curved in height that hang together (corners within 2 µm) and can be seen from above: its outline is what of them is seen from above (a ring keeps its hole), its `top` is its highest point and its `floor` its lowest, mm above the stock's bottom, its key `surface@x,y,z`. A face under an overhang is none, a bevel or rounding that is an `edge` shape is not found again, and a group wholly smaller than the least floor area is none. Written only for a part read with its faces (STEP). A flat cut to its `floor` would cut into the part: only a pocket down to the part (`fromModel.toModel`) takes one, and any other step refuses it in words. Nothing new is written for it: the kind was in the format, and the file stays at version 19. |
| `top` | no | Where its material begins: the floor of the shape it lies in. No lower than `floor`. Missing for the stock's surface. |
| `floor` | yes | The lowest a flat-floored cut may go without cutting into the part. For a hole ending in a point, the bottom of its cylinder. |
| `open` | no | Of an area written before version 8 only: open to the side, and how far it runs into the waste past the part, mm, more than 0. Such an area of a tied pocket or contour runs into the waste unless the step's `margin` is 0. |
| `areas` | no | Of an outline only: the part's areas at flat heights that lie in it, at most 10000 with at most 1000000 points together, holes' too, which a pocket on the outline clears. Each is `{ "key", "outer", "holes", "top", "floor", "open" }`: `key` which level of the part it is, in the axes of the model's file as a shape's `key` is, so that a step's `levels` know it again after the part is moved, turned or lifted and its shapes are worked out anew, at most 255 characters, written by the app with no two alike in one outline (a key on two areas picks both), missing for an area written before version 10; an area is split by height: where the part's flat faces at the area's height, seen from above, lie in two places or more apart, each floor so apart is a piece, and so is each part of what is left of the area, which lies over something deeper, but a part one floor holds all round (a hole in it, a deeper pocket inside it), which is that floor's; floors in one place, or none, keep the area whole, key and all; the pieces meet edge to edge and join back point for point into the area, a sliver under 0.02 mm wide goes to the piece beside it, and a floor's edge within 0.01 mm of the area's wall runs along the wall (the rule is in `crates/inlay-core/src/pieces/`); each piece has the key `{key}/p@{x},{y}`: `key` the one the area would have whole, which no area of the outline takes then, and `x,y` the piece's own centre of area in the axes of the model's file, to a hundredth of a millimetre (of the file's two axes that lie flat once the part stands, x and y where z is up); an area whose pieces cannot be made so, or more than 500, or an outline whose pieces would pass the limits above, is kept whole; the pieces of one area stand together, the largest first, the others in an order taken in the axes of the model's file, and share the area's letter (`C`, then `C1`, `C2`; of a top, `Top-1`, `Top-2`); a project opened without its part's shapes worked out anew keeps its areas as they are; `outer` and `holes` rings as a region's, `outer` of 3 points or more; `top` and `floor` heights as the shape's own, `top` no lower than `floor` and missing for the stock's surface; `open` `true` for an area that runs out to the side of the part, missing for false. Not written when empty. |
| `hole` | no | Of an area or a hole only: `{ "diameter", "end", "angle", "tip" }`. `diameter` more than 0. `end` is `through`, `flat` or `point`; a shape of kind `hole` has one, and it ends in a point. Of a point only, and each may be missing: `angle`, the point's angle in degrees, between 0 and 180; `tip`, the height of the point, from 0 up to `floor`. |
| `edge` | edge only, and required | `{ "side", "width", "angle" or "radius" }`. `side`: `outside` or `inside`, where the material is cut away. `width`: how wide it is seen from above, more than 0 but of a plain edge. A bevel has an `angle`, degrees off upright, between 0 and 90; a rounding a `radius`, more than 0; never both. A plain edge has neither, and a `width` of 0: its shape is its ring filled, `side` is where the air beside the line is, inside the ring (a hole, a pocket) or outside it (the part's outline, an island), and its `top` and `floor` are both the height of its line. `along` (since version 17), of a bevel or a rounding the part has along part of its rim only: `{ "from", "to" }`, the stretch of the shape's outer ring it runs along, from the place `from` forward in the order of the stored points to the place `to`, round past the last point where `to` is less than `from`. Places are counted as a tab's (`tabsAt`): the whole part the edge of the ring, from 0 (edge i runs from point i to point i + 1, the last back to point 0), the fraction how far along it; each a number, 0 or more and less than the ring's number of points, and `from` never `to`. The shape is then still a closed ring filled: the rim where the sharp corner would be, which along the stretch is the bevel's foot line seen from above, on its air side, and beyond it the rim as the part has it. Two bevels on one rim are two shapes of one ring, each with its own stretch. Missing for an edge all the way round, and never of a plain edge. |
| `lost` | no | `true`: the feature is not in the model's present file. Such a shape is cut by nothing. Default `false`; not written when `false`. |

Lengths other than heights are at most 100000.

### Step

One inlay (a pocket and its matching plug or insert), one plain operation on the stock
(a pocket, a facing, a contour, a chamfer, a drilling, a thread, finishing to the model or locating holes), one cut made while the bar turns
on the 4th axis (a lathe profile, a parting off), or one thing done by hand (a glue-up,
a sawing, a turn). What
it is and its numbers are its `task`. The order of the steps is the order the stock goes
through them.

| Field | Meaning |
|---|---|
| `id` | Unique within the project. |
| `name` | Shown in the list. |
| `color` | Optional. The colour of the inlay in the app's pictures, as `#rrggbb`. It changes nothing in the G-code. |
| `material` | For an inlay: the key of the material of its plug or insert, which says which cutting rows its board is cut with. Default `hardwood`. Its pocket is cut in the stock's material, as is every other step, whose `material` means nothing. One exception needs no field: a facing that starts above the surface (`above` greater than 0, or `aboveAuto`) over shapes of an inlay trims that inlay's glued-in plug, and is cut in the inlay's material. |
| `regionIds` | The design regions this step covers. Each must exist in the design. The app keeps a region in one inlay at most; plain operations may use any regions, also those of an inlay or of each other. A facing may have none. |
| `setup` | Clearances and tabs for this inlay's files, as above. Optional: without it the project's `setup` is used. The app gives every new inlay its own. |
| `cutOutToolId` | The flat end mill that cuts a plug out of its board, when `cutOut` is set. Optional: without it, the largest of the inlay's `clearingToolIds` whose flutes reach through the board is used. A file is refused when the chosen tool's flutes are shorter than the board plus `throughCut`. |
| `rowProfiles` | By tool id, the key of the profile whose cutting row the tool runs in this step: `{ "0a6c…": "face_finish" }`. A tool without an entry runs its plain row. May be missing. A build is refused when the tool has no such row for the step's material, or when the profile is for adaptive clearing (as its copy under the project's `profiles` says, or, without a copy, a key of `adaptive`). Cutting a plug or insert out of its board is a full-width slot and always runs the plain row. |
| `cutOverrides` | By tool id, the numbers of the tool's cutting row that this step changes: `{ "0a6c…": { "feed": 900.0, "stepdown": 0.5 } }`. Any of `rpm`, `feed`, `plunge`, `stepover` and `stepdown` (mm and mm/min), each greater than 0. A number left out is the row's own, so it follows the row when that is changed. May be missing. A build is refused when a changed `rpm` is over the machine's top speed or a changed `stepover` is wider than the tool. Cutting a plug or insert out of its board runs the plain row as it is. |
| `task` | Type and parameters, below. |

`task` for a V-carve inlay:

| Field | Meaning |
|---|---|
| `type` | `vcarve` |
| `engagementDepth` | How deep the plug sits in the pocket. Greater than 0. |
| `glueGap` | Space left under the plug. 0 or more. Pocket depth = engagement depth + glue gap. |
| `sawGap` | Space between the pocket surface and the plug's backer. Greater than 0. |
| `startDepth` | How deep the surface the pocket is cut into lies below the stock's, such as the floor of an earlier pocket or facing: the pocket's moves are those of one at the surface, that much lower, but for travel, which stays at the travel height; the plug is not changed. The material above it is taken to be gone over the plug's blank. 0 or more; the pocket must stay above the bottom of the stock. Default 0; may be missing, and is not written when it is 0. The fit check measures from that surface, a glue-up seats the plug on it, and `aboveAuto` heights are that much lower. |
| `clearingToolIds` | Flat end mills that clear the flat floor, in the order they are used. Each cuts only what those before it left. May be empty: the V-bit then clears the floor too. |
| `vbitToolId` | The V-bit, or `null` when not chosen yet. |
| `plugMargin` | Width of blank left around the shapes on the plug. Greater than 0. Default 8. The plug blank is the shapes' bounding box grown by this on every side. |
| `plugThickness` | Thickness of the plug blank. Greater than 0. Default 10. Must exceed engagement depth + saw gap. |
| `cutOut` | Cut the finished plug out of a larger board as one piece, round the edge of its blank. Default false. Needs an end mill in `clearingToolIds` with cutting edges at least 0.2 mm longer than the board is thick; the largest such is used. The board is then the blank plus that tool's diameter and 5 mm, rounded up to a whole millimetre, on every side. |
| `tabs` | When cutting the plug out, leave tabs that hold it to the board. Default false. |
| `relief` | Cut the tips of the plug's narrow ridges and corner edges back by the glue gap, so that they cannot hold the plug up. Default true, also for files that do not say. |
| `floorRidge` | The highest ridge the V-bit may leave between passes on a flat floor. 0.01 to 1. Default 0.1. Its passes there are no further apart than its tip flat plus 2 × `floorRidge` × tan(half its angle), whatever stepover its cutting settings give. |
| `reliefKeep` | How far below the finished face a relief cut stays. 0 to 5. Default 0.5. |
| `trimDepth` | How far below the stock's surface the fit check judges the finished face. 0 to 2. Default 0.1. |

`floorRidge`, `reliefKeep` and `trimDepth` may be missing, and are not written while they
have their defaults.

`task` for a flat pocket inlay:

| Field | Meaning |
|---|---|
| `type` | `flat` |
| `pocketDepth` | Greater than 0. |
| `startDepth` | How deep the surface the pocket is cut into lies below the stock's, such as the floor of an earlier pocket or facing: the pocket's moves are those of one at the surface, that much lower, but for travel, which stays at the travel height; the plug is not changed. The material above it is taken to be gone over the plug's blank, or over loose inserts. With loose inserts, a rapid descent where the tool would reach past the drawing grown by half `allowance`, as into an inside corner rounded off for the insert, stops at `plungeClearance` above the stock's surface instead, and the tool is fed down from there. 0 or more; the pocket must stay above the bottom of the stock. Default 0; may be missing, and is not written when it is 0. |
| `allowance` | Gap between insert and pocket wall all round. 0 or more. Half is added to the pocket and half taken off the insert. |
| `tabs` | Leave tabs that hold whatever is cut out of the insert board (the loose inserts, or the plug) to it. Default false. |
| `tabsBy` | Loose inserts only, and only with `tabs`: how the tabs are set. `"spacing"`: worked out along each outline from the setup's `tabSpacing`, kept off `tabsFree`; `tabsAt` is kept and not used. `"hand"`: only the tabs of `tabsAt`, none worked out, and an outline with none placed has none; `tabsFree` is kept and not used. Default `"spacing"`; not written then. Since version 12. |
| `tabsAt` | Loose inserts only, and only with `tabs` and `tabsBy` `"hand"`: tabs put where they are wanted, a list of `{ "shape", "ring", "at" }`. `shape` is the id of one of the step's shapes; `ring` the ring of it the tab is on: 0, the outer outline, left out of the file, or k, its k-th hole counted from 1 in the order of its `holes` (since version 13); `at` is a place on that ring, as its stored points give it: the whole part is the edge, counted from 0, the fraction how far along it. Edge i runs from point i to point i + 1, the last edge back to point 0, so 3.25 is a quarter of the way along the fourth edge. 0 or more and less than the number of points of the ring. Default none; not written when empty. The cut that frees a plug's blank, with a backer or a V-carve, is a rectangle and takes none. |
| `tabsFree` | As `tabsAt`, with `tabsBy` `"spacing"`: stretches of outline kept free of worked-out tabs, a list of `{ "shape", "ring", "from", "to" }`, ring and places as in `tabsAt`. A stretch runs from `from` forward, in the order of the stored points, to `to`, round past the last point when `to` is less than `from`; `from` equal to `to` is the whole ring. No tabs are worked out on a hole: a stretch of one changes nothing. Default none; not written when empty. |
| `insertStyle` | `loose` (default): each shape is cut right through the board as its own piece, the same way up as it goes in (mirrored, to go in face down, where an end mill wider than the smallest has to cut it out: see `clearingToolIds`). `backer`: the shapes are left standing on a shared backer as one plug, mirrored, to be glued in face down. |
| `sawGap` | Backer plugs only: space between the stock's surface and the backer. 0 or more. Default 1.5. The plug is cut `pocketDepth` + `sawGap` deep. |
| `cutOut` | Backer plugs only: cut the finished plug out of a larger board as one piece, as for a V-carve plug. Default false. Loose inserts are always cut out. |
| `clearingToolIds` | Flat end mills that cut the pocket, in the order they are used. Each cuts only what those before it left. Corners of both parts cannot be sharper than the radius of the smallest. Loose inserts are cut out by the smallest whose flutes reach through the insert board plus `throughCut`. Where that is not the smallest of all, the inserts are cut mirrored, to go in face down: that tool cuts round them to the pocket's depth plus `insertFitExtra`, the smaller ones, in their order, cut what it left there and the smallest takes the walls, and it then goes on through the board. Tools wider than it have no part in the insert. A file is refused when none reaches. Files written before inlays took several tools have `toolId` instead (one id or `null`); it is read as a list of one or none. |
| `insertThickness` | Thickness of the board the insert or plug is cut from. Greater than 0. Default 4. Loose inserts: at least `pocketDepth`. Backer plugs: more than `pocketDepth` + `sawGap`. |
| `insertMargin` | Width of board left around the shapes on the insert board. Greater than 0. Default 8. |

`task` for a plain pocket: the regions cleared to a flat floor.

| Field | Meaning |
|---|---|
| `type` | `pocket` |
| `depth` | Greater than 0. As deep as the stock's thickness or deeper, the regions are cut right through as holes, with a warning. |
| `startDepth` | How deep the clearing starts: the material above it, over the regions, is taken to be gone already, and the first pass goes down from there. 0 or more. A file is made only when it is less than `depth` and than the stock's thickness. Default 0; may be missing, and is not written when it is 0. |
| `rest` | `true`: the pocket clears only what the stock still holds over its regions, down to `depth`, when the list gets to it. It is worked out from the simulated stock at the step's place in the list, and made anew when a step above it changes. Material counts as left where it stands more than 0.02 mm above the floor; material thinner than about two cells of the simulation is not seen. Only "at the floor or not" is known: material an earlier step cut partway is cleared over its whole area. Where nothing is left the step cuts nothing, says so, and its file is still made. Built outside the list, where the stock at its place is not known, the whole of the regions is cleared, and it says so. On a pocket that clears down to the part (`fromModel.toModel`) it holds at each level. Default `false`; may be missing, and is not written when `false`. |
| `pattern` | The shape of the tool's path. `offset` (default): rings that follow the outline, from the middle outwards. `raster`: straight passes side to side, then once round the edge of each area at each depth. |
| `direction` | Which way `raster` passes run: `longer` (default; may be missing), along the longer side of each area; `x`, left and right; `y`, to and from the front. Rings take no direction. |
| `clearingToolIds` | Flat end mills, in the order they are used. Each cuts only what those before it left. Inside corners are left rounded to the smallest. |
| `fromModel` | The pocket takes its heights from the model: see "A step tied to the model" below. May be missing. |

`task` for a facing: an area milled flat.

| Field | Meaning |
|---|---|
| `type` | `facing` |
| `above` | Material standing above the stock's surface (Z0) that is milled away first, such as the backer of a glued-in plug. 0 or more. Default 0. |
| `marginAuto` | `true`: `margin` is not used while any of the facing's regions belongs to a V-carve inlay or to a flat one with `insertStyle` `backer`; the margin is then the widest `plugMargin` or `insertMargin` of those inlays. Default `false`; may be missing, and is not written when `false`. |
| `aboveAuto` | `true`: `above` is not used, and the height is taken from the steps before this one instead. It is the highest of the plugs and inserts glued in before it (`glue` steps) whose blanks reach into the facing's area: the inlay's `plugThickness` less `engagementDepth`, or `insertThickness` less `pocketDepth`, or what an earlier `saw` step or facing over that blank left of it. 0 when there are none; a build is then refused unless `depth` is greater than 0. That is what `facing_start` gives; the app builds the facing's files, its own and its part of a file for the stock, for what stands on the simulated stock where the facing cuts when the steps get to it, rounded up to 0.01. Default `false`; may be missing, and is not written when `false`. |
| `depth` | How far below the stock's surface the area ends up. Less than 0 ends it that far above the surface, in the material standing there. Never less than `-above`. Default 0. `above` + `depth` must be greater than 0 for there to be anything to cut. |
| `startDepth` | How deep the first pass starts: the material above it, over the area, is taken to be gone already, as for a facing in the floor of another. 0 or more. A file is made only when it is less than `depth`, and only with no material above the surface: `above` 0 and `aboveAuto` not set. Default 0; may be missing, and is not written when it is 0. |
| `margin` | How far beyond the rectangle around the regions the area reaches. 0 or more. Default 0. Not used without regions. |
| `pattern` | The shape of the tool's path, as for a pocket, but `raster` is the default and has no pass round the edge. |
| `direction` | Which way `raster` passes run: `longer` (default; may be missing), along the longer side of the area; `x`, left and right; `y`, to and from the front. Rings take no direction. |
| `stop` | Where the tool stops at the edge of the area. `inside`: its edge on the area's edge, its centre half its diameter inside; nothing beyond the area is cut, and the area's corners are left round to the tool's radius. A build is refused when the area is narrower than the tool; one as wide as it, to 0.001 mm, gets one pass down the middle. `edge` (default): its centre on the edge, so the area is flat to its corners and the tool cuts half its diameter beyond it. `past`: its centre `stopPast` beyond the edge. May be missing, and is not written when `edge`. |
| `stopPast` | With `stop` `past`: how far past the edge of the area the tool's centre goes, greater than 0 and at most 50. It cuts that and half its diameter beyond the area. Not used with the other stops, where it is 0 or more. Default 0; may be missing, and is not written when it is 0. |
| `toolId` | The flat end mill, or `null` when not chosen yet. |

Without regions the area is the whole stock; with regions it is the upright rectangle
around them, grown by `margin`. The tool's centre goes to the edge of the area, so it cuts
half its diameter beyond it, unless `stop` says otherwise. The tool travels `safeHeight`
above the standing material, that is `safeHeight` + `above` over the surface. Where the list
asks what stands where a facing cuts (`aboveAuto`, and a later facing's), its area is the
rectangle grown by `stopPast` with `stop` `past`, and the rectangle itself otherwise; a
facing with `stop` `inside` leaves material in its corners and beyond its area, and is taken
there to take down nothing that stands, so that a later facing starts above that material.

A file without `stop` and `stopPast` is a facing on the edge, which is how every facing was
cut before they came, and makes the same G-code.

`task` for a contour: a cut along the outlines of the regions.

| Field | Meaning |
|---|---|
| `type` | `contour` |
| `side` | `outside` (default): the tool runs its radius outside the regions, and inside their holes. `inside`: its radius inside the regions. `on`: its centre on the outlines. |
| `depth` | How deep the cut goes, greater than 0 and less than the stock's thickness; or `null` (default) for right through the stock, `throughCut` past its bottom. |
| `startDepth` | How deep the cut starts: the material above it, where the tool runs, is taken to be gone already, and the first pass goes down from there. 0 or more. A file is made only when it is less than `depth`, or than the stock's thickness in a cut right through. Default 0; may be missing, and is not written when it is 0. |
| `tabs` | Leave tabs across the cut, on the outer outline of each region. Default false. Their size is in the step's `setup`; in a cut that is not through they are no thicker than half its depth. |
| `tabsBy` | With `tabs`: `"spacing"` or `"hand"`, as for a flat inlay. Default `"spacing"`; not written then. Since version 12. |
| `tabsAt` | With `tabs` and `tabsBy` `"hand"`: tabs put where they are wanted, a list of `{ "shape", "ring", "at" }`, as for a flat inlay. The places are on the outer outline or a hole (`ring`) of a closed shape of the step. A drawn contour cuts its shapes as one area: an outline inside another of its shapes, or a hole another of them fills, is not cut, and a tab there is not left. Default none; not written when empty. |
| `tabsFree` | With `tabs` and `tabsBy` `"spacing"`: stretches of outline kept free of worked-out tabs, a list of `{ "shape", "ring", "from", "to" }`, as for a flat inlay. Default none; not written when empty. |
| `toolId` | A flat end mill, a ball end mill or a V-bit, or `null` when not chosen yet. |
| `fromModel` | The contour takes its heights from the model: see "A step tied to the model" below. May be missing. |

With an open line among the regions the whole contour is cut on the line, whatever `side`
says, the closed regions too. A line is cut from one end to the
other and back, a pass deeper each way: an end mill goes down along the stretch it cuts
next, at the ramp angle, and a V-bit or a ball end mill straight down. They get no tabs and no finishing pass.

With a V-bit the contour engraves a line. Half its width at `startDepth` is the tip's radius
plus (`depth` - `startDepth`) × tan(half the bit's angle), and that stands in for the tool's
radius under `side`: `outside` and `inside` put the edge of the line on the outline. The bit
goes straight down and round in passes of its row's stepdown, without a ramp or a finishing
pass. A file is then made only with a `depth`, without `tabs`, and with `depth` -
`startDepth` no more than the height of the bit's cone or its `fluteLength`.

A ball end mill engraves a round-bottomed groove in the same way, and is cut as a V-bit is:
straight down and round in passes of its row's stepdown, without a ramp, a finishing pass or
tabs, and a file is made only with a `depth`. The line is as wide as the ball makes it at
the depth of the cut (`depth` - `startDepth`): on a ball of radius R, 2 × sqrt(d × (2R - d))
at depth d, and its whole width from a depth of R down, as its straight flutes cut. That
width stands in for the tool's under `side`, as a V-bit's does. A ball end mill is held to
its `fluteLength` as an end mill is, lap by lap against the material that stands beside its
groove. No other step takes one: a pocket, a facing, a chamfer, a drilling, an inlay and the
cutting out of a plug refuse it in a sentence that says why.

`task` for a chamfer: the top edge along the outlines of the regions, bevelled with a
V-bit or rounded over with a corner-rounding bit.

| Field | Meaning |
|---|---|
| `type` | `chamfer` |
| `side` | `outside` (default): the material outside the regions has been cut away, and the bit runs there. `inside`: the regions are pockets or openings, and the bit runs inside them. |
| `width` | Width of the bevel seen from above. Greater than 0. Not used with a corner-rounding bit, which cuts its own radius. |
| `startDepth` | How deep the edge lies below the surface, as the edge of an opening in a pocket's floor: the passes are those of an edge at the surface, that much lower. The material above it is taken to be gone on both sides of the edge. 0 or more; the tip must stay above the bottom of the stock. Default 0; may be missing, and is not written when it is 0. |
| `tipClearance` | How far beyond its tip flat a V-bit's axis is kept from the outline. 0 to 5. Default 0.2; may be missing, and is not written when it is 0.2. Not used with a corner-rounding bit. |
| `toolId` | The V-bit or corner-rounding bit, or `null` when not chosen yet. Files written when a chamfer took a V-bit only have `vbitToolId` instead, which is read the same. |
| `fromModel` | The chamfer takes its heights from the model: see "A step tied to the model" below. May be missing. |

A V-bit's axis runs its tip-flat radius plus `tipClearance` from the outline, on the side
named, with the tip (`width` + `tipClearance`) / tan(half the bit's angle) below the
surface. The bevel is then `width` wide whatever the clearance, and the tip, which hardly
cuts, is in the air beside the edge. A larger clearance takes the bit deeper and further
out, so the bevel is cut higher up the flutes.

A corner-rounding bit's axis runs half its `tipDiameter` from the outline, so that the
side of its tip is on the outline, with the tip `cornerRadius` below the surface. The edge
is then a quarter circle of that radius, ending level with the surface.

In the G-code's header a corner-rounding bit is written as Fusion writes one: type
`radius mill`, with `CR=` its corner radius and `TD=` its tip diameter. Whether the
Carvera controller draws that type has not been checked.

A ball end mill is written in the header as a `ball end mill` with `CR=` its radius, as
before; its stored `tipAngle` is not written.

In the simulation a ball end mill is a ball as wide as the tool. What the simulation leaves
is held against a brute-force sweep of the same shape to 0.002 mm.

When a G-code file is read back (to check it or to simulate it), numbers are read as the post writes them: an optional minus, digits, and digits after a point if any, so no exponent (`1E1`), no plus sign, no bare point (`.5`, `5.`), and no `NaN` or `inf`; a word with such a number is refused.

`task` for a drilling: a hole at the centre of each region, as wide as the tool.

| Field | Meaning |
|---|---|
| `type` | `drill` |
| `depth` | How deep the hole goes, greater than 0, with its tip above the bottom of the stock; or `null` (default) for right through the stock: `throughCut` past its bottom and on by the length of the point, half the drill's diameter / tan(half its `tipAngle`), so that the hole is full width where it leaves the stock. |
| `depthOf` | What `depth` is the depth of. `point` (default): the drill's point, so that the hole is full width a point's length less deep. `full_width`: the hole at its full width, so that the point ends a point's length deeper, which must still be in the stock. Nothing to a hole right through, or to an end mill. May be missing, and is not written when it is `point`. |
| `startDepth` | How deep the holes start: the material above, over each hole, is taken to be gone already, and the drill comes down fast to there. `depth` is still measured from the surface. 0 or more. A file is made only when it is less than the depth the tip ends at, or than the stock's thickness in a hole right through. Default 0; may be missing, and is not written when it is 0. |
| `pause` | Whole seconds the tool waits out of the hole after each lift between two pecks, 0 to 30. Default 0; may be missing, and is not written when it is 0. |
| `toolId` | The drill, or a flat end mill, which is plunged straight down and has no point; or `null` when not chosen yet. |
| `fromModel` | The drilling takes its heights from the model: see "A step tied to the model" below. May be missing. |

A hole is at the centre of area of its region's outer outline, whatever the region's shape
and size. The regions are not joined first as for other operations: two that overlap
are two holes, and two with one centre are one. The holes are drilled nearest first,
from the stock's bottom-left corner. The drill goes down at the `plunge` of its cutting row, by the row's
`stepdown` at a time; between two such pecks it goes up at full speed to `plungeClearance`
above where the holes start, waits there for `pause` seconds, written as `G4 S` and the
seconds on a line of its own, and goes back to 0.5 mm above where it stopped. The row's
`feed` and `stepover` are not used. A file is refused when a drill's tip ends more than its
`fluteLength` below where it starts to feed, `plungeClearance` above `startDepth` and
no higher than the surface, or an end mill's more than its `fluteLength` below the
surface. In the simulation a drill is its cylinder with a cone of its
`tipAngle` for a point.

`task` for a lathe profile: a part's outline turned with flat end mills, roughed and finished,
while the bar turns. Since version 31. The step holds no shapes (`regionIds` is empty): it names
its part. Lengths along the bar count from the part's low end, the one towards the chuck.

| Field | Meaning |
|---|---|
| `type` | `lathe` |
| `model` | The id of the placed part among the design's `models`. |
| `from`, `to` | Where the stretch turned begins and ends, mm from the part's low end, 0 to 100000. Each may be missing, and is not written then: the part's own end. A stretch that does not end further along than it begins, or goes past the part, is read and refused where the step is built. |
| `clearingToolIds` | Flat end mills, in the order they are used: each cuts only what those before it left. Default empty, which gives no file. |
| `allowance` | What the roughing leaves for the finish, on radii and on shoulders, mm, 0 to 2. Default 0.2. |
| `ridge` | The most the finish leaves standing on a cone or a dome, mm, 0.005 to 0.5. Default 0.02. |
| `faces` | The faces it cuts, the bar turned only as far as they need. Since version 33. Missing, and not written, for a part turned all round. With it `from` and `to` are kept and not used. |

`faces` of a lathe profile:

| Field | Meaning |
|---|---|
| `moves` | `along`: the bar is held still for each line along it. `round`: it rocks under the mill over curved faces, and is held still for flat ones, for hollows and for what the rocking leaves. Default `along`. |
| `picked` | The faces, each `first`, `count`, `area` and `middle`. Default empty, which is read and refused where the step is built. |
| `picked[].first`, `count` | The face's run of triangles among those of the body placed, `first` counted from 0. A run past the last of them is read and refused where the step is built. |
| `picked[].area`, `middle` | The area of that run, mm², 0 or more, and its middle by area, `[x, y, z]` in the axes of the model's file, both of the part at the size it is placed at (`scale`). They tell a part that is read otherwise since: where the area is off by more than 0.01 mm² and a thousandth of it, or the middle by more than 0.02 mm, the step is refused and the faces are to be picked again. |

A profile whose stretch goes to an end of the part leaves a stem past it until the part is parted off:
half as thick as the part beside that end, and 2 mm across at the least. So at the part's low end, and at
its far end where something holds the bar there (`base.farEnd`). At a free far end all the bar past the
part is turned away. Up to version 34 the profile had a `neck` for the far end, 2 by default.

A part whose surface has gaps, a side that one triangle only has, is read, and a step on faces of it is
refused where it is built.

`task` for a parting off: the slot that cuts a part off the bar at one of its ends, the bar turning.
Since version 31. It holds no shapes either.

| Field | Meaning |
|---|---|
| `type` | `part_off` |
| `model` | The id of the placed part, as for a lathe profile. |
| `toolId` | A flat end mill, or `null` when not chosen yet. |
| `neck` | How thick the bar is left at the part's end face, mm across: 0.5 to 50, or 0, which cuts right through and is refused where nothing holds the bar's far end. With `end` `far` also below 0 to -1: right through, the tip as many mm past the bar's axis beside the end face. Default 2. |
| `end` | `far` for the part's end away from the chuck, which is refused where nothing holds the bar there. Missing, and not written, for `chuck`, the low end. |

`task` for a cut along grooves: picked grooves that wind round a part, cut while the bar turns. Since
version 34. It holds no shapes either. No lead, hand or number of starts is said: a groove is found in
the part each time.

| Field | Meaning |
|---|---|
| `type` | `grooves` |
| `model` | The id of the placed part, as for a lathe profile. |
| `picked` | A point `[x, y, z]` of the middle of each groove, at any depth, in the axes of the model's file, the part at the size it is placed at (`scale`). Default empty, which is read and refused where the step is built, as are a point that lies in no groove and grooves that are not alike in length, width and depth. |
| `clearingToolIds` | Flat end mills, ball end mills and V-bits, in the order they are used: each goes only where those before it left something. Default empty, which gives no file. |
| `ridge` | The most that may stand between ways side by side, mm, 0.005 to 0.5. Default 0.02. |
| `twice` | `true` where the last pass of each way is run twice. Missing, and not written, for once. |

`task` for a thread on the bar: an outside thread, by its numbers on a round peg of a part or as it
is drawn on the part, cut with a V cutter while the bar turns. Since version 36. It holds no shapes either. Its size is said as that
of the thread in a hole, below: a line of a table is known by its diameter and pitch.

| Field | Meaning |
|---|---|
| `type` | `bar_thread` |
| `model` | The id of the placed part, as for a lathe profile. |
| `from`, `to` | Where the thread begins and ends, mm from the part's low end, as for a lathe profile. Missing, and not written, until a peg is picked or they are typed, which gives no file. |
| `drawn` | A point `[x, y, z]` of a thread drawn on the part, in its groove, in the axes of the model's file as `picked` above. The thread is then cut by the drawing's numbers, and of this table `from`, `to`, `diameter`, `pitch`, `hand`, `starts` and `fit` are kept but not used. Missing, and not written, for a thread by its numbers. |
| `diameter` | The thread's outer diameter by its name, 1 to 30. Default 3. |
| `pitch` | 0.2 to 4, and under half the diameter. Default 0.5. |
| `hand` | `right` (default) or `left`. |
| `starts` | How many grooves run side by side, 1 to 8. Default 1. |
| `fit` | `as_bought` (default), thinner by the middle of the standard's class for screws, 6g or 2A; or `exact`, by the thread's own numbers. |
| `thinner` | How much thinner it is cut besides, mm across, -0.2 to 0.5. Default 0. |
| `toolId` | A V-bit of 60° or less, or `null` when not chosen yet. |
| `ridge` | The most that may stand between passes at the root and up the flanks, mm, 0.005 to 0.5. Default 0.02. |
| `twice` | As for a cut along grooves. |

A number outside these ranges is refused as the file is read, in words. Speeds and depths come
from each mill's cutting row, and `rowProfiles` and `cutOverrides` apply as to any step. Of the
step's `setup` only `safeHeight` and `plungeClearance` touch a cut made while the bar turns, and
along grooves and a thread the angle a mill goes into the material at.
All four need the stock held on the 4th axis: with it on the bed the file is read and the step is
refused. A list that holds one of them not suppressed is laid from the axis from its first
stock, every step of it: what is left between sides, what still joins and the tabs held are not
worked out for it.

`task` for a thread: a screw thread milled with a thread mill in a hole at the centre of each
region, the hole drilled before. Since version 20. Every field is written.

| Field | Meaning |
|---|---|
| `type` | `thread` |
| `diameter` | The thread's outer diameter, mm, 1 to 30. Default 3. |
| `pitch` | mm from one turn to the next, 0.2 to 4, and under half `diameter`. Default 0.5. A thread of a table (ISO metric coarse and fine, UNC, UNF) is these two numbers: the file names no standard. |
| `hand` | `right` (default) or `left`. |
| `depth` | How far below `startDepth` the tool's end goes, greater than 0; or `null` (default) for right through the stock, past its bottom by the pitch and `throughCut`, so that the last turn is whole. |
| `startDepth` | How deep the holes start, 0 or more: the material above, over each hole, is taken to be gone already. Default 0. |
| `hole` | The width the holes were drilled, mm, greater than 0; or `null` (default) for the thread's usual drill: its table's, else `diameter` − `pitch` to 0.1 mm. |
| `holesThere` | The user says the holes are there, drilled by hand or by another program: the stock is not asked for them (see below). Default false. |
| `passes` | Passes in the radius, 1 to 10, of equal area; or `null` (default) for the tool's cutting row's `passes`, else 2. |
| `spring` | The last pass is run again. Default true. |
| `looser` | mm added to the thread's diameter, −0.2 to 0.5: the circle the tool runs on goes out by half of it. Default 0. |
| `toolId` | The thread mill, or `null` when not chosen yet. |
| `fromModel` | The thread takes its holes from the model: see "A step tied to the model" below. May be missing. |

The tool goes down the middle of each hole to the bottom, out to the wall on half a circle
rising a quarter of the pitch, round the wall in half turns of `G3` with `Z` rising half the pitch
each, until its end is at `startDepth` or above, and back to the middle on half a circle: a right
hand from the bottom up, a left hand from the top down, always counter-clockwise, which with
the spindle turning clockwise is climb milling. The circle its centre runs on is the
thread's, less the cutter's radius, taken back for the loss on a small circle as far as the
tooth's tip reaches past the thread's root (`tipFlat`); the passes before the last are on circles
between the hole's wall and that one. The row's `feed` is the feed at the centre for the thread
the tool is sold for (`threadDiameter`): each pass keeps the feed at the teeth the same and is
written with its own feed at the centre. The row's `plunge` takes the tool down the middle; its
stepdown and stepover are not used. A file is refused when the tool has more than one row of
teeth, teeth of another angle than 60° (a `tipAngle` more than 0), a flat on its teeth too wide
for the pitch, is not narrower than the hole, reaches less deep than the thread
(`shoulderLength`, else `fluteLength`), or when the hole leaves nothing to cut ("The hole is 4 mm
wide: nothing is left for an M4 thread.": an ISO metric coarse thread is named by its diameter
alone, any other by its name). It is refused too when "Looser by", less than 0, is what leaves the
tool no circle to run on ("Looser by -0.2 mm leaves \"…\" no room to go round inside an M4
thread: make the fit less tight."); when a pass would cut more than half the tool's width into
the wall, from where the pass before left it, or the drilled wall for the first ("The first pass
would cut 1.77 mm into the wall of the hole, more than half the width of \"…\", 1 mm. Drill the
hole wider or take more passes."); when a pass's centre would be fed under 1 mm/min ("On its
circle of 0.425 mm, \"…\" would be fed only 0.5 mm/min at its centre to keep its teeth at 2
mm/min: choose a narrower thread mill, or give its row a faster feed."); and, where the tool
gives a `neckDiameter` and the thread is longer than its teeth are tall (`teethRows` × the
pitch), when the neck on the last pass would reach past the hole's wall ("The neck of \"…\" is
2.6 mm wide: on the last pass it would rub the wall of the 3.3 mm hole above its teeth. Choose a
thread mill with a slimmer neck."). A hole narrower than the thread's smallest bore is warned
of, with what the first pass cuts ("The hole is 3 mm wide, under the 6.65 mm M8×1.25 wants at the
least: the first pass cuts 0.88 mm into the wall."). The step's panel is given the same passes
and feeds as the file is written with. In the simulation a thread mill is its cylinder, which
leaves the hole at the thread's outer width; the thread itself is not drawn.

The holes are looked for in the stock as the steps before leave it, and the step is built on
that stock in the list. Over a disc as wide as the cutter at each centre, every cell has to be
cut down to 0.2 mm below where the tool's end goes in a blind thread, so that the tool stops
short of the floor, and right through in a thread right through or where that is past the
stock's bottom (each to within 0.02 mm). A hole whose centre is not cut below `startDepth` is no
hole; one cut at its centre but with the stock standing at `startDepth` within the disc is too
narrow, and its width is said "about", to the grid; any other is too shallow, and the shallowest
over the disc is said. Each such hole is refused with where it is and what to drill, the first
three of them and how many more. The steps that made the holes, and that took the material
above `startDepth` over them, are named in "Run this after". Built by itself, on a stock that is
not known, the step says that the holes could not be checked, and is made. Where holes are
not ready and steps above in the list could not be made, a last refusal names them, as
"\"Drill\" further up the list could not be made, so the holes are looked for without it.": the
hole may be missing because of them. With `holesThere`
the stock is not asked, the step is built by itself, and the file's notes say what it counts on:
each hole that wide and at least that deep, or right through; of holes of a part of several
widths or depths, "as wide and as deep as the part has it".

`task` for finishing to the model: a part's slopes and curves gone over with a ball end mill, down
to the part. Since version 30. Every field is written. Its path is written point by point as it
was worked out, with no arcs, so that the file keeps off the part as the path does. The material
standing over the path is measured on the stock as the steps above leave it, and the file says
where more stands than the tool's `stepdown`. Of a bar on the 4th axis no file is made of it yet.

| Field | Meaning |
|---|---|
| `type` | `finish` |
| `along` | Which way the passes side by side run, as the material lies on the machine: `x` (default), left and right, or `y`, to and from the front. A pocket's `longer` is refused as the file is read. |
| `ridge` | How high a ridge may stand between two passes, mm, more than 0. Default 0.01. The stepover is not kept: it follows from the ridge and the ball, and the row's own is not used. One typed for the step's tool in `cutOverrides` is refused when the step is built. |
| `everything` | `true`: goes over everything inside its shapes. Default `false`: slopes and curves alone, with flat floors and upright walls left as they are. |
| `toolId` | The ball end mill, or `null` (default) when not chosen yet. Any other kind of tool is refused when the step is built. |
| `fromModel` | `{ "toModel": {} }`: such a step is always tied to the model and always goes down to the part, so one written without either is read as with both. Its shapes are the part's outline, for all its slopes, or single `surface` shapes; any other is refused. An `allowance`, a `start` or a `deepest` in `toModel` is refused when the step is built. `leave`, `margin`, `levels`, `levelCuts`, `starts` and `depths` are kept and not used, and a width typed for its shapes is refused. |

It is built on the stock as it stands when the list gets to it, counts as clearing no floor for the
steps after it, and is refused where the part's file is not read. With a bar on the 4th axis it
waits.

#### A step tied to the model

A pocket, contour, chamfer, drilling or thread with `fromModel` in its `task` is tied to the model:
its shapes are a model's, and it cuts each from the top to the floor that the shape's
`feature` gives, made into depths below the stock's surface (`start` = thickness - `top`, 0
where `top` is missing; depth = thickness - `floor`). A floor within 0.000001 mm of the
stock's bottom is cut right through, `throughCut` past it. A depth typed for a shape
(`depths`) ends its cut in place of the floor. A drilling goes down to the
point of a hole that ends in one, and is refused for a shape that gives no hole's width
("Shape 47 is a hole whose width the part does not give, so it is not drilled."). The side a contour or chamfer runs on is the shape's:
inside an area or a hole, outside an outline, the `side` of an edge; a chamfer is as wide as
its edge, or as its width typed (`widths`). An edge along part of its rim (`edge.along`) a
chamfer cuts along its stretch alone: each pass from one end to the other, the bit lifted
between; where the part goes on past an end, the bit stops short of it so as not to cut
into it, the file's warnings saying how much of the bevel it leaves there, and the step is
refused where it could run nowhere along the stretch so. The check against the part judges
it by its band beside the stretch, and a width typed wider asks for that band alone. A
plain edge, which has no width of its own, a
chamfer bevels from its line's height at its V-bit's angle (45° where none is chosen yet),
as wide as its width typed or else the task's own `width`, the foot as much below the top as
that width over the tangent of the angle; a corner-rounding bit rounds it to its
`cornerRadius`, any width typed for it unused (not refused) while that bit is chosen. The `depth`, `startDepth`, `side` and `width` typed into the task are kept and not
used while it is tied, and are used again if `fromModel` is taken away. Finishing to the model is
always tied (its `task`, above). Any other step with `fromModel` is refused.

A thread tied to the model (since version 20) takes, as a drilling does, the round holes of a
part, and areas with one: any other shape is refused ("Shape 11 is an area with no round hole,
which a thread with depths from the part does not cut."), and a shape whose centre lies outside
the stock is left out ("… so it is not threaded. It is left out."). Each hole is threaded at the
centre of area of its outline, as wide as the part has it (`feature.hole.diameter`), from where
its material begins; two of one width on one centre are one hole. How far the thread goes in
it: a hole right through the stock, past its bottom by the pitch and `throughCut`, as a thread
right through; one through a part lifted off the stock's bottom, one with a flat floor, and one
ending in a point, whose floor is where its full width ends, to 0.2 mm short of the part's bottom
or that floor, the hole being needed down to it; one whose floor is the stock's bottom, to 0.2 mm
short of it, the hole being needed only as deep as the tool goes, which no drilling could make
otherwise. A depth typed for a hole (`depths`)
is where its full width ends, in place of the part's; at or past the stock's thickness the hole
is threaded right through. A start typed (`starts`) is where it starts. `leave` is not used: the
hole is the part's. The task's `depth`, `startDepth` and `hole` are kept and not used while it is
tied; the thread, its hand, `passes`, `spring`, `looser`, `holesThere` and `toolId` are. A
shape that gives no hole's width is refused ("Shape 47 is a hole whose width the part does not
give, so it is not threaded."). A
hole the thread mill does not go into, or that leaves nothing of the thread, is refused naming
it ("Shape 43 is a hole 3 mm wide, and \"M4×0.7 Thread Mill 12 reach\" is 3.15 mm across its
teeth: it does not go in."). Its holes are looked for in the stock as a drawn thread's are, each
with its own width and depth. The thread bores the hole out past the part's wall to the thread's
outer width: once the step has been made and cut, the check against the part takes that ring,
from the hole's top down to where the part has the hole go, no lower than the step really cut
and only where the part stands no higher than the hole's top, as no cut into the part, where the
stock before the step stood no more than 0.05 mm below the part's top (so a cut an earlier step
made into the wall stays a cut into the part), and the
file's notes say so once: "Shape 56 is threaded wider than the part has it, to the thread's
outer width, 7 mm: the check against the part takes that as asked for." A thread that goes
below the hole's floor, as by a depth typed deeper, still cuts into the part, and is said to.

| Field | Meaning |
|---|---|
| `leave` | Material left above each floor, mm, 0 to 10. Not written by version 19 but where an outline keeps areas without a `key` (from before version 10): a version 18 file's `leave` is turned into ends typed as it is read (see the version 19 note above), and only there is it kept, and honoured as it was, on what is cut to a floor, not on what is cut right through or to the part's bottom. The page says so in a line, with a button that takes it away. Default 0; not written when 0. |
| `margin` | Of a pocket on a part's outline: how wide a ring round the outline it clears too, mm, 0 to 1000, down to the part's lowest level open to the side, so that what a round bit leaves at the end of its run falls in the waste. With `levels` picked on the outline, only beside the edges where the picked levels open to the side run out to the outline, down to the lowest of those levels, and none where no picked level is open. The areas and the ring keep off the other parts' outlines, and the ring within the stock. 0 keeps the tool within the outline, as where another part or a clamp lies beside it. A margin narrower than a tool's radius is warned of; one as wide as it is not. Of an area written before version 8 that is open to the side, 0 keeps the tool within the part, and any other lets it run as far as the area was written. Default 6; not written when 6. |
| `levels` | Of a pocket on a part's outline: the levels it clears, by the outline's shape id, each the `key` of an area the outline keeps, at most 10000 to an outline, none blank or longer than 255 characters: `{ "13": ["area@15.00,0.00,-7.00"] }`. An outline without an entry has all its levels cleared. An entry with no keys is read as none, and never written. A key that no area of the outline has is a level lost, as a shape not in the model's new file is: it is cut by nothing, and the step says so; where none of an outline's picked levels is left, the outline has nothing to cut. A level picked without the level its `top` is the floor of is cut from the stock's surface, unless a step before it in the list, tied to the model and not suppressed, clears down to that floor; then from its `top`, as with all levels picked. Entries for shapes the step does not hold mean nothing. Not written when empty. |
| `depths` | Of a pocket, a contour, a drilling or a thread: by shape id, the depth typed for the shape, mm below the stock's top, where its cut ends in place of where the part has it end: `{ "13": 16.5 }`. It is taken to the thousandth of a mm, as the G-code writes it, before anything is judged of it. Where the cut starts stays the part's, unless `starts` says otherwise, and nothing is left above it: a depth typed short of the part's floor leaves that much standing on it, and a step that comes to that floor starts that much higher. At or past the stock's thickness the cut goes right through, to the depth typed, and takes the tabs, the spoilboard and the rest of any cut right through; the spoilboard's word says how far past the bottom it goes. A cut the part has right through, typed shorter, is not through and leaves no tabs, and the file's notes say so. A depth typed at or above where the cut starts leaves the shape nothing to cut, said as any such shape is. A floor typed below the part's cuts into the part, which the check against the part says, as of any step tied to the model. Of a drilling (since version 15): a hole ending in a point is moved whole, the drill's point to the depth typed; a flat one has its floor there; a hole the part has right through has its full width end there, the point below it; typed at or past the stock's thickness any hole goes right through, its full width to the depth typed and the point past it. In the file each is a number more than 0 and at most 100000; the build refuses one more than 2 mm past the stock's bottom (the most `throughCut` may be; both to the thousandth), one for a pocket on a part's outline, whose levels are each cleared to their own end (`levelCuts`), and any for a chamfer, so that a file whose stock was made thinner since still opens. Entries for shapes the step does not hold mean nothing; the page drops them when a shape leaves the step. Since version 14. Not written when empty. |
| `widths` | Of a chamfer: by shape id, the bevel's width typed for an edge, mm seen from above, in place of the part's: `{ "15": 1.25 }`. It is taken to the thousandth of a mm before anything is judged of it. The bevel keeps its top and slope, and its foot on the edge's line goes as much deeper as it is wider; its passes, its layers, how deep the tip runs and the note of what to cut before follow it. A bevel typed wider than the part has it is asked for: once the chamfer has been made and cut, the check against the part takes its band, down to its slope but no lower than the chamfer really cut, as no cut into the edge's own part, and the file's notes say so once; a cut deeper than that, beside the band, into another part, or into a wall of the part standing above the bevel's top, is still a cut into a part, and a chamfer that could not be made asks nothing. A bevel typed narrower than the part has it leaves material of the part's bevel, which is no fault, and the file's notes say so once. Of a plain edge, which the part has as 0 wide, the width typed (or else the task's `width`) is what it is bevelled to, at the V-bit's angle: always asked for as a bevel typed wider is, and the file's notes say so once, as "Shapes 8 and 9 are plain edges of the part, bevelled 1 mm wide as typed: the check against the part takes that as asked for."; rounded by a corner-rounding bit, its band is asked as a bevel of 45° as wide as the radius, no lower than the bit really cut. The build refuses a width for a rounded edge, which is as wide as its bit's radius, one rounded to nothing, one whose foot would go below the stock's bottom or that is wider than the stock's longer side (both to the thousandth, the most said), and any for a step that is no chamfer. In the file each is a number more than 0 and at most 100000, so that a file whose stock was made thinner since still opens. Entries for shapes the step does not hold mean nothing; the page drops them when a shape leaves the step. Since version 15. Not written when empty. |
| `starts` | Of a pocket, a contour, a drilling or a thread: by shape id, the start typed for the shape, mm below the stock's top, where its cut starts whatever lies above it, in place of where the part has its material begin: `{ "12": 3 }`. It is taken to the thousandth of a mm. In the file a number from 0 to 100000; the build refuses one not above the stock's bottom, one for a chamfer, and one for a pocket on a part's outline, whose levels each have their own (`levelCuts`). A start at or below the end leaves the shape nothing to cut, said as any such shape is. A pocket with one typed is cut on the stock as it stands when the list gets to it: material above the start is not refused, since it may have been cleared by hand, and a file that counts on earlier steps having taken it away says which in its `before` lines. Entries for shapes the step does not hold mean nothing. Since version 19. Not written when empty. |
| `levelCuts` | Of a pocket on a part's outline: by the outline's shape id, by a level's `key`, where that level's cut starts and ends as typed: `{ "13": { "area@15.00,0.00,-7.00": { "start": 2, "depth": 14.25 } } }`, each of `start` and `depth` optional, never both missing (such an entry is dropped as the file is read). `start` and `depth` are held as `starts` and `depths` are. It says nothing of which levels are cleared, which `levels` does. A level typed deeper than the part is cut into the part, which the check against the part says; typed at or past the stock's thickness, it goes through, as a shape does. Entries for shapes or keys the step does not clear mean nothing. Since version 19. Not written when empty. |
| `built` | By shape id, what each shape was cut as when the step was last generated: `[start, end]`, mm below the surface, the stock's thickness for a cut right through, or the depth typed past it, with 0 ≤ start < end ≤ 100000. For a chamfer, the edge's own top and foot below the surface, the foot as much deeper as a width typed is wider; of a plain edge, the foot its bevel or rounding has as cut, so that a width changed, the task's too, is a change. Entries for shapes the step no longer has are kept, and mean nothing. Not written when empty. |
| `builtLevels` | As `built`, of each level a pocket on a part's outline cleared: by the outline's shape id, by the level's `key`, `[start, end]`, so that a level's row can say "was". Since version 19. Not written when empty. |
| `builtStock` | The stock's thickness when `built` was last written, mm, more than 0: a cut kept as ending there, or past it, went right through. Not written with an empty `built`. Missing in a file written before it was kept: `built` is then taken as of the stock's thickness now. Neither it nor `built` changes what a step cuts. |
| `toModel` | Of a pocket on a part's outline or on its `surface` shapes: present, also as `{}`, where it clears down to the part, level by level, in place of its flat levels alone: `{ "allowance": 0.3, "start": 2, "deepest": 12 }`. `allowance` is the material left on the part, sideways and above, mm, 0 to 10, default 0; `start` where the levels begin, mm below the stock's surface, the material above it taken to be gone, 0 to 100000, default 0; `deepest` the greatest depth, mm below the surface, more than `start` and at most 100000, no level lying below it though the part does, missing for as deep as the part goes. None of them is written at its default. `leave`, `levels`, `levelCuts`, `starts` and `depths` are kept and not used while it is there (not refused); `margin` is used. It may go with `rest` ("only what is left"): at each level the pocket then cuts only what the stock, as the steps before it left it, still holds there, each level starting no higher than the material that stands over where the tool goes; where the stock at its place is not known the whole is cleared, and where nothing is left it cuts nothing, and says so. On any shape but a part's outline or a `surface` it is refused. Held to `surface` shapes in place of the outline it clears level by level only over them and as far beside them as the width of the widest end mill of the step, no deeper than the lowest `floor` of them less `allowance`, never into the part; all the surfaces of one part in the step are one clearing, and with the outline of the same part among the shapes the file is the outline's. `rest`, `start` and `deepest` hold for it as for an outline. It counts as clearing no floor for the steps after it. A file with such a pocket opened by an older app is refused in words there; no version was added for it. Its row runs from `start` to its deepest level, never through: until the levels are worked out, that is `deepest` where the part goes deeper, else the floor of the lowest flat area the outline keeps, and never nearer the part's own bottom than the step's tab thickness; one that starts at or below that has nothing to cut. It is cut level by level (slopes and curves as stairs one level high, never into the part, never through the stock) with no finishing pass along the walls, and its build is refused in a sentence where the part's file is not read. Refused on a contour, a chamfer or a drilling. Since version 18. Missing: its flat levels, as before. |

A step tied to the model with none of these is written `"fromModel": {}`.

Where each shape of a step is cut, or why it cannot be, is said by `shape_cuts` in
`crates/inlay-core/src/heights.rs`. A shape named twice in a step is cut once. It refuses
a step tied to the model unless every shape of it is a model's, each is of a kind the
operation cuts (a pocket: areas, holes and the outline, and the outline alone where it clears down to the part; a contour: any but a surface, a plain edge or an edge along part of its rim; a chamfer: edges, plain ones and those along part of a rim too;
a drilling: round holes, that is a `hole`, or an `area` with a `hole`), each begins no
higher than the stock's surface, a cut right through begins above the stock's bottom,
each depth typed is one the step takes (see `depths`), each width (see `widths`; of a plain
edge with no width typed, the task's `width` is held to the same: more than 0 to the
thousandth, its foot no lower than the stock's bottom, no wider than the stock), each start
typed (see `starts`), and each level's start and depth typed (see `levelCuts`). In any step it refuses a `lost` shape, a shape of
a part that does not fit in the stock or is no longer in the drawing, a part's shape in a
drawing that is scaled or mirrored, which would be scaled with it, and a model's shape in
an inlay, which is for drawn shapes.

The file of a step is not made while any of these is refused. A step tied to the model is
not cut to its heights yet, and is not made a file at all, rather than be cut to the depths
typed into it.

`task` for a glue-up: the plug or the inserts of an inlay glued into its pocket, by hand.

| Field | Meaning |
|---|---|
| `type` | `glue` |
| `inlayId` | The `id` of the step whose plug or inserts are glued in. It must be a V-carve or flat inlay of the project. |

A glue-up has no file, no tools and no regions; its `material` and `setup` mean nothing.
What it says is its place among the steps: when the stock is taken through them in order,
the steps after it find that material on the stock. A version of the app from before glue-ups
refuses a file that has one.

`task` for sawing a backer off: the backer of a glued-in plug sawn off, by hand.

| Field | Meaning |
|---|---|
| `type` | `saw` |
| `inlayId` | The `id` of the step whose plug is sawn off. It must be a V-carve inlay, or a flat one with `insertStyle` `backer`. |
| `leave` | How far above the stock's surface the saw leaves the plug standing. 0 or more. |

Like a glue-up it has no file, tools or regions, and says what it says by its place: the
steps after it find the plug `leave` high and nothing of its blank around it. It does
nothing before the inlay's glue-up.

`task` for a turn on the 4th axis, since version 25: `{ "type": "turn", "to": 90 }`. `to` is the
angle the bar is turned to, in degrees counted from how it first lay, whatever turns stand
above it, right-handed about X: at 90 the face first at the back is up, at 180 the face first
underneath, at 270 the face first at the front. It is kept from 0 up to 360 and to a
thousandth of a degree (360 is 0, and -90 is 270), and written so. Any angle is read. At
one that is none of 0, 90, 180 and 270, a slant, a facing of all of the bar is built, and a
drilling or a pocket tied to a part on the part's shapes of that very angle (see `key`):
a step on drawn shapes, on a part's shapes of a face or of another angle, or of any other
kind on a part's shapes, is refused there in words.
Refused as the file is read are a `to` that is no number, `about`, `angle`, `moves` or
`origin` beside it, and any other field. It
stands only in a project whose stock is held on the axis (`base.held`), and a turn by hand
only in one held on the bed.

`task` for a turn by hand: the material turned about the axes of the machine, as the
material lies when it is turned: turned over, so that the face under it comes up, stood on an
edge, spun on the bed, or more than one of these in one step. Since version 21; about `z`
and by 90 or 270 degrees, and `moves`, since version 24.

| Field | Meaning |
|---|---|
| `type` | `turn` |
| `about` | Of a turn of one move: `x`, `y` or `z`, the machine's axis it turns about, X to the right, Y to the back, Z up. |
| `angle` | Of a turn of one move: `90`, `180` or `270` degrees, right-handed about the axis. About `x`: by 90 the edge at the back comes up, by 180 the material is turned over and the front edge goes to the back, by 270 the edge at the front comes up. About `y`: by 90 the edge on the left comes up, by 180 it is turned over and the left edge goes to the right, by 270 the edge on the right comes up. About `z` the material only spins on the bed, the same face up: by 90 counter-clockwise seen from above, the edge on the right going to the back, by 180 half round, by 270 clockwise, the edge on the right going to the front. |
| `moves` | Of a turn of more than one move, in place of `about` and `angle`: `[{ "about": "x", "angle": 270 }, { "about": "z", "angle": 90 }]`, done in order, each `about` and `angle` as above, about the machine's axis as the material lies when that move is made. One move or more. |
| `origin` | Optional, since version 22, on one turn over (about `x` or `y` by 180, or moves that come to it) only. `{ "hole": 2, "second": 3 }`: the files after the turn, up to the next turn, are measured in X and Y from the centre of the locator hole cut for shape `hole` (see locating holes below), as the material lies once turned; `second`, optional, a second locator hole to set the angle by. Shapes are named by their ids, whole numbers. Missing (or `null`): X0 Y0 taken on the stock, as before. Not written when missing. |

An agent's `step_add` and `step_update` may give a turn as `about` and `angle`, as `moves`, or as the
faces to be up and at the front; none of that is a field of the file, which always holds the fewest
moves, so that the page and an agent write the same turn.

A turn is kept as where it takes the material, and written as the fewest moves that take it
there: one move as `about` and `angle`, as every turn written before version 24 is, so that
such a file is written back as it was; two as `moves`. No more than two are ever needed.
Where two ways are as short, the one written is always the same: first the move that brings
up the face that ends up (tipped or rolled up, or for the face underneath turned over about
`y`), then a spin about `z`. Moves that come to no change are a turn all the same: it begins
a side and ends a file, and says the material lies as it lay; it is written as
`[{ "about": "z", "angle": 90 }, { "about": "z", "angle": 270 }]`.

Any other axis, any other angle, `moves` beside `about` or `angle`, an empty `moves`, a move
with a field other than `about` and `angle`, and an `origin` on a turn that is not one turn over about
`x` or `y` are refused as the file is read, in words that say what is taken. So is a field a
turn does not have (any but `type`, `about`, `angle`, `moves` and `origin`), in words that
name it: a later form of the turn is never read as part of it. Like a
glue-up it has no file, tools or regions, and says what it says by its
place. It ends a file, as every step by hand does. A suppressed turn does nothing.
An `origin` of another form (`"corner"`, a hole named by text, a field other than `hole` and
`second`) is refused as the file is read, in words.

A side is numbered by the turns: the steps before the first turn are cut from side 1, and
each turn that counts begins the next side, side 2, side 3, whichever face it brings up. A
suppressed turn does not count. The turns above a step, in order, say how the material
lies for it: about `y`, a place `x, y` at `z` under the top lies at `w - x, y` and `-t - z`,
with `w` the stock's width and `t` its thickness; about `x`, at `x, h - y`, with `h` its
depth; about `x` then about `y`, at `w - x, h - y` and `z`: side 3, with the face first up
up again and the cuts of side 1 on it. The shapes stay where they are drawn on the
material: a step after a turn is built from them as they lie, each outline cut the same way
round as before the turn, and its file is measured from the work origin taken on the stock
as it lies then.

A spin about `z` begins a new side too, though the same face is up. A spin half round lies
as the turns over about `x` and then about `y` do, and is built as they are. Spun a quarter
round, the page turns with the material: by 90, a point `x, y` of a page `w` wide and `h`
deep lies at `h - y, x` on a page `h` wide and `w` deep. Drawn shapes and the part's shapes
are cut at their place in the material, each outline the same way round, its tabs where
they were put.

A quarter turn about `x` or `y` stands the material on an edge: it is then as thick as it
was wide (about `y`) or deep (about `x`), and every depth, the stick-out and a cut below the
bottom are read against that thickness. The page up is the edge's (see the shape's `key`):
only the part's shapes of that edge lie on it, and a step on drawn shapes there is refused
in words, as an edge has no page to draw on yet. A step tied to a part is built on an edge
for a part turned in its place by a whole number of quarter turns and standing inside the
material; any other is refused in words. With an edge up the cuts are held against the
part as that edge sees it, each place (`at`) on that edge's page, and material left is said
from an edge only where more than a cell of it stands. Where the part's map for that edge is
not at hand, the side is named to the end of the list, in words and in `notCheckedOn`. With an
edge up at the end of the list, what is left between the sides, what still joins and the tabs
held are not said, in words and as `betweenUnsaid` (`endsOnEdge`). Nor are they in a list on the
4th axis that turns the bar to a slant, wherever it ends (`hasSlant`): each step with tabs says
that they are not checked, and material left is said only where more than two cells of it stand.
A side at a slant has its `face` null and its `angle` beside it, as the `angle` of every side of
such a list is, and its cuts are held against the part as it is seen from there. Each place (`at`)
of it, on its steps too, is on the page of the bar as it lies turned to that angle, the one
`seenAtAngle` gives the stock on: X along the bar from the first jaws' tips, Y to the back from the front of
the bar as it is seen there, mm. Where the part's map for that slant is not at hand, or no step cut
anything from it and the list goes on to another angle, the side is named in `notCheckedOn`. In any other list, with a face up they are said,
also after a cut on an edge: a thickness with an end that such a cut made is known to a cell, and
is given with what it is said to (`saidTo`; `thickestSaidTo` for a joint's thickest, `leftSaidTo`
for what is left of a tab) and, where it is no more than that, as `perhapsCutThrough`. A place
left between with such an end gives its least as `thinnest`, the one to read there, and beside it
`thickestAt` and `thickestSaidTo`, where its thickest stands and what that is said to. Of the part,
`thickest`, `thickestSaidTo`, `at`, `between` and `lastCut` are of the thickest place, and
`thinnest`, `thinnestAt` and `saidTo` of the least at such places. At one, `shortBy` is the least
that stands and `meets` the depth that first meets the edge's cut, not one that clears it
everywhere. `brokenIntoBeside` says the face's cut has already broken into the edge's beside the
place: all that stands there is said, often only the wall of a round hole, and it has no `lastCut`,
no step being told it stops short of it. A glue-up, a sawing off and an
inlay's steps are refused with an edge up, and after a
step that cut the material standing on an edge. Locating holes, and the files of a side
measured from a locator hole, are refused where a quarter turn (by 90 or 270) counts above
them, a turn that only turns the material over or spins it half round not counting as one;
pin holes before a turn that is not one turn over are refused on the step.

The stock is carried through every lie: each side's cuts are kept in the frame they were
cut in, and the side that comes up is lowered by what the sides at right angles to it took,
cube by cube on one grid fixed in the material, never to less material than stands and up
to a cell more. A hole into an edge that breaks out of no face up is not seen from above;
it shows again when that edge comes up.

In a list with a turn that counts, every file cut from the stock says its side in its name
(`Plate-01-side-1-stock.cnc`) and in its header. A file of side 1 says only `(Side 1 up)`,
and is otherwise the file of the same list without the turn. A file after a turn says the
side with how the material lies, that X0 Y0 and Z0 are taken on the stock as it lies now,
and, with Z0 on the top, that its depths count on the stock being as thick as the project
says, the thickness as the material lies: its width or its depth where it stands on an edge. How the material lies is one line, as it always was, where only turns over and a
spin half round could bring it so (`(Side 2 up, turned over about Y: the left edge is now on
the right)`). Anywhere else it is the side, where the material ends up, and the moves of the
turn that began the side, numbered, the faces named as the material first lay:

```
(Side 2 up)
(Up: the front edge. At the front: the left edge.)
(From side 1, turn it by hand:)
(1. Tip it away: the front edge comes up.)
(2. Spin it a quarter left: the left edge comes to the front.)
```

The file's name says the side alone, never an edge. A plug's or an insert's file, cut on a
board of its own, says no side. A list with no turn that counts names and writes its files
as it did before turns.

What a step after a turn takes from steps of the other side is nothing: a rest pocket, a
run-out through a level's mouth or a facing above the surface counts only the steps since
the last turn. Not built yet, and refused in words on the step: a step on a part's shapes
after a turn of a kind other than a pocket, a contour, a drilling, a thread or a chamfer; an
inlay whose glue-up or sawing stands after a turn its pocket stands before; steps on either
side of a turn exported as one file. The cuts after a turn are held against the parts as
the side up sees them, but with an edge up (see above).

With an `origin`, the files after the turn up to the next take X0 Y0 on the centre of the
hole as the material then lies, and Z0 as the stock's origin says; the X and Y of the
stock's origin are not used there. Their cuts land where they would with X0 Y0 on the
stock: only the numbers move. In place of the line that X0 Y0 and Z0 are taken on the
stock, the header names the hole (how wide, and where it lies from the left and front
edges of the stock as it lies now) and where the second lies from it in X and Y, or that
there is none and the angle is set against an edge of the stock; what to do before says
to set X0 Y0 on the hole's centre. No file probes: the operator finds the centre. Refused
in words on the files after the turn: a hole whose shape is no longer in the drawing or
is an open line, one no locating holes for the probe above the turn are cut for (not
suppressed), and a second that is the first. Said as a problem on the turn (`locator`),
from the stock as the side it brings up sees it, with what the other side cut beneath: a
hole not open there (cut blind from another side, cut away, or not cut); one whose edge
comes within 2 mm of the stock's edge as it lies, or runs off it; and one round which,
within 2 mm of its edge, less than 2 mm of material stands, or less than the stock is
thick where it is thinner. At each place round it what stands is the lesser of how high
the top stands above the hole's floor and how thick the material is there, so that a
pocket cut round a hole from the other side counts as much as one cut from above.

`task` for locating holes: a hole at the centre of each of its shapes (the centre of area
of its outer ring), `diameter` wide whatever the shape's own size. Since version 22.

| Field | Meaning |
|---|---|
| `type` | `locate` |
| `with` | `probe`: locator holes, for a turn's `origin`. `pins`: holes for dowel pins, each cut beside its mirror about the line of the next turn that counts below the step (`x = w/2` for a turn about `y`, `y = h/2` about `x`, the stock as it lies; a hole on that line is cut once). |
| `diameter` | mm, greater than 0. Default 6 with the probe, 4.1 with pins. |
| `depth` | mm at full width, greater than 0; or `null` (default) for right through the stock. Pin holes always go right through, and a `depth` with `pins` is refused. |
| `boardDepth` | mm, greater than 0, default 6: how deep pin holes go at full width into the board under the stock. Written with the probe too, and used only with pins. |
| `toolId` | A drill as wide as the holes (to within 0.01 mm), which drills them, or a flat end mill narrower, which clears each as a pocket on a circle of the holes' size. A flat end mill as wide as the holes or wider, and any other tool, is refused in words. |

All fields are written. An unknown `with`, a `depth` with pins and a size not above 0 are
refused as the file is read, in words. Pin holes with no turn below them are refused on
the step. After a turn, the holes are cut where the shapes lie as the material lies.

Pin holes have a second file, as an inlay's plug: the same holes, at the same X and Y from
the same X0 Y0 as the step's own file, `boardDepth` deep into the board the stock is to lie
on, with Z0 on the board's top whatever the stock's origin says. It is cut before the stock
is laid on, says no side, and is named as the board's (`Plate-01-Pins-board.cnc`). It is
cut with the tools' rows for the stock's material, which its notes say: no setting says
what the board is made of. Locating
holes are never glued in nor sawn. The files after a turn whose stretch before holds pin
holes (not suppressed) say in their header that the stock lies on their pins.

## G-code of cuts while the bar turns

The files of a bar on the 4th axis turn it with `G0 A90.000`, alone on its line, at the
height of travel. The core can also write and read a cut that turns the bar as it goes.
**A lathe profile and parting off make such files.** No such cut has been run on a machine
yet. The cut changes neither the project file
nor the tool library.

- **The cut** is a `G1` with an A, beside X, Y, Z or alone. The words stand in the order X, Y,
  Z, A, F, each only if it changes, A on every cut that turns the bar. X, Y, Z and A have three
  places. Y0 and Z0 are on the axis. The angle may go past one turn.
- **`G93`** stands alone on its line before the first cut of a stretch that holds such a cut,
  and `G94` after its last. A stretch ends where the bar is turned alone, where its angle is
  called back, and where the tool is changed or stops.
- **A lathe profile on picked faces** with the mill along the bar (`faces.moves` `along`) has no
  such cut: the bar is turned alone, at the height of travel, between lines. `round` has
  such cuts over curved faces, and none where it goes along the bar.
- **Under `G93` every `G1` has an F**, with an A or without: one over the minutes the line
  takes, to four digits that count and at least three places. The minutes are the way of the
  middle of the tool's tip against the material, along and round the axis together, over the
  feed. There is no arc.
- **`G92.4 A0 S0`** stands alone on its line after a stretch that left the angle further than
  one turn from 0, with the tool at the height of travel. It brings the angle back by whole
  turns and moves nothing.
- **The reader refuses**: an A on a `G0` beside X, Y or Z, or on an arc; an A on a cut under
  `G94`, before any turn since the tool was put in, or out of the order above; under `G93`
  an arc, a `G1` with no F, and a cut that goes nowhere against the material; `G92.4 A0 S0`
  in `G93`, below the height of travel or before any turn since the tool was put in; any
  other `G92`; and any A in a file on the bed.

## SVG import

Read by `crates/inlay-core/src/import/svg.rs`.

- Units: `mm`, `in`, `px` and the rest are honoured, as is `viewBox`. A size without a unit
  is in CSS pixels, 96 to the inch.
- Transforms, groups, `<use>`, basic shapes and CSS styles are resolved.
- Each filled path becomes one region per separate filled area, with its fill rule
  (`nonzero` or `evenodd`) applied, so self-crossing paths are untangled and nested
  subpaths become holes.
- Regions from different paths are kept separate, even where they overlap.
- A filled path that is not closed is closed, as a fill would paint it.
- A path with a stroke but no fill, as CAD and DXF exports draw everything, becomes the
  area its closed outlines enclose. An outline counts as closed when the path closes it or
  it ends within 0.001 mm of its start. Outlines that do not close on their own are joined
  end to end wherever two ends are within 0.01 mm, in either direction, so a shape drawn
  as separate lines and arcs is read as one outline.
- Outlines have no fill to say which side of a line belongs to which shape, so the shapes
  are the areas between the lines: an outline that lies wholly inside another, at least
  0.01 mm clear of its edges, is cut out of it. A circle drawn around six shapes becomes
  the web between them. Outlines that cross or touch stay whole, one lying on the other.
  The same outline drawn twice is one shape.
- Filled shapes are not cut this way: a filled shape drawn over another leaves both whole.
- An outline without a fill that does not close, also after joining, comes in as an open
  line on its layer, thinned to within 0.005 mm, and is counted in the report.
- Left out, and reported after import: text
  that has not been converted to outlines, embedded images, and filled areas under
  0.01 mm².
- Clip paths and masks are ignored: the full shape is imported.
- The layers of an Inkscape drawing (groups with `inkscape:groupmode="layer"`) are kept,
  under their labels, the last drawn on top; a hidden layer is not imported, and is
  named after the import. What is
  drawn outside every layer is on a layer called "No layer". Outlines are joined, and cut
  out of each other, within a layer only. A layer that ends up without shapes is left
  out, and a drawing whose shapes are all on one layer comes in without layers. Of two
  layers with one name the later gets a number after it. Groups of other programs are
  not taken for layers.

## DXF import

Read by `crates/inlay-core/src/import/dxf.rs`. Both forms are read: text (ASCII) and
binary (`dxf_binary.rs`), which starts with `AutoCAD Binary DXF` and is told apart by
that. A binary file's group codes are one byte up to R12 (`AC1009`) and two after; its
text is Windows-1252 before AutoCAD 2007 (`AC1021`) and UTF-8 from it.

- Entities read: `LINE`, `ARC`, `CIRCLE`, `ELLIPSE`, `LWPOLYLINE` and old-style
  `POLYLINE` with their bulges, and `SPLINE` (any degree, with weights; a spline given
  only by fit points is read as straight runs between them). Arcs and polylines drawn in a
  mirrored plane (extrusion direction pointing down) are turned the right way; a `LINE`'s
  points are in the drawing's own coordinates and are not. The frame points of a
  spline-fit `POLYLINE` (vertex flag 16) are left out: only its curve is read. A text file
  may start with a UTF-8 byte order mark.
- The `ENTITIES` section is read, and the blocks its `INSERT`s place, from the `BLOCKS`
  section: moved, scaled (also mirrored), turned and in rows and columns as the `INSERT`
  says, and blocks in blocks to 16 deep. What is drawn on layer `0` in a block takes the
  `INSERT`'s layer; the rest keeps its own. Block names are matched whatever the case of
  their letters, as in AutoCAD. An `INSERT` of a block the file does not hold is left out
  and reported by the block's name, also in the error when nothing else is drawn. At most
  10,000 copies of blocks are placed, and 100,000 curves read in all; past them the rest
  is left out and said, so that a block placing itself several times, or a vast array,
  cannot hang the page. `HATCH`, dimensions and anything
  else not listed above are reported; text is reported as text.
- Units come from `$INSUNITS`: inches, feet, millimetres, centimetres and metres. Without
  it, or with a unit not listed, the numbers are taken as millimetres and the import says so. Curves are flattened to
  within 0.01 mm whatever the unit.
- Lines, arcs and curves are joined end to end where their ends are within 0.01 mm, and
  the shapes are the areas between the closed outlines, exactly as for an SVG drawing
  made of outlines. Chains that do not close come in as open lines and are counted. When some did,
  the import tries larger gaps, 0.02 mm to 2 mm, and offers the smallest that closes
  them all, or failing that the one that closes most, with how many it closes; taken,
  the drawing is brought in again with that gap. This holds for SVG drawings too.
- A DXF file has no page. The stock is the extent of the shapes and lines plus 5 mm on every
  side, with the drawing's origin at its bottom-left corner.
- Layers are kept, under their names, in the order their first entities appear, the last
  on top; an entity that names no layer is on layer `0`. Lines are joined, and outlines
  cut out of each other, within a layer only. Layers without shapes are left out, and a
  drawing whose shapes are all on one layer comes in without layers. Names are taken
  without the spaces around them; a layer without a name is called by its number.
- Colours and line types are ignored, also a layer's own.

## Test drawings

`crates/inlay-core/tests/drawings` holds 14 SVG and 11 DXF files, each exercising one
way real files differ, and `manifest.json`, which says what the import of each must find.
Both are written by `tools/make_test_drawings.py`, which works the expected numbers out
from the geometry. The tests in `crates/inlay-core/src/import/corpus_tests.rs` import
every drawing, build every kind of inlay from its largest shapes, and simulate a few.

## Libraries for other programs

Written from the tool list by `inlay-core::export`. They are made as the tooling library's
own generators made them, byte for byte: the fixtures
`crates/inlay-core/tests/fixtures/export-*` are what those generators wrote for the made-up
list `export-library.json` while that program was in use. They are kept as they are and
hold the app to those bytes; they cannot be made again from here.

### Makera CAM and Makera Studio (`.tlslibrary`)

Both are dumps of Qt's `QDataStream` with no header, compression or checksum, all
big-endian: unsigned 32-bit numbers, doubles, one-byte truth values, and text as a byte
length followed by UTF-16, where a length of `0xFFFFFFFF` is null. The layouts, decoded
from one export of each app, are at the top of `export/makera.rs`.

- A tool's id in a library is the one pinned in `ids`, else derived from its name, so
  that the same list gives the same file. Groups and settings likewise.
- Makera CAM: 8 doubles per tool (diameter, 0, tip diameter, half the tip angle, flutes,
  0, 0, 0). No "All" group is written, since importing one adds a group called "All".
  Materials go without their thumbnails, which a tool list does not hold.
- Makera Studio: 13 doubles per tool (shank, `studioUnknown1`, shoulder, flute length,
  diameter, tip diameter, flutes, length, half the tip angle, thread diameter, pitch, 0,
  drill diameter). A setting without a `modified` time gets the time of the export.
- Both apps import only the first top-level group of a file, so several are put under
  one called "Imported".
- Makera CAM drops every byte of value 13 when it reads a library and misreads the rest.
  Cutting values are lowered to the nearest value without one; a count of 13 groups is
  padded with an empty group the app skips; anything else that would hold one (a size
  that would visibly change, a name with `č` in it) is refused.

### Fusion 360 (`.json`)

Autodesk's tool library schema, version 14. An end mill is a `flat end mill`, a ball end
mill a `ball end mill`, a V-bit a `chamfer mill`, a corner-rounding bit a `radius mill`
measured at its pilot, and so on. Every cutting row is a preset named after its material,
with " – " and the profile for a row on one. A preset ramps at its material's `rampAngle`,
or at its built-in angle, or at 2 degrees, Fusion's usual, where the material has neither. Tools are ordered by top group, diameter,
flute length and name. Guids are derived from names, so the same list gives the same file.

### Reading an app's export back

`inlay-core::import::makera` reads either layout (whichever takes the whole file) and
compares it with the list at the rounding the writers use, so a library written from the
list shows no differences, except where a value had to be moved for Makera CAM.
