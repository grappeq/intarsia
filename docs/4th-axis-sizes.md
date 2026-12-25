# The 4th axis: every number, what it measures, where it comes from

The 4th axis holds a bar in a chuck and turns it under the tool. To keep the tool, the
collet and the spindle's housing clear of what holds the bar, the app needs the sizes on
this page. They are typed in **Settings, Machine, 4th axis**.

Every size a cut needs has a default but one. The defaults are the Carvera Air's with its
K02-50 chuck. Most were measured on one machine, so **confirm the exact sizes on your own
machine**. A caliper and a rule do for all but the jaws' tips from X0 and how far each step
stands out: take those with the machine's probe or a rule. A size you type replaces the
default, and **Put back** beside it brings the default again. For the collet's two sizes this
empties the field on the bed too.

All lengths are in mm.

## Where each number comes from

| From | Meaning | Mark in Settings |
|---|---|---|
| **Measured** | Measured on one Carvera Air with a caliper, a rule or the machine's probe. Nothing is published for it | measured on one Carvera Air |
| **Maker** | Published by Makera, on its pages or in the machine's firmware | Makera's |
| **Choice** | A setting or a margin of the app, not a size of the machine | none |
| **Seen** | Watched on one Carvera Air | none |
| **Yours** | No default | measure it, where a cut needs it |

## The module

![The module from the front: chuck, bar, tailstock](pictures/axis-module.svg)

| Setting | Default | What it measures | From |
|---|---|---|---|
| Jaws' tips from X0 | 39.4 | Along the bar, from the place the machine calls X0 on the 4th axis to the tips of the first chuck's jaws. No tool and no collet goes past the tips towards the chuck | Measured, with the probe |
| Far end | Tailstock | What holds the bar's other end: a tailstock, a second chuck, or nothing | Choice |
| Tailstock's body | 47 | How wide the tailstock's body is across. The tool stays off it | Measured |
| Kept off the chucks | 2 | The gap kept between the tool, the collet or the housing and the chuck, the tailstock or the second chuck | Choice |

## The chuck's jaws

A jaw is a staircase of three steps (two to four can be typed). The app keeps the collet and the housing off each
step, so a bit can come nearer to the chuck where the jaw is low.

![One jaw from the side](pictures/axis-jaw-side.svg)
![The chuck seen along the axis](pictures/axis-jaw-along.svg)

| Setting | Default | What it measures | From |
|---|---|---|---|
| Step 1, the long one | 9.2 wide, 13.4 out | **Wide**: how much of the jaw's height this step takes, measured away from the axis. **Out**: how far the step's end stands out of the chuck's face, along the bar. Step 1 is the one nearest the axis and stands out furthest | Measured: wide with a caliper, out with the probe |
| Step 2 | 8.4 wide, 8.5 out | The same, for the middle step | Measured |
| Step 3 | 8.9 wide, 3.3 out | The same, for the step furthest from the axis | Measured |
| Jaw, thick across | 10 | The jaw's thickness, seen along the axis. Its corners swing a little wider than its flat face as the chuck turns | Measured |
| How far the jaws travel: inner end from the axis, nearest and furthest | none | How near to the axis, and how far from it, a jaw's inner end can stand. Optional: with it typed, a bar too thin or too thick for a face is warned of | Yours, optional |

The grips are hollow so that they hold a round bar, which then sits a little into them.
The widths above are therefore on the careful side: on a 20 mm rod they give 73 across
the widest step, and a caliper reads about 70.5.

The settings have one mark for the whole jaw, and **Put back the Carvera Air's jaw** brings
all of it again.

**The check on each bar.** Before a bar is cut, measure across the jaws with a caliper as
they hold that bar, from their tips back. The bar's panel gives each reading as a span, such as
44.4 to 48.4 mm: tick only if yours are within it. It reaches 4 mm under the widths, for the
hollow grips. A reading further under means another face of the jaws holds the bar, or the jaw's sizes are not right. No step
is cut on the axis for that bar until you have ticked, and a change of the bar, the jaw or the
way it holds asks again.
Reversed, measure across the widest place: jaws set the usual way in read the same as
reversed ones at one of their steps.
The check proves only how far across the jaws stand, not how far each step is out or how
thick a jaw is.

### Without the jaws

**Remove the jaws** says the chucks have no such steps. Type instead the circle the chuck
and its jaws sweep as they turn, measured across the jaws' outer corners, opened for your
widest bar: **First chuck and jaws sweep**, and with a second chuck **Second chuck and
jaws sweep**. The app then treats the whole chuck as one cylinder of that width, which
costs reach. It has no default, and there is no caliper check. **Put back the jaws' steps**
returns the jaw as it was when you removed it (after a reload, the default one) and clears
the sweeps. They come back if you remove the jaws again before leaving Settings.

![What a chuck and its jaws sweep](pictures/axis-sweep.svg)

## The spindle

![The spindle from the front](pictures/axis-spindle.svg)

| Setting | Default | What it measures | From |
|---|---|---|---|
| Collet, across | 16 | The collet at its widest. The same size as **Collet width** under **Collet** | Measured |
| Collet's bottom below the housing | 20 | From the underside of the housing down to the flat bottom of the collet, where the tool comes out. The same size as **Collet height** | Measured |
| Housing, from the tool's middle (left and right) | 35 and 45 | How far the housing reaches from the tool's middle to each side, seen from the front of the machine. Left is towards the first chuck. With **Housing width** typed under **Collet**, a side not typed is half of it | Measured |

## Heights and the back

![From the collet's bottom down to the axis](pictures/axis-height.svg)
![The back, seen from above](pictures/axis-back.svg)

| Setting | Default | What it measures | From |
|---|---|---|---|
| Axis below the collet, Z fully up | none | With Z at its top, from the flat bottom of the collet straight down to the axis the bar turns about. Measure it with a rule. **It sets every depth**: an error here is the same error in every cut | Yours |
| The back: Y behind the module | -21 | The machine's own Y of a place behind the module, as the Controller shows it, 0 or less. The tool goes straight there before each change of tool and at a file's end. -21 is where the machine parks itself | Measured: it is also what the maker's firmware says |

## Limits and the A axis

![A90 seen from the tailstock's end](pictures/axis-a90.svg)

| Setting | Default | What it measures | From |
|---|---|---|---|
| Longest bar | 200 | The longest bar the module takes | Maker |
| Widest bar with no warning | 92 | The widest circle a bar may sweep as it turns with no warning. A wider one is warned of and cut | Maker |
| At A90 | The back comes up | Which way the bar rolls on a quarter turn. To check: stick a mark on the side of the bar that faces the back of the machine and send A90. The mark is on top: the back comes up. It went underneath: the front comes up | Seen on one Carvera Air |
| A turns at | 1800° a minute | How fast the axis turns: 5 turns a minute, the stock firmware's cap. The community firmware allows about 6.6 turns a minute, which is about 2380 | Maker's firmware |

## What happens while a number is missing

- **Axis below the collet not typed**: no step is cut on the 4th axis.
- **The jaws removed and no sweep typed** (the second chuck's too, where there is one): no
  step is cut on the 4th axis.
- **A bar with no caliper tick** (with jaws): no step is cut for that bar.
- **A bar that does not say how far it sticks out**: no step is cut for that bar.
- **With a second chuck**: no step is cut until the bar's far end is said to be held and how
  much of the bar is in that chuck is said (0 is allowed). The bar's panel takes the
  material between the chucks or, with the jaws removed, what is in the second chuck's jaws.
- Every other size falls back to its default.
