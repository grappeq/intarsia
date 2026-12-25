import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { leadsOutside, outsideImports, outsideReport, readAliases, scriptSpecs } from "./outside-imports.mjs";

// Writes the files into a folder of their own, gives the guard what it finds there, and
// takes the folder away again.
function guard(files) {
  const root = mkdtempSync(join(tmpdir(), "outside-imports-"));
  try {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), text);
    }
    return outsideImports(Object.keys(files), (p) => readFileSync(join(root, p), "utf8"));
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

const deep = "web/src/a/b/x.ts";
// From web/src/a/b/: four steps up is the repository's root, two is web/src.
const OUT = "../../../../mcp/src/commands.json";
const IN = "../../model/rect";

const KINDS = {
  "static import": (p) => `import x from "${p}";`,
  "named import over lines": (p) => `import {\n  a,\n  b,\n} from "${p}";`,
  "type import": (p) => `import type { A } from '${p}';`,
  "side-effect import": (p) => `import "${p}";`,
  "export from": (p) => `export { a } from "${p}";`,
  "export star": (p) => `export * from "${p}";`,
  "dynamic import": (p) => `const m = await import("${p}");`,
  "dynamic import of a template": (p) => "const m = await import(`" + p + "`);",
  "typeof import": (p) => `let s: typeof import("${p}");`,
  require: (p) => `const m = require("${p}");`,
  "new URL": (p) => `const u = new URL("${p}", import.meta.url);`,
  "new Worker": (p) => `new Worker(new URL("${p}", import.meta.url), { type: "module" });`,
  "?raw": (p) => `import s from "${p}?raw";`,
  "?url": (p) => `import s from "${p}?url";`,
  "reference path": (p) => `/// <reference path="${p}" />`,
  "reference types": (p) => `/// <reference types="${p}" />`,
  "import.meta.glob": (p) => `const g = import.meta.glob("${p}");`,
  "import.meta.glob of a list": (p) => `const g = import.meta.glob<string>(["./*.ts", "${p}"], { eager: true });`,
};

for (const [kind, write] of Object.entries(KINDS)) {
  test(`${kind}: found when it leaves web/, with its file, line and path, and not when it stays`, () => {
    const out = guard({ [deep]: `// first line\n${write(OUT)}\n`, "web/src/ok.ts": "" });
    assert.equal(out.found.length, 1, JSON.stringify(out));
    assert.equal(out.found[0].path, deep);
    assert.equal(out.found[0].spec.replace(/\?.*/, ""), OUT);
    assert.ok(out.found[0].line >= 2);
    assert.deepEqual(guard({ [deep]: write(IN) }).found, []);
  });
}

test("the line is the one the path stands on", () => {
  const text = `const a = 1;\n/* two\nlines */\nimport {\n  b,\n} from "${OUT}";\nconst t = \`\n\${a}\n\`;\nimport "${OUT}";\n`;
  assert.deepEqual(guard({ [deep]: text }).found.map((f) => f.line), [6, 10]);
});

test("a template with a value in it is judged by what stands before the value", () => {
  assert.equal(guard({ [deep]: "import(`../../../../mcp/${name}.js`);" }).found.length, 1);
  assert.deepEqual(guard({ [deep]: "import(`./locales/${name}.js`); import(`${base}/x`);" }).found, []);
});

test("relative paths are resolved from the file's folder, and web/'s own files are inside", () => {
  const inside = (from, spec, kind = "module") => assert.equal(leadsOutside(from, { spec, kind }), false, `${from} ${spec}`);
  const outside = (from, spec, kind = "module") => assert.equal(leadsOutside(from, { spec, kind }), true, `${from} ${spec}`);
  inside("web/src/agent/link.ts", "../../package.json");
  inside("web/src/a.ts", "..");
  outside("web/src/a.ts", "../..");
  outside("web/src/a.ts", "../../webby/x");
  outside("web/src/a.ts", "./../../docs/x.md");
  outside("web/src/a.ts", "..\\..\\mcp\\x");
  outside("web/src/a.ts", "/../mcp/x");
  outside("web/src/a.ts", "C:/elsewhere/x");
  inside("web/src/a.ts", "/src/x");
  outside("web/src/a.ts", "../../mcp/x", "url");
  inside("web/src/a.ts", "x/y.wasm", "url");
  inside("web/src/a.ts", "https://example.com/../../x", "url");
  inside("web/src/a.ts", "react");
  inside("web/src/a.ts", "occt-wasm/dist/occt-wasm.wasm?url");
  inside("web/src/a.ts", "@fontsource/ibm-plex-sans/400.css");
});

test("what only looks like an import is left alone", () => {
  const text = [
    `// import x from "${OUT}";`,
    `/* require("${OUT}") */`,
    `const s = 'import x from "${OUT}"';`,
    `const t = \`export * from "${OUT}"\`;`,
    `const a = Array.from("${OUT}");`,
    `const r = x.require("${OUT}");`,
    `const u = new URL("${OUT}", base);`,
    `const p = join(dir, "${OUT}");`,
  ].join("\n");
  assert.deepEqual(guard({ [deep]: text }).found, []);
});

