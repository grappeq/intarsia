// After the build: the app's large files laid ready compressed beside
// themselves, as name.br and name.gz. The app's own server sends one of them
// in the file's place to a browser that takes it (inlay-server, `page`), as
// long as it is no older than the file; a host that compresses by itself
// leaves them alone. The reader of STEP files is 21 MB as it is, 5.4 MB as
// .br and 6.9 MB as .gz.
//
// Plain JavaScript, run by node after `vite build`: see package.json.

import { readdirSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";

/** The files that are laid ready: the modules of WebAssembly, which are large and which no build step has made smaller. */
export function toCompress(names) {
  return names.filter((name) => /\.wasm$/i.test(name)).sort();
}

/** A file's bytes in both codings. Brotli at 9 of 11: the last two steps make the reader a tenth smaller and take half a minute. */
export function compressed(bytes) {
  return {
    br: brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 9, [constants.BROTLI_PARAM_SIZE_HINT]: bytes.length } }),
    gz: gzipSync(bytes, { level: 9 }),
  };
}

/** Lays every large file of a folder ready. `folder` is its path. Gives what it wrote: name, size as it is, and as .br and .gz. */
export function precompress(folder) {
  const done = [];
  for (const name of toCompress(readdirSync(folder))) {
    const bytes = readFileSync(join(folder, name));
    const { br, gz } = compressed(bytes);
    writeFileSync(join(folder, `${name}.br`), br);
    writeFileSync(join(folder, `${name}.gz`), gz);
    done.push({ name, size: bytes.length, br: br.length, gz: gz.length });
  }
  return done;
}

/** True when this file is what node was started with, by whichever path its folder was reached, and not taken in by a test. */
export function isProgram(started, here) {
  try {
    return started !== undefined && realpathSync(started) === realpathSync(here);
  } catch {
    return false;
  }
}

if (isProgram(process.argv[1], fileURLToPath(import.meta.url))) {
  const mb = (bytes) => `${(bytes / 1e6).toFixed(2)} MB`;
  const done = precompress(join(dirname(fileURLToPath(import.meta.url)), "..", "dist", "assets"));
  for (const { name, size, br, gz } of done) console.log(`${name}: ${mb(size)}, .br ${mb(br)}, .gz ${mb(gz)}`);
  // A build without them is not what was asked for: the reader would go out at its full 21 MB.
  if (done.length === 0) {
    console.error("No module of WebAssembly was found in dist/assets to lay ready compressed.");
    process.exit(1);
  }
}
