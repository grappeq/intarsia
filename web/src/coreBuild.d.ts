// See build/coreBuild.ts: the hash of the core's wasm, "" where there is none.
declare module "virtual:core-build" {
  const build: string;
  export default build;
}
