// The name of the reader's module in the built app. The reader of STEP files,
// OpenCASCADE, is under the LGPL: it is given out as a file of its own, under
// a name that says what it is and which version, so that another build of it
// can be put in its place by name. A build would otherwise name it after its
// contents. Used by the build's configuration, and free of it to be tested.
//
// When the reader's version is raised in package.json, check what the app
// takes of it that its typings do not say rightly, or say otherwise: in
// readStep.ts, a mesh's face groups give their start and count in entries of
// the indices, three to a triangle, where the typings say triangles
// (`groupsOf`, which leaves the faces out when they are not so), and which
// way a face looks is told from the mesh's normals. Read the test parts again
// (docs/design/plan.md, slice 3.5a) and compare their faces with the
// fixtures in model/fixtures/. readStep.test.ts fails on a raised version to
// say so.

/** The reader's module as its package names it. */
const READER = "occt-wasm.wasm";

/** The JavaScript that loads the reader's module, which comes from the same build of the reader and goes with it. */
const LOADER = "occt-wasm";

/** The name every other piece of the app's code is given: after its contents. */
export const CODE_BY_CONTENTS = "assets/[name]-[hash].js";

/** A version given as a range would name a file that is not that version. */
function held(version: string): string {
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error(`The reader of STEP files is to be held to one version in package.json, not to "${version}".`);
  return version;
}

/** The name a piece of code is given in the built app: the reader's loader its own, beside the module it loads. */
export function chunkName(chunk: { name?: string }, version: string): string {
  return chunk.name === LOADER ? `assets/occt-wasm-${held(version)}.js` : CODE_BY_CONTENTS;
}

/** The name every other asset is given: after its contents. */
export const BY_CONTENTS = "assets/[name]-[hash][extname]";

/** The name an asset is given in the built app. `version` is the reader's, as the app's package.json holds it to. */
export function assetName(asset: { names?: readonly string[]; name?: string }, version: string): string {
  const names = asset.names ?? (asset.name === undefined ? [] : [asset.name]);
  if (!names.includes(READER)) return BY_CONTENTS;
  return `assets/occt-wasm-${held(version)}.wasm`;
}
