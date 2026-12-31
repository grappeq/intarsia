# The drawing's 3D view at any angle of the 4th axis

Plan of 2026-12-29 · 4 of 5 done

- [x] W232 The page's sums for a bar at any angle · 2026-12-29 · bdddd6b9
- [x] W233 The part, the bar and its holding drawn at the angle · 2026-12-29 · bdddd6b9
- [x] W234 Faces picked in 3D at the angle, and 3D offered there · 2026-12-29 · 8cbf50d8
- [x] W235 An open turn shows the bar at its angle, and a face clicked sets the angle, with no button first · 2026-12-29 · a763ecc6
- [ ] W236 "Turn to this face" from a right click, on the 4th axis · later

Asked for by the owner on 2026-12-29, with a hexagonal part: four of its six flats come up at
60, 120, 240 and 300 degrees, and there the 3D button is greyed out. Line numbers are of
`16ae6c7f`.

Mockup: `mockups/slant-3d.html`, to be tried at <https://claude.ai/artifact/86U6zpveiiD8BHyLVuZV3S>.

## What is wanted

- With the bar at any angle, 3D shows the part and the bar turned to it, the side that is cut
  on top, as it does at 0, 90, 180 and 270.
- 3D is what opens there, as at the quarters. The flat page stays, behind the same button.
- A face is clicked in 3D and picks the very shape a click on the flat page picks.
- An open turn to a slant shows the material turned, not "Drawn as the bar first lay".
- Nothing that is cut changes: no change in `crates/`, and none in the project's file.

## The owner's answers, 2026-12-29

- **How 3D says the angle**: words at the foot, "Side 2: at 60°". Not taken: a small end view.
- **A right click on another flat**: no "Turn to this face" for now.
- **Added by the owner**: while a turn on the 4th axis is open, faces are always there to be
  picked. The button "Pick a face of the part in 3D" goes: a click on a face sets the angle.
- The rest as the mockup's last card has it.

## What was found

| Piece | How it is today |
|---|---|
| The gate | `DesignCanvas.tsx:322` gives false for a side with an angle; the button is disabled and says why at 1246 to 1248 |
| Why | `PickView.lie` is one of the 24 lies (`model/lie.ts`). At a slant it is null, with `angle` beside it, so `Parts3D` would draw the first lie |
| An open turn | `lieOfAngle` gives the first lie for a slant; `slantDrawn` (`axisView.ts`) says so under the view |
| The shapes | Already in the frame of the angle's page: across from the page's edge, heights above the lowest the bar reaches (`turn/at_slant.rs`). They are not to be turned again |
| The size as it stands | The core says it for a side (`slantSizeOfSide`). For an open turn that no side has yet it has to be worked out |
| Chucks, grey ends, the first top's mark | `axisView` takes a slant's rotation and depth already, for the stock's view (`lieShownKey`) |
| Clearances | `clearancesAsk` reads the angle from the lie's key (`angleShown`) |
| The camera | Keeps its place by the lie's key, so a new angle needs a key of its own |
| A swing | Only a turn by hand swings. A turn on the axis changes at once, at a slant too |

## How it is to be built

**One rotation about the bar's axis.** A point `p` of the bar as it first lay stands at
`R(p - c) + c'`: `R` is `slantRotation(angle)`, `c` the middle of the bar as it first lay and
`c'` the middle of the page of that angle. It is the core's `on_page`. The 24 lies stay as
they are, with whole numbers, and a slant never goes through `pointLying`.

### 1. The sums

A new file, `web/src/model/slantLying.ts`, with its tests beside it. No screen changes.

- A point, a direction and a part's triangles as they stand at an angle, and back.
- The size as it stands, of a rectangular and of a round bar, for an open turn.
- The key of the angle, the same text as `lieShownKey` gives.
- Tests: the size and the points against the core's own at 30, 45, 60 and 300 degrees, a
  rectangular and a round bar; at 90 the same as `pointLying`; there and back.

### 2. The drawing

`Parts3D.tsx`, still behind the closed gate, tried with the gate opened by hand.

- The parts and a rectangular bar are turned; a round bar is round at any angle.
- The shapes are those of the angle (`shownBy`), as they are kept, not turned.
- Chucks, stepped jaws, grey ends, the first top's mark and Clearances get the slant's key and size.
- While the core has not said the size, the view says that it is being worked out, as the
  flat page does. It never shows the bar as it first lay in place of it.

### 3. The picking

- The faces are told by the triangles as they stand and the shapes of that angle.
- The gate goes, with the button's words. What is picked stays when 3D is switched on or off.
- The mark of a face no side reaches, and faces of a lathe profile and grooves picked with
  the bar at a slant, are where the part is.
- The foot of the view says the side and its angle.
- `guide.md`: "At a slant" says that 3D shows it.

**The place to watch.** At a slant a flat's corners differ in height by the last digits of the
numbers, where at a quarter they are equal. A flat must not be told as several faces, or as a
slope, for that. Tests: a hexagonal part made in the test, all six flats, each picked on the
flat page and in 3D, giving the same shape; the same with the part tilted in the bar.

### 4. An open turn

- The view shows the material at the angle typed, at once. `slantDrawn` and its words go.
- **Every click on a face sets the angle**, for as long as the panel is open: `bringAsk` is
  asked when the panel opens and stays asked after a click, a typed angle and a chip. The
  button goes; a short line says that a face can be clicked. The face under the pointer is
  lit. A drag turns the view and sets nothing.
- The 3D switch still turns 3D off with a turn open. The panel then offers "Show in 3D", as
  the panel of a lathe profile does (`components/pickedIn3d.tsx`).
- A face that leans along the bar leaves the angle and says why, as today; the next click
  works. Of two quick clicks the last one counts, whichever the core answers first.
- A face clicked while the bar stands at a slant: the direction is undone by the whole
  rotation, not by one of the 24.
- Undo covers changes of the drawing only, so a turn's angle, clicked or typed, is not taken back
  by it, as before. A turn by hand on the bed is as it was.

## Not part of it

- Drawing on the page of an angle (Edit stays greyed there).
- The stock with what earlier steps cut away: the drawing's 3D shows the uncut bar at every
  angle, and "Stock, step by step" shows the cuts.
- A drawn shape at a slant, and the kinds of step the core refuses there.

## Trying it

By hand, with a hexagonal part of the project's own making in a round and in a rectangular
bar: each of the six angles, 3D on and off, a pocket and a drilling picked in each, an open
turn typed from 0 to 45, a second chuck and stepped jaws, a phone's width.
