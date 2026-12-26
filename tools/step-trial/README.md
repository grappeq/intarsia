# The trial of a STEP reader

Stage 0 of [the 3D plan](../../docs/design/3d-plan.md): what a reader of STEP gives of a
part, and what the core's `model.rs` makes of its triangles. Not part of the app, and
nothing here is built or tested with it. What was learned is in
[plan.md](../../docs/design/plan.md).

The reader is [occt-wasm](https://github.com/andymai/occt-wasm), OpenCASCADE compiled to
WebAssembly. Its compiled module is LGPL-2.1; it is fetched by `npm install` and not kept
in this repository.

```
npm install --ignore-scripts
node make-part.mjs                          # writes test-part.step, test-part-inch.step, two-bodies.step
node read-part.mjs test-part.step test-part # lists features, writes test-part.tris
cargo run --release --manifest-path areas/Cargo.toml -- 3 test-part.tris
```

- `make-part.mjs` makes the plan's test part with the reader's own modelling calls: a
  counterbore over a hole right through, a pocket open to the side, a floor with a
  fillet, a drafted wall, an island, holes blind and through, flat and pointed, a bevel
  and a rounded edge.
- `make-notched-part.mjs` (`node make-notched-part.mjs` writes `notched-part.step`) makes a
  110 x 50 x 10 plate with a slot 96 x 12 right through it, seven notches of 3 x 5 mm and
  4 deep on each long side of it, open to it, and a shallower pocket apart from them: the
  notches are the only floors of their height, so each is a level of its own, numbered
  after the letter of what lies over the slot at their height.
- `make-turned-part.mjs` (`node make-turned-part.mjs` writes `turned-part.step`) makes a
  part 58 mm long to be turned out of a bar with a flat end mill of 3.175 mm: collars, a
  square shoulder, a groove as wide as the mill and one of 2 mm, a cone, a domed end, a flat
  along part of a collar, and a hole across a neck. Its axis lies along X.
- `read-part.mjs <file.step> <out> [up] [deflection] [--faces] [--edges]` reads any STEP
  file and lists the unit it is written in, its bodies, and the features of the plan's
  table: floors, holes and how each ends, walls, slopes, roundings, and what faces down.
  `--faces` lists every face with its kind, its numbers and the faces it meets, and
  `--edges` every edge with its kind, its numbers and the faces it lies between. `up`
  is `auto` (along the part's thinnest side), or one of `+z -z +y -y +x -x`. It writes
  `<out>.tris`, the triangles turned so that up is +Z and stood on z = 0, in the folder
  it is run from and never beside the file read.
- `areas <margin> <out.tris>...` runs `Model` on those triangles: the flat heights, and
  the areas and the floor seen at each.

The same in a browser is the page `web/step-trial.html`, which the web app's dev server
serves and its build leaves out: `npm --prefix web run dev`, then
`/step-trial.html?file=trial-data/test-part.step`, with the file put in `web/trial-data`,
which git does not see; or choose a file on the page.

What is written here is ignored by git. STEP files that are not the project's own are
read where they lie and never copied in.
