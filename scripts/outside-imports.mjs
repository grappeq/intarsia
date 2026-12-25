// The guard against the page pulling in a file from outside web/. The Image workflow builds
// the page in Docker with only web/ at hand, so such a path passes every local check and
// breaks there. Nothing here runs a command; the files are read through `read`.

import { posix } from "node:path";
import { isTestFile } from "./check-lib.mjs";

const PAGE = "web";
const SCRIPT = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/;

export const isPageSource = (path) => path.startsWith(`${PAGE}/src/`) && (SCRIPT.test(path) || path.endsWith(".css"));

// After these a "/" starts a regular expression, not a division.
const BEFORE_REGEX = new Set(["return", "typeof", "case", "do", "else", "in", "of", "new", "delete", "void", "instanceof", "yield", "await", "throw"]);

// The words, strings and marks of a script, comments left out, each with its line; and the
// `///` comments apart. Enough to find imports, not a parser. A quote with no partner on its
// line (an apostrophe in JSX text) is a mark like any other.
function lex(text) {
  const tokens = [];
  const references = [];
  const braces = []; // true for a `{` opened by `${` in a template
  let i = 0;
  let line = 1;
  const parens = []; // true for the `(` of an if, while or for
  let afterCondition = false; // the last `)` closed one of those
  const push = (type, value, at = line) => tokens.push({ type, value, line: at });

  // Reads a template from `i` to its closing backtick or its next `${`.
  const template = () => {
    let value = "";
    while (i < text.length) {
      if (text[i] === "`") {
        i++;
        return { value, open: false };
      }
      if (text[i] === "$" && text[i + 1] === "{") {
        i += 2;
        braces.push(true);
        return { value, open: true };
      }
      if (text[i] === "\\") value += text[++i] ?? "";
      else value += text[i];
      if (text[i] === "\n") line++;
      i++;
    }
    return { value, open: false };
  };

  const regexEnd = () => {
    let inClass = false;
    for (let j = i + 1; j < text.length && text[j] !== "\n"; j++) {
      if (text[j] === "\\") j++;
      else if (text[j] === "[") inClass = true;
      else if (text[j] === "]") inClass = false;
      else if (text[j] === "/" && !inClass) return j + 1;
    }
    return null;
  };

  while (i < text.length) {
    const c = text[i];
    if (c === "\n") {
      line++;
      i++;
    } else if (/\s/.test(c)) {
      i++;
    } else if (c === "/" && text[i + 1] === "/") {
      let end = text.indexOf("\n", i);
      if (end < 0) end = text.length;
      const comment = text.slice(i, end);
      const ref = comment.match(/^\/\/\/\s*<reference\s+(path|types)\s*=\s*(["'])(.*?)\2/);
      if (ref) references.push({ spec: ref[3], line, kind: ref[1] === "path" || ref[3].startsWith(".") ? "reference" : "module" });
      i = end;
    } else if (c === "/" && text[i + 1] === "*" && !/[\p{L}\p{N}_]/u.test(text[i - 1] ?? "")) {
      // Glued to a word it is page text ("src/*"), not a comment.
      let end = text.indexOf("*/", i + 2);
      end = end < 0 ? text.length : end + 2;
      line += text.slice(i, end).split("\n").length - 1;
      i = end;
    } else if (c === '"' || c === "'") {
      let value = "";
      let j = i + 1;
      while (j < text.length && text[j] !== c && text[j] !== "\n") {
        if (text[j] === "\\") j++;
        value += text[j++] ?? "";
      }
      if (text[j] === c) {
        push("string", value);
        i = j + 1;
      } else {
        push("mark", c);
        i++;
      }
    } else if (c === "`") {
      i++;
      const at = line;
      const t = template();
      // A template with a `${` in it is a path only as far as its first one.
      push("string", t.value, at);
    } else if (c === "}" && braces.at(-1)) {
      braces.pop();
      i++;
      template();
    } else if (/[\p{L}\p{N}_$]/u.test(c)) {
      const word = text.slice(i).match(/^[\p{L}\p{N}_$]+/u)[0];
      push("word", word);
      i += word.length;
    } else {
      const last = tokens.at(-1);
      const before = tokens.at(-2);
      // `w!` and `n++` end a value, so a "/" after them divides.
      const value = before && (before.type === "word" ? !BEFORE_REGEX.has(before.value) : before.type === "string" || ")]".includes(before.value));
      const postfix = (last?.value === "!" && value) || ((last?.value === "+" || last?.value === "-") && before?.value === last.value);
      const regexMayStart =
        !last ||
        (last.type === "mark" && !postfix && (!")]}<".includes(last.value) || (last.value === ")" && afterCondition))) ||
        (last.type === "word" && BEFORE_REGEX.has(last.value));
      const end = c === "/" && regexMayStart ? regexEnd() : null;
      if (end) {
        push("regex", "");
        i = end;
        continue;
      }
      if (c === "(") parens.push(last?.type === "word" && ["if", "while", "for"].includes(last.value));
      if (c === ")") afterCondition = parens.pop() ?? false;
      if (c === "{") braces.push(false);
      if (c === "}") braces.pop();
      push("mark", c);
      i++;
    }
  }
  return { tokens, references };
}

// The paths a script names in order to pull a file in: [{ spec, line, kind }]. `kind` says
// how a bare name is read: "module" (a package or an alias), "url", "reference" or "glob" (a path
// from the file's own folder). A path worked out while running is not seen.
export function scriptSpecs(text) {
  const { tokens, references } = lex(text);
  const found = [...references];
  const is = (k, value) => tokens[k]?.value === value && tokens[k]?.type !== "string";
  const add = (k, kind) => {
    if (tokens[k]?.type === "string") found.push({ spec: tokens[k].value, line: tokens[k].line, kind });
  };
  const follows = (k, words) => words.every((w, n) => is(k + n, w));
  for (let k = 0; k < tokens.length; k++) {
    if (tokens[k].type !== "word" || (is(k - 1, ".") && !is(k - 2, "."))) continue;
    const word = tokens[k].value;
    if (word === "from") add(k + 1, "module");
    else if (word === "require" && is(k + 1, "(")) add(k + 2, "module");
    else if (word === "import") {
      add(k + 1, "module");
      if (is(k + 1, "(")) add(k + 2, "module");
      if (follows(k + 1, [".", "meta", ".", "glob"])) {
        let open = k + 5;
        while (open < tokens.length && !is(open, "(")) open++;
        if (!is(open + 1, "[")) add(open + 1, "glob");
        else for (let j = open + 2; j < tokens.length && !is(j, "]"); j++) add(j, "glob");
      }
    } else if (word === "new" && follows(k + 1, ["URL", "("]) && follows(k + 4, [",", "import", ".", "meta", ".", "url"])) {
      add(k + 3, "url");
    }
  }
  return found;
}

export function styleSpecs(text) {
  // Strings are matched too, so that a "/*" inside one opens no comment.
  const bare = text.replace(/("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')|\/\*[\s\S]*?\*\//g, (c, string) => string ?? c.replace(/[^\n]/g, " "));
  const found = [];
  for (const m of bare.matchAll(/@import\s+(["'])(.*?)\1|url\(\s*(?:(["'])(.*?)\3|([^)"'\s]+))\s*\)/g)) {
    found.push({ spec: m[2] ?? m[4] ?? m[5], line: bare.slice(0, m.index).split("\n").length, kind: "url" });
  }
  return found;
}

// The `paths` of web/tsconfig.json, which may have comments and trailing commas: { paths },
// or { error } when it cannot be read.
export function readAliases(text) {
  const json = text.replace(/("(?:\\.|[^"\\])*")|\/\/[^\n]*|\/\*[\s\S]*?\*\//g, (_, s) => s ?? "").replace(/("(?:\\.|[^"\\])*")|,(?=\s*[}\]])/g, (_, s) => s ?? "");
  try {
    return { paths: JSON.parse(json).compilerOptions?.paths ?? {} };
  } catch (e) {
    return { error: `web/tsconfig.json cannot be read (${e.message}), so the outside-import guard cannot follow its "paths".` };
  }
}

// Whether `spec`, written in the file at `from`, leads outside web/. Both are paths from the
// repository's root with forward slashes.
export function leadsOutside(from, { spec, kind }, paths = {}) {
  let path = spec.replaceAll("\\", "/").replace(/[?#].*$/, "");
  if (kind === "glob") {
    if (path.startsWith("!")) return false;
    path = path.replace(/[*{].*$/, "");
  }
  if (path === "") return false;
  if (/^[a-z]:\//i.test(path) || path.startsWith("file:")) return true;
  if (/^[a-z][a-z0-9+.-]*:/i.test(path)) return false; // http:, data:, node:, virtual:
  const outside = (target) => target !== PAGE && !target.startsWith(`${PAGE}/`);
  // Vite reads a leading "/" as the page's own folder.
  if (path.startsWith("/")) return outside(posix.join(PAGE, path));
  if (kind !== "module" || /^\.\.?(\/|$)/.test(path)) return outside(posix.join(posix.dirname(from), path));
  for (const [pattern, targets] of Object.entries(paths)) {
    const [head, tail = null] = pattern.split("*");
    const fits = tail === null ? path === head : path.length >= head.length + tail.length && path.startsWith(head) && path.endsWith(tail);
    if (!fits) continue;
    const rest = tail === null ? "" : path.slice(head.length, path.length - tail.length);
    if (targets.some((t) => outside(posix.join(PAGE, t.replace("*", rest))))) return true;
  }
  return false;
}

// Every place in the page's sources that pulls in a file from outside web/. `paths` are the
// repository's files, `read` gives the text of one. A test's `new URL(..., import.meta.url)`
// is let be: it reads a file while the test runs, which the Image build never does, and the
// type check does not follow it.
export function outsideImports(paths, read) {
  const aliases = paths.includes(`${PAGE}/tsconfig.json`) ? readAliases(read(`${PAGE}/tsconfig.json`)) : { paths: {} };
  if (aliases.error) return { found: [], error: aliases.error };
  const found = [];
  for (const path of paths.filter(isPageSource)) {
    const specs = path.endsWith(".css") ? styleSpecs(read(path)) : scriptSpecs(read(path));
    for (const s of specs) {
      if (s.kind === "url" && !path.endsWith(".css") && isTestFile(path) && !s.spec.includes("?")) continue;
      if (leadsOutside(path, s, aliases.paths)) found.push({ path, line: s.line, spec: s.spec });
    }
  }
  return { found };
}

export function outsideReport({ found, error }) {
  if (error) return error;
  if (!found.length) return "The page pulls in nothing from outside web/.";
  const lines = found.map((f) => `  ${f.path}:${f.line}  ${f.spec}`);
  return [`Paths that leave web/ (${found.length}):`, ...lines, "The Image build has only web/ at hand, so nothing under web/src may import a file from outside it."].join("\n");
}