test("an apostrophe in a page's text, a tag's slash and a quote in a pattern hide nothing", () => {
  const text = [
    `const q = /["'\`]/g;`,
    `const half = a / 2; const b = "/*";`,
    `export const A = () => <p>Don't stop<br /></p>;`,
    `export const B = () => <A x={1} />;`,
    `const late = import("${OUT}");`,
  ].join("\n");
  assert.deepEqual(scriptSpecs(text).map((s) => s.spec), [OUT]);
});

test("a spread does not hide a require or an import", () => {
  assert.equal(guard({ [deep]: `const a = { ...require("${OUT}") };` }).found.length, 1);
});

test("a test's new URL is let be, since the Image build neither runs nor follows it; its imports are not", () => {
  const read = `const f = new URL("../../../crates/x.json", import.meta.url);`;
  assert.deepEqual(guard({ "web/src/model/a.test.ts": read }).found, []);
  assert.equal(guard({ "web/src/model/a.ts": read }).found.length, 1);
  assert.equal(guard({ "web/src/model/a.test.ts": `import x from "../../../mcp/x.json";` }).found.length, 1);
});

test("style sheets: @import and url(), but not comments or data", () => {
  const css = `/* url(../../docs/no.png) */\n@import "../../docs/a.css";\n.a { background: url(../../docs/b.png) }\n.b { src: url("../../docs/c d.woff") }\n.c { background: url("data:image/svg+xml,<svg/>"), url(#id), url(./d.png) }\n@import url('../../docs/e.css');\n`;
  assert.deepEqual(guard({ "web/src/a.css": css }).found.map((f) => [f.line, f.spec]), [
    [2, "../../docs/a.css"], [3, "../../docs/b.png"], [4, "../../docs/c d.woff"], [6, "../../docs/e.css"],
  ]);
});

test("aliases from tsconfig's paths are followed, comments and trailing commas in it too", () => {
  const tsconfig = `{\n  // aliases\n  "compilerOptions": { "paths": { "@/*": ["src/*"], "@mcp/*": ["../mcp/src/*"], "words": ["../docs/words.ts"], }, },\n  "include": ["src"]\n}`;
  const out = guard({ "web/tsconfig.json": tsconfig, "web/src/a.ts": `import "@/model/x";\nimport "@mcp/commands.json";\nimport "words";\nimport "react";\n` });
  assert.deepEqual(out.found.map((f) => f.spec), ["@mcp/commands.json", "words"]);
  assert.match(readAliases("{ nope").error, /cannot be read/);
  assert.match(outsideReport(guard({ "web/tsconfig.json": "{ nope", "web/src/a.ts": "" })), /cannot be read/);
});

test("a division, a pattern after a condition and a star in a page's text hide no later import", () => {
  const before = [
    "const s = w! / 2 + `/${x}`;",
    "const s = `${w! / 2}/`;",
    "const s = f()! / 2 + `/`;",
    "const s = n++ / 2 + `/`;",
    "const s = n-- / 2 + `/`;",
    "if (s) /`/.test(s);",
    "while (a(b)) /\"/.test(s);",
    "const p = <p>Files in src/*</p>;",
    "if (!/`/.test(s)) go();",
  ];
  for (const line of before) {
    assert.deepEqual(scriptSpecs(`${line}\nawait import("${OUT}");\n/* end */`).map((s) => s.spec), [OUT], line);
  }
});

test("a reference path is a path, with or without ./, and a test's is followed too", () => {
  const bare = `/// <reference path="b/../../../../../mcp/x.d.ts" />`;
  assert.equal(guard({ [deep]: bare }).found.length, 1);
  assert.equal(guard({ "web/src/a/b/x.test.ts": `/// <reference path="${OUT}" />` }).found.length, 1);
  assert.deepEqual(guard({ [deep]: `/// <reference types="vite/client" />` }).found, []);
});

test("a comment mark inside a style sheet's string opens no comment", () => {
  const css = `.a { content: "/*" }\n@import "../../docs/a.css";\n.b { content: "*/" }`;
  assert.equal(guard({ "web/src/a.css": css }).found.length, 1);
});

test("only the page's sources are asked", () => {
  assert.deepEqual(guard({ "web/build/a.ts": `import "../../mcp/x";`, "mcp/src/a.js": `import "../../docs/x";`, "web/src/a.md": `import "../../x"` }).found, []);
});

test("the report names each place and says why it matters", () => {
  const text = outsideReport({ found: [{ path: "web/src/a.ts", line: 3, spec: "../../mcp/x" }] });
  assert.match(text, /\(1\)[\s\S]*web\/src\/a\.ts:3  \.\.\/\.\.\/mcp\/x/);
  assert.match(text, /The Image build has only web\/ at hand/);
  assert.equal(outsideReport({ found: [] }), "The page pulls in nothing from outside web/.");
});
