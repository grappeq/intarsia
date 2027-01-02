# Using the app

The app turns shapes from drawings into G-code for a Carvera Air running the Carvera
Community Firmware. For each inlay it writes two files: one cuts the pocket into the stock,
the other cuts the piece that fills it. It simulates both files and reports how the two
parts will fit. It also cuts plain pockets, contours and chamfers into the stock, and faces
it. The stock can be wood, plastic or metal.

**Check every file before you run it.** The app is experimental: a few jobs have been
machined with it on a Carvera Air, with success, and that is all. Look at the simulation,
read the file, and run it above the stock first. You use the app and its files at your own
risk; see [Before you cut](#6-cut).

Everything runs in the browser. Projects and tools are stored in that browser only; use
"Save to file" to keep a copy or move a project to another computer. When the app is opened
from a server set up to hold them (the README's "With a server"), everything is kept there
instead, projects included, and every browser that opens it sees the same; where this
guide says "in this browser", read "on the server". The header says which it is: "Saved in
this browser" or "Saved on this server". When the server cannot be reached the header says
"Server out of reach: changes wait here", and they are saved when it answers. If a project
was saved from another window or browser while you changed it here, the app stops saving it
and asks: keep both (yours becomes a copy under Projects), use the other, or keep yours.

## Your projects

The **Projects** tab lists every project kept, with its folders on the left.

- **Folders.** "+ New folder" makes one; a folder's "⋯" renames it, makes a folder inside
  it (up to four deep), moves it into another or deletes it. Deleting a folder deletes no
  project: the ones in it go to **Unfiled**.
- **All projects** shows every project, **Unfiled** the ones in no folder, and a folder
  its own and those of the folders in it, each with where it is.
- **A project's row** opens it. Its "⋯" renames, duplicates, moves it to a folder, saves
  it to a file or deletes it. The open project is not deleted from here.
- **A project with a part** that takes long to open shows a bar in the 3D view, where the
  part will appear, and in the header. Once the part is there it can be worked with; if its
  shapes have not been checked in this browser before, or by this version of the app, its
  line in **Layers** has a thin bar while they are.
- **Several at once.** Tick projects to move them, save them (as one `.zip` of project
  files) or delete them together. Rows can be dragged onto a folder.
- **New project** starts one in the folder shown, and **Open file…** opens a project file
  from disk. A project is kept as soon as it has a drawing.
- **Search** finds by name in what is shown; the list is in order of last change or name.

Moving a project to a folder does not change it, nor when it was last changed. The
folder of the open project is shown before its name at the top, and leads to it.

### The address

The address says where you are, after its `#`: the project, the inlay or operation that is
open, what the large area shows, the folder or tool shown, the settings page.

- **Reloading** comes back to the same place of the same project. A pocket, plug or fit in
  3D is made again, and so is the stock, step by step.
- **Back and Forward** go from view to view, project to project and step to step.
- **A bookmark or a copied address** opens that place, in a browser that keeps the project.
  When the project is gone the app says so, and shows the Projects tab; when Back or
  Forward leads to one that is gone, it says so and stays where it is.
- **Two tabs** each keep their own project when they are reloaded.

| Address | Shows |
|---|---|
| `#/p/<project>` | The project: its drawing and list |
| `#/p/<project>/tools`, `/export` | The panel's Tools or Export page |
| `#/p/<project>/step/<step>` | An inlay or operation |
| `…/pocket`, `/plug`, `/fit` | That step's part in 3D, or its fit |
| `…/stock/<n>`, `/plain` | The stock after the nth entry of the list; `/plain` when it is not compared with the parts (it is, by itself) |
| `#/new` | A new project, until it has a drawing |
| `#/projects`, `/unfiled`, `/in/<folder>/<folder>` | The Projects tab and the folder shown |
| `#/tools`, `#/tools/<tool>` | The tool list, or a tool's sheet |
| `#/settings/<page>` | Materials, profiles, machine, defaults or agent |

## 1. List your tools

The header has four tabs. **Projects** is the list of what you have made, **Design** the
project you are working on. **Tools** holds
your tools, and **Settings** the materials and profiles they refer to, your machine, and
what a new step starts with. What is under Tools and Settings is kept in this browser and
used by every project.

### The list

Under **Tools** your tools are listed on the left and the one you pick is shown on the
right.

- The **filter** box reads sizes however they are typed: `1/8 2f`, `6x18`, `ø6`, `m3`,
  `r1`, `s4` for a 4 mm shank. Words find a tool by its name, group, kind, style, coating,
  the materials it suits, or the shop it came from. Every word must match.
- The chips below narrow the list by **shank**, **flutes** and **style**, and the
  **Material** choice by what a tool is recommended for. A press shows *only* tools with
  that option; a second press *hides* them, and the chip is struck through; a third
  clears it. Within one row "only" options add up; rows combine. "Reset" clears the
  filter box and every chip. The chips are remembered.
- **Sort** orders the list by group (in groups, by size within each), by diameter, by
  flute length or by name. Outside "Group" the list is one run without headings.
- **Needs attention** shows only the tools with something to look at, and lets you pick
  one kind: a cutting row whose latest result is a failure or still to confirm, something
  noted as still to check, no cutting settings at all, or no known flute length. A mark
  after a tool's name counts them, in red when a row failed.
- A group's heading folds it away. "in use" marks the tools the open project cuts with.

**Add a tool** offers an end mill, a V-bit, a corner-rounding bit, a drill, a ball end mill
and a thread mill. What each can cut is in
[Which cutter each operation takes](#which-cutter-each-operation-takes).

**Add the starter set**, on an empty list and under "Import and export", or **Use the
starter tools** on the start page while the list is empty, adds 50 bits for a
1/8" collet with cutting settings to start from, and the materials those are for. It adds
only tools the list does not have, and changes none that it has. The settings are a
starting point and untested here: check them before you cut, and delete the bits you do
not own.

**Import and export**, at the foot of the list, brings in and saves whole tool lists. A
tool file is this app's own: your tools, materials and profiles, to keep or to move to
another browser. It can also be dropped onto the window. An imported tool with the name of
one you have replaces it.

A `tools.yaml` of the old tooling library is no longer read: build the app as it was at
commit `8302a5e`, which still reads one, import it there, export a tool file and import
that here.

The same menu writes your tools for other programs. After each, the app says what the
file holds and what to know about it.

- **Export for Makera CAM** and **Export for Makera Studio** write a `.tlslibrary`. In
  the app, select the group the tools should go under and import the file. Both apps add
  what they import as new tools, also when it is there already, so delete the old ones
  first. A tool goes to the apps ticked under its Tool settings, "Goes to". Each app gets
  one setting per material: the plain row, or for want of one the first row on a profile,
  which the export warns about since the app may run it as a full slot. A material only
  goes where it is tied to one of the app's own materials, which
  the materials that come with the starter set are, where the app has such a material, and
  those of an imported tool file that has the ties; materials added here have none, and one
  you had before keeps its own. Makera CAM cannot read a
  file with a byte of value 13 in it: a feed of 13 mm/min is written as 12, with a note,
  and what cannot be moved that way is refused with the reason.
- **Export for Fusion 360** writes a `.json` tool library with every tool, each cutting
  row as a preset. "By group" writes one library per top group, since libraries are the
  only folders Fusion's tool library has, as one `.zip` to unpack: each file is named
  after its group, with look-alike letters such as full-width ones made plain. A length
  that is not known is written as a stand-in (flutes three diameters long, the tool 20 mm
  beyond its shoulder), and said so.
- **Take values from a Makera export…** reads a `.tlslibrary` that Makera CAM or Makera
  Studio exported and shows where its numbers differ from yours: sizes, cutting values,
  and settings for a material a tool has no row for. Tick what to take. Tools are matched
  by their id, else by exact name and group; one matched by name comes unticked. Only
  numbers are taken: no name, group or material changes, and no tool is added. A 0 in
  the export, which the apps use for "unknown", never replaces a value you have. A
  `.tlslibrary` dropped on the window does the same.

### A tool's sheet

Picking a tool shows it drawn to scale, from the side and from its tip, with what is
known about it. A length that is not known is drawn dashed, at a guess. The style word
(Upcut, Downcut, Compression, Straight, Roughing, Corn, PCB) sets how the flutes are
drawn.

The sheet explains itself behind its "?" marks, beside For, Stepover, Stepdown, How hard,
Stock and source and, under Tool settings, Number and Goes to; the lines always on it
report.

**Cutting settings** has one line per row: what it is for, its speed, feed, plunge,
stepover and depth, and **How hard** it cuts: a small scale of the feeds model's five
stops, from gentle to aggressive, with a mark where the row sits. A row is measured by
what it removes per turn of the spindle (feed over speed, times stepover, times depth),
which is what the cutting force follows; a drill by how far it goes down per turn. The
taller tick is the stop the row's suggestions start at: slot-safe, the reviewed stop, for
a plain row. The word beside it says where the mark is: "slot-safe" on a stop, "≈ firm"
near one, "below gentle", "above aggressive". For a tool whose five stops are all the
same cut, as a corner-rounding bit's are (its whole radius deep, at the same capped feed),
it says how far the row is from that cut instead: "8% over every stop". Under the scale, "chip thick", "chip thin"
or "power high" says that the row's own numbers are outside anything the model allows;
hold the pointer over one for the numbers. Clicking a line opens it:

- what its numbers come to: the chip per tooth with the band it should stay in, the speed
  at the edge, and the power a full-width cut would take, with the same warnings in full;
- where the row goes when the list is written for the Makera apps, once your materials
  are tied to theirs (those that come with the starter set are);
- its **field log**: the latest result and the entries behind it. A result counts only for
  the numbers it was cut at: change the row and it is untested again. A run of a project's
  files (see [Logging a run](#logging-a-run)) shows its minutes and where it came from in
  the same line: "11.5 min · Rose, Chessboard · Clean edges.", the step before the project. "Correct" beside an
  entry changes its result, words or date, and a run's minutes, and gives an entry recorded without numbers the
  row's present ones when you tick that it was cut at them; "Remove" takes it out;
- **Log a result…**, for after a cut: ok, worked but still to confirm, or failed, with a
  line on what happened. It is recorded at the numbers the row has at that moment, and
  kept at once.

A tool's **remarks**, when it has any, are folded under its name: longer notes of any
length.

Under **Stock and source**, "A cutter broke or wore out…" notes the loss and takes one off
the count on hand; such an entry can be corrected or removed too. **Tool settings**, folded
at the foot, holds the tool's group, kind and number, and which other programs' libraries
it is meant for.

### Editing a tool

**Edit tool** turns the sheet's values into fields where they stand: the name, the facts,
every cell of the cutting rows, the stock and the source. The drawing follows as you type.
A bar at the bottom counts what you have changed; nothing is kept until you press "Save
changes", and "Cancel" puts everything back. Picking another tool with unsaved changes
asks first.

In a cutting row, the two choices at the left say which material the row is for and which
kind of cut ("any cut" is the plain row). The button beside the stepover switches it
between mm and percent of the diameter. The × at the right deletes the row, and "Add a
row" adds one for the next material without settings. A ball end mill's row has a **Ridge**
beside its stepover: the height of the ridges that stepover leaves between passes on a flat
floor. Type a ridge and the stepover follows; type a stepover and the ridge follows. A new
row starts from a ridge of 0.01 mm. Its "chip thin", "chip thick" and "power high" are
judged at the width the ball cuts at the row's depth.

Under the name, **Suggested** offers the standard name for a tool of its kind and sizes
when the name is another: `Ø6×15 2F`, `Ø1 Ball S4 2F`, `90° Chamfer Ø6`, `R1 Corner Round
Ø4`, `M6×1 Thread Mill 19 reach`, with the style word at the end. "Use" takes it. A name
another tool has gets the overall length after it. The coating beside the name offers the
common ones; any other can be typed. "Add something to check" under the remarks notes
what is still to measure or try; it then shows under Needs attention until you press
"Checked" on the sheet.

Under the rows, **Suggestion** shows what the feeds model would start from for the row
you are working on: the one you last clicked into, and to begin with the first plain row
that holds none of the model's suggestions. A row that differs from every suggestion says
"differs" beside its material.

- The slider picks one of the five stops. A row on a profile starts at its profile's
  stop, marked under the slider; a plain row starts where you left the last plain row.
- **Ramped entry** suggests the plunge for a tool that goes down along a ramp.
  **Adaptive** reshapes the suggestion for adaptive clearing: a light sideways cut taken
  deep. It can be looked at for any row, but taken only into a row on a profile, since a
  plain row may be run as a full slot. **Lubricated** changes the answer for titanium and
  aluminium only.
- "This row" and "Suggested" stand one above the other under the columns they belong to,
  with what differs in bold. What the model does not stand behind for the kind of tool (a
  drill's feed, stepover and depth) is in italics, and left as the row has it.
- The line under them says where the numbers come from, and then how the row stands:
  "✓ matches slot-safe · ramped" when it holds a suggestion exactly, whichever stop and
  ways of cutting that is, or else where it sits, as its scale shows it.
- "Use suggestion" copies the suggested values into the row. The stepover stays in the
  unit the row has.

The suggestion shows too while the sheet is only read, for the row whose numbers you
opened; "Use suggestion" there starts editing with the values taken. While a tool goes
to Makera CAM, its name is checked as you type for letters that app cannot read.

Slot-safe is the reviewed stop: values for a dry Carvera Air with a spindle of about
200 W, where any cut may be a full slot. The others are rough starting points or
untested, and say so. The model knows nothing of your coating, workholding or coolant:
read the notes under it.

**Tool settings** has "Delete this tool…"; while editing it also changes the tool's kind.

A number that cannot be used is marked, and says why under its field: the value the
field had is kept, and comes back when you leave it.

- A **corner-rounding bit** (fillet bit) rounds an edge over. It is used by the chamfer
  operation only. Give the radius it cuts and the diameter across its tip, below the
  rounded edge. Its sheet warns when the radius is not half the body less the tip, since
  the libraries for other programs are written from the two diameters.
- **Flute length** is the deepest the tool can cut. The app refuses a cut deeper than
  that. Leave it empty if unknown and the app warns instead.
- A **ball end mill** is a ball as wide as its *diameter*. The tip angle the Makera apps
  store on every end mill means nothing for it here.
- **Tip flat diameter** of a V-bit: measure it. A bit sold as pointed often has a flat of
  0.1 mm or more, and the app's geometry depends on it.
- **Cutting settings** are per material. A tool cannot be used on a material it has no
  settings for. Each material has one *plain* row, safe for any cut, and can have further
  rows made for one kind of toolpath, such as a finishing pass ("For").
- A V-bit's **stepover** spaces its passes over a flat floor, where only the tip cuts;
  wider leaves higher ridges, and an inlay puts the passes closer where it must, to keep
  the ridges under its "Ridges on the floor, at most". The "?" beside Stepover on a
  V-bit's sheet shows it.
- A ball's feeds are judged from the width it cuts at its depth, not from its diameter: a
  ball end mill cutting 0.2 mm deep cuts a good deal narrower than it is. The feed per tooth
  is raised, by at most twice, for the chip that the ball's curve thins. The suggested
  stepover is the one that leaves ridges 0.01 mm high on a flat floor, which is narrow:
  wider leaves higher ridges. The Ridge column of a ball's row shows that height.

Tools are shared by all projects. A project keeps its own copy of the tools it uses, so it
opens correctly elsewhere; the copy leaves out your stock, prices, sources and logs.

### Settings

**Settings** lists four pages on the left, each with a line on what it holds now, and
shows the one you pick. A column heading with a dotted line under it says more when the
pointer is held over it.

**Materials** lists what you cut. Hardwood and softwood are always there. Add a material
by name, such as oak or acrylic, then give your tools cutting settings for it. A material
can be renamed at any time, and deleted (the × at the right) once no cutting settings,
tool or part of the open project uses it. Materials that came with an imported tool list
are here too, with the materials of the Makera apps they are tied to. For a material of
your own, "Suggest feeds as for" says which known material it cuts like, so that a tool's sheet
can suggest starting values for it and place its rows.

**Profiles**: a profile names one kind of toolpath, such as a finishing pass or a slot, so
that a tool can keep a further cutting row tuned for it beside its plain one. You need
none to cut. The page adds, renames and deletes them; deleting one also deletes its rows
from your tools, after asking. "Suggested feeds start at" and the four marks under "Cut"
(ramped, lubricated, full width, adaptive) only say where the suggestion on a tool's
sheet begins for the profile's rows. A profile marked **Adaptive** is for other CAM
programs: this app has no such toolpath and does not cut with its rows. A profile's name
matters in one place: it says which operations start a bit on it (see
[Make an inlay](#3-make-an-inlay)), so "Face finish" is where a facing's bit starts.

**Machine** holds the limits files are checked against. They start as those of the
Carvera Air; "Fill in for" sets them for the Carvera.

- **Travel** in X and Y: a file whose moves span more is refused.
- **Collet**: its **Size** (**Collet width** and **Collet height**), the **Housing width** of
  what is above it (under **Housing above it**; it needs the collet's height; empty: as wide
  as the collet, on the bed, and the Carvera Air's housing on the 4th axis), and **Grips at least**, the least
  of a bit that must be inside the collet. All are empty to start with, and no length of a
  machine is filled in for you: measure them on yours. Until the collet's width is set, files
  on the bed do not say how far a bit must stick out (see [How far a bit must
  stick out](#how-far-a-bit-must-stick-out)). Each can be emptied again.
- **Spindle speed**, lowest and top: a tool set to turn faster than the top is refused.
  Suggested cutting settings keep within the two, and run wood and plastics at the top.
- **4th axis**: the sizes of the module, see [On the 4th axis](#on-the-4th-axis).
- **Rapid speed** is only used for the time estimates.
- **A tool change takes**: added to a file's time for each tool it loads. At 0, as it
  starts, the time is given without tool changes.
- **First tool number**: the tools of a file are numbered from here, in the order they are
  used. On a Carvera with a tool rack, T1 to T6 are the rack's slots and are loaded
  automatically, whatever is in them; start at 7 to be asked for each tool by hand.

The files are always written for the Carvera Community Firmware, whatever is set here.

**Toolpath defaults** holds the clearances and tabs a new step, whether an inlay or another
operation, starts with: travel height, plunge height, the ramp, the finishing pass, the tabs,
and how parts are cut out. They are described under "Tabs" and "Clearances" below. Each
step keeps its own copy, so changing a value here does not alter steps you have already
made. A value of your own has "Put back the app's" beside it, and "Back to the app's
values" puts them all back.

**By an agent:** `defaults_get` reads these defaults, and `defaults_set` changes them when
you ask it to: the page then asks you to allow the change, naming each value. A file made
before each step kept its own copy has steps that are cut with the project's values
instead; `project_setup_set` changes those.

## 2. Bring in a drawing or a part

Use **Import drawing or part** or drop the files on the window. The app reads SVG and DXF
drawings and STEP parts (.step, .stp), and takes several files at once.

- Shapes are filled, or drawn as lines that join into closed outlines. Lines are
  joined where their ends meet within 0.01 mm. An outline that still does not close comes
  in as an **open line**: it has no area, so only a contour can run along it, to engrave
  it or cut a slot. The notes after the import say how many came in so, offer to join
  larger gaps, up to 2 mm, with how many outlines that closes, and have a button that
  removes the lines.
- In a drawing made of outlines only, as CAD programs export, the shapes are the areas
  between the lines. A circle drawn around six shapes is the web between them. Outlines
  that cross or touch each other stay whole, one lying on the other.
- Text must be converted to outlines first. Images are ignored.
- After the import the app lists what it left out.

### The stock

The stock is the piece of material the pockets and the other operations are cut into. The first
drawing sets its size: the drawing's page, or for a DXF file, which has no page, the shapes'
extent plus 5 mm on every side.

The **work origin** is where every G-code file counts from, and where you zero the machine.
Choose it under **Stock and drawings**: X and Y at one of nine points of the stock (the
corners, the middle of each edge, or the centre), picked on the small picture of the stock drawn there,
and Z0 on **Top of the stock** or on **Bed, under the stock**. The default is the
bottom-left corner, on the top face. X always grows to the right and Y up the stock,
whichever point you pick. Plug and insert boards use the same point on their own board.
With Z0 on the bed the depths count on the thickness, so measure the stock: the app says so
before cutting. The Carvera's automatic Z probe sets Z0 on the top of the stock, so with Z0
on the bed set it by hand or turn the probe off: the app says so
before cutting too. Every file says where
its zero is in a comment of its header, such as `(Z0 = top of the stock, X0 Y0 = left
bottom corner of the stock)`. The choice is kept with the project.

Under **Stock and drawings** you set the stock's width, height and thickness, its material, and its
colour. The colour field shows the colour and its name; a click opens swatches in four groups
(woods, plastics, metals and sheet) and any other colour. Until you pick one, the stock is shown in a colour that fits
its material: aluminium silver, brass, copper, plastic off-white, wood tan. Colours change
nothing in the files. Changing the size leaves the shapes where they are and as large as they
are. Shapes may lie outside the stock or run over its edges: a mark for a positioning pin
beside the stock, say, or a pocket that runs off its edge. The app says so when there are
such shapes, and a step that uses one cuts outside the stock as well: keep clamps, stops
and pins out of the tool's way, and mind that left of the stock and below it X and Y are
negative. A shape no step uses is never cut. "Fit the stock to the shapes",
under "More", makes it the shapes' extent plus 5 mm.

These settings are for the stock only. A plug or an insert is cut from a board of its own,
whose size follows from the shapes and the inlay's settings.

**Add drawing or part**, in the bar above the drawing, puts the shapes of further files on the
same stock; so does dropping files on the window. The shapes come in at their own size, in
the middle of the stock, selected and with "Edit" switched on: press M and drag them to
their place (see *Moving*). The stock keeps its size: shapes too large for it reach over its edges. "Replace the drawing",
under "More", starts over with one file; what was made from the old drawing is removed.

"Start with an empty stock", on the start screen, gives a stock of 200 x 150 mm without a
drawing, to face it, to draw shapes on or to add drawings to.

If a DXF or an Illustrator SVG comes in at the wrong size, the file's unit was not what
the app took it for: switch to "Edit", select its shapes, press S and type the right width.

### Editing the drawing

A drawing often holds several parts, or parts you do not want. The bar above the drawing
switches between two things a click on the drawing can do: **Pick shapes**, for making
inlays and operations, and **Edit**, for changing the drawing itself: drawing shapes
on the stock, and moving, resizing, turning and deleting them.

While editing, a toolbar above the drawing holds what can be done to the selected
shapes, as buttons with a symbol each (point at one to read what it does) and, under them,
the selection's position as numbers. The panel at the side shows what is
selected, the stock's size and the keys. "Pick shapes", or "Done editing" in the panel,
goes back.

The app treats the drawing as outlines here, and each outline is a shape of its own. A
shape that lies inside another, such as the disc in a ring, is not part of it: moving,
resizing or deleting the ring leaves the disc where it is. The hole a shape makes in the
shape around it follows the shape, and closes when the shape is deleted or moved out.

Selecting:

- Click a shape to select it: that one outline, without what lies inside it. To take a
  part with everything in it, drag a box around it, or Shift-click its shapes. Shapes
  selected together move together.
- Shift-click adds to the selection or takes away from it. Drag to select what the box
  encloses, also starting on a shape or a part (with **Move** on, on one that is not
  selected); with Shift or Ctrl it adds. Click empty
  space, or press Escape, to clear it.
- The size and position of the selection are shown under the drawing. X and Y of the
  toolbar are the distances of its reference point from the stock's bottom-left corner;
  the small grid of nine squares beside them chooses that point. W and H are in **Scale**.

Changing the selection:

- A drag moves nothing until **Move** is on (see *Moving* below). The arrow keys move the
  selection by 1 mm, or by 0.1 mm with Shift. Or type X and Y.
- Turn it with **Rotate** (see *Turning* below), resize it with **Scale** (see *Scaling*),
  or mirror it.
- Centre it across the material, along X or Y: a button of **Move**.
- Copy it (Ctrl+D): the copy lands to its right.
- Offset it: the button beside X and Y opens a small form, a distance (2 mm to start, at
  most 1000 mm) and **Outwards** or **Inwards**. **Offset** makes new shapes that far outside or inside each
  selected shape, and selects them; the originals stay, and it is one step to undo. Each
  shape is offset on its own, as a filled area: outwards its outline grows and its holes
  shrink, and a hole that closes is gone; inwards its outline shrinks and its holes grow.
  Inwards, a shape that splits gives a shape for each piece, and one too thin for the
  distance gives none: a line says so, and goes with the next offset that comes to
  something. A shape whose outline crosses itself, as a bowtie does, cannot be offset, and
  a line says that instead. Corners the outline moves away from come out round,
  to the distance's radius, made of straight pieces within 0.005 mm of the arc; the others
  stay sharp. The new shapes belong to no inlay and go on the layer drawn on. They lie
  over what is there where they fall: no hole is cut for them or in them, so an inlay on
  the original cuts what it cut, and none is cut later while one is moved, turned,
  resized or mirrored inside the other. Moved out and back in, it is cut as for any shape.
  If a shape is moved or deleted while the offset is worked out, nothing changes and a
  line says so. An open line cannot be offset: it has no inside.
- "Keep only" deletes every other shape and fits the stock to what is left: the way to
  put one part of a sketch on a stock of its own.
- Delete it (Delete key). An inlay that loses all its shapes is removed; the app asks
  first.

Typed numbers apply when you press Enter or leave the field. Ctrl+Z undoes and Ctrl+Y
redoes, up to 50 steps, also after editing.

The stock and the view:

- The work origin stays where it is set under **Stock and drawings**, and is marked on the
  stock with arrows for +X and +Y. Shapes can be moved, resized
  and drawn past any of its edges, and the stock keeps its size; the view shows them. "Fit
  the stock to the shapes" makes it the shapes' extent plus a margin.
- The mouse wheel zooms, also outside editing. Drag with the middle button to move the
  view; double-click empty stock, or press "Whole stock", to see all of it.

Shapes keep their inlays when they are moved, resized or turned. A shape dropped wholly
inside another on its layer becomes a hole in it, as if it had been drawn there. Shapes may lie
partly on top of each other, and filled shapes of an imported drawing stay whole where
one covers another: the app does not cut one around the other. Shapes of one inlay are
merged; two inlays over the same material only work cut one after the other, the second into
the first once it is glued in.

In a narrow window the "mm" after the number boxes is left out.

### Moving

**Move**, the toolbar's button with four arrows, or the M key, moves what is selected,
parts and drawn shapes. M, the button or Escape ends it; that Escape leaves the selection
alone. It works in the drawing and in 3D.

- **Handles.** A line from the reference point to a round handle for each axis: X red, Y
  green, Z blue. A drag goes along that axis. Z is for parts, in 3D; seen from above it has
  none.
- **The thing itself.** Drag a selected shape or part: it goes across the material, never
  up or down. Seen nearly level, it goes along X or Y only. In 3D, drawn shapes are moved
  by their handles. Any other drag draws a box to select with, or in 3D turns the view.
- **Steps.** The place in the field goes by whole mm. Shift goes by 10, Ctrl goes free. To
  drag the thing itself by 10, press Shift once the drag has begun: a press with Shift
  selects. A label says how far. Escape while the drag is held puts it back. One drag is one step to
  undo.
- **Catching.** Sides catch on sides and middles on middles, of the material and of what is
  not selected, within 7 pixels and at most 2.5 mm. A part's bottom, top and middle catch
  on the material's. A dashed line shows what caught. None with Shift or Ctrl.
- **Bottom.** A part goes no lower than the material's bottom. With parts and shapes
  selected, Z moves the parts alone.
- **Fields and buttons.** X, Y and Z of the reference point, then **Centre X**, **Centre Y**
  and **Centre Z across the material**, **Flush with the material's top** and **Sit on the
  material's bottom**. The last three are there where the drawing has a part.

### Turning

**Rotate**, the toolbar's button with a cube in a circular arrow, or the R key, turns what is
selected, parts and drawn shapes. R, the button or Escape ends it; that Escape leaves the
selection alone.

- **Handles.** A ring about each axis has a round handle to drag, in the drawing and in 3D.
  Seen from above, the X and Y rings are lines.
- **Steps.** A drag goes by whole degrees and catches within 3° of every 45°. Shift goes by
  15°, Ctrl goes free. A label by the handle says the change. Escape while a handle is held
  puts the drag back.
- **Fields.** X, Y and Z take the place's row, and any angle can be typed. They
  are turns about the stock's X, then Y, then Z, from how the part's file has it.
- **Reference point.** The rings are centred on it and things turn about it. It is taken when
  Rotate is turned on and when the point or the selection changes, and stays between turns,
  so that turns there and back end where they began.
- **On the bottom.** A part that stands on the stock's bottom stands on it after a turn, and
  none goes below it.
- **Z only.** Drawn shapes, and several things at once, turn about Z only.
- **Sit on a face.** In 3D, click a flat face of one part: it is turned the shortest way that
  puts that face down, onto the stock's bottom.
- **Shapes.** A part that stands another way has its shapes worked out anew; a step that held
  one may then find it lost, which a notice says, and undo turns it back. A floor or a hole
  that ends up tilted is not found as one.

### Scaling

**Scale**, the toolbar's button with a small square growing into a large one, or the S key,
changes the size of the selected drawn shapes, or of one part of a 3D model. S, the button or
Escape ends it; that Escape leaves the selection alone.

- **Chain.** Closed, as it is at first, the proportions are kept and there is one handle.
  Click it open: width, height and the corner each have a handle.
- **Handles.** A round handle to drag, in the drawing and in 3D. The reference point stays
  where it is.
- **Steps.** With the chain closed a drag goes by whole percent, with it open by whole mm.
  Both catch at 50%, 100%, 150% and so on. Shift goes by 10, Ctrl goes free. Escape while a
  handle is held puts the drag back.
- **Fields.** W, H and a percentage take the place's row. With the chain closed a typed
  width or height takes the other with it. No side goes under 0.5 mm.
- **100%** is the size when Scale was turned on or the selection last changed. Type 100 to
  go back. With width and height scaled apart the field shows a dash.
- **A part** scales evenly: the chain stays closed, and its height is shown as Tall. 100% is
  the size in its file, whatever it was when Scale was turned on, and it can be 10% to 1000%
  of it. One that stands on the material's bottom stands on it after. One that does not can only be
  made as large as fits above it: scale it from its bottom, or put it down first. One part at a time.
- **A cuboid or a cylinder** made with **Add** (see *A cuboid or a cylinder by its size*) has
  its own sizes in the row: W, H and Tall, or Diameter and Tall, each typed by itself, in mm, in
  place of the percentage and the chain. The reference point stays, and a part on the bottom
  stays on it; one that is not is refused a size that would reach it. A handle still scales
  evenly, and the fields then show the sizes that come of it. Undo takes back one typed size.
- **A part's shapes and steps.** The part shows its new size while its shapes are worked
  out, and a notice then says what became of them, as for a new version of its file. Steps
  keep its shapes. What is typed in a step, such as a depth, stays as it is, and a step whose
  tool no longer fits says so when it is made.

### A cuboid or a cylinder by its size

Beside the drawing tools, **Add: Cuboid** (a block) and **Add: Cylinder** (a can) add a 3D
part of typed size, which is then a part like one from a STEP file: it has its shapes, and the
same operations cut it (see *Cutting a part from its 3D model*).

- **Sizes.** The row under the buttons takes **W**, **H** and **Tall**, or **Diameter** and
  **Tall**, in mm, 0.1 to 5000. They start at 40 × 30, or a diameter of 30, as tall as the
  stock is thick. **Add**, or Enter in a size, adds it; Escape or the button again leaves.
- **Where it goes.** A dashed shape shows it, in the drawing and in 3D: on the stock's bottom,
  in free room beside the parts and drawn shapes. With no room it comes in the middle, over what
  is there, and the row says so, as it does of one taller than the stock. **Move** puts it
  elsewhere.
- **On the 4th axis** a cylinder lies along the bar, its middle on the bar's axis, so that a
  lathe step can cut it as it comes: at first 40 mm long, and no thicker than the bar or 30 mm.
  A cuboid stands on the stock's bottom there too; **Centre Y across the material** and **Centre
  Z across the material** in **Move** put it on the axis. **Rotate** turns either. One on the
  axis stays on it when a size is typed in **Scale**: the reference point then counts along the
  bar alone. A cuboid as high as the bar counts as standing on the bottom, and stays there.
- **Names.** They are Cuboid 1, Cylinder 1 and so on in **Layers**, saved with the project;
  Undo takes the last added out.
- **Changing its size.** Select it and use **Scale**: its own sizes are typed one by one, and
  a handle still scales it evenly.
- **Shapes that share a space** stay separate parts, as any two parts do: they are warned
  **Overlaps**, and cutting one can cut into the other. They are not joined.

### Drawing shapes

While editing, the toolbar's **Draw** group holds three shapes, rectangle, ellipse and
polygon, and the line. Choose a shape and drag on the stock. The line under the drawing
gives the shape's size as you drag.

- **Rectangle** and **ellipse** fill the box you drag out. Shift makes a square or a
  circle; Ctrl draws from the middle instead of from a corner. A rectangle takes a
  *corner radius*, which rounds its corners by no more than half its shorter side.
- **Polygon** is dragged from its middle to one of its corners, so the drag sets both
  the size and which way the shape points. Shift turns it in steps of 15°. It takes its
  number of *sides*.
- **Line** is clicked point after point and left open. Enter or a double click ends it,
  Backspace takes the last point back, and Shift keeps a stretch to steps of 15°. A
  point put down near a point or a line that is drawn snaps to it, the point first, and
  a ring shows where; Ctrl or Alt puts it exactly where the pointer is. With Shift a
  stretch still ends on a point within reach, and otherwise where its direction meets a
  line. A click back on the line's first point closes it: it is then a shape with an
  area, like any other, unless it crosses itself, when it stays a line. The
  line under the drawing gives its length. A line is a stroke without an area: a contour
  runs along it, and no other step takes it.
- Escape during a drag abandons the shape, and drops a line that is being drawn; Escape
  otherwise puts the tool away.

The panel beside the drawing shows the mouse and keys of what is being done: of the tool
chosen, of the selection, or of picking shapes.

The shape comes in selected and the tool is put away, so that its place can be typed in X
and Y at once, and its size in W and H after S (**Scale**). Choose the tool again for the next one, or copy
the shape with Ctrl+D.

A drawn shape is an outline like any imported one, and from then on it is nothing more:
a circle is not kept as a circle, and its curve is made of straight runs that stay within
0.01 mm of it, as imported curves are. It joins the drawing as outlines do: drawn wholly
inside another shape it is a hole in that shape and the piece that fills it, and drawn
around other parts it gets a hole for each. It stays a shape of its own either way: a
click selects it without what is inside it. Drawn partly over another shape, both
stay whole. A shape can be drawn over the stock's edges or beside it.

### Layers

A drawing can be kept in layers: shapes that are named, shown, locked and coloured
together. **Layers**, at the top left of the drawing, opens their list, the top layer
first. A drawing starts with one. With more than one, each layer's shapes are outlined
in its colour.

- The number on a layer's line is how many shapes it holds, and is blue when some of the
  selection is on it. Click it to select them all: the quick way to make an inlay or an
  operation from a whole layer.
- A double click on a layer's line does the same; on a part's line it selects the part
  whole, with all its levels, or while the drawing is edited, the part alone. With no step
  open, a click on a part's name opens Edit with the part selected.
- A part's line opens, by the chevron before it, on what is said of the part: see
  *Cutting a part from its 3D model*. The foot of the list says the state of the stock once
  for all the parts, with the button that works it out, and holds **Ignore differences
  under** behind **More**.
- **+** at the head adds a part from its STEP file. A cuboid or a cylinder is added while the
  drawing is edited (see *A cuboid or a cylinder by its size*).
- The eye hides a layer. A hidden layer's shapes cannot be picked, but the inlays and
  operations that use them cut them all the same, and say how many of their shapes are
  hidden.
- Drag the list by its heading to where it is not in the way; a double click on the
  heading puts it back in the corner. The cross folds it away.

The rest is there while the drawing is edited:

- **+** also adds a layer above the one that is drawn on: choose **New layer** in its menu.
  Click a layer's name to draw on it:
  new shapes go there. Press F2 on the name, or the button beside it with the text
  cursor, to rename it.
- Drag a layer by its grip, or press the up or down arrow on the grip, to put it higher
  or lower.
- The lock keeps a layer's shapes from being selected, moved or deleted while editing.
  They can still be picked for inlays and operations.
- The square before the name sets the colour of the layer's lines.
- The bin, which shows when a line is pointed at, deletes the layer with its shapes.

To put the selected shapes on another layer, right-click one of them and choose the
layer under **Move to layer**, or use the toolbar's button of that name, or the arrow on
the layer's line in the list. "New layer" there makes one for them. A hidden or locked
layer takes none. The same right-click menu selects everything on the shape's layer,
copies and deletes.

**Holes are a matter of one layer.** A shape wholly inside another on the same layer is a
hole in it; on different layers both stay whole, whatever lies inside what. So a recess
on one layer and an inlay inside it on another are two whole shapes: the recess is
pocketed right across, and the inlay is cut into its floor with a *start depth*. Moving a
shape to another layer closes the hole it filled and opens one where it now lies inside
a shape. One case is left as it is, here as when a shape is drawn or dragged: a shape
that comes between another and what is already a hole in that one lies on top, and cuts
no holes.

A drawing brought in with **Add drawing or part…** comes onto a layer of its own, named after
its file, or onto the layers it has. The layers of a DXF file and of an Inkscape SVG are
kept; a layer hidden in Inkscape is left out, and the import says so.

## 3. Make an inlay

Click the shapes that will be cut from one material, then choose the kind of inlay. Each
inlay is edited in its own panel; "All operations" takes you back.

What the stock is made of is set once, as its **Material** under "Stock and drawings":
every pocket and operation cut in the stock uses its tools' cutting settings for that
material. An inlay has one choice of its own under "Material and tools", the **Material of the
inlay**, for the board its plug or insert is cut from. A facing that trims a glued-in
plug is cut in that inlay's material.

Under each chosen bit a card says how it cuts in this step: the speed, feed, plunge,
stepover and stepdown of the cutting row it runs.

- When the bit has rows on **profiles** for the material, the card begins with a button
  for each: "Plain", the row that is safe for any cut, then one per profile. The one in
  use is marked; click another to run that row. A bit with only its plain row has no
  buttons. A profile for adaptive clearing is shown and cannot be chosen: the app has no
  such toolpath.
- A bit you choose starts on the profile for what it is chosen for, when it has such a
  row. The app goes by the profile's name: one named for facing in a facing, for clearing,
  pockets or roughing where it clears, for chamfers, bevels or edges in a chamfer, for
  drilling, pecking or holes in a drilling, for
  carving or engraving as the V-bit of an inlay, and one marked "Full width" (or named for
  slots or contours) in a contour. Otherwise it starts on the plain row. A bit that was
  chosen before keeps the row it had. The app does not check a row against the kind of
  cut.
- **Edit** opens a field for each number. Type one to change it for this step only; it is
  then shown in blue, the link reads "Edit (1)", and the arrow beside the field puts the
  row's own back. A field left empty follows the row, also when you tune it in the tool
  list later. "Reset all" empties them.
- In an inlay whose material is not the stock's, the card has two lines, "Pocket" and "Plug",
  one for each material's row. A number you change is changed for both.

Cutting a plug or insert out of its board always uses the plain row, unchanged.

There too, an inlay has a **colour** (**Colour of the inlay**). The field shows the colour and its name; a click opens swatches in four groups, woods, plastics, metals and sheet, and any other colour. A new inlay gets a colour that stands out from the stock's.
The drawing shows each inlay in its colour on the colour of the stock, so
it previews the finished piece; the 3D view of the plug and the fit view use the same
colours. Colours change nothing in the files.

### V-carve inlay

The pocket and the plug both have sloped walls cut with a V-bit, so corners stay sharp.
The plug is glued in face down and its backer is sawn off.

- **Plug goes in by**: how deep the plug goes into the pocket.
- **Glue gap**: space left under the plug.
- **Gap for the saw**: space between the stock's surface and the plug's backer, for the saw.
- **Start depth**: for a pocket cut into a surface below the stock's, such as the floor of
  an earlier pocket or facing. The pocket is cut as it would be at the top, that much
  lower; the plug is cut as before. The material above must be gone over the plug's blank,
  which the cross-section shows dashed. The fit check measures from that surface, and the
  glue-up seats the plug on it.
- **End mills for the flat floor**: optional. They clear the flat floor before the V-bit,
  which is much quicker than the V-bit alone.

Parts of the design too narrow for the plug to reach the depth the plug goes in by are marked red
on the drawing after generating.

**Relieve the plug's narrow ridges and corner edges** is ticked for a new inlay. Where a
shape is narrower than the V-bit is wide at the depth the plug goes in by, the plug has a ridge that
comes to a point and fills the pocket's groove to the bottom. The same happens along the
edge that runs into every corner. There is no room for glue under such a point, and a bit
with a tip flat cuts the groove a little shallower than the point is high, so the point
holds the whole plug up. With relief, the plug file ends with the V-bit running along
those ridges and cutting their points back by the glue gap, plus what the tip flat costs.
The cut is hidden inside the joint: it stays 0.5 mm below the finished face, so very
shallow parts, right at the outline, are not relieved. The plug file says how much was cut
back.

**Finer points** holds three numbers that seldom need changing, and says "(changed)" when
one is not the usual:

- *Ridges on the floor, at most* (0.1 mm): on a flat floor only the V-bit's tip cuts, so
  its passes are put close enough to leave ridges no higher than this, whatever stepover
  its cutting settings give. The file says when it does. Lower is smoother and slower.
- *Keep relief below the face by* (0.5 mm): how close to the finished face a relief cut
  may come.
- *Sanded off after glue-up* (0.1 mm): how far below the surface the fit check looks
  for gaps, which is about what sanding takes off once the plug is in.

### Flat inlay

Upright walls cut with an end mill. Corners are rounded to the radius of the smallest end
mill chosen; the outline that will really be cut is drawn dashed after generating. Loose
inserts are cut out by the smallest end mill whose cutting edges reach through their
board. Where a longer, wider one has to do it, the inserts are cut mirrored and go in
face down: the long end mill cuts round them a little deeper than the pocket, the shorter
ones cut the corners there as they do in the pocket, and the long one comes back to go
through the board. What it leaves in the inward corners further down stands above the
surface. "Sharp corners: extra depth" in the clearances (0.5 mm) sets how much
deeper than the pocket the shorter end mills go.

- **Pocket depth** and **gap all round**: half of it comes off the insert and half is
  added to the pocket.
- **Start depth**, as for a V-carve inlay: the pocket cut into a lower surface. The material
  above must be gone over the plug's blank, or over loose inserts. Where a tool of loose
  inserts would come down past the drawing, as into an inside corner rounded off for the
  insert, it is fed down from above the surface instead of coming down fast.
- The insert can be made two ways, under "Insert":
  - **Loose pieces**: each shape is cut right through its board as its own piece, the same
    way up as it goes in, or mirrored where a longer end mill has to cut it out (above). A board thicker than the pocket is deep leaves the insert proud,
    to sand flush.
  - **One plug**: the shapes stay together on a shared backer, mirrored. Glue it in face
    down, then saw or plane the backer off. This keeps many small shapes in their places.

### Several end mills

Add more than one end mill and they are used in the order listed; drag one by its grip to
change the order. Each cuts only what the
ones before it left, so put the largest first; the app says so when the order wastes a
tool. A tool that fits nowhere, or has nothing left to cut, is left out of the file.

### Cutting the plug out

A V-carve plug, or a flat inlay's plug, is carved into a blank the size of the shapes plus
the blank beyond the shapes. Under "Plug blank and cut-out" you can instead have the file cut the plug out
of a larger board as its last step, as one piece, with or without tabs. The file then says
how large the board must be.

- With tabs, the plug stays attached until you cut the tabs.
- Without tabs it comes loose on the last pass: hold it down with tape.
- Either way the cut goes 0.2 mm past the bottom of the board. Put a spoilboard under it.
- The end mills clear the floor out over the plug's edge, into the border, which is waste.
  So a blank beyond the shapes narrower than an end mill is still cleared by it and not left to a smaller
  tool or the V-bit, and no thin wall of material is left standing along the edge. The board
  the file asks for allows for this.
- **End mill for the cut-out**: left alone, the largest of the inlay's end mills that
  reaches through the board does it. Choose another to cut the plug out with a tool the
  inlay does not otherwise use, such as a longer one. The app shows how deep the cut is
  beside the tool's flute length, and refuses the file when the flutes are too short.

### Tabs

An inlay's panel, and a contour's, has one **Tabs** section: three pictures, of which one is
chosen. Under them is only what that one needs.

- **None**: no tabs. What the cut frees comes loose on the last pass: hold it down with tape.
- **Evenly**: the app works the tabs out. **Width** (4 mm), **Thickness** (1 mm) and
  **Spacing** (40 mm): an outline gets a tab about every spacing, and at least three, where
  it is long enough. **Keep an edge free** brings the flat drawing and turns a click on it into that: click an
  outline to keep the edge there free of tabs, click it again to take that away. An edge
  runs from corner to corner, so a smooth curve is one edge. A tab that falls on a free edge
  moves to just past its end, or is left out where it cannot stand.
- **By hand**: only the tabs you place, none worked out. **Width** and **Thickness** as
  above. **Place a tab** brings the flat drawing and turns a click on it into that: click an outline to put a
  tab there, click a tab to take it off. **Start from the even ones** puts a tab wherever
  Evenly would, in place of those placed, to move or take off from there. An outline with
  no tab placed has none, and the file says that nothing holds what it frees.

A line under the buttons says what is set ("3 placed", "1 edge free"), with **Clear** beside
it. Escape ends the mode of the drawing. Placed tabs and free edges are both kept in the
step, whichever is chosen, so going from one to the other loses nothing.

A tab can be placed on a hole of a shape too: click by the hole. A tab on a hole holds what
is in it, the waste of a cut outside or the island of a cut inside, to the material round it; it
does not hold the part. Evenly leaves no tabs on holes, so there is no edge of one to keep
free, and a click by a hole in Keep an edge free says so. A shape of the step standing in
another's hole is an outline of its own. A drawn contour, and loose inserts, cut their shapes
as one area: an outline inside another of its shapes, or a hole another of them fills, is
not cut, and a click there says "That outline is not cut by this step."; a tab placed there
before is taken away by a click on it, and the build says it is not left. A tab placed on a
hole goes with the hole: when what fills it is moved, turned or mirrored within the shape,
when another hole of the shape is closed, and when the shape is moved or mirrored alone and
the hole stays. It is dropped, which is said, when its hole is closed.

A tab placed on a corner sits on the corner. Two tabs closer together than the tool is wide
are one. The tool never comes in on a tab. A
tab is never thicker than half the stock. An open line takes no tabs. The drawing shows
placed tabs and free edges as you set them, and after the files are made every tab in its
true shape: the width is the narrowest, in the middle of the cut, and at the walls a tab is
wider by the tool's diameter. The places follow a shape that you move, scale, stretch, turn
or mirror. When a model's shapes are written anew they follow where the outline is the same
one moved, and are dropped where it is not, and the page says so.

By hand is in a contour, on drawn shapes or tied to a model's, and in a flat inlay of loose
inserts. A tied contour leaves tabs only where it cuts right through; a tab placed on a shape
it does not cut through does nothing, and the file says so. The cut that frees a plug's
blank (a V-carve inlay, or a flat inlay on a backer) is round a rectangle: None and Evenly
only. A contour cut with a V-bit or a ball end mill leaves no tabs: None and Evenly only, to turn them off.

### Clearances

"Clearances", at the bottom of an inlay's panel, holds how that inlay's two files are cut.
A new inlay starts with your defaults from **Settings**, "Toolpath defaults"; "Back to your
defaults" returns to them. The app's own values are in brackets.

- **Travel height** (5 mm): how high above the stock the tool moves between cuts. Raise it
  to clear clamps.
- **Plunge from** (1 mm): the tool drops fast to this height above material already cut, then
  goes down at the plunge feed.
- **Cut past the bottom** (0.2 mm): how far into the spoilboard a part is cut out.
- **Board around a cut-out plug** (5 mm): what is left of the board on every side, beyond
  the cut.
- **Ramp angle** (5°): an end mill does not plunge into the material. It goes down along the path
  it is about to cut, at this slope, and back and forth where the path is too short. Set 0
  to plunge straight down. V-bits, corner-rounding bits and drillings are not affected: they
  plunge, or start in the air.
  **Ramp angle by material** (on by default) lets each file ramp at the angle of the material it cuts:
  metals want a shallow angle, wood a steeper one. Set a material's angle under Settings,
  Materials. Each material the app knows by name has a built-in angle, shown greyed until you
  type one: wood, epoxy tooling and plastic 5°, Bakelite 4°, circuit board, carbon fibre and
  synthetic stone 3°, aluminium, brass and copper 2°, titanium 1°. Your number replaces it, and
  blank brings it back; your own materials have none until you give them one. An inlay's
  pocket is cut in the stock's material and its plug or insert in its own; a material with no angle of its own ramps at the number above. Each
  project keeps a copy of the angles of the materials it cuts, so it opens the same anywhere:
  your library's angle replaces the copy while it has one, a copy stays where the library has
  none, and clearing a material's angle in Materials puts the built-in one back in the open
  project. A project made before the built-in angles keeps cutting as it did: a material with
  no angle of yours ramps at the number above there.
  Off, every file ramps at the number above.
- **Helix where there is room** (off): an end mill that goes down into an area it clears,
  a pocket, an inlay's pocket, the clearing round a plug or insert, goes down round a circle
  instead of along a line, at the ramp angle, and the first ring of the clearing starts where
  the circle ends. The circle is nine tenths of the tool's width, smaller where room is short,
  down to half of it, and never outside the area; where there is less room than that, or it
  would take more than 100 turns, the tool does what it does without the helix there,
  and the file's notes say in how many places. Contours and cut-outs, which ramp along their own
  outline, the finishing pass along the walls, V-bits, chamfers and drillings are not affected.
  With a ramp angle of 0 the tool plunges, helix or not. A step has a setup of its own, so
  ticking this in the Toolpath defaults changes new steps only, not those already there.
- **Left for a finishing pass** (0.1 mm): end mills clear a flat pocket, and cut an insert
  or a contour out, this far short of the walls. The smallest end mill then goes along
  every wall and takes the rest off, so that the walls are cut by one tool and show no step
  where two tools met. It goes down as deep as it is wide at a time, a contour's whole wall
  at once, while what it takes off is at most a tenth of its width; more than that, and it
  goes down by its stepdown, which the file says. Set 0 for none. A V-carve inlay's walls
  are cut by the V-bit, so it has no such pass.

## 4. Other operations on the stock

Pockets, contours, chamfers, drilled holes, threads, facing and *Finish to the model* are made like inlays: click shapes,
then choose the operation. They are listed with the inlays, and each has a panel and a file of its own.

A shape is cut from one material, so it belongs to one inlay at most. Operations are not bound by that:
they use any shapes, also those of an inlay or of another operation. Clicking a shape that
has an inlay opens the inlay; Shift-click selects it instead. With an operation open, any
click adds a shape to it or takes it away. With none open, a click on empty stock clears
what is picked, and a drag moves the view.

Hold Shift and drag over the drawing to pick every shape that lies wholly in the box; the
drag may begin on a shape. They are added to what is picked, or to the operation or inlay
that is open, and nothing is taken away. A line says what in the box was left out: what an
open step does not take, and shapes lost from their part. Escape abandons the box. The box
is for the drawing: in the 3D view, switch **3D** off first.

- **Pocket**: clears the shapes to a flat floor, at the depth given, with one end mill or
  several in order. Inside corners are rounded to the smallest; what is really cut is drawn
  dashed after generating. "The tool's path" chooses between rings that follow the outline
  (the usual way) and straight passes side to side, which end with a pass round the walls
  at each depth. For straight passes, "The passes run" chooses their direction as it does
  for facing: along the longer side of each shape, along X, or along Y. "Start depth"
  begins the clearing below the surface, for a deeper pocket in the floor of another:
  nothing is cut above it, and the material there must be gone over the shapes. Its file alone
  is simulated with that material taken out. "Only what is left" clears just the material the stock
  still holds over the shapes when the list gets to the pocket, which is what an earlier
  step left: put a small tool in a pocket of its own after a larger one and tick it, and it
  goes only into the corners and slots the larger tool could not reach. Without it, a step
  of its own knows nothing of the steps before it and goes over the whole of its shapes,
  mostly through air. Where nothing is left the pocket cuts nothing and says so. It sees
  only whether the material stands or is at the floor: material an earlier step cut partway is
  cleared over its whole area. It is worked out from the stock at the pocket's place in the list, for its own
  picture as for the Export, and again whenever a step above it changes. A step above that
  cannot be made is left out of it, and the pocket says which.
- **Contour**: takes an end mill, a ball end mill or a V-bit along the outlines. *Outside the shapes* keeps the shapes:
  the tool runs round them, and inside their holes. To cut round the outside of a part
  only, add everything inside it to the operation too. *Inside the shapes* cuts them away,
  leaving an opening of their size. *On the line* puts the tool's centre on the outline.
  What the tool cannot enter is left standing: a hole or a gap narrower than it, cut
  outside, a neck, cut inside. The file says how much, and what is cut is dashed on the
  drawing.
  The cut goes to a depth, or right through the stock and a little into the spoilboard,
  with or without tabs. Tabs are left on the outline of each part. What is cut right
  round without one, such as the waste in a hole, an island, a part too small for tabs or
  what a line closes round, comes loose: the file says to hold it down with tape. "Start depth" begins the cut below the surface, for a cut on the
  floor of a pocket or one that goes on where another stopped: nothing is cut above it,
  and the material there must be gone where the tool runs. Its file alone is simulated with
  that material taken out.
  With a **V-bit** the contour engraves a line. The line is as wide as its depth makes
  it, so the panel has a "Line width" beside the depth: typing in either sets the other,
  and a picture shows both. What is kept is the depth, so another V-bit cuts as deep and
  another width. *Outside* and *Inside* put the edge of the line on the outline.
  With an **open line** among the shapes the whole contour runs on the line, and the
  other two sides are greyed out, and the file warns where the step was set to another
  side: put shapes to be cut outside or inside in a contour of their own. Tabs are left
  on closed shapes only: a line has no part to hold. A line is cut back and forth, a pass
  deeper each way, without tabs: with a V-bit an engraved line, with an end mill a slot
  as wide as the tool. A V-bit
  goes straight down, a pass at a time, does not cut through the stock and leaves no
  tabs; it cuts no deeper than its cone is high or its cutting edges are long.
  A **ball end mill** cuts a round-bottomed groove as a V-bit cuts its line: as wide as
  the ball is at the depth, straight down a pass at a time, to a depth, without tabs. The
  panel has the same "Line width", and a picture of the groove with its round bottom. A ball
  cuts no wider than its diameter: a wider line typed there is held to the diameter, at the
  ball's radius deep, and the panel says so.
  Deeper than its ball it cuts as wide as it is, with its straight flutes. It is held to
  its cutting edges as an end mill is, from the material that stands beside the groove.
  *Finish to the model* and *Grooves* take one too. Any other step that has one chosen is
  not built, and says so.
- **Chamfer**: shapes the top edge along the outlines. With a V-bit the edge is bevelled
  to the width given. With a corner-rounding (fillet) bit it is rounded over to the bit's
  own radius, and there is no width to give. Choose the side where the material has been cut
  away: round the shapes, or inside them. Run it after that edge has been cut. The bit's
  tip runs beside the edge, where it expects air; in uncut material it would leave a groove.
  The panel draws the edge in section with the bit against it, to scale: the bevel's width
  and height, the tip's depth, and the room the bit needs beside the edge, where the material
  must be gone (dashed). "Tip clearance" is how far out a V-bit's tip runs, 0.2 mm
  unless changed. The
  bevel stays as wide; more clearance takes the bit deeper and cuts the bevel higher up
  its flutes, where it cuts better, and needs that much more room beside the edge.
  "Edge depth" is for an edge below the surface, such as that of an opening in a pocket's
  floor: the same bevel, that much lower. The material above the edge must be gone on both
  sides of it.

  The edge is cut in passes, each a band of its own in the drawing. No pass goes deeper
  than the cutting row's stepdown, or takes more material than a full groove that deep, which
  is the cut the row is set for. The edge widens as it deepens, so the passes get
  shallower going down: full stepdowns while the edge is narrow, then less and less. A
  deeper stepdown in the row gives fewer passes. A corner-rounding bit is held to the
  groove of a 90° V-bit as deep, flat tip and all, as the feeds model reads it.

  A bevel wider than the V-bit's flank, or than its cutting edges reach, is cut in layers
  from the top: in each layer the bit runs first with its flank on the bevel, then in
  steps out to the edge, so that the uncut part of the bit above the flank only ever
  meets material already taken away. That goes round the outline many times; the panel and
  the file say how many. The panel, and an agent's step_build, name the narrowest V-bit of the
  same angle in the tool list that would cut it from one track; the file's own notes name only
  one of the bits the project's steps use. On a part's edges the file says where the tip runs round
  each of them, the edges alike named together.
- **Drilling**: drills a hole at the centre of each shape, with a drill from the tool list,
  or with a flat end mill plunged straight down, which leaves a flat floor and has to be
  one that cuts at its centre. A hole is as wide as the tool, whatever size its shape is drawn: draw a circle where
  each hole goes. The file says when a shape is not a circle, which is drilled at its
  centre of area, when that centre lies outside a shape bent round it or in a hole of the
  shape's own, as a ring's does, and when circles
  are drawn at another width than the drill's. Shapes that overlap are a hole each. After
  generating, the holes as they are drilled are drawn dashed. The holes are drilled
  nearest first, from the stock's lower left corner.

  A new drilling starts with the drill its circles are drawn for, when they are all one
  width and the tool list has a drill of it; otherwise with the only drill of the list;
  failing that with an end mill as wide as the circles, or none. The panel draws one hole in section, to scale, with the drill at its bottom:
  the drill's width, the length of its point, how deep the hole is full width and how
  deep the point goes, the stock and the spoilboard for a hole right through, and the
  material that must be gone above a start depth (dashed). For holes that start below the
  surface it gives three depths: the start, the hole itself from there down to the tip,
  and the tip from the surface.

  The *depth* is that of the drill's point, so the hole is full width a little less deep;
  the picture says how deep. "Depth measured to" changes that to *the full width*: the
  hole is then as wide as the drill down to the depth, as a pin or a screw needs, and the
  point goes on below by its own length. An end mill has no point, and no such choice.

  A hole deeper than the tool's cutting edges are long is said so under the fields as
  soon as the numbers give it, with a red line across the tool in the picture where its
  cutting edges end; no file is made for it. What counts is where the tip ends, point
  included, and for a drill only the part below where it starts to feed, which is the
  "Plunge from" height above the start depth: above that it stands in material that is gone. Where a shank wider than the drill then comes
  below the surface, the file asks you to make sure the material is gone that wide. An end
  mill's cutting edges are held to the whole depth. *Right through the stock* takes the point past the bottom
  by "Cut past the bottom" and on by its own length, so that the hole is full width where
  it leaves the stock. Put a spoilboard under it. "Start depth" is for holes in the floor
  of a pocket: the drill comes down fast to it, the depth is still measured from the
  surface, and the material above must be gone over each hole.

  The drill goes down at the plunge feed of its cutting row, by the row's depth per pass
  at a time. Between two such pecks it lifts out of the hole to clear the chips and comes
  back to 0.5 mm above where it stopped. A depth per pass as deep as the hole drills it
  in one go. "Wait between pecks" makes the tool wait out of the hole after each lift, in
  whole seconds up to 30, with the spindle running: chips fall off a small drill
  meanwhile, and lubricant runs back in. The file's time counts the waits. The feed and
  stepover of the row are not used. For a hole wider than any tool, cut a pocket or an
  inside contour with an end mill.
- **Thread**: mills a screw thread with a thread mill in the hole at the centre of each
  shape. The hole is drilled first, by a drilling step before it in the list, or outside the
  app: tick *The holes are already there*, and the stock is not asked for them (the file's
  notes say to make sure each is there). Without the tick the holes are looked for in the
  stock. Pick the thread from the table (ISO metric coarse and fine, UNC, UNF) or type its
  diameter and pitch, and its hand. The panel gives the bore range, the usual drill and the
  thread depth, and draws the hole in section, to scale, with the thread mill on its last
  pass. *Right through the stock* or a *thread length*, a *start depth* as for a drilling,
  and the *drilled hole* (the usual drill unless you type another). *Passes* (empty takes
  the tool's row), *Looser by* (to tune the fit) and *Last pass twice* set the cut. The
  table of passes gives each pass's width, the circle the tool's centre runs on and its
  feed, and two lines say how much was taken back for the cutter's size and how much the
  flanks are still thinned. The cut always climbs: a right hand thread from the bottom up,
  a left hand one from the top down. A new thread step starts with the thread mill sold
  for its thread, or the only one in the list. The drawing, after generating, shows two
  dashed circles to each hole: the thread's width and the drilled hole's.
  A thread step on a 3D part's holes (round holes, and areas with a round hole) takes its
  holes from the part: each is threaded as wide as the part has it, from where its material
  begins to 0.2 mm short of its floor, or right through. The panel then has no length, start or
  drilled hole to type; each hole's *From* and *To* are typed in the table as for a drilling,
  and the picture is drawn for the first hole, with the widths of the others named under it.
  The line in the list reads "depths from the part".
- **Facing**: mills an area flat with an end mill. Without shapes that is the whole stock,
  and the tool runs out over every edge. With shapes it is the rectangle around them plus
  the *Face beyond the shapes*. Give a *depth below the surface* to flatten the stock, and *start above the
  surface* to remove what stands on it, such as a glued-in plug. A new facing over a part
  whose top lies below the stock's starts with the depth of that top (of several parts, the
  highest), and follows the shapes you add or take out, and the margin, until you type a depth. After a turn
  that top is the part's as the material then lies: turned over, what was its underside, and with an edge up
  the side of the part that looks to that edge. With a start above the
  surface, the depth may be less than 0: the cut then ends that far above the surface. A
  start under 0 begins the facing below the surface instead, for one in the floor of
  another: nothing is cut above it, and the material there must be gone over the area. The
  panel draws it in section: where the cut starts, what comes off, and what it reaches beyond the shapes. The tool goes side to side in straight passes;
  "The passes run" chooses along the longer side of the area (the fewest turns), left and
  right along X, or to and from the front along Y, which matters for the look of a faced
  surface in wood. "The tool's path" can make it go in rings instead.
  "The tool stops" chooses, by pictures, where the tool stops at the edge of the area.
  *On the edge*, as it always did, puts its centre on the edge: the area is flat to its
  corners, and the tool cuts its radius beyond. *Inside* keeps its edge on the area's
  edge: nothing beyond the area is touched, but the corners are left round to the tool's
  radius, and over a glued-in plug the plug's blank is left standing there and wherever it
  reaches beyond the area. An area narrower than the tool is refused, and one as wide as
  it gets one pass down the middle. Of the whole
  stock, inside keeps the tool off the clamps, and leaves the stock's corners. *Past the
  edge* takes the centre further out, by *Past by* (1 mm to start, up to 50), for a clean
  edge all round: with a 6 mm tool and 1 mm it cuts 4 mm beyond the area. A line under the
  choice says how far beyond the area it cuts, and the section drawn above follows it.
  Hover a picture for what it is for.

  No facing is meant to cut a part. One that does, by the smallest difference said or more (see
  [Checking the stock against the model](#checking-the-stock-against-the-model)), is a fault,
  though it is not tied to the model: the stock, step by step, warns of it on the step, "Cuts into
  the part "Block": up to 1 mm deep, the deepest at X .. Y .. mm, over about .. mm². A depth of
  6 mm stays clear of it.", and the file is still given. The last sentence is left out at a slant,
  and where no depth that stays clear can be typed. There is no way to mark such a cut as meant.

### Which cutter each operation takes

| Operation | Flat end mill | Ball end mill | V-bit | Corner-rounding bit | Drill | Thread mill |
|---|:---:|:---:|:---:|:---:|:---:|:---:|
| V-carve inlay | ✓ ¹ | – | ✓ | – | – | – |
| Flat inlay | ✓ | – | – | – | – | – |
| Pocket | ✓ | – | – | – | – | – |
| Facing | ✓ | – | – | – | – | – |
| Contour | ✓ | ✓ ² | ✓ ² | – | – | – |
| Chamfer | – | – | ✓ | ✓ | – | – |
| Drilling | ✓ | – | – | – | ✓ | – |
| Thread, in a hole | – | – | – | – | – | ✓ |
| Finish to the model | – | ✓ | – | – | – | – |
| Lathe profile, on the 4th axis | ✓ | – | – | – | – | – |
| Grooves, on the 4th axis | ✓ | ✓ | ✓ | – | – | – |
| Thread on the bar, on the 4th axis | – | – | ✓ ³ | – | – | – |
| Part off, on the 4th axis | ✓ | – | – | – | – | – |

1. The V-bit is always needed. Flat end mills clear the flat floor and cut the plug out.
2. As a groove to a depth, not through the stock, and without tabs.
3. 60 degrees or sharper, with a tip flat of a quarter of the pitch at most.

A glue-up, a sawing off and a turn of the material take no cutter.

### Cutting a part from its 3D model

A STEP file (`.step`, `.stp`) brought onto the stock is a part to be cut out of it: drop it
on the window, or choose it where drawings are added. It is stood on its thinnest side in
the middle of the stock, on the bottom. The part brings its **shapes**, worked out from
the model, on a layer of its own named after it: the outline, each way right through and
each round hole as a shape of its own, and its bevelled or rounded edges. The outline
keeps the part's areas at flat heights, its **levels**: they are not shapes of their own,
but a pocket can take them one by one. The shapes go
with the part and cannot be changed one by one. **Add a part…**, under the **+** at the head of **Layers**, brings another STEP file.
A file that takes longer to bring in shows a bar, its reading and then the finding of its shapes,
with **Cancel**: nothing of it is then added.

#### Placing a part

A part is placed under **Edit**, as drawn shapes are. A click on any of its shapes, its
outline or its name selects the whole part: one box, its name and size beside it. Shift-click
and a box dragged round it add it to what is selected, and a selection may hold parts and drawn shapes together; Ctrl+A takes
the parts too. A click on a part's name in **Layers** does the same, outside Edit too, where
it opens Edit with the part selected (not while a step is open), and shows the part's layer
first where it is hidden. On the drawing a part whose layer is hidden is not selected.

- **Moving**: with **Move** (see *Moving*), or nudge it with the arrow keys. **X** and **Y** are of the point of
  the selection's box chosen in the 3 by 3 grid. **Z** is the part's height in the stock,
  0 at the stock's top and less below it, of its top, middle or bottom as its own three
  points choose: a part on the bottom of 12 mm stock is at Z −12 of its bottom. A part
  goes no lower than the bottom. Its size is changed in **Scale**
  (see *Scaling*).
- **Turning** is **Rotate** (see *Turning*). A part's row in **Layers** says the side that is
  up, or its three angles where it is tilted.
- **Flush with the material's top** puts each part's top at Z 0; **Sit on the material's
  bottom** stands it on the bottom; **Centre Z** puts its middle at half the thickness, and
  is greyed for a part taller than the material. Each is greyed where it is so already.
  **Centre X** and **Centre Y** centre the whole selection. All are in **Move**'s row.
- **Copy beside** (Ctrl+D) places the same STEP file again beside it, with its own shapes
  on its own layer; **Delete** takes the part away with its shapes, asking first where a
  step uses them. Delete is refused only where it would leave nothing on the stock.
- **Its file ▾**, with one part alone selected, holds **New version of the file…**,
  **Write the shapes anew** (for a project from before that had none, or shapes from an
  older app), and the choice of body where the file has several.

Mirror and **Keep only** are greyed while a part is in the selection, and **Scale** takes
one part at a time. Rotate is greyed for a part alone while its STEP file is not read and while its
shapes are being written: the title says why. In **Layers** a part's row is the part: its name, how many shapes it has, and its eye,
which hides or shows it. The chevron before it opens the row on its size and, in groups, what
is said of the part (see *Cutting a part from its 3D model*), with its way up and turn, its
position and its height off the bottom folded under **Part details**; a part selected alone
has its row opened, and several rows may be open. Closed, the row of a part with something to mend has a
dot of the warning colour, and so has **Layers** folded away. The state of the stock is said
once, at the foot of the list. A part more detailed than the app can work with says "Curves
simplified, within 0.01 mm" under **Part details**, in grey and as no warning: its curves were
simplified a little, and are still within 0.01 mm of your file.

#### Picking what to cut

A project that holds a part always opens in 3D, under **Pick shapes** and under **Edit**. A
drawing tool taken up under **Edit** brings the flat drawing until you leave **Edit**, and a step of drawn shapes opens
on it, since 3D does not show them; so do drawn shapes selected under **Edit**. Under **Pick shapes**, point at a surface of
the part: it lights, and a line beside it says what a click takes.

- A flat floor, or a wall or a rounding that rises from it: that **level** of the part.
- The outside wall: the whole part, by its outline.
- A hole's wall, floor or point: the hole. A bevelled or rounded edge: the edge whose band
  the face lies on, near its line and no wider than its bevel. A countersink inside a part
  whose top edge is bevelled is the countersink's own edge, not the bevel round the top.
- The top at the stock's surface, the underside, a face that looks down, or a slope under
  an overhang: nothing. The line says why. A slope seen from above is a Slope, a shape of its own.
- A face on a bevel or rounding is its edge and also a Slope. A click takes the edge; while a
  pocket down to the part is open, it takes the Slope.

Shift adds to what is picked, Ctrl takes away, and a click on nothing clears it; a drag
only moves the view. A double click on the part, or on its line in **Layers**, takes it
whole, with all its levels. The **3D** button switches to the flat drawing, which stays
until you switch back or open another project. In the drawing the levels lie over the
outline, each deeper one on top of the one round it: click one to pick it, or the outline's line for the whole
part. Pointing at a row of a step's card lights its shape or level in both.

The part is a plain grey, so that what is picked shows in blue against it. With a step open
that takes its depths from the part, each picked shape carries a small tag with its number, the
number its row has. A tag takes no clicks, and a small hole has its tag beside it. A picked
shape with something to cut is blue. One with nothing to cut is picked but not cut: in the
drawing a dashed edge and no fill, in 3D the part's own grey. Pointing at a row, or at a shape,
fills it whole in orange, and in 3D a hole or a way through shows a flat cap at its top, orange
when pointed at and blue when picked and cut, to be seen from above. An edge of a chamfer is
its line: in the drawing a thick line and no fill, with its tag on the line, in 3D its bevel.

With a step open, a part's shape it cannot cut gives way, in the drawing and in 3D, to one it
can that lies in the same place: a countersink and its hole have one circle, which is the hole
in a drilling and the countersink in a chamfer. In 3D the pointer passes over the bevel of a
countersink in a drilling to the hole under it, and a face with nothing under it the step can
cut lights nothing; the line says so. A shape the step holds already stays clickable, to take
it out. A double click takes the part whole only for a step that cuts the outline.

Only a pocket takes levels. With a contour, a chamfer or a drilling open, a level is the
whole part.

Click a part's surfaces into a pocket, a contour, a chamfer or a drilling, or pick them
and choose the operation: the step then takes its **depths from the part**. Each shape
is cut from its own top to its own floor, unless you type a start or an end for it (below).
The panel is a table with **From** and **To** in mm below the surface. A row holds shapes
that are alike and cut alike, and an edit of it is an edit of them all (below):

- for a pocket on the outline, from the top of its highest level to its deepest floor:
  it clears all the material above the part, level by level, and never below its surface.
  With some levels picked, it clears those alone, each with a row of its own, and leaves
  the others standing. A level starts on the floor of the deepest level round it that is
  cleared, in the same step or one before it, and at the stock's surface where none is;
- where it starts in the **From** field, where it ends in the **To** field;
- the outline of a contour and the ways through: "through" where the part stands on the
  stock's bottom, the field showing where the cut really ends ("12.2 mm through"), and a
  depth where the part is lifted off it. A contour leaves tabs on what it cuts through;
- for a drilling the hole's width, then its depth in a field: "Ø 3, to tip [16.6] mm" for a
  hole ending in a point, the depth of the drill's point; "Ø 6, to [5] mm" for a flat floor;
  "Ø 6, to [18.5] mm through" for a hole right through, where its full width ends. Pointing at
  the field says which;
- for a chamfer the bevel's width in a field, then the V-bit that cuts it, "[1.5] mm V-bit
  90°"; a rounded edge shows its radius there and takes no other;
- a row whose start lies above the part's material, where material may be left on the floor round
  it, says so and by how much when you point at it;
- "nothing to cut", with why when you point at it: such a shape is left out, and the file
  says so;
- "was 5", "was through" or "was 2 to 5 mm" after the numbers, where the shape is cut
  otherwise than when the step was last generated, as when the part's file, its side up or angles,
  a start or an end typed or the stock's thickness changed since; a chamfer's row says
  "changed", with what it was when you point at it. The step's line in the list says
  "changed" too. A shape added to the step since, or one that had nothing to cut then and
  has a cut now, is not marked: there is nothing it was.

To start or end a shape of a pocket, a contour or a drilling elsewhere, type in its row's **From**
or **To** field:

- Enter, or leaving the field, takes it. The part's number is grey; a typed one has a blue frame,
  and under the row **Part's: 3 to 22.75** gives both back. Typing the part's number does too.
- From is 0 or more, and above the stock's bottom. The cut starts there, whatever lies above:
  material standing above it is warned of (below).
- To is more than 0. At or past the stock's thickness, up to 2 mm past, the cut goes right
  through, with tabs. A way through typed shorter says **not through**: no tabs, and the file
  says so.
- A start at or below the end leaves nothing to cut, and the row says so.
- A To below the part's floor cuts into the part, and the row says "0.75 mm into the part";
  the stock step by step says so too.
- Of a drilling: a hole ending in a point moves whole, its point to the To typed; a flat
  hole has its floor there; a hole right through has its full width end there, the point
  below it. At or past the stock's thickness any hole goes right through.
- Numbers go to the thousandth of a mm, as the G-code does, and stay as typed when the part
  is moved, turned or lifted: check them then.
- **To leave material on a floor, type a To that much higher** than the part's (a smaller
  number): a To 0.3 mm higher leaves 0.3 mm. A step that comes to the same floor starts
  that much higher, as it would for material left. *Leave above the floors*, one number for
  every floor of a step, is gone: a project that had it opens with each end typed so, and
  cuts as before. The step keeps it only on an outline whose areas have no keys yet (a
  project from before version 10, until the part's file is read); the panel says so in a
  line with **Take it away**.
- Not for a chamfer, which has no From or To. A pocket on the outline has them for each level.
- Pointing at a shape in the drawing lights its row and brings it into view.

**Rows and levels.** Shapes of one kind and size (to 0.01 mm) with the same depths in the part
and the same start and end as cut share a row: "5 areas", the size ("39.5 × 6.5 mm", or "Ø 7.6 mm"
for a round one), and which ("A to E", "7, 8"). The triangle opens a kind, a row to each shape; one
changed gets a row of its own. The **X** takes the group out of the step.
Levels of an outline have no number: they are lettered A, B, C by place in the outline's list
(highest floor first), with the outline's number before the letter where the step has more
than one outline. The part's own top is called *Top*, and has no row while it lies at the stock's surface. An outline whose levels can be told apart has no row of its own, but its
cleared levels have, also where all are cleared. With *Only what is left* ticked, a From with
nothing typed shows where the material stands, when that is known and deeper.

**Warnings** under a row are one line each, some with a button that types the number that mends them:

- "Material still stands here from 3 mm", **Start at 3**: a start typed below where the material is.
  Said only for a start typed, and where the stock is worked out. Glued-in material above the
  surface is said too ("Material stands 1.2 mm above the surface here"), with no button.
- "Too deep for this bit: it reaches 12 mm here", **Stop at 12**: of a pocket's or a contour's end
  mill whose cutting edges are shorter than the cut is deep (below). Of a cut right through it
  says how deep through is, with no button.
- "0.75 mm into the part", for a To typed past the part's floor.

The file is made all the same: the material may have been cleared by hand. Where the simulation
finds a fast move going through it, the file begins "Do not run this file".

**Material above a start, and a bit's reach.** A pocket with a start typed, or an end mill whose
cutting edges are shorter than its deepest cut, is cut on the stock as it stands when the list gets
to it, as one with *Only what is left* is: the steps above it matter, and a change of one
makes it again. How far such a bit reaches is measured from the material that stands over and beside
each cut (within 0.5 mm of it), as it stands when the bit gets there, less what the pocket's own
shallower levels have cleared round it, and not from the stock's surface. Where the file is
right only because earlier steps took that material away, its notes say "Run this after "Pocket 1" is
done: it takes away material this file counts on being gone." A bit that reaches too short is refused,
with how far it does reach there. A wider shank is looked at in the same way. Where the stock is
not known, or a glue-up above could not be done, the reach is measured from the surface, as before. A drilling
and a pocket down to the part are always measured from the surface.

**A contour's bit** is measured in the same way, from the material on both sides of the strip it runs
in. Facing the part first makes the part's side lower, but the waste on the other side counts too:
where the facing stops at the part's edge, waste stands at its full height beside the bit. Give the
facing a margin of about half the contour's bit, so that it takes that waste down as well. The
refusal says near which X and Y the material stands so high.

**One pocket inside another.** A level holds the deeper ones inside it, and the rules go for each. Cleared in one step
with the part's numbers, the outer is cut first and the inner from the outer's floor. An outer
that ends shallower than the part leaves material, and the inner starts on it; one that ends at
or below the inner's floor takes all of it, and the inner has nothing left to cut. An inner
typed to start higher than the outer's floor cuts air there; deeper, material unless it is gone. In
two steps, either one first, the inner starts on what the outer leaves. Of three, one in the other,
with the middle one left out, the innermost starts on the outermost's floor. A short bit reaches the inner's
floor from the outer's, where the outer is cleared round it first and wide enough for the shank; otherwise the inner is refused.
Inner pockets in outers of different depths are not alike, and have rows apart.

**The side view**, under the drawing, is for a pocket, a contour or a drilling that takes its
depths from a part. It cuts across the middle of the first shape of the picked row, across its
narrow side (a dashed line in the drawing says where), to scale. It shows the material as it
stands before the step, the part's floors, what the step cuts (the picked row stronger) and the
first bit standing at the end of the cut, with a line of words ("12 mm of material beside the bit,
12 mm of cutting edge: reaches"). The **From** and **To** lines can be dragged, in steps of
0.25 mm, and hold on to the top of the material and the part's start (From), and the part's floor and the
bit's reach (To); a click on a line changes nothing, and a drag types the number once, as the field does. The lines take
the arrow keys as well (Shift for ten steps; Home and End go to the ends). A number typed stays until you give the part's
number back: **Part's: 3 to 22.75** under the row does that, and typing the part's own number is none typed. Steps have no
undo of their own. Picking a row, a field or a shape in the side view picks it in all
three places. It can be closed, and the browser remembers.

To bevel an edge of a chamfer wider or narrower than the part has it, type a width in its row:

- It is taken as a depth is, says **typed**, and **Part's: 1.5** gives the part's width back.
- The bevel keeps its top and its slope; its foot goes deeper as it is wider. The passes, the
  layers, how deep the tip runs and what to cut before follow it.
- Wider than the part's is asked for: the stock step by step does not count the band it bevels,
  down to its slope and no lower than the chamfer cut, as a cut into that part, and the file's
  notes say once that it is cut as typed. A cut deeper than that, beside it, into another part,
  or into a wall of the part standing above the bevel's top, still counts. A chamfer that
  could not be made asks nothing.
- Narrower than the part's leaves some of the part's bevel: no fault, and the file's notes say
  it once.
- At most as wide as keeps the bevel's foot above the stock's bottom, and no wider than the
  stock: the field says the most.
- A rounded edge is as wide as its bit's radius: a width typed for it is refused under the row.
- Widths go to the thousandth of a mm.

Each row ends in an **X** that takes its shapes out of the step, with the start, depth or width typed
for them and the levels picked of them; a level's row has its own **X**, which takes that level out,
and the outline with its last level; it works as a click on the shape in the drawing, and on a lost shape
too. One undo takes it back. A row of a hole or an edge that has others of the part like it
(the same width and depth, the same bevel) offers **+ 3 alike**, once for the group, on its
first row: it picks the rest into the step at once, and pointing at it lights them. An agent
finds them in project_get, under `alike`.

Each time you or an agent ask for a tied step's files, the project keeps what each of its
shapes was cut from and to, and the stock's thickness: **Generate** in the step's panel,
the G-code file of the step's menu, **Log a run…** when it makes the files, **Download**
in the export tab, and an agent's `step_build`, `step_log_run`, `timeline_build` and
`gcode_export`. The stock step by step and the export
tab working the list out by themselves, to be looked at, keep nothing. The files asked for
say once among their notes what was cut otherwise than the time before ("Since it was last
generated: shape 13 is cut 6 mm deep, was 5"), and the "was" and "changed" are gone. The
export tab marks a step "changed" and shows that sentence with its file, before you
download it. Undo of the drawing leaves the record as it is: it says what the files last
made cut. A shape taken out of the step, or deleted, leaves the record with it.

A pocket on the outline has a
**Clear round the part**, 6 mm unless you change it: a ring that wide round the outline is cleared too,
down to the part's lowest level open to the side, so that the tool runs on past the open
edges into the waste. With some levels picked, the ring is cleared only within that
far of where a picked level runs out to the outline, down to the deepest such level;
there is none where no picked level runs out to it. Make it at least the tool's radius, or the file says the tool
leaves material where the open edges meet the walls. 0 keeps the tool within the outline, as
where another part or a clamp lies beside it. The pocket keeps off the other parts, and the ring
within the stock. A contour's tool list offers to show only
tools long enough for its deepest row. A contour that cuts right through the stock takes
an end mill: a V-bit does not cut through, and the panel says so.

**Down to the part.** A pocket on a part's outline has a choice under *The cut*:
*Its flat levels*, as above, or *Down to the part*.

Down to the part clears all the material above the part, level by level, slopes and curves too.
Each level is one flat cut. On a slope the levels make stairs.
It never cuts through the stock, and it has no finishing pass along the walls: a finishing step does that.

**Cutting a slope.** Each group of sloped or curved faces of a part that hang together and can be seen
from above is a shape of its own, a **Slope**, drawn hatched; the part's row says how many, under **Part details** ("Slopes, 2 of 9 shapes").
A fillet round a pocket's floor is one, a dome is one. Pick it in the drawing or in 3D like any shape,
and make a pocket on it with *Down to the part*, or *Finish to the model*: no other step, and no pocket on
*Its flat levels*, takes a Slope, and the panel says so. The faces of a bevel or rounding are a Slope too, beside its edge: a
chamfer takes the edge, a pocket down to the part the Slope. The pocket's depth table has a row for it.

- It clears only over the Slope and as far beside it as the width of the widest end mill of the step: a
  6 mm bit clears up to 6 mm beyond the Slope's edge. There is no margin to type.
- Each level is cut a hair (0.012 mm) further inside that edge than the one before, so that the bit
  never comes down fast beside material the level above passed by a hair. Over many levels that adds up, to
  a quarter of the bit's width at most: with a 6 mm bit the deepest levels reach 4.5 mm beside the Slope.
- Past that quarter (some 60 levels of a 3.175 mm bit, 125 of a 6 mm one, counted over all the step's
  tools) the file is still safe but slow: the bit feeds down from higher at each level, and the time
  shown says so. It comes up only with a very fine depth per pass; a deeper pass, or a first step that
  takes the material above, avoids it.
- It goes no deeper than the Slope's lowest point, less *Leave on the part*, and never into the part.
- *Start at*, *No deeper than* and *Only what is left* hold for it as for the outline.
- Several Slopes of one part are cleared as one.
- With the part's outline among the shapes, the file is the outline's: a Slope adds nothing to it.
- It leaves stairs one level high on the Slope. *Finish to the model*, below, goes over them.

The usual way is two steps. First a pocket on the outline or on the flat levels, with a large end
mill, that takes the material above. Then a pocket down to the part on the Slope with a smaller end mill
and *Only what is left* ticked, so that it cuts only what the first left beside the Slope. On the test
fillet, a 6 mm bit held to the slope takes 0.54 min where the outline takes 1.05 min; and a 3.175 mm
bit after a wide outline step takes 1.40 min with *Only what is left* where clearing everything takes
4.13 min.

Material above the part further than a bit's width from the Slope is not cleared by this pocket: the first
step does that, and the file names the steps it counts on. A dome that the STEP file gives as flat
facets, each its own face, is read as rings of bevels and split. Nothing of this has been on the machine.

It has three numbers, and one line under them that says where the levels run and what the first bit is:

- **Leave on the part**: material kept above the part and beside its walls, 0 to 10 mm. 0 clears right down to it.
- **Start at**: how far below the surface the levels begin, 0 to 100000 mm. The material above is taken to be gone. 0 for the surface.
- **No deeper than**: the deepest level. Empty, it is as deep as the part goes. It must be more than *Start at*.

The levels you picked and the starts and ends you typed are kept, and not used then;
they come back when you choose *Its flat levels* again. *Clear round the part* works as before.
*Only what is left* works for such a pocket: at each level it cuts only the material the steps above it
left there, so a small bit after a large one does not clear the whole part again. Material thinner than
about two cells of the stock's grid along a wall an earlier step cut is not seen, and is left.
Where the steps above took everything, the step cuts nothing and says so.
The choice is for a pocket whose shapes are all a part's outlines.

While the paths are made, the line says "Working out the paths: level 14 of 46", with a bar. Stop ends it.
A bit whose stepdown would take it down to a part in more than 500 levels is refused: give it a larger stepdown.
The simulation checks the bit's shank too: a shank that meets material is reported as a problem of the file.

**Finish to the model.** A ball end mill goes over a part's slopes and curves, down to the part.
Clear the part first with a pocket down to the part, then finish. Add *Finish to the model* from the
operations, pick the part's outline (for all its slopes) or single Slopes, and a ball end mill.

- **Ridge height** is how high a ridge may stand between two passes, 0.01 mm unless you change it.
  **Stepover** is how far apart the passes lie, seen from above. Each sets the other.
- **Along X** or **Along Y**: which way the passes run where the part is gentle, left and right or to and
  from the front.
- Where a face stands steeper than 45 degrees, the passes go round the part at even heights instead. The
  app picks for each region.
- Flat floors and upright walls are left to the end mill. Tick *Flat floors and upright walls too* to go
  over everything inside the shapes.
- The ball never cuts into the part. What it cannot reach stays, and the check against the part tells of it.
- The check looks closer at the faces this step goes over: it tells a cut into them from 0.02 mm, and
  material left there that is more than about twice the ridge height.
- Where more material stands over the path than the bit should take in one pass, the file warns how high
  and what to do.
- The time shown is an estimate: how much the machine slows on many short moves is not measured yet.
- With the material on the 4th axis the step waits: a bar is not finished with a ball yet.

A shape inside another starts on that one's floor. Cut the one round it first, in the same
step or one before it: the file says what has to be gone before it runs. Choose the
outline for a pocket, which clears the part's levels, or only the levels to be cleared, and the outline and the ways through
for a contour right through, with tabs, which frees the part. Round holes are for a
drilling.

A project from before, whose pockets held the part's areas, opens with each such pocket on
the whole outline. A pocket that held only some levels, say only a counterbore, then
clears every level above the part, and a second such pocket on the same part, after it,
finds nothing left to cut. Its *Clear round the part* is as far as its own open areas ran into the waste,
or 0 where it held none open.

A project from before levels could be picked takes them as the whole part until the
part's STEP file is read, which needs the file at hand, as the 3D view does: the levels
are then named, with nothing else changed, and can be picked one by one. A pocket keeps the levels it picked
when the part is moved, turned or lifted, and when it gets a new version of its file. A
level the new file has not is **lost**: its row says "Level lost", it is cut by nothing,
and the file says so. Take it out with the button on its row, or pick another.

What is refused, with a line at the top:

- a part's shapes and drawn shapes in one step, whichever comes first;
- a part's shape in an inlay, which is for drawn shapes: draw the inlay over the part, as
  on any stock;
- a shape the part no longer has after it was turned about X or Y or made another body:
  its row says "lost", and **Take lost shapes out** takes them out of the step; until
  then, and while a shape of a part that is gone is in it, the step cannot be generated.

A step with no shapes left keeps its depths from the part, until a shape is chosen into it again:
a drawn one makes it a step on drawn shapes. A step made before steps took their depths
from the part, on a part's shapes, is cut to the numbers typed into it, and offers **Take
the depths from the part**. The list says "depths from the part" of each such step.
Round holes are told apart by how they end: right through, to a flat floor, or to a
point, which is a shape of its own, the hole down to where its full width ends, with its
point below. A drilling takes all three: its row says the hole's width and, for a point,
how deep its tip lies ("Ø 3, point 118°, tip 6.2 mm"). What the app finds and cannot give
as a shape is said in the part's row in **Layers** in a word or two, the sentences behind the "?" beside$
it: a hole that opens downward under the part or lies closed inside it ("1 hole not
reached"), one whose bottom it cannot tell, and faces it set aside. A part whose shapes
were written before holes were told apart says "Holes not told apart": **Write the shapes
anew**, under **Its file**, tells them, and a step keeps the holes it holds.

A level edge bevelled or rounded all the way round is a shape of its own, an **edge**, named
with its bevel's width and the included angle of the V-bit that cuts it, or its rounding's
radius, which side of the material it lies on and how deep its foot is ("bevel 2 mm, V-bit 90°,
outside, foot 4 mm deep"): a bevel 45° off upright is cut by a 90° V-bit. A chamfer takes
it: its row says "2 mm, V-bit 90°", or "r 3" for a rounding. Before a file is made, the row
says "no V-bit of 90°" or "no bit of r 3" where your tool list has no bit that cuts the
edge, and which bit of the list would ('use "V 90°"') where the step's own does not. The
part's row names what it cannot give: the area of
faces not reached from above ("790 mm² not reached"); and faces sloped or curved, which are shapes of their own, **Slopes** ("Slopes, 2 of 9 shapes" under **Part details**; see below). Where none comes of them, the row says why: seen only in pieces too small, or not seen from above.

A bevel or rounding that runs along only part of a rim is a shape too, and a chamfer cuts it
along that stretch only:

- In the drawing it is shown with the part's other shapes, not only while a chamfer is open
  (a plain edge is the one that waits for a chamfer). It is a line along its stretch, with a
  small tick square to it at each end. It is never filled, and it never shows the rest of the rim. Click
  near the line to pick it; a click beside the rest of the rim, or inside it, does not.
- In 3D the bevel's own faces light up, along the stretch, and a click on them picks it.
- Its row says how far it runs: "1.5 mm, V-bit 90°, along 60 mm", or "r 3, along 32.5 mm".
- The width, and the bit, are as for any bevel of the part.
- Two bevels on one rim are two shapes. Shapes alike are of the same side, kind, width and
  height, a rim of the same size, and a stretch as long; never a bevel all the way round.
- The part's row counts it among its shapes, as any bevel.
- A bevel along part of an edge that is not one even strip is not cut, and is named on the part's row
  ("1 uneven bevel along an edge: not cut"), and no chamfer cuts it.

A sharp level edge all the way round, which the model neither bevels nor rounds, is a
**plain edge**: the rim of a hole, a way through or a pocket, or the part's top edge. It is a
shape too, named with its side and how deep its line lies ("plain edge, inside, 3 mm down"),
for a chamfer to bevel:

- It shows only while a chamfer is open. With another step open, none, or in Edit, it is not
  drawn, numbered or picked, and a click on a hole's ring takes the hole.
- With a chamfer open, click its ring in the drawing, or in 3D the wall under it or the flat
  face at its rim. In 3D a picked plain edge is drawn as a ring line at its height.
- Only a chamfer takes one. A pocket, a contour or a drilling on it is refused, in the panel
  and to an agent.
- The chamfer's **Width for plain edges**, under its heading, is the width each plain edge is
  bevelled to. A row's own field types another for that edge: it says **typed**, and
  **Step's: 1** gives the step's width back. The field says the most it may be.
- The bevel's slope is the V-bit's, 45° while none is chosen. A corner-rounding bit rounds
  each plain edge to its radius: the row says "plain edge, r 3" and has no field, and the
  step's field is greyed, with why.
- A plain edge's bevel is asked for: the stock step by step counts no cut into the part for
  it, and the file's notes say once which plain edges were bevelled, how wide.
- Layers does not count plain edges among a part's shapes.
- A part whose shapes were written before plain edges were found says **No plain edges yet**:
  **Write the shapes anew**, under **Its file**, finds them.

**New version of the file…**, under **Its file** with the part selected in Edit, brings a changed STEP file of it. The part
keeps its side up or angles, turn, lift and body, and is placed so that the file's origin stays where
it was on the stock; where the new file has no such body, the part is all of it, and the
notice says so. Its shapes are worked out anew and matched to the old ones: a shape found
again keeps its number, and a step that holds it cuts it as the new file has it. A shape not
found again that a step holds stays in that step as "lost", and the step is not ready until
**Take lost shapes out**; one that no step holds goes. A new shape gets a new number. The
notice says what came of it in short facts: the part's new size and how far its box moved,
where the new file changed them ("part now 65 × 40 × 13 mm · its box moved (-2, 0) mm"),
then "3 shapes changed · 2 changed in steps · 1 new · 2 lost in steps". "Changed in steps"
counts the changed shapes a step holds whose cut is not as it was: their depth, through or
not, a hole's width or how it ends; look at those steps before cutting again. A part that
had no shapes gets all of the new file's written, as at **Write the shapes anew**.

Where the part's old file is not kept here, the part is placed by the corner of its box
instead, and the notice says so: check where it lies before cutting. Where the app cannot
place the new file for another reason, it says why, and nothing is changed. Another part of
the same file is left as it is: bring the new version to each. The same file changes
nothing, and says so. Undo puts the old part, its shapes and its steps back as they were.

### Trimming a plug flush

An inlay with a plug on a backer (a V-carve inlay, or a flat inlay made as "One plug")
has a line "Trim the plug flush" under **After the cut** in its panel, with what the
facing will take off. Its **Add** adds a facing to the list as an operation of its own, named "Trim" and the
inlay's name, over the inlay's shapes and in its material, and opens it. It goes in after the
inlay's glue-up when the list has one, else at the end:

- *Start on the material left above the surface* is ticked. The height the cut starts at
  is then how far the plug stands above the stock by the inlay's own numbers, as long as
  the inlay's glue-up is above the facing in the list; it follows when the inlay changes.
  That is the number the panel shows. The facing's files, its own and its part of a file
  for the stock, start where the material stands on the stock itself, which is worked out
  when they are made: a plug that rests a little high is then not run into. If you saw
  the backer off first, add that as a step, below; the facing then starts at what the
  saw left.
- *Depth below the surface* is 0, so the cut ends flush with the stock. A depth under 0
  stops that far above the surface: -0.2 leaves the plug 0.2 mm proud, to sand flush.
- *Same as the inlay's plug blank* is ticked: the *Face beyond the shapes* is the plug's own, so that
  the area is the plug's blank, and stays so when the inlay's *Blank beyond the shapes* is changed. Untick
  it to type another.

Choose its end mill and generate its file like any other operation's; run it once the
glue has set. Once an inlay has such a facing, its panel leads to it instead of offering
another. Loose inserts are not offered one.

A facing made by hand over an inlay's shapes does the same: its panel says how far that
plug stands above the surface and offers to fill in the fields. Any facing can take its
height from the list: it is the highest of the plugs and inserts glued in above it whose
blanks reach into its area, each as an earlier facing over it left it. Without a glue-up
above it there is nothing to take, and the panel says so.

The file starts cutting at that height and travels above it. Z0 is still the stock's
surface, so set it beside the plug, not on it. The 3D view of the file alone shows the
stock only, not the material standing on it; "Stock, step by step" shows the plug too.

### The glue-up as a step

Gluing a plug or inserts in is done by hand, and has no file. It can still be a line of
the list: **Glue-up**, under "By hand" where inlays and operations are added,
adds it. With one inlay that has none yet it is for that one; with several it asks which,
by name and material, or takes all of them; with shapes selected it is for their inlays. An
inlay's own panel has it as well: **After the cut** lists what is done with the inlay once
it is cut, the glue-up first, each line with **Add** while it is not in the list and
**Open** once it is. The step goes in right after its inlay, drawn with a dashed edge.

Its place in the list is what it says. The lines above it find the stock without the plug;
the lines below it find the plug on the stock. Drag it like any other line. Deleting an
inlay deletes its glue-up with it.

**Saw off the backer**, beside it, is the other step done by hand, for a plug on a backer
that has its glue-up in the list; it asks which plug in the same way, and the inlay's
panel offers it too. It goes in after the
glue-up. Its one number is how far above the surface the saw leaves the plug standing,
which starts at the inlay's gap for the saw: the most the saw can leave. From that step on the
backer is gone, with all of the blank around the shapes, and the plug stands that high.

A glue-up is also where the machine stops, so no file goes across one: what is cut before
it and what is cut after it are always separate files.

#### Checking the stock against the model

Whenever the stock is worked out (the tab **Stock, step by step**, the button at the foot of **Layers**,
or an agent's `timeline_build`), it is compared with each part in it, after every line of the
list. Where the material stands higher than the part, material is **left**; where it lies lower, the
part is **cut into**. Each cell is held against the highest and the lowest of itself and its
eight neighbours, so that a cell at a wall or at the part's edge, where a neighbour is off the
part or on the wall, is not called cut into. Differences under the number in **More**, **Ignore
differences under** (0.01 to 1 mm, at the foot of **Layers**), are not told: 0.05 mm unless
you set another. It is part of the project, one step to undo, and left out of the file while
it is 0.05. A part is checked on the grid the stock is simulated on, whose cells are from 0.05
to about 0.2 mm: a rib or a way through narrower than some three cells has nothing left to
compare.

The stock's 3D view has one line for each part above it, and so has **Export**, under "The
stock": a fault where there is one (▲), otherwise what is still to cut, otherwise that
nothing differs, with **Details**, which shows the drawing with the part's row open in
**Layers**. The line is of the end of the list
and says so ("At the end of the list: …") under any other point; where the stock is not
worked out, was called off, failed or is out of date, it says that, with the button that works
it out. More than four parts: the faults first, four lines, then "N more parts: see Layers". In **Export**, a cut into a part and
a piece cut free are written out as lines, not only as marks. A step's own card, made on its
own, says once "Not checked against the part here: see Stock, step by step", where the step
has depths from a part, or what it cuts lies over a part (a facing without shapes mills the
whole stock, and one with shapes also its margin and its tool's reach beyond them): only the
stock worked through the list is compared. A file that was shown out of the list has that check
on its card, and says this only of a part the check could not be made against.

A step's card also says what the stock, step by step, finds of its file, on the stock as the
steps before leave it (a glued insert standing proud, say): its warnings are listed, and where
it finds problems the card says not to run the file. Where the stock is not worked out for the
project as it is, a step with others before it reads "Simulated without problems, this step
alone". The download stays open in both cases.

Where the stock is not worked out, the foot of **Layers** says so once for all the parts, with
the button that works it out: "Stock not worked out", "Working out cancelled", "Working out
failed" (with the error behind its "?") or "Stock out of date"; the sentence is on hover.
Numbers of an older stock are not given as current. Otherwise a part's opened row says what the
list came to, and only what there is to say, one line to a row, its words at the left and its
amount at the right. The rows are in groups, and a group with nothing in it is left out:

- **Needs a look**: the warnings, in a coloured box with "▲", the part cut loose first of all;
  then what is still to cut, what another side brings up, the grooves no step cuts and what was
  not checked. A warning, or anything not checked, is never folded away.
- **Material left**: on level faces, on slopes, for other steps.
- **Holding**: the outline held, what still joins the part, the neck it hangs by.
- **Cut as drawn**.
- **Part details**, folded: the way up, the position, the height off the bottom, and the facts
  that ask nothing of you, such as the slopes and the simplified curves.

Where nothing differs, that is said under the size. A row that leads to the stock or the drawing
is a link. The "?" at its right end, which can be tapped, says it in plain words, most with a
drawing over them (not of your part), with what you can do and, in small grey words, the exact
place and caveats. The rows say, in these words or shortened to a label and an amount ("On slopes", "up to 2.0 mm"):

- "Not checked: STEP file missing" (with **Bring the file…**), "Not checked: the STEP file could
  not be read", "Not checked: too much to compare" or "Not checked: higher than the stock":
  the part has nothing to compare, and the reason is on hover.
- "▲ Cut loose by "Outline": nothing holds it": a step cut the part free of the stock and
  nothing holds it at the end of the list.
- "▲ Cut into by "Pocket 2": up to 0.2 mm": an operation with depths from the part took material
  from the part. That is a fault, and the file is still given.
- "▲ Cut into by "Facing 1": up to 1.0 mm": a facing took material from the part. No facing is
  meant to, so it is a fault too, and the file is still given.
- "▲ Cut into, by no step known: up to 0.3 mm": the stock stands below the part where no
  step named accounts for it.
- "▲ Overlaps "Wedge": 30.5 mm²", on both parts: they hold the same material seen from above.
- "To cut: the outline and 8 shapes" or "To cut: 3 shapes, 1 partly cut": what is not cut,
  or cut in part; the kinds are on hover. The outline is in it only where it is not cut: where
  it is all there is, "Outline not cut yet". A free outline says nothing.
- "12.4 of its 14.0 minutes of cutting run where the material is gone already when the list gets
  here": a step's moves at a feed, most of its time, take nothing from the stock as it
  stands. It is said from 5 minutes in the air and 60 % of the time at a feed. On a pocket
  it goes on to say to tick "Only what is left". Of a round bar, or a bar turned to a
  slant, it says "run where there is no material": beside such a bar there never was any.
- "Outline held in 4 places": a fact of its own, which is as meant if those are your tabs.
- "Cut as drawn by "Engrave": up to 1.0 mm": an inlay or an engraving over the part, as you
  drew it. It is no fault and no check.
- "Material left: up to 5.0 mm in 3 places, 8.1 mm² in all": what no step has cut yet, with the
  area of all the places, which says how little it may be: the corners a round bit leaves
  are many and small. It is no error by itself; the places are those that hang together.
- "Material left on slopes: up to 2.0 mm": material that stands on a slope. A pocket down to
  the part leaves it as stairs, and *Finish to the model* goes over those. What its ball does not
  get into stays, as where a slope meets a floor. Its "?" says where the most stands.
- "The stock is as the part has it", where there is nothing to say.

After a turn each side says its own rows. On a side with an edge up two of them are quiet: "Side
2 · Uncut over the edge: up to 20 mm" while the outline is not cut, and "Side 2 · Left by a
drill's point: up to 1.47 mm" for what the point leaves at the corner of a flat-floored hole.

A click on a line about a cut or material left shows the stock in 3D at that step with the
colours on. A click on a shapes line leaves the drawing's editing and lights the shapes up.

**Compare**, a switch above the stock's 3D view (its full name is "Compare with the part"), is
on by itself where a part is checked. It colours the stock at each part by the difference at the line shown: blue where
material is left, violet where it is left on slopes, red where the part is cut into (by an
operation with depths from the part, by a facing, or by none known), yellow where any other
operation on drawn shapes cut it, as drawn. The colour is weaker at the smallest difference and full at 0.5 mm,
or at twice the smallest where that is more; the key's scale is a grey ramp. The part
seen through the stock, the switch **Part**, starts off while the comparison is on, and is grey when on. The glued-in
plug or insert is coloured on its top. Under "Against the part" the key names the colours that
are in the picture ("Material left", "Material left on slopes", "Cut into the part", "Cut as
drawn"). "Cut into the part" is always listed, and reads "Cut into the part: none" where every
cut was held against every part and none was found, not even one made as drawn; where that cannot
be said, as with a side not checked or a project changed since, it is listed without "none". Pointing at the stock, or tapping it, reads the
number there, "material left 0.30 mm" or "cut into the part 0.20 mm", also without the
dimensions shown. On a stock whose colour is close to one of these, the app takes another
colour for it that stands out, and the key shows the colours in use.
With the switch off, the address says so, as `…/stock/<n>/plain`, and the
switch is offered only where the stock was compared with a part.

A file whose simulation finds "a rapid move goes through the stock" begins its box with "Do not
run this file: the tool moves fast through material." Where the step has depths from a part whose
top lies below the stock's top, and no Facing comes before it, the box says how far, and to
add a Facing before the operation (one that goes down as far as the part's top) or, where no
part is taller, to make the stock as thick as the part; it says "if nothing cuts that material
first", since it does not know. Where only the bit's side touches material, by no more than 0.02 mm,
as it does coming down fast beside a wall cut before, it is not told of: where a wall stands is
hardly known closer than that. Material further in under the bit is told of however thin.

What it does not see: where a wall stands (a pocket cut a tenth too wide is not seen, as
only its floor and what is beside its walls are compared); the part's undersides, which
cannot be seen from above; a tab from material that was forgotten; and which line of a file
cut into the part, since only the step is named. Material that a step cuts free is not counted
as left. A piece of the stock cut right through all round is a check of its own, on the
line that frees it.

In the 3D view a cut into a part that goes right through the stock shows as the hole it
is, with no colour: there is no material there to colour. The part's row and the step's own
check say such a cut, and an agent's picture from above draws it.

An agent is told what the part's row says, in data and at more length, by `timeline_build` and by
`stock_render` at the end of the list (`againstModels`): for each part what a step tied to
the model took out of it (a fault, to be reported to you), what a facing took (a fault too),
what any other drawn step took (what you drew), what stands below the part now and a cut no step accounts for (a fault too), the material
left and where, the places, and the worst shapes, in bounded lists with the counts of the
rest. `stock_render` at an earlier point says what the stock holds over each part there, and
with `against` draws the difference in the same colours. An agent sets the smallest
difference with `check_set`. `project_get` says what the last stock found of each part,
and whether that is out of date, failed or not worked out.

### Turning the material over

Some work is cut from both faces: a pocket from the top, then the material turned over and
a pocket from the other face. **Turn**, under "By hand" where inlays and operations are
added, puts that turn in the list as a step, at the end, named "Turn 1", "Turn 2". Like a
glue-up it is done by hand and has no file, tool or inlay. Drag it to where the material is turned, open it,
rename it, suppress it, duplicate it or delete it like any other line. A suppressed turn
does nothing.

**Where the material lies.** One turn step takes the material to any way it can lie, as one
step. Its panel shows the material as it lies, with six arrows: tip it away or toward you, roll it
left or right, spin it a quarter left or right on the bed. Press as many as you like: the step
holds where the material ends up, and writes the fewest moves that get it there, so a turn over
is still "about Y". A quarter turn stands the material on an edge; a spin keeps the same face up.
Under the picture the panel says, in the core's words, where it ends up ("Up: the front edge.
At the front: the face first underneath.") and its moves. A face that is sloped is refused, with the
nearest face and how far off it is. In the 3D view, a right-click (a long press on a phone) on a
face of a part opens **Bring this face up**, which sets the turn to bring that face up.

**Sides.** What is cut before the first turn is **Side 1**; each turn begins the next side,
Side 2, then Side 3 after a second turn, whichever face is up (after two turns the first
face is up again, and it is still Side 3). A list with a turn has a heading over each side
in the list: its number, how the material lies, and where the origin is. A list with no
turn looks as it did.

**Shapes keep their place in the material.** A drawn shape is where it is drawn on the
material, and a step after a turn cuts it from the side that is up, at that place. While a
step that cuts from another side than the first is open, one line over the drawing says the
drawing is still seen from Side 1. Tabs laid by spacing stand where the step puts them on
the material as it first lay; one that has to be spaced anew after a turn says so in the
step's warnings. What the step's files leave is drawn over the shapes it belongs to, on the
drawing as it is seen from Side 1: the tabs, the narrow stretches and the outline it cuts.
An agent is told the same places in the same frame, as its own shapes are: the tabs in
`step_build` and in `project_get` (`tabsLeft`). A problem's place and a line number are of
the file, as the material lies when it is cut.

**Shown as it lies.** For a side with a flat face up that does not lie as the material first
lay, turned over, spun on the bed or both, the flat drawing has a switch, **Shown**, with "As
drawn" and "As it lies". Where no turn brings another face up, as with turns that only spin, the
switch shows while a step of that side is open. As it lies, everything on the drawing is where it lies on the machine
seen from above, texts stay upright, the origin mark is at the corner the files count from, and
a click does what it does as drawn. With the face first underneath up, its shapes are solid. A line at the foot says what is swapped or turned, and while
shapes are picked the line under the drawing gives their place from the left and the bottom as
they lie. The choice is kept in the browser. Edit shows the drawing as drawn, and so does an
agent's picture of it.

**Clearances over the drawing.** With the material on the 4th axis the flat drawing has a switch,
**Clearances**, off until you turn it on; the choice is kept in the browser. With a step open it draws
bands across the bar for that step's bit: **no cut** where its middle cannot go, and **to N**
where it goes no deeper than N mm, less than in the middle. The lines at the foot of the drawing say how far out the bit is
counted (the most a file lets it), and that N is only the room where the cutting length is not typed.
While the drawing is edited the bands stay those of the step that was open. The bit is the one the
bar's picture shows where that is one of the step's own, else the step's first; with several of its
own, choose one beside the switch, and the picture shows that one too.

A shape of the step that is refused where it lies is outlined, with a short line and how far to
stick the bit out; the **?** has the whole of it. Every bit of the step is checked. Pockets,
contours, drillings and facings are marked; chamfers, threads, inlays, a pocket down to the part, a
pocket that runs past a part's open edge and any step with the bar at another angle than 0 or 180
are not, and a line says so. The marks are a first look: the step's own check,
when its file is made, is what holds. Nothing is moved or changed.

**Clearances in 3D.** The two 3D views of a bar on the axis, the stock step by step and the one
while editing, have the same switch: on in one is on in all. Over the bar it draws, for the bit
chosen beside it (the open step's, until you pick another): orange hatch where the material is
**never cut**, green rings where **a part fits** whose ends are cut round, and, where the bit does
not reach the middle of the bar, what is **too deep for this bit**. With **No bit** only the ring
that holds for every bit is drawn. A line says why where no part fits, as for a drill. It only
shows: nothing is refused or changed by it. In the stock's view the bit is chosen in the key over
the picture, with the colours and that line.

**Show chucks**, beside it (in the stock's view the switch **Chucks**), draws what holds the bar in those two views: the chucks with their
jaws, or the tailstock, and their names. It is off until you turn it on, and kept in the browser
too. With it off, the grey ends of the bar still show where the jaws are, and the view is fitted
to the bar; switching it fits the view again.

**Show first top**, after it (**First top** in the stock's view), marks with a small triangle the first top: the side that was up
before any turn. Its tip points toward the material. It lies on the chuck while the chucks are
shown, and with them hidden on the grey end in its jaws, or on the start of the bar where how far
the jaws take it in is not known. It turns with the material and shows faintly through what hides
it. It is on until you turn it off, and kept in the browser.

**A side on an edge.** When an edge is up, its heading says so ("Side 2 · front edge up") with
the size of the material as it lies, and the file's header says the edge too, but the file's name
carries only the side. **Export** says it under the file ("side 2 · front edge up"). Only the
part's shapes of that edge can be cut there, and they are kept on that edge's own page: with a step
on them open, or with **Picking for** set to that side, the drawing area shows the part
in 3D as it stands, or with **3D** off the edge's page instead of the drawing, and Draw and Edit are greyed, as drawn shapes cannot be cut with an edge up.
A step on drawn shapes there waits, and says so. Glue-ups, sawing off and inlays are refused with
an edge up.

**What the check did not look at.** What was cut standing on an edge is checked against the part
from that edge, and said on the step and on the part's line as any side's cut is, its place on that
edge's page. Where the part as that edge sees it is not at hand, that side is not checked. Where the
material stands on an edge when the list ends, what is left between the sides, what still joins the
part and the tabs held are not said. The part's line says so quietly, in a line of its own with no mark
of something to mend, and it is never read as "nothing found": it is what the check cannot say. An agent has these as `notChecked` of each part, apart from what was found.

**After a cut on an edge.** With a face up again at the end of the list, what is left between the
sides, what still joins the part and the tabs held are said. Where a cut from an edge made an end of
a thickness, it is known only to a cell of the material, and is said so: "0.4 mm, to 0.1 mm". One
that is no more than that is "perhaps cut through": do not rely on it to hold. Of what is left
between, the line keeps "up to" the thickest and adds the least at those places: "up to 2 mm in
2 places, the thinnest 0.4 mm, to 0.1 mm". Where the thickest is itself read from such a cut, it
says so too: "up to 2 mm, to 0.1 mm". The depth said to meet a cut made on an edge only
first meets it, and may not clear it everywhere. Where a cut from a face has already broken into
the cut from an edge, what stands beside the break is still said, often only the wall of a round
hole, and the step is not told it stops short there; the line says "beside a break into the cut
from an edge" after the thinnest where it knows that the thinnest stands there.

**The files.** The lines from one turn to the next are one file, and none goes across a
turn. In a list with a turn each file says its side in its name (`Plate-01-side-2-stock.cnc`)
and in its header: the side, how the material lies, and that X0 Y0 and Z0 are taken on the
material as it lies now. Side 1's file says only that side 1 is up. With Z0 on the top of
the material, the header also says that its depths count on the material being as thick as
the project says, so measure the material. A plug's or an insert's file is cut on a board
of its own and names no side. **Export** says the side under each file. A list with no turn
writes the files it always wrote.

**The 3D view.** After a turn, the stock in 3D can be looked at from above, the side that is up
and the cuts made from it, and from below, the face that is down, with the cuts of the other
sides. For a cut made standing on an edge, **Look from** picks the face to look from, and the
stock is shown as that face's cuts left it. An agent's `stock_render` takes `from: "below"` for the
first, `seenFrom` (a face: top, bottom, front, back, left, right) for the second, and `project_get`,
`timeline_build` and `gcode_export` say the side of each step and file, how the material lies there
(`up`, `front`, `size`, `lie`) and the turn before it, a turn its `moves` and where it `ends`.

**What is left between the sides.** Where a cut from one side and a cut from the other
meet, material may stand between them and still join a part to the rest of the stock: a web.
Each part's line over the 3D view and in Export then says "Left between the sides: up to
0.36 mm in 2 places", marked as something to mend; the file is still given. The step that cut
last there is told it stops short of the other side's cut, with the depth that would meet it,
in its warnings, on its chip in the stock view and under its Depth ("0.36 mm short of the cut
from side 1. 3 mm meets it."). Open the part's row in Layers for the rest: a row for each side
that has something to say, its number at the start ("Side 2 · Cut into by ..."), and one row,
"Still joined in 6 places: 4 tabs, 2 others", which opens a table of what still holds the part
after the last step: what it is, where (X and Y of the drawing) and how thick. A tab another
side has cut into reads "Tab, cut into from side 2 · 0.4 of 1.0 mm", and the step that made the
tabs says so under its Tabs ("After the last step: 1 of 4 tabs cut into from side 2, 0.4 mm
left."), marked only where nothing is left of a tab. An agent has the same in `timeline_build`
and `stock_render`: per part `sides`, `leftBetweenSides` and `stillJoined`, per step
`shortOf` and `tabsHeld`. A list with no turn says none of it.

**A part's other side.** After a turn the part shows the face now up, and its shapes: a
recess underneath, holes from below, or the shapes of an edge. They are of the face the step stands on, and a step on
them is cut from that side. With a step open, the 3D view shows the part as the material
lies for that step; with none open, **Picking for** over the view, Side 1 and Side 2, says
which side's shapes are picked and where a new step goes (at the end of that side). On the
flat drawing, which stays as first laid and seen from Side 1, the underside's shapes are
drawn dashed where they lie and can be clicked there. A step dragged across the turn keeps
its shapes but waits: it is marked "!" with "Shapes are on side 2", gives no file, and is
mended by dragging it back or picking shapes of the side it stands on. The part's detail
says "From side 2: a recess and 2 holes" for what only the other side brings up, and, where
no side of the list reaches a face of the part, "No side reaches: 5 faces, 185 mm²" over a
table of them (face, where, how high, area); that is read from the part's own geometry, not
from what the steps cut, and the files are still given. What a lathe profile turns
counts as reached once the stock is worked out with it. Facing, sawing off and inlays
cannot take a part's shapes after a turn, and say so. An agent reads the same in
`project_get` (each shape's `face`, any of the six, and `sides`, a part's `undersideShapes`,
`edgeShapes` for each edge, `fromOtherSide` and `noSideReaches`, a step's `waiting`) and in `timeline_build`; `step_add` puts a step on
the underside's shapes after the turn, as the page does, and says when a step it was told to
place waits.

**What is not there yet.** A step that takes its numbers from the part after a turn is
refused in words where the core does not build it; the part's check stops at the first turn.
The places left between the sides are not marked on the drawing. An inlay whose glue-up or sawing stands after a
turn its pocket stands before is refused, and so are steps on either side of a turn
exported as one file. The 4th axis turns the material by itself: see
[On the 4th axis](#on-the-4th-axis).

**For an agent.** `step_add` and `step_update` take the turn as `about` (x, y, z) with `angle`
(90, 180, 270), as `moves` in order, or as `up` and `front` (the face that is to be up and the face
at the front, as the material first lay: top, bottom, front, back, left, right). Any of them is
written as the page writes it, its fewest moves, so the page's panel and an agent give the same
file. An update that gives one form replaces the turn, never both. A pair of faces that is no lie
(the same face, or opposite faces) is refused in words. The answer says where the material ends up
and the moves, in the core's words. A turn is over about Y by default.

**Not built.** A quarter turn is built as far as the material goes; a locating hole is cut only
above every quarter turn: none after one. What stands on an edge cuts the part's shapes of that edge,
nothing else.

### On the 4th axis

A bar held in the module's chuck is turned by the machine, and one file cuts all its sides.

**Holding it.** Under **Stock and drawings**, set **Held** to **On the 4th axis**. The **Bar**
is **Rectangular** (the length, Width (Y), Thickness) or **Round** (the length, Diameter; its
page is as deep as the diameter). The length is one number, the material between the jaws,
measured with a rule and named by what holds the far end: **Between the jaws** with a second
chuck, **Jaws to tailstock**, or **Out of the jaws** to a free end. Nothing counts what the jaws
hold, and X 0 is at the first jaws' tips. It is the same field beside the drawing while it is
edited. A board just put on the axis has it empty, and no step cuts until it is typed; it is asked
for again after a drawing is replaced or scaled, or the stock made larger, where a second chuck
comes or goes, and where a free end is put on the tailstock. An undo or redo gives a length back as typed only if it was typed in the same set-up:
a set-up ends when the bar goes on or off the axis, what its far end is on changes, or a second chuck comes or goes in the machine's settings. The jaws turned round keep the length as typed. The bar goes further into them one way than the other, so measure it again and type the new length: the jaws' tips are taken to be where the length says. **Fit stock to
shapes** leaves at a jaw or the tailstock the margin or what the bits need there, whichever is
more: room to cut round the part, with the finishing allowance, what a pocket on the outline of a
part clears round it, and the slot of a parting off. It may shorten a typed length where something holds the far end; where the shapes need more,
where the end is free, or where none is typed, it says how much they need and the length is to be
typed. **Free end** is **On the tailstock** or
**Free**, and its words follow what the machine has at the bar's far end: **Far end** is **In the
second chuck** or **Free** with a second chuck there, and **Free end** is **Held** or **Free** with
nothing there.

With the chucks said to have no jaws and what one sweeps left empty, the panel says that no step is
cut until the jaws' steps or the sweeps are typed in the machine's settings; the **?** has the whole
line.

**How the jaws hold it** is a picture to tap for each way the jaw can grip; a bar newly put on
the axis starts on the only one that can hold it, else the usual way. The **?** beside it shows
what a caliper should read across the jaws (below). Under them stands the bar in the jaws drawn to
scale, its held ends grey, with the walls at the jaws' tips and the line of what the jaws and the
chuck sweep.

**How deep a bit cuts.** Under the bar's picture, **Show the reach of** picks one of the project's
bits; it starts as the first tool of the step last open, else none, and a bit chosen over the
drawing among a step's own is chosen here too. The picture then shades, from the
top of the bar down, how deep that bit cuts along the bar, with a number on each stretch, mm, and
**no cut** where no tool goes. The line under it says the depth in the middle and beside the jaws,
and how far the bit must stick out to reach the axis everywhere. With the bit's length typed, the
depths are counted with the bit as far out as a file on this bar lets it (the line says how far);
without it, as far out as each cut needs. They are of the bar as no step has cut it.
The line also says where the cutting edges are what ends a depth, or that their length is not typed.
It begins with the step and the angle of the bar it is counted for. A rectangular bar is drawn as it
lies at that angle while a reach is shown.

A change of the machine changes no bar. Where a bar no longer fits it (the far end changed, the
jaws removed or changed), its panel says so in a line with a button that puts it right, and asks
for the length again where a second chuck came or went.

Y0 and Z0 are on the axis and X0 is by the headstock, so there is no work origin to
pick. A bar too long for the module is refused, and so is the switch while the list
holds a turn of the other kind: turns are never converted. A bar that sweeps more than 92 mm as
it turns (a round bar's diameter, a rectangular bar's diagonal) is built, and each step that cuts
warns of it: go on at your own measure. A new project's page is 150 mm deep, so set it to the
bar's own. Nothing asks whether the bar or a chuck's jaws clear the bed as they turn, nor whether
the bar fits under the spindle: see it as you set the jaws and turn the bar by hand. The
list and a turn's panel say a round bar's size as how long it is and how far across: "200 long,
50 across".

A module may have a second chuck in the tailstock's place: **Far end** in the machine's settings.
A project opened here takes this browser's machine, not the one in its file. A bar is cut only
where what it was set up on is what the machine has there: on a machine with a second chuck its far
end is held in it, and otherwise each step that cuts says why.

**Turns.** **Turn**, under "4th axis" where inlays and operations are added, adds a turn on the axis, to the next quarter. In its panel, **Turn to** takes
any angle, counted from how the bar first lay, the chips give 0°, 90°, 180° and 270°, and **Bring a
face up** needs no button: while the turn is open, a face of a part clicked in 3D sets the angle,
one click after another, and the face under the pointer is lit. A drag turns the view and sets
nothing. A face that leans along the bar is refused with the nearest angle. The view shows the bar
at the angle set; with its **3D** button off, **Show in 3D** in the panel brings it back. The list says "On the axis, to 30°". The machine makes the turn inside the file, so
nothing is done by hand and the file does not end there. Drawn shapes are cut with the bar at 0° or
180°; at 90° or 270° a step with drawn shapes says it cannot be cut there. A glue-up, a sawing off,
an inlay and locating holes are cut with the material on the bed.

**At a slant** (any angle but those four):

- Built: a facing of all of the bar, and a drilling or a pocket on a part's shapes seen at that
  angle, with depths from the part. **Lathe profile**, **Grooves**, **Thread on the bar** and
  **Part off** turn the bar themselves, so
  the angle it stands at is no matter to them. Every other step is refused in words.
- A facing's picture is the bar's section as it stands, with 0 at the highest the uncut bar
  reaches. A depth taken from a part before a turn was put above the facing stays as it was, and
  the panel says so under it. Where the facing then cuts into a part, the step warns of it.
- The part's shapes of that angle are written by themselves, and written again when the part, the
  bar or the material's size changes.
- While shapes are picked for such a side, **3D** shows the part and the bar turned to the angle,
  and a face is clicked there as a shape is on the page of that angle. The foot of the view says the
  side and the angle. The **3D** button shows the page in its place.
- Headings and a step's file say how large the bar is as it lies. **Look from** offers each angle
  that was cut. The material may be shown a little fuller than it is, and the view says how much.
- In the stock view from above, the front and back faces of a rectangular bar show what was cut
  from them, where the bar lies at a quarter angle. In a list with no slant each face is as it was
  when last up. A round bar, and any bar at a slant, is drawn with plain sides.
- The part is checked at the angle where its shapes and the bar as seen from there are at hand;
  else the side is named as not checked.
  A part's rows for such a side name the angle ("Side 2 at 30°"), and a checked side with nothing to
  report says it is as the part has it.
  The page of that angle, where its shapes are picked, has a small cross at each place the check found
  something there, and the cross says what on hover.
- In a list with a slant, what is left between the sides, what still joins and the tabs held are
  not worked out.

**In 3D.** With **Dimensions** on, the numbers under the pointer are as the file counts
them: X from its zero by the headstock, Y and Z from the axis. A step's own view shows the bar as
it lies where the step stands, as a plain block: a round bar is not drawn round there, and at a
slant the block is the box round the bar.

**The machine's sizes.** Settings, **Machine**, **4th axis** holds them in four groups, with the
limits and the A axis folded under them. They have defaults, the Carvera Air's: the jaws'
steps, how far their tips stand from X0 (39.4 mm), the tailstock's body (47 mm), the back (-21) and
the collet on the axis (16 mm wide, 20 mm high) as measured on one machine and marked so, the
longest and widest bar and A's rate the maker's. Confirm them on yours.
[Every number of the 4th axis](4th-axis-sizes.md) shows with pictures what each one measures.

- **The module**: how far the jaws' tips stand from X0, what is at the **Far end** (Tailstock,
  Second chuck or Nothing), the tailstock's body, and how much is **Kept off the chucks**.
- **The chucks' jaws**: their steps (below), shown as the Carvera Air's until you type one. With the
  jaws removed, what each chuck sweeps as it turns with its jaws set on the bar is to be typed: no
  step is cut until then.
- **The spindle**: **Collet, across** and **Collet's bottom below the housing** (the same two sizes
  as under **Collet**), and the **Housing, from the tool's middle** to the left and to the right,
  seen from the front.
- **The back**.

No height of the axis is typed: the Controller's Z probe on the module puts Z0 on the axis, and
the machine measures each tool.

- **The back: Y behind the module**: the machine's own Y behind the module, as the Controller shows
  it, 0 or less. Move the spindle behind the module and read it.
- **Collet, across**: how wide the collet is.
- **Collet's bottom below the housing**: how far the collet's flat bottom stands below the
  underside of the spindle's housing.

A side of the housing not typed is half of **Housing width** (under **Collet**) where that is
typed, and otherwise the Carvera Air's as measured on one machine: 35 mm to the left of the tool's
middle and 45 mm to the right.

**Stepped jaws.** With the steps of the chucks' jaws known, the housing may come over a low step
lower than over a high one, so that a bit sticks out less.

- With the machine: each step's width and how far it stands out of the chuck's face, from the long
  end, how thick a jaw is, and, if you like, how near its inner end comes to the axis and how far
  from it. A bar outside what a face can then hold is warned of.
- With each bar: which face of the jaws holds it. That is the long end, or with the jaws reversed
  the inner or the outer step. Both chucks are taken to be set alike.
- With each bar, if you like: measure across the jaws with a caliper. The **?** beside **How the
  jaws hold it** draws the jaws from the side, for this bar and face, with the caliper across two
  opposite jaws at each step from their tips back and the reading to expect at each; reversed, one
  reading, across the widest place. A little less is usual, as the grips are hollow. More means
  the jaws stand out further than the app counts: check the jaw's sizes in the machine's
  settings. It only tells; no step waits on it.
- Look at which way round the jaws are. Set the usual way in, each of their steps but the
  widest reads the same across as one of the reversed faces: the tips as the outer step, the
  middle one as the inner step. Only a reading across the widest place tells them apart.
- **The app cannot check the jaws themselves.** It does not catch jaws that stand out further
  than typed, or jaws mounted another way than said, most likely where a reversed face is said.
  Measure the jaw's sizes with care, as the housing is kept above the jaws by them.
- Reversed, the bar's end is on a step: the app works out from the jaws how far it goes in.
  A face the jaw does not have gives no file either.

**What holds the bar** is a wall. No move brings the tool or the collet over the chuck's jaws, a
second chuck's or the tailstock, or within 2 mm of them (the module's clearance), at any height.
The housing may pass over, high enough: the file then asks for the bit to stick out further, or
the step gives no file. A free end has no wall. The machine itself checks none of this.

**A facing of all of the bar** stops short of each wall, and the step says how much is left
there. A bar with too little free length for a pass gives no file.

**The way to the back.** Before each change of tool and before its end, the file takes the tool
straight back behind the module at the height of travel, and lifts it there. Before the first tool
it lifts first, then goes back. After a change the bar is turned with the tool at the back. The
tool then goes along the back, down to the height of travel, and only then out over the bar.

A bit seated so far out that it cannot be lifted to a Z of the file, or so short that it cannot
get down to one, is stopped by the machine's own limit alone. The community firmware's limit
on Z is off on the Carvera Air as shipped, as read in its
code: switch **Soft Limits** on in the Controller. Not tried on the machine: that the limit stops
such a bit, this order, and what stands behind the module at the height of travel.

**The file.** A file of a bar on the axis is saved as one of the bed is: from the step's card,
from Export, and joined from picked steps. Two try files have run on a Carvera Air with firmware
2.3.1c and Controller 2.3.0: one that cut nothing, with a change of tool, A to 90 degrees and back
and the way to the back; and one the app's core wrote, with marks 0.2 mm deep at 0 and 180 degrees
on a round bar 20 mm across held in two chucks. Other
versions have not been tried. Nor have a cut at 90 degrees or at a slant, a rectangular bar and
how its A0 is set, a tailstock or runout.

A file that cuts nothing turns no A and is not one to run: Export says why in its place. No cut
made while the bar turns has been run on a machine yet: see
[Turning a part](#turning-a-part-on-the-4th-axis).

Under the file stands what is to be done before a run:

- Tick the Z probe in the Controller.
- Switch on Soft Limits in the Controller.
- Set the origin for the 4th axis with 0 and 0 typed.
- Clear any levelling.
- Set A0 with the bar as it first lay, a rectangular one with the face first up level. Leave it, for a file that does not begin at the first cut.
- Have the spindle at the back, behind the module, before the run starts and before the machine
  is homed or reset. From elsewhere those go in a slant, and the file first goes straight back:
  clear only from beside the bar between the jaws.

Where a step would ask for a
spoilboard, a cut through the bar says that it comes out into air under it and that what it frees
is loose.

**For an agent.** `stock_set` takes `held`, `bar`, `diameter`, `width` (the one length; `null` for not said),
`tailstock`, `heldOn` (`tip`, `inner`, `outer`, `outermost`).
A bar put on the axis with no `heldOn` starts on the same face as in the page.
`step_add` and `step_update` take a turn as `to`, any angle, or as `face`: the direction a face
looks out to in the material as it first lay, `[x, y, z]` (along the bar, to the back, up).
`project_get` says how the bar is held (`holding`), each step's `angle`, and the `angle` of a
part's shape seen at a slant, whose place is on the page of that angle. `stock_render` takes
`seenAtAngle` for an angle that was cut. `machine_get` and `machine_set` read and set the module's
sizes, the collet's width and height (`holderDiameter`, `holderHeight`), the housing's width
(`spindleDiameter`) and how far the housing reaches to the left and to the right of the tool's middle
(`spindleLeft`, `spindleRight`); the page asks you to allow a change. The jaws are `jaws` of `axis`,
as `{ steps: [{ wide, out }], thick }` or `"none"`, with `jawsFrom` and `jawsTo`; `holding.jaws` of `project_get`
says how they stand on the bar and what a caliper should read. `bar_reach` says
how deep a tool cuts at each place along the bar (`cuts`), what ends that (`boundBy`), how far to stick
it out to reach the axis, and for a cut at a place the lines its step would be refused in for how deep
it goes and what it comes too near. `deepest` beside `cuts` is only how far the collet and the housing
let the tip go. Off the middle of a round bar, and at a slant, give a cut its `across`: without it the
bar is taken to be as high there as it is anywhere. A cut that goes right through the bar says
`through`, and a drill is then not refused for going deeper than the bar. With `stepId` of a drilling
it also answers `holes`, one for each shape, with its place, its depth and in `refused` the lines it
is refused in, the drilling's own among them. `gcode_export`
writes the files as it does the bed's, each in `made` with the angles it turns to (`turns`). One
that is not given out is listed in `notGivenOut` with the line that says why.

### Turning a part on the 4th axis

Four steps cut while the bar turns. They are offered only for a bar on the 4th axis, under
"4th axis", and each is of one part of a 3D model.

- **Lathe profile** turns the part's outline: cylinders, cones, square shoulders, grooves and
  domed ends.
- **Grooves** cuts grooves that wind round the part: see [Grooves](#grooves).
- **Thread on the bar** cuts an outside thread on a peg: see [Thread on the bar](#thread-on-the-bar).
- **Part off** cuts the slot that takes the part off the bar, at its end by the chuck or at its far end.

**What you set.** In a lathe profile with **Cut** on **All round**: the part (where there are several), the stretch (**From**, **To**, counted from the
part's end by the chuck, or all of it), **Left for the finish** (0.2 mm), **Ridge on slopes**
(0.02 mm) and the tools. The panel draws the outline, and what the tools cannot reach in
orange. In a part off: the part, the **End** (**By the chuck** or **Far end**), one tool and the neck. Speeds and depths come from each tool's
cutting row.

This is the profile **All round**. It can instead cut [picked faces](#picked-faces) alone.

**How it cuts.** The mill stands beside the axis, its rim over it, so that its side cuts and not
its middle. It moves onto the axis only to square a corner or to finish a tip. It works from the
free end towards the chuck. The bar turns so that the material furthest out passes at the row's
feed, never faster than the A axis turns. A thin part is therefore cut slowly, and the step says
how slowly.

**Tools.** One flat end mill or more, in the order they are used: put the widest first. Each cuts
only what those before it left. The finish leaves the ridge you set on cones and domes.

**What is left on the part.**

- A groove narrower than every mill stays, and the step says it, named by where it begins: "Groove at 18 mm, 2 wide and
  1.5 deep: too narrow for these mills." A narrower mill added after clears it.
- A corner no flat mill reaches is said the same way, with its place and depth.
- A stretch that is not all in the bar is refused by its profile, and a part that is not is
  warned of by its part off.
- A flat, a hole or a slot is not turned. It is left for other steps.
- A stretch that is not round is turned to the circle its corners sweep, and the step says where.

**The ends.** A lathe profile cuts no neck. Where its stretch reaches an end of the part that
something holds, it leaves a stem past that end, half as thick as the part beside it and 2 mm at
the least: the one by the chuck drives the part, and the one at a held far end joins it to the
tailstock or the second chuck. At a free far end the bar past the part is turned away. A part off
parts one end of the part; add one for each end you want parted. **Far end** can be chosen only
where the bar's far end is held.

**The neck.** A part off leaves a neck, 2 mm across unless you set another. Stop the spindle and
saw it by hand, then file the stub. Where the part has no material as wide as the neck there, as
at a hole, the file is made and warns: the neck holds only while the bar is solid there. A neck
of 0 cuts right through; by the chuck it is taken only where the bar's far end holds the part.
At the far end it may also be below 0, down to -1: the mill goes that far past the middle, so
that an error in the height leaves no pip. -0.2 is 0.2 mm past the middle.

**What a later step is told.** A step that cuts into a stem, or into or past a neck, says so, and
how thick it was. Past the far stem of a profile it is told only where that stem is under 4 mm
across: it alone drives the bar there, so move the step above the profile. A flat on the part that
runs out over a stem is not said, unless it goes less than half as far from the axis as the part
reaches there.

**The order in the list.** The profile first, then flats and holes, then the part off at the far
end, and the one by the chuck last: the chuck drives the bar through that end. A new part off is
put in that order. With two parts, start with the one furthest from the chuck.

**The part's card.** What was turned is judged round the bar. Material seen from above on level
faces is not said a second time where the check round the bar says every place of it, nor on
slopes where its deepest is what that check found. Turned slopes are not counted as partly cut, and after a part off the neck's line
stands in place of "Outline held". The card has a line for each end that is parted off, and says where a stem still holds
a far end that no part off has cut. A cut into the part seen from above that no step accounts for
is said also where the bar was cut as it turned, as perhaps that. Where lathe profiles that ran
take all of the part's length, its underside is cut: it is not said to be "Underside not cut" or
"not reached". That takes the stock worked out as the project is now.

After a part off by the chuck:

- nothing more of that part is cut;
- with a neck, only what lies between the chuck and the slot may still be cut, not the neck;
- with a neck of 0, no step that cuts may follow at all.

After a part off at the far end, the part is still cut. With a neck, a step past it or into it is warned of. Cut right
through, a step that cuts past the slot is refused: the bar there is loose on a tailstock, and with a
second chuck nothing drives it. What of it does not reach the second chuck is loose there too.

**What the simulation calls loose.** What reaches the chuck is held, however short, and so is what
reaches a second chuck. What reaches a tailstock alone is held only after a part off by the chuck
cut it off there; after any other cut through it is loose. All else is loose. A bar less than 0.1 mm
thick counts as cut through. A part in a loose piece is named by the step that freed it. Of a loose
piece with no part in it, a part off at the far end says it itself before the run.

**What a second chuck alone holds** is not loose, but nothing drives it. The step that cuts it off
from the first chuck says so, with where it begins and which parts are in it. A part off right
through says it before the run.

**How long.** It is slow, mostly because of the A axis. For a test part 58 mm long in a 14 mm bar,
with a 3.175 mm mill taking 0.5 mm a pass, the app works out about 95 minutes for the profile and
13 for the part off. Neither was timed on the machine. Bar past a free end is turned away, so a
shorter bar saves time.

**Not tried on the machine.** No cut made while the bar turns has been run on a machine yet. Run
the first one in air, with nothing in the chuck and a hand on the stop: see that the bar turns the
way the simulation shows, and steadily. Then take a light cut on scrap, and measure it before you
cut the part. A file stopped inside a step that turns the bar leaves the machine in the
feed-by-time mode (`G93`): do not start such a file again from a line in its middle, start a file
from its top, where every file sets `G94`. The part's card says what a turning step cut into, what is left for other steps
and how the part hangs. In 3D the bar is seen round, as it is after each step, and at a turning
step the mill stands by it where it made its last cut, or where the path shown ends. **Tool**
hides it.

The file of a flat or a hole below such a step was checked on the bar as that step turns it: run
that step's file first. Saved without that step, by its own **Generate file**, from its menu in the
list, or with only some steps ticked in Export, the file warns: "... above is not in this file, and this step was checked
as if it had been cut. Run its file first." With the bar not yet turned, a cut that starts below
the bar's surface would come down fast into material.

**One step's file.** In a list with a lathe profile or a part off, **Generate file** of any
step simulates it on the round stock as the list has it, and its 3D view draws the bar as
**Stock, step by step** does. The first time it takes the whole list through, which can take
minutes: a bar says which step is being cut, and **Cancel** ends it.

**Firmware.** Such a file needs the community firmware 2.2.0c or later, and says so among the
lines before a run.

#### Picked faces

For a few faces of a part, such as the flats of a hexagon, there is no need to turn the bar all
round. A new lathe profile added in the page starts with **Cut** on **Picked faces**, and the bar then turns only as far
as those faces need; **All round** turns the whole outline, as above.

- **Faces.** Click them on the part in 3D, with nothing to press first; a second click takes one out. **+ N alike**
  adds those of the same kind, size and distance from the axis as the one picked last; it is
  there only where there are some to add. A face that looks along the bar cannot be
  picked. A part from an STL file has no faces: its lathe profile starts on **All round**.
- **Ridge on curves** starts at 0.005 mm. **Left for the finish** and the tools are as above.
  The stretch is not used.
- **Bar turns** and the time are said once the file is made.

**How the mill moves.**

| Mill moves | What happens | When |
|---|---|---|
| **Along the bar** | The bar is held still in each cut, and turned between lines with the mill lifted. No cut turns the bar. | The usual choice, and the one to try first: it leans on less that is untried. |
| **Round the bar** | The bar rocks from one side of the faces to the other as it cuts, the mill going a little along at each end. A flat face, a hollow, and what the rocking leaves beside a wall are still cut along, the bar held still. | Curved faces, where you want the marks to run round the part. It can take several times as long. |

Round the bar with more than one tool, what the rocking does not come to on a curved face is cut
by the last of them alone. Beside a wall that can leave a larger tool nothing to do, and the step
says so: with the larger tool by itself, or along the bar, it is then often quicker.

Whichever faces you pick, the mill never goes into the rest of the part. The step is refused, with
the reason, where a face is not as it was when picked (the part has changed: pick it again), where
the part's surface has gaps (nothing would hold the mill up there: mend the part's file), where
the mill cannot come down to all of a face, such as a hollow narrower than the mill, and where a
line would come too near what holds the bar. A profile on picked faces leaves no stem, and
does not count as turning the part all round.

**It has not been tried on the machine.** Run the file in air first, with nothing in the
chuck and a hand on the stop, then on scrap material, and measure it.

#### Grooves

A **Grooves** step cuts picked grooves of a part, the bar turning as the mill goes along each one.

- **Picking.** Click grooves on the part in 3D, with or without a step open; a second click takes
  one out. **+ N alike** adds those of the same kind (length, width and depth). One step holds one
  kind: add a step for each.
- **The list may not be complete.** A groove that is not offered is not cut by this step, or has to
  be cut another way. Look at the part before you cut. The flats of a twisted bar may be offered as
  grooves too.
- A part a few hundredths of a mm off the axis may be offered no groove at all: put it on the axis.
- **Mills.** Flat end mills, ball end mills and V-bits, used in the order listed. Each cuts to its
  full depth before the next, and a later one goes only where something is left.
- **Ridge between passes** (0.02 mm) is the most left between ways side by side. **Last pass
  twice** runs each way's last pass again. Speeds and depths come from each mill's cutting row.
- **Depth.** The file takes a groove whole and never deeper than the groove. What the part has
  deeper than that, and hollows that are not cut, are said.
- **The bar beside the grooves.** The cutting edges may cut it. Where a mill's shank, or its side
  above its cutting edges, would go into it, the step is refused and says where and how thick the
  bar stands: turn the bar down further there by a lathe profile above, or take a mill with more
  room over its tip or longer edges.
- **No lengths typed.** With a shank wider than the mill and neither its flute length nor its
  shoulder length typed, the grooves are cut, and the step warns where the shank may run into the
  bar. A V-bit with no flute length counts as cutting no higher than its slanted side: where its
  side above that may run into the bar, the step is refused.
- **What stays.** Where more than 0.05 mm is left, the step says how much, where and why: a mill
  too wide, or walls it cannot come to.
- The part's card says which grooves no step cuts.

**It has not been tried on the machine.** As with the other cuts that turn the bar, run the file
in air first, with nothing in the chuck and a hand on the stop, then on scrap material, and measure
it.

#### Thread on the bar

A **Thread on the bar** step cuts an outside thread on a part, with a V cutter, the bar turning
once for each lead. It is for a screw end or a stud that takes a nut.

**Draw the peg in one of two ways.**

- **Plain.** A round stretch of one thickness, 1 mm long or more. Choose it in the panel, or type
  **From** and **To**, mm from the part's end by the chuck. The size comes from the table or is
  typed, with the hand and the number of starts.
- **With the thread on it.** Choose **The thread on the part**: it is cut as drawn. One drawn in
  pieces, or that crosses another or sinks into the part, is refused: draw the peg plain.

Either is picked in the panel's list or by a click on it in the 3D view while the step is open.
A drawn thread can be clicked before that too: **Thread on the bar** then makes the step of it.

A standard size on a plain peg is worked out faster than a drawn thread.

**Fit**, of a plain peg:

- **As a bought screw**: a little thinner than the table's numbers, as bought screws are, so that a
  bought nut goes on.
- **Exact**: the table's numbers, nothing off.
- **Thinner by** cuts that much thinner again, -0.2 to 0.5 mm across. It is the one fit a drawn
  thread has.

**The cutter** is one V-bit:

- 60 degrees or sharper,
- its tip flat a quarter of the pitch at most,
- as wide as the thread's groove at the crest, or wider.

**Before the step.** Turn the bar down to the peg with a **Lathe profile** above this step. A bar
that still stands thicker than the peg is refused.

**Also refused**

- A peg that is not round and of one thickness, no thicker than the thread's root, or so thick
  that no crest would stay between two turns.
- A flat or ball end mill, a thread mill, a blunter V, or a V whose cutting edges are shorter than the
  thread is deep.
- A shank, or a V's side above its cutting edges, that would run into the peg or into a bar that stands
  thicker beside the thread. The V goes a little past an open end. Turn the bar down further there with a
  wider mill, or take a V with longer edges and a narrower shank.
  Of a V narrower than its shank, type the **flute length** or the **shoulder length**: with neither, the
  shank is taken to begin where the V is at its widest, and may refuse a thread or cut it short.
- Something holding the bar, or another part, in the way: a thread is not cut short.
- A picked thread that is no longer where it was, or a drawn groove that is no thread (cut it with
  **Grooves**).

**Warned of**, and still cut: a peg thicker or thinner than a screw of that size is, a root that
stays high, and a stretch, by a shoulder or where a drawn thread fades out, where the thread is
not whole.

**Ridge between passes** (0.02 mm) is the most left between them. **Last pass twice** runs each
way's last pass again. A drawn thread is never cut deeper than it is drawn, except by
**Thinner by**.

**It has not been tried on a machine yet.** Run the file in air first, with nothing in the chuck
and a hand on the stop, then on scrap material, and measure it with the nut.

### The stock, step by step

Every line of the list has a grip: drag it to put the list in the order to cut in, or
select the grip and press the up or down arrow.

Each inlay and operation can make a file of its own, simulated on a fresh stock (but for a
list with a [lathe profile or a part off](#turning-a-part-on-the-4th-axis)). The tab
**Stock, step by step**, beside "Drawing" above the drawing, takes one stock through the
whole list instead, from top to bottom: each line is cut into the stock as the line before
left it, and a glue-up puts the plug or the inserts on it, in their material. It is there as
soon as the list has a line, and works the stock out the first time it is opened. The
panel on the right has a tab of its own for getting the files, **Export**, beside
"Operations".

**Export** lists everything there is to cut, each line with a tick, its tools by their
numbers and its time. Under "The stock" are every inlay's pocket and every operation, in
the order of the list. The lines from one step done by hand to the next stand in a frame,
and the steps done by hand stand between the frames. Under "Plugs and inserts" each
inlay's plug or inserts has a frame of its own, since it is cut from another board. "3D"
at the end of a line, or the name of a step done by hand, goes to the stock in 3D as it
is after it. A line that cannot be made says why and cannot be ticked; one the simulation
found problems in says so.

Tick what you want to cut now; everything is ticked to start with, and **All** and
**None** are at the top. Each frame comes to **one file**, shown at its foot with its
name and its time: the frame's ticked lines, in the order of the list. What there is to
do before cutting stands beside "Before cutting" as small marks, one for each kind of
thing (a spoilboard, tape, clamps, the size of the board); point at a mark, or click it,
for a picture and a line on it. Notes on what a line cuts are in its own panel. Tools go by their numbers in the project (the **Tools**
tab, below), and a tool that the next line also starts with stays in the spindle. A
comment in the file, "Step 2:" and the line's name, stands where each line begins. A
frame with nothing ticked makes no file.

A file's name is the project's name, then a two-digit number, then what it is:
"Coaster-01-stock", "Coaster-01-Leaf-plug", "Coaster-03-stock". The number is the place in
the list of the file's first line, and a plug or insert has the number of its inlay, so
the machine's file list shows the files in the order they are cut. A file keeps its number
whatever else is ticked. A file that cuts one line only is named after that line, as
"Coaster-02-Trim" or "Coaster-01-Leaf-pocket", the same name the file has when it is made
in that inlay's or operation's own panel.

**Download**, which stays at the foot of the tab, saves every file. After a change to
the project the tab says so, and works the list out again when asked. While an inlay or
operation is open, the panel shows that one; its back link returns to the tabs.

**Tools**, between the two, is the list of the project's tools, each drawn under the
number it goes by. A tool gets the lowest free number when an inlay or operation first
uses it, and keeps it: every file of the project, for the stock or for a plug, calls for
the tool by that number, so the machine is loaded once. A tool's name goes to it in your
tool list, where its sizes and cutting settings are. Each line of **Export** shows the
tools it needs. Choose another number for a tool to move it; if the number is taken, the two
tools change places. Files made before that are out of date. A tool that nothing uses
any more keeps its number until it is taken off the list. The numbers are saved with the
project.

An inlay's plug or insert always has its own file: it is cut from another board. Its 3D
view and its fit are in the inlay's own panel.

In **Stock, step by step**, above the 3D view is the list again, as a row of buttons with
a slider: pick a line to see the stock after it, or step through with the arrows. Under
the buttons is what happened at the line that is shown. The view keeps its angle while you
step. The switch **Tool path** draws the path of the line that is shown, with the line numbers of
its file.

Where a part is checked, the switch **Compare** colours the stock by how it differs
from the part: see "Checking the stock against the model", above.

- A plug is put where the fit check puts it: turned over and lowered until it touches.
  The line under the buttons says how far it stands above the surface, and how much
  higher than designed it rests when that is more than a hair. Loose inserts rest on the
  floor of their pockets.
- A glued-in piece is cut like the stock's own. A facing after the glue-up leaves the
  inlay flush, in its own colour; a pocket cut into a glued-in plug is an inlay in an
  inlay, and where it goes deeper than the plug, the stock's material shows again.
- A line that cannot be made says why and leaves the stock as it was; the lines after it
  go on from there.
- A line that runs into material it did not expect is marked with "!": an operation put
  before the facing that trims a plug travels through the plug, and the simulation says
  so with the G-code line. A facing with a height typed in that starts lower than the material
  stands is told how far the tool would go into it at once.

After a change to the project the tab and the view say so, and the downloads wait until
the files are generated again. Generating again does only what the change touches: the
lines up to the first one that changed are taken as they came out, so a change near the
end of the list is quick, and one at its top does everything anew.

A glued-in piece is drawn as a body of its own, underside included: a backer stands off the
stock by the gap for the saw, and the stock shows under its edge. Apart from where a facing starts, the cuts are
the ones the lines make on their own: nothing else is recalculated for the material that is
on the stock.

## 5. Generate and check

**Generate files** makes both files of an inlay, or the one file of an operation, and
checks them. For each file the panel shows:

- whether the simulation found a problem (a rapid move through material, a cut below the
  stock, a cut deeper than the tool's flutes, or a shank wider than the tool cuts meeting
  material above its shoulder, or above its flutes where no shoulder is given). Do not
  run a file that has one;
- in one line, the size of stock it needs, the time and the tools;
- what to check, one line for each, open: where what it cuts may not be what was drawn
  or meant, such as a hole that lands outside its shape or corners a tool cannot reach.
  Point at a line, or click it, for the whole of it. With nothing to check the file is
  said to be simulated without problems;
- **Before cutting** (amber marks): what the file asks of you before it is run, such as
  a spoilboard to put under the stock, a part to hold down with tape or clamps to keep
  clear;
- **Stick-out**, among what to do before cutting, once the machine's collet is set under
  Settings, Machine: how far each bit must stick out of the collet, such as `"Ø1 end mill"
  must stick out 14 to 46 mm.`, one line for each bit, also in the G-code's header. See
  [How far a bit must stick out](#how-far-a-bit-must-stick-out);
- **Cut free**, among what to check: a piece of the stock that the simulated file cuts
  loose, material or waste, with how many there are and, of the largest, its size and the
  middle of its box, in the drawing's millimetres (on a plug's or an insert's board, in
  that board's). A loose piece can be thrown by the tool or break it, so such a cut is
  one to make knowingly: it is said also where the step is set to cut loose, as a plug
  without tabs, inserts cut loose or a contour with its tabs off, beside the line under
  "Before cutting" that says to hold it down with tape. In the stock step by step the
  same is said on the line that cuts the piece free, also where two lines free it between
  them. The stock, which is not said to be loose, is the piece that has the most of the
  stock's edge, since that is where it is held, so a part cut out of a narrow frame is the
  piece said, not the frame; where no piece reaches the edge it is the largest. The size
  is about right, to the simulation's grid, a tenth or two of a millimetre on a usual
  piece. A hair-thin sliver, under about 0.1 to 0.4 mm wide, is not said, and a glued-in
  plug hangs on the stock;
- **Notes** (grey marks): what the file does as it was asked to, such as how many tabs
  are left, how a drill pecks or which row a tool runs.

The Export tab shows each file's checks and what to do before cutting as the same
marks, and leaves the notes out.

**Show in 3D** shows the simulated part. The simulation is run on the text of the G-code
file itself, so what you see is what the file does. Curves are written as arcs (G2 and
G3), which keeps the files short.

Above the 3D view is one row of switches, each pressed while on: **Stock** (the material
itself), **Tool path**, **Compare**, **Dimensions**, **Clearances**, **Part**, **Chucks**,
**Moves in the air**, **Tool** and **First top**, each only where the view has such a thing.
The row never wraps: the switches that do not fit are under **More** at its end, as tick
boxes with their full names. A key over the bottom left corner of the picture names the
colours of what is on, and **Fold** puts it away; on a narrow screen it stands under the
picture.

Turn on **Dimensions** to measure the part. All numbers are in mm.

- The stock's size in X and Y and its thickness are drawn along its edges.
- Arrows mark the work origin and the directions of X, Y and Z, as the machine must be
  zeroed: at the point you chose, on the stock's top face, or on its underside when Z0 is on
  the bed.
- On the surface: the extent of the shapes and what is left around them. On a plug that is
  the blank beyond the shapes; on the stock, the distance to each edge.
- A plug cut out of a larger board also shows its own size, the border of board left
  around it and the width of the cut that frees it.
- Point at the stock to read the position under the cursor and the depth of the simulated
  surface there.

**Tool path** shows where the tool goes:

- Each tool's cutting moves have their own colour; moves in the air are red and can be
  switched off. On a stock whose colour is close to one of them, the app uses another colour
  that stands out, and the key shows the colours in use. The switch **Moves in the air** is
  disabled while the path is off.
- With **Stock** off only the path is left, so that the passes inside the material can be
  seen. The switch works without the path too, and nothing is read under the pointer then.
- The "Path shown" slider draws the path up to any point of the file. A cone marks where
  the tool is, and the line of the file and the tool are named beside the slider. With
  the slider selected, the arrow keys step one move at a time.
- For a step that turns the bar on the 4th axis, the path is drawn wound round the bar, so that
  each cut lies in the groove it makes. As the slider steps, the bar turns and the mill stays
  on top, as on the machine. The bar's angle is named beside the slider. The mill is drawn with
  its shank, where that is wider than what it cuts with.
- With **Dimensions** on as well, a line runs from each edge of the stock to
  where the moves drawn cut closest to it, as "cut … to edge". It measures to the tool's
  edge at the top of the stock, so a V-bit counts as wide as it is at its depth. An edge
  the cut reaches has none. For a step that turns the bar, only the lines from its two ends are
  drawn.

### Fit

For a V-carve inlay the app turns the simulated plug over, lowers it into the simulated
pocket and reports where it rests, how much of the wall touches, the glue gap and any gaps
in the finished face. **Show fit** opens a map; click anywhere to see a cross-section and
the exact heights there.

For a flat inlay the fit is worked out from the outlines: the gap at the wall and how far
the insert stands above the surface.

The fit check works on a grid of 0.05 to 0.2 mm, coarser for larger stock. Differences
smaller than a cell are noise. A plug that "seats once pressed" is held off by a little
material in sharp corners, which a V-bit with a tip flat always leaves: the pocket's corner
is rounded to the flat's radius and the plug's is not. The sharper the bit and the larger
its flat, the more: a 0.2 mm flat on a 30° bit can hold a plug up by 0.37 mm. Clamp the
plug down firmly, or use a bit with a smaller flat.

## 6. Cut

Download each file and run it on its own board.

- Set the work origin where the file's card says (**origin** beside its name, such as
  "top right, bed"): the same point of the stock for X and Y, and Z0 on its top face or on
  the bed. The default is the bottom-left corner, on the top face. A plug or insert board
  is zeroed at the same point of its own board.
- Tool numbers in the file start at T1, or at the first tool number set for your machine,
  in the order the tools are used. The firmware asks for each tool in turn.
- The pocket file, the files of the other operations and the files for the stock are
  for the stock. The plug or insert file is for its own board, of the size the app gives.

Before the first real cut, run `machine-tests/m0-air-cut.cnc` as an air cut. It confirms
that the machine reads this app's G-code as intended.

The simulation checks the file against the stock and the tools you described, not against
your machine as it stands. It cannot see clamps, a wrong work origin, a tool that differs
from its entry in the tool list, or a stock of another size. Run a new file once with Z0
set well above the stock, keep a hand near the stop button, and wear eye protection. The
app comes with no warranty: what a file does on your machine is your responsibility.

### Logging a run

Once a step's files have run on the machine, the run can be logged with the cutting rows
that cut in them. Each row gets one entry in its field log:

- how long it ran, in minutes: the simulated running time of its tool in the files (moves
  between cuts included), or the time you give, to a tenth;
- the numbers it cut at: the row's, with the numbers the step changes for itself in their
  place. A run at numbers the step changed is history for the row, like any cut at other
  numbers;
- where it came from: the project, the step and the files, by name;
- how it went (ok, worked but still to confirm, or failed) and a note, when you give them.
  A run may have neither. A run with no outcome says the files ran, not how the numbers
  held: an earlier failed or provisional result of the row still counts, and still shows.

The same row in both files of an inlay is one entry, its minutes added up. A file that
could not be made, whose simulation found problems, or that the stock, step by step,
says not to run, is not logged. A tool that is only
in the project, not in your tool list, has no log here: it is left out, and said.

**From the page:** right-click the step's line in the list of operations and choose **Log a
run…**, under "Export its G-code". A step done by hand has none, and a suppressed step's is
greyed. When the files on screen are not the step's as the project is now, the step opens
and they are made first, as **Generate** makes them. A file that cannot be made, that
the simulation found problems in, or that the stock, step by step, says not to run, is said
in one line, and nothing is logged.

Then a form, **Log a run of "Rose"**:

- each file with a tick, its name and its simulated minutes. Under it, one line for each
  tool that ran: its name, the material and profile of its row, and its minutes, which you
  can change. "step's own numbers" marks a row the step changed numbers of. A row that
  cannot be logged is greyed, with why in short. Untick a file to leave it out;
- how it went: only the run, ok, worked but still to confirm, or failed;
- what happened, if you want, and the date, today to start with.

Beside **Log the run** is how many entries it writes: one per row and set of numbers, the
same row in both files of an inlay being one, its minutes added up. It is off while no
file is ticked, nothing can be logged, a minutes field is empty, under 0.1 or over 10000,
a row's minutes over both files come to more than 10000, or the date is empty. The entries
are saved to your tool list at once, and a line says how many there were. The form closes
by itself when another project is opened, or the step or the project is changed meanwhile:
open it again for the files as they are now. A tool or row taken from the tool list
meanwhile logs nothing, and a line says which.

**By an agent:** `step_log_run` logs a run of one step's files, when you tell it they ran.
It makes the files first when those shown are out of date, a dry run too. A dry run shows
the rows it would log, with their minutes, before any log is written. `tool_log_cut` corrects an
entry afterwards, its minutes among what it can change; where a run came from stays.

## How far a bit must stick out

On the 4th axis what bounds a bit is counted from the axis: see [On the 4th axis](#on-the-4th-axis).

A bit is put in the collet anew at every tool change, so the app keeps no stick-out for a
tool. Once the collet's width is set (Settings, Machine: **Collet width**), each file says
instead, for each of its bits, how far it must stick out of the collet:

- **at least** as far as keeps the bit's cutting edges out of the collet, and the collet
  and a wider housing 1 mm off the material, as the
  simulation finds it over every move;
- **at most** as far as the bit's length allows less what the collet grips at least.

It is one line among what to do before a run for each bit, and a comment in the G-code's
header. Seat the bit anywhere in the range. The collet is taken at least as wide as the bit's
shank. Where no seating works (the bit would have to stick out more than it can, or
nothing), the file says why: it is refused where the
bit's own lengths show that alone, and otherwise has a problem at the move that asks the most,
and is not one to run. Pick a longer bit and make it again.

No file is held against how far the machine goes in Z. Have **Soft Limits** on in the
Controller: the machine then stops before a height it cannot reach, such as with a bit that
sticks out too far to be lifted. That it does is read in the firmware's code, not tried on
the machine. A file on the bed does not remind you of this before a run.

A file exported for only some steps takes its numbers from the stock as the whole list
leaves it before those steps, so the steps left out are taken to have been run. Where the
collet stands against a wall of material, its place is good to about one cell of the
simulation's grid, for which the app keeps the collet one cell further off.

## What the app does not do

- It does not read text that is not outlines.
- It checks every cut against the length of the tool's cutting edges, so nothing above
  them ever goes below the stock's surface, and against a shank wider than the tool
  cuts, which may not meet material. That is said once for a tool in a file, at the
  first line it meets material. It does not see a shank whose tool has neither a
  shoulder nor a flute length in the tool list, nor a rub of less than 0.05 mm. It keeps
  the collet off the stock once its width is set under Settings, Machine. It does not hold a
  file against how far the machine goes in Z, and does not know clamps, or anything under
  the stock, such as a spoilboard.
- It does not pack inserts to save material.
- A file's own 3D view does not show material standing above the stock's surface, such as a
  glued-in plug. "Stock, step by step" does, once the glue-up is a step of the list.
- It does not snap or align shapes to each other, so a second drawing is placed by eye
  or by typed position. Only the points of a line snap as it is drawn.
- It draws rectangles, ellipses, polygons and lines of straight stretches, and nothing
  freer: no curves, no
  editing of an outline's points, no joining or cutting of one shape with another, and no
  text.
