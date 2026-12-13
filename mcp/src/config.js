// What the relay is started with: its options, and the folder it keeps its
// pairing token and the page's last command list in.

import { randomBytes } from "node:crypto";
import { cpSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join, resolve } from "node:path";

/** The hosted app. A page from here may connect without being named. */
export const HOSTED_APP = "https://grappeq.github.io/intarsia/";
export const DEFAULT_PORT = 7391;

export const USAGE = `\
intarsia-mcp: lets an AI agent drive the Intarsia page open in your browser

  --app <url>     the Intarsia page to open and to let connect
                  (default: ${HOSTED_APP}). A page on this computer
                  (localhost, 127.0.0.1) may always connect.
  --port <number> the port on 127.0.0.1 the page connects to (default: ${DEFAULT_PORT})
  --out <folder>  where exported files are written unless a call names a
                  folder (default: the folder the agent was started in)
  --pair          print the port, the pairing token and a pairing link, and exit
  --version       print the version and exit

Each has an environment variable too: INTARSIA_MCP_APP, INTARSIA_MCP_PORT,
INTARSIA_MCP_OUT, and INTARSIA_MCP_TOKEN for a pairing token of your own.`;

/**
 * An environment variable of this server: INTARSIA_MCP_<name>, else the name
 * it had before the app was called Intarsia, INLAY_MCP_<name>.
 */
export function envVar(env, name) {
  return env[`INTARSIA_MCP_${name}`] || env[`INLAY_MCP_${name}`] || undefined;
}

function configDirNamed(folder, env, platform, home) {
  if (platform === "win32" && env.APPDATA) return join(env.APPDATA, folder);
  if (platform === "darwin") return join(home, "Library", "Application Support", folder);
  return join(env.XDG_CONFIG_HOME || join(home, ".config"), folder);
}

/**
 * The folder the token is kept in, by the platform's custom. The first time
 * it is asked for with only the folder of the old name (inlay-cam-mcp) there,
 * that one's files are copied into a temporary folder next to the new one,
 * which is then renamed into place: the new folder is whole or not there, and
 * of two copies started together one wins. The old folder is never changed.
 * If the copy fails, the old folder is the one answered, so that the token is
 * not lost. A new folder that exists, even empty, is used as it is.
 */
export function configDir(env = process.env, platform = process.platform, home = homedir(), fs = { cpSync, renameSync, rmSync }) {
  const given = envVar(env, "CONFIG");
  if (given) return given;
  const dir = configDirNamed("intarsia-mcp", env, platform, home);
  const old = configDirNamed("inlay-cam-mcp", env, platform, home);
  if (existsSync(dir) || !isDirectory(old)) return dir;
  const temp = `${dir}.tmp-${process.pid}-${randomBytes(4).toString("hex")}`;
  try {
    fs.cpSync(old, temp, { recursive: true });
    fs.renameSync(temp, dir);
    return dir;
  } catch {
    // Another copy of the server may have made the new folder first.
    const won = existsSync(dir);
    try {
      fs.rmSync(temp, { recursive: true, force: true });
    } catch {
      // A leftover temporary folder does no harm.
    }
    return won ? dir : old;
  }
}

function isDirectory(path) {
  try {
    return statSync(path).isDirectory();
  } catch {
    return false;
  }
}

/** The origin of a URL as a browser sends it in its Origin header; null for what is no http(s) URL. */
export function originOf(url) {
  try {
    const parsed = new URL(url);
    return parsed.protocol === "http:" || parsed.protocol === "https:" ? parsed.origin : null;
  } catch {
    return null;
  }
}

/**
 * Reads the options. Answers `{ error }` for one that cannot be used,
 * `{ help: true }` or `{ version: true }` when only that was asked.
 */
export function readOptions(argv, env = process.env) {
  const out = {
    app: envVar(env, "APP") || HOSTED_APP,
    port: envVar(env, "PORT") || String(DEFAULT_PORT),
    out: envVar(env, "OUT") || null,
    token: envVar(env, "TOKEN") || null,
    pair: false,
  };
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    const value = () => {
      const next = argv[++i];
      if (next === undefined) throw new Error(`${arg} needs a value`);
      return next;
    };
    try {
      if (arg === "--app") out.app = value();
      else if (arg === "--port") out.port = value();
      else if (arg === "--out") out.out = value();
      else if (arg === "--pair") out.pair = true;
      else if (arg === "--help" || arg === "-h") return { help: true };
      else if (arg === "--version" || arg === "-v") return { version: true };
      else return { error: `${arg} is not an option` };
    } catch (e) {
      return { error: e.message };
    }
  }
  const port = Number(out.port);
  if (!Number.isInteger(port) || port < 1 || port > 65535) return { error: `${out.port} is not a port` };
  if (!originOf(out.app)) return { error: `${out.app} is not the address of a page (http:// or https://)` };
  if (out.token !== null && !/^[A-Za-z0-9_-]{16,}$/.test(out.token)) {
    const name = env.INTARSIA_MCP_TOKEN ? "INTARSIA_MCP_TOKEN" : "INLAY_MCP_TOKEN";
    return { error: `${name} must be 16 or more letters, digits, - or _` };
  }
  return { ...out, port, out: out.out ? resolve(out.out) : null };
}

