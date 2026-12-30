# Crates kept here

Copies of other crates, changed, and used in place of the published ones
through `[patch.crates-io]` in the workspace's `Cargo.toml`. They are not
members of the workspace: their own tests are not run with ours.

## cpp_map 0.2.0

A copy of [cpp_map](https://crates.io/crates/cpp_map) 0.2.0 as published on
crates.io (commit `1912fd11818b599948ecafdfa6f9af3bc56eec7e` of its
repository, as its `.cargo_vcs_info.json` says). It is the skip list that
holds the beach line of `boostvoronoi`, the Voronoi library the medial axis
of a V-carve is worked out with.

Licence: MIT or Apache-2.0, at the user's choice. Both texts are kept in the
copy, `LICENSE-MIT` and `LICENSE-APACHE`; it is taken here under MIT.

### What was changed, and why

The skip list gave each node a level drawn from the thread's random
generator, `rand::rng()`, which the operating system seeds. With an input the
Voronoi library allows, the levels change nothing but speed. With one it does
not allow, such as an outline that touches or crosses itself, the diagram
follows the levels, so the same file could give different toolpaths from one
build to the next. The core mends such outlines before they reach the
library; this is what keeps a build repeatable should one get through.

Each list now draws its levels from a generator of its own, SplitMix64 from a
fixed seed, so the same inserts always give a list of the same shape. The
changes, marked "Changed for inlay-cam" where they are made:

- `src/skiplist.rs`: a field `dice` in `SkipList`, the state of the generator.
- `src/skiplist/skiplist_impl.rs`: `coin_flip` draws from `dice`, through a
  new `next_dice`, in place of the thread's generator. That generator is now
  a unit struct `Dice` that stands where it was passed, so that the functions
  that pass it along keep their shape. `use rand::Rng` is gone.
- `src/skiplist/insert.rs`, `src/skiplist/extend.rs`: `rand::prelude::ThreadRng`
  in their signatures is now `Dice`.
- `Cargo.toml`: `rand` is no longer a dependency, only one of the crate's own
  tests.

Left out of the copy: the crate's CI files, its lock file, its `.cargo`
folder, `.gitignore`, `.cargo-ok`, `run_grcov.sh`, and `Cargo.toml.orig`, the
manifest as its author wrote it, which still names `rand`. `Cargo.toml` is the
one crates.io publishes, with the change above.

To move to a later version: copy it here in place of this one, make the same
changes, and check that the core's test
`the_library_gives_the_same_diagram_every_time` passes.

## i_overlay 9.1.0

A copy of [i_overlay](https://crates.io/crates/i_overlay) 9.1.0 as published on
crates.io (commit `117637e3a65804973da2bfd7c59f42773f4dcc0d` of its
repository, as its `.cargo_vcs_info.json` says). It is the library behind the
offsets, unions and differences of outlines (`geom/offset.rs` and
`geom/boolean.rs` of the core).

Licence: MIT or Apache-2.0, at the user's choice, as its `Cargo.toml` and its
`README.md` say; it is taken here under MIT. The published crate names the two
texts and holds neither. `LICENSE-MIT` here is the one its author ships with
`i_float` 5.0.0, the same project's crate of numbers, and `LICENSE-APACHE` is
the licence's standard text.

### What was changed, and why

Before it can join or offset outlines the library splits their sides where
they cross. Left to choose (`Auto`), it goes through a list below 2,000 sides,
a tree from there to 32,000, and past that it cuts the sides into columns and
looks at a column at a time (`Frag`). On the long outlines of short sides that
a part's curves give, offset by more than the curves turn at, the tree is
several times slower than the columns, and an offset cannot be told which way
to go: `outline` takes no solver, in 9.5.0 neither.

The columns are now taken from 2,000 sides up. All three ways find the same
crossings. The change, marked "Changed for inlay-cam" where it is made:

- `src/core/solver.rs`: `MIN_FRAGMENT_COUNT` is 2,000 in place of 32,000. An
  explicit `Solver::TREE` gives way to the columns past that size too, as it
  did past 32,000.
- `Cargo.toml`: the crate's tests, which are not in the copy, and the
  dependencies only they need are no longer named.

Left out of the copy: the crate's `tests`, `docs` and `readme` folders (the
pictures its `README.md` shows are in the last), its change log, its lock
file, `rustfmt.toml`, `.gitignore`, `.cargo-ok`, `.cargo_vcs_info.json`, and
`Cargo.toml.orig`, the manifest as its author wrote it. `Cargo.toml` is the
one crates.io publishes, with the change above.

To move to a later version: copy it here in place of this one, make the same
change if it still chooses the tree there, and check that the core's tests in
`geom/many_sides.rs` pass. They hold the shapes to what 9.1.0 gives as
published, not the time: that is to be measured.