/** The pairing token: the one given, else the one kept in the config folder, made on first use. */
export function pairingToken(given, dir = configDir()) {
  if (given) return given;
  const file = join(dir, "token");
  try {
    const kept = readFileSync(file, "utf8").trim();
    if (/^[A-Za-z0-9_-]{16,}$/.test(kept)) return kept;
  } catch {
    // None kept yet.
  }
  const made = randomBytes(24).toString("base64url");
  try {
    mkdirSync(dir, { recursive: true });
    writeFileSync(file, `${made}\n`, { mode: 0o600 });
  } catch {
    // Without a place to keep it, it lasts as long as this run.
  }
  return made;
}

/** The link that opens the app already paired with this relay. */
export function pairingLink(app, port, token) {
  const url = new URL(app);
  url.hash = `agent=${port}:${token}`;
  return url.href;
}

/**
 * The commands the page last said it has, so that they are listed before a
 * page connects. Before any page has, the ones this server was shipped with:
 * the page's of the same version (commands.json beside this file, kept in
 * step with web/src/agent/commands.ts by a test there).
 */
export function rememberedCommands(dir = configDir(), shipped = new URL("./commands.json", import.meta.url)) {
  for (const file of [join(dir, "commands.json"), shipped]) {
    try {
      const kept = JSON.parse(readFileSync(file, "utf8"));
      if (Array.isArray(kept) && kept.length > 0) return kept;
    } catch {
      // Not there, or not readable: the next.
    }
  }
  return [];
}

export function rememberCommands(commands, dir = configDir()) {
  try {
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "commands.json"), JSON.stringify(commands));
  } catch {
    // Not kept: the next start lists them once a page has connected.
  }
}

/** How many projects' folders are kept; the ones used longest ago are dropped past it. */
export const FOLDERS_KEPT = 300;

/** The folders kept for projects, and whether the record is there but could not be read. */
function readRecord(dir) {
  let raw;
  try {
    raw = readFileSync(join(dir, "output-folders.json"), "utf8");
  } catch {
    return { folders: {}, unreadable: false };
  }
  try {
    const kept = JSON.parse(raw);
    if (!kept || typeof kept !== "object" || Array.isArray(kept)) throw new Error("not a record");
    const folders = {};
    for (const [id, entry] of Object.entries(kept)) {
      if (entry && typeof entry.folder === "string" && entry.folder !== "") folders[id] = { folder: entry.folder, name: typeof entry.name === "string" ? entry.name : "", used: Number(entry.used) || 0 };
    }
    return { folders, unreadable: false };
  } catch {
    return { folders: {}, unreadable: true };
  }
}

/** The folders kept for projects: `{ [projectId]: { folder, name, used } }`, empty when none are or the file cannot be read. */
export function readFolders(dir = configDir()) {
  return readRecord(dir).folders;
}

/**
 * Keeps `folder` (an absolute path) for a project, or forgets the project's when `folder` is null. Answers
 * `{ ok: true }` (with `setAside: true` when the record there could not be read and was moved to output-folders.json.bad
 * instead of being written over), or `{ ok: false, why }` when the record could not be written: it is the caller's to say so, never to fail on.
 */
export function keepFolder(id, name, folder, dir = configDir(), now = Date.now()) {
  try {
    // Read just before the write, so that what another server kept in the meantime is not lost.
    const { folders: all, unreadable } = readRecord(dir);
    let setAside = false;
    if (unreadable) {
      renameSync(join(dir, "output-folders.json"), join(dir, "output-folders.json.bad"));
      setAside = true;
    }
    if (folder === null) delete all[id];
    else all[id] = { folder, name: name ?? "", used: now };
    const ids = Object.keys(all);
    if (ids.length > FOLDERS_KEPT) {
      ids.sort((a, b) => all[b].used - all[a].used);
      for (const old of ids.slice(FOLDERS_KEPT)) delete all[old];
    }
    mkdirSync(dir, { recursive: true });
    const file = join(dir, "output-folders.json");
    const temp = `${file}.${process.pid}.tmp`;
    writeFileSync(temp, JSON.stringify(all, null, 1));
    renameSync(temp, file);
    return { ok: true, ...(setAside ? { setAside } : {}) };
  } catch (e) {
    return { ok: false, why: e?.message ?? String(e) };
  }
}
