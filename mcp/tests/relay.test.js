// The relay end to end: a stand-in for the page on one side, MCP messages on the other.

import assert from "node:assert/strict";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { FOLDERS_KEPT, configDir, envVar, keepFolder, pairingLink, pairingToken, readFolders, readOptions, rememberCommands, rememberedCommands } from "../src/config.js";
import { SharedLink, hostIsLocal, originAllowed, probeRelay } from "../src/link.js";
import { Mcp, safeName } from "../src/mcp.js";

const TOKEN = "test-token-0123456789";
const APP = "https://grappeq.github.io";
// Below every system's range for outgoing connections (Linux from 32768, Windows and macOS from 49152): a port in that range can be taken, for a moment, by a request another test makes, and the relay then does not listen.
// A block of ports for each run, by its process: two runs at once would else meet on the same ones, and a port one run closes to have it taken over could be taken by the other.
let nextPort = 20000 + (process.pid % 300) * 40;
const open = [];
after(() => open.forEach((link) => link.close()));

// These tests share the machine with builds of the core, where a process can stand still for seconds. So none of them waits a set time
// for something to happen, and the times after which a thing is given up are far past any such pause; a test about one of them says so.
/** How long the page may go without asking before it is taken for gone. */
const GONE_MS = 60_000;
/** How long a wait for something that is bound to happen may take, so that one that does not happen fails and does not hang. */
const GIVE_UP_MS = 60_000;

async function until(holds, what) {
  const give = Date.now() + GIVE_UP_MS;
  while (!holds()) {
    assert.ok(Date.now() < give, `waited for ${what}`);
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** A link that holds a port no one else does: another run of these tests on this computer has the same ports and token, and a link that joined its relay would see its page. */
async function ownLink(goneMs) {
  for (;;) {
    const port = nextPort++;
    const link = new SharedLink({ port, token: TOKEN, origins: [APP], version: "9.9.9", retryMs: 100, goneMs, pollMs: 200 });
    await link.start();
    if (link.role === "holder") return { link, port };
    link.close();
  }
}

/** A relay on a port of its own, or, given a port, beside whatever holds it. */
async function relay({ port: given, remembered = [], out = null, goneMs = GONE_MS, config = mkdtempSync(join(tmpdir(), "intarsia-mcp-config-")) } = {}) {
  let link, port;
  if (given === undefined) ({ link, port } = await ownLink(goneMs));
  else {
    port = given;
    link = new SharedLink({ port, token: TOKEN, origins: [APP], version: "9.9.9", retryMs: 100, goneMs, pollMs: 200 });
    await link.start();
  }
  open.push(link);
  const sent = [];
  const dir = mkdtempSync(join(tmpdir(), "inlay-mcp-"));
  const mcp = new Mcp({ link, options: { app: `${APP}/intarsia/`, port, out }, token: TOKEN, version: "9.9.9", send: (m) => sent.push(m), cwd: dir, remembered, config });
  // A page that answers late is not a busy page, but for the test that is about one.
  mcp.lookupMs = GIVE_UP_MS;
  const ask = async (method, params) => {
    const id = sent.length + 1000;
    await mcp.handle({ jsonrpc: "2.0", id, method, params });
    const answer = sent.find((m) => m.id === id);
    assert.ok(answer, `no answer to ${method}`);
    return answer.result ?? answer;
  };
  return { link, mcp, sent, dir, port, ask, config };
}

const post = (port, path, body, headers = {}) =>
  fetch(`http://127.0.0.1:${port}${path}`, { method: "POST", headers: { Origin: APP, ...headers }, body: JSON.stringify(body) });

const COMMANDS = [
  { name: "project_get", description: "The project.", inputSchema: { type: "object", properties: {} }, readOnly: true },
  { name: "drawing_import", description: "Brings in a drawing.", inputSchema: { type: "object", properties: { file: { type: "object" }, replace: { type: "boolean" } }, required: ["file"] }, takesFile: true },
  { name: "gcode_export", description: "The files.", inputSchema: { type: "object", properties: {} }, givesFiles: true },
  { name: "Bad Name", description: "Dropped." },
];

/** A page that answers each command with what `answer` gives for it. */
async function page(port, answer, pageId = "page-1") {
  const hello = await post(port, "/link/hello", { token: TOKEN, pageId, appVersion: "0.1.0", commands: COMMANDS });
  if (!hello.ok) return { status: hello.status, body: await hello.json() };
  const { session } = (await hello.json()).welcome;
  let on = true;
  const loop = (async () => {
    while (on) {
      const res = await post(port, "/link/next", { session }).catch(() => null);
      if (!res || res.status === 410) break;
      const { call } = await res.json();
      if (!call) continue;
      let body;
      try {
        body = { session, id: call.id, result: await answer(call) };
      } catch (e) {
        body = { session, id: call.id, error: { code: "invalid_input", message: e.message } };
      }
      await post(port, "/link/result", body);
    }
  })();
  return { session, stop: () => ((on = false), loop) };
}

test("options are read and refused", () => {
  assert.equal(readOptions([], {}).port, 7391);
  assert.equal(readOptions(["--port", "8123", "--app", "https://tools.example/"], {}).app, "https://tools.example/");
  assert.match(readOptions(["--port", "x"], {}).error, /not a port/);
  assert.match(readOptions(["--app", "tools.example"], {}).error, /not the address/);
  assert.match(readOptions(["--nope"], {}).error, /not an option/);
  assert.equal(pairingLink("https://grappeq.github.io/intarsia/", 7391, "abc"), "https://grappeq.github.io/intarsia/#agent=7391:abc");
});

test("who may connect", () => {
  assert.ok(originAllowed(APP, [APP]));
  assert.ok(originAllowed("http://localhost:5173", []));
  assert.ok(!originAllowed("https://evil.example", [APP]));
  assert.ok(hostIsLocal("127.0.0.1:7391"));
  assert.ok(!hostIsLocal("evil.example:7391"));
  assert.equal(safeName("../../etc/passwd"), "passwd");
  assert.equal(safeName("..\\..\\a:b.nc"), "a_b.nc");
});

test("a page is turned away by a wrong token, a foreign origin, and while another is connected", async () => {
  const { port, link } = await relay();
  // The first page's request for the next command is held till the end, so that it is one still asking however late the second comes.
  link.holder.pollMs = GIVE_UP_MS;
  assert.equal((await post(port, "/link/hello", { token: "wrong", pageId: "p" })).status, 401);
  assert.equal((await post(port, "/link/hello", { token: TOKEN, pageId: "p" }, { Origin: "https://evil.example" })).status, 403);
  assert.equal((await post(port, "/peer/state", { token: TOKEN })).status, 403);
  const first = await page(port, () => ({}));
  await until(() => link.holder.session.waiting, "the first page to ask for a command");
  const second = await page(port, () => ({}), "page-2");
  assert.equal(second.status, 409);
  link.close();
  await first.stop();
});

test("the page's commands are tools, and a call goes to the page and back", async () => {
  const { port, ask, sent } = await relay();
  const before = (await ask("tools/list")).tools.map((t) => t.name);
  assert.deepEqual(before, ["intarsia_status", "intarsia_open", "output_folder_set", "intarsia_run"]);
  assert.equal((await ask("tools/call", { name: "project_get", arguments: {} })).isError, true);

  const p = await page(port, (call) => {
    if (call.name === "project_get") return { name: "Coaster", files: [{ file: 1 }], images: [{ mimeType: "image/png", data: "AAAA", label: "The drawing" }] };
    throw new Error("width must be greater than 0");
  });
  assert.ok(sent.some((m) => m.method === "notifications/tools/list_changed"));
  const tools = (await ask("tools/list")).tools;
  assert.deepEqual(tools.map((t) => t.name).slice(4), ["project_get", "drawing_import", "gcode_export"]);
  const importer = tools.find((t) => t.name === "drawing_import").inputSchema;
  assert.deepEqual(importer.required, ["path"]);
  assert.deepEqual(Object.keys(importer.properties), ["replace", "path"]);
  assert.ok(tools.find((t) => t.name === "gcode_export").inputSchema.properties.overwrite);

  const got = await ask("tools/call", { name: "project_get", arguments: {} });
  // Only a command that gives files has `files` taken for files to write.
  assert.deepEqual(JSON.parse(got.content[0].text), { name: "Coaster", files: [{ file: 1 }] });
  assert.equal(got.isError, undefined);
  assert.deepEqual(got.content[2], { type: "image", data: "AAAA", mimeType: "image/png" });

  const viaRun = await ask("tools/call", { name: "intarsia_run", arguments: { name: "project_get" } });
  assert.equal(JSON.parse(viaRun.content[0].text).name, "Coaster");

  const refused = await ask("tools/call", { name: "gcode_export", arguments: {} });
  assert.equal(refused.isError, true);
  assert.match(refused.content[0].text, /invalid_input: width must be greater than 0/);
  assert.equal((await ask("initialize", { protocolVersion: "2025-03-26" })).protocolVersion, "2025-03-26");
  await p.stop();
});

test("a file is read here for the page, and the page's files are written here", async () => {
  const { port, ask, dir } = await relay();
  writeFileSync(join(dir, "leaf.svg"), "<svg/>");
  let seen;
  const p = await page(port, (call) => {
    seen = call.input;
    return call.name === "gcode_export" ? { files: [{ name: "../pocket.nc", text: "G0 X0\n" }] } : { shapes: 1 };
  });
  await ask("tools/call", { name: "drawing_import", arguments: { path: "leaf.svg", replace: true } });
  assert.deepEqual(seen, { replace: true, file: { name: "leaf.svg", text: "<svg/>" } });

  // A STEP file is text, and goes as its bytes all the same: with the mark at its start that making it text would drop.
  const step = Buffer.concat([Buffer.from([0xef, 0xbb, 0xbf]), Buffer.from("ISO-10303-21;\n")]);
  writeFileSync(join(dir, "Part.STEP"), step);
  await ask("tools/call", { name: "drawing_import", arguments: { path: "Part.STEP" } });
  assert.deepEqual(seen, { file: { name: "Part.STEP", base64: step.toString("base64") } });
  writeFileSync(join(dir, "part.stp"), "ISO-10303-21;\n");
  await ask("tools/call", { name: "drawing_import", arguments: { path: "part.stp" } });
  assert.deepEqual(seen, { file: { name: "part.stp", base64: Buffer.from("ISO-10303-21;\n").toString("base64") } });

  const first = JSON.parse((await ask("tools/call", { name: "gcode_export", arguments: { folder: "out" } })).content[0].text);
  assert.deepEqual(seen, {});
  assert.equal(first.saved[0].path, join(dir, "out", "pocket.nc"));
  assert.equal(readFileSync(first.saved[0].path, "utf8"), "G0 X0\n");
  const again = await ask("tools/call", { name: "gcode_export", arguments: { folder: "out" } });
  assert.equal(again.isError, true);
  assert.match(JSON.parse(again.content[0].text).notSaved[0].why, /there already/);
  const over = await ask("tools/call", { name: "gcode_export", arguments: { folder: "out", overwrite: true } });
  assert.equal(over.isError, undefined);
  await p.stop();
});

test("a page that stops asking is gone, and what it was running is turned down", async () => {
  const { port, link, mcp } = await relay();
  // The page takes the call and never answers, so it asks for no other; only then is the time it may stay silent made short.
  await page(port, () => new Promise(() => (link.holder.goneMs = 1)));
  const answer = await mcp.call("project_get", {});
  assert.equal(answer.isError, true);
  assert.match(answer.content[0].text, /unavailable: .*stopped answering/);
  assert.equal(link.page, null);
});

test("a second copy sends its calls through the first, and takes the port over when it stops", async () => {
  const first = await relay();
  const second = await relay({ port: first.port });
  assert.equal(first.link.role, "holder");
  // A first ask of the holder that was given up is made again: waited for, not taken as the answer.
  await until(() => second.link.role === "relay", "the second copy to find the first");
  const p = await page(first.port, () => ({ name: "Coaster" }));
  assert.equal(await second.link.waitForPage(GIVE_UP_MS), true);
  const got = await second.ask("tools/call", { name: "project_get", arguments: {} });
  assert.equal(JSON.parse(got.content[0].text).name, "Coaster");
  await p.stop();
  first.link.close();
  await until(() => second.link.role === "holder", "the second copy to take the port over");
  assert.equal(second.link.role, "holder");
});

test("before any page has connected, the commands shipped with the server are listed", () => {
  const dir = mkdtempSync(join(tmpdir(), "intarsia-mcp-config-"));
  const shipped = rememberedCommands(dir);
  assert.ok(shipped.some((c) => c.name === "project_get"), "commands.json ships with the server");
  assert.ok(shipped.some((c) => c.name === "tool_log_cut"));
  assert.ok(shipped.some((c) => c.name === "step_log_run"));
  // Once a page has said its own, those are listed instead.
  rememberCommands([{ name: "only_this", description: "x", inputSchema: { type: "object" } }], dir);
  assert.deepEqual(rememberedCommands(dir).map((c) => c.name), ["only_this"]);
});

test("every command the server's instructions name is one the page has, or the server's own", async () => {
  const { ask } = await relay();
  const { instructions } = await ask("initialize", { protocolVersion: "2025-03-26" });
  const shipped = new Set(rememberedCommands(mkdtempSync(join(tmpdir(), "intarsia-mcp-config-"))).map((c) => c.name));
  const own = ["intarsia_status", "intarsia_open", "intarsia_run", "output_folder_set"];
  const named = [...new Set(instructions.match(/\b[a-z]+(?:_[a-z]+)+\b/g))].filter((word) => !["work_origin"].includes(word));
  assert.ok(named.includes("step_log_run") && named.includes("tool_log_cut"), named.join(", "));
  for (const name of named) assert.ok(shipped.has(name) || own.includes(name), `${name} is named in the instructions`);
});

test("the commands last seen are listed before a page connects", async () => {
  const { ask } = await relay({ remembered: [{ name: "project_get", description: "The project.", inputSchema: { type: "object" } }] });
  assert.ok((await ask("tools/list")).tools.some((t) => t.name === "project_get"));
});

// Where files go, kept with the project.

/** A page whose open project can be changed, which gives one file per export. */
async function filesPage(port, state = { id: "p1", name: "First" }, { withProject = true } = {}) {
  const me = await page(port, (call) => {
    if (call.name === "projects_list") return { open: state.id, projects: [{ id: state.id, name: state.name }] };
    if (call.name === "gcode_export") return { files: [{ name: "pocket.nc", text: "G0 X0\n" }], ...(withProject ? { project: { id: state.id, name: state.name } } : {}) };
    return {};
  });
  return me;
}
const said = (answer) => JSON.parse(answer.content[0].text);

test("a folder given once holds for later calls of the project, and not for another", async () => {
  const { port, ask, dir, config } = await relay();
  const state = { id: "p1", name: "First" };
  const p = await filesPage(port, state);
  const first = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "kept" } }));
  assert.equal(first.saved[0].path, join(dir, "kept", "pocket.nc"));
  assert.equal(first.outputFolderFrom, "call");
  assert.equal(first.outputFolderRemembered, true);
  assert.equal(readFolders(config).p1.folder, join(dir, "kept"));

  const later = said(await ask("tools/call", { name: "gcode_export", arguments: { overwrite: true } }));
  assert.equal(later.saved[0].path, join(dir, "kept", "pocket.nc"));
  assert.equal(later.outputFolderFrom, "project");

  state.id = "p2";
  state.name = "Second";
  const other = said(await ask("tools/call", { name: "gcode_export", arguments: {} }));
  assert.equal(other.saved[0].path, join(dir, "pocket.nc"));
  assert.equal(other.outputFolderFrom, "start folder");
  assert.equal(other.outputFolderRemembered, undefined);
  assert.equal(readFolders(config).p2, undefined);
  await p.stop();
});

test("the order is the call's folder, the project's, --out, the start folder", async () => {
  const outDir = mkdtempSync(join(tmpdir(), "inlay-mcp-out-"));
  const { port, ask, dir, config } = await relay({ out: outDir });
  const p = await filesPage(port);
  assert.equal(said(await ask("tools/call", { name: "gcode_export", arguments: {} })).saved[0].path, join(outDir, "pocket.nc"));
  // A folder given relative is counted from --out.
  assert.equal(said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "a" } })).saved[0].path, join(outDir, "a", "pocket.nc"));
  // Then the project's kept folder.
  assert.equal(said(await ask("tools/call", { name: "gcode_export", arguments: { overwrite: true } })).saved[0].path, join(outDir, "a", "pocket.nc"));
  const abs = join(dir, "abs");
  const given = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: abs } }));
  assert.equal(given.saved[0].path, join(abs, "pocket.nc"));
  assert.equal(readFolders(config).p1.folder, abs);
  await p.stop();
});

test("intarsia_status names the folder and where it comes from; output_folder_set sets and clears it", async () => {
  const { port, ask, dir, config } = await relay();
  const before = said(await ask("tools/call", { name: "intarsia_status", arguments: {} }));
  assert.equal(before.outputFolder, dir);
  assert.equal(before.outputFolderFrom, "start folder");
  assert.equal(before.project, undefined);

  const p = await filesPage(port);
  const unset = said(await ask("tools/call", { name: "intarsia_status", arguments: {} }));
  assert.deepEqual(unset.project, { id: "p1", name: "First" });
  assert.equal(unset.outputFolderFrom, "start folder");

  const set = said(await ask("tools/call", { name: "output_folder_set", arguments: { folder: "later" } }));
  assert.equal(set.outputFolder, join(dir, "later"));
  assert.equal(set.outputFolderFrom, "project");
  assert.equal(readFolders(config).p1.folder, join(dir, "later"));
  // Made on the first write, not when it is set.
  assert.throws(() => readFileSync(join(dir, "later", "pocket.nc")));
  const wrote = said(await ask("tools/call", { name: "gcode_export", arguments: {} }));
  assert.equal(wrote.saved[0].path, join(dir, "later", "pocket.nc"));

  const cleared = said(await ask("tools/call", { name: "output_folder_set", arguments: { folder: null } }));
  assert.equal(cleared.outputFolder, dir);
  assert.equal(cleared.outputFolderFrom, "start folder");
  assert.deepEqual(readFolders(config), {});
  await ask("tools/call", { name: "output_folder_set", arguments: { folder: "again" } });
  await ask("tools/call", { name: "output_folder_set", arguments: {} });
  assert.deepEqual(readFolders(config), {});
  const bad = await ask("tools/call", { name: "output_folder_set", arguments: { folder: 3 } });
  assert.equal(bad.isError, true);
  await p.stop();
});

test("output_folder_set with no page connected is refused, and status falls back", async () => {
  const { ask, dir, mcp } = await relay();
  const refused = await ask("tools/call", { name: "output_folder_set", arguments: { folder: "x" } });
  assert.equal(refused.isError, true);
  assert.match(refused.content[0].text, /No Intarsia page/);
  assert.ok(mcp.tools().some((t) => t.name === "output_folder_set"));
  assert.equal(said(await ask("tools/call", { name: "intarsia_status", arguments: {} })).outputFolder, dir);
});

test("a page that does not name the project in the export is asked, and one that cannot say falls back", async () => {
  const { port, ask, dir, config } = await relay();
  const p = await filesPage(port, { id: "p1", name: "First" }, { withProject: false });
  const first = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "old" } }));
  assert.equal(first.outputFolderRemembered, true);
  assert.equal(readFolders(config).p1.folder, join(dir, "old"));
  await p.stop();

  const lost = await relay();
  const q = await page(lost.port, (call) => {
    if (call.name === "projects_list") throw new Error("no");
    return { files: [{ name: "pocket.nc", text: "G0\n" }] };
  });
  const answer = said(await lost.ask("tools/call", { name: "gcode_export", arguments: { folder: "x" } }));
  assert.equal(answer.saved[0].path, join(lost.dir, "x", "pocket.nc"));
  assert.equal(answer.outputFolderRemembered, false);
  assert.match(answer.outputFolderNote, /not remembered/);
  const status = said(await lost.ask("tools/call", { name: "intarsia_status", arguments: {} }));
  assert.match(status.outputFolderNote, /could not be read/);
  await q.stop();
});

test("a record that cannot be kept never fails the call", async () => {
  const blocked = join(mkdtempSync(join(tmpdir(), "inlay-mcp-")), "file");
  writeFileSync(blocked, "not a folder");
  const { port, ask, dir } = await relay({ config: join(blocked, "config") });
  const p = await filesPage(port);
  const answer = await ask("tools/call", { name: "gcode_export", arguments: { folder: "k" } });
  assert.equal(answer.isError, undefined);
  const body = said(answer);
  assert.equal(body.saved[0].path, join(dir, "k", "pocket.nc"));
  assert.equal(body.outputFolderRemembered, false);
  assert.match(body.outputFolderNote, /not remembered/);
  const set = await ask("tools/call", { name: "output_folder_set", arguments: { folder: "k" } });
  assert.equal(set.isError, true);
  await p.stop();
});

test("a kept folder that cannot be written to is named, and not replaced by another", async () => {
  const { port, ask, dir, config } = await relay();
  const p = await filesPage(port);
  // A file where the folder should be.
  const wall = join(dir, "wall");
  writeFileSync(wall, "x");
  keepFolder("p1", "First", wall, config);
  const answer = await ask("tools/call", { name: "gcode_export", arguments: {} });
  assert.equal(answer.isError, true);
  const body = said(answer);
  assert.equal(body.outputFolderFrom, "project");
  assert.ok(body.outputFolderProblem.includes(wall));
  assert.match(body.outputFolderProblem, /output_folder_set/);
  assert.equal(body.saved.length, 0);
  assert.equal(readFolders(config).p1.folder, wall);
  await p.stop();
});

test("the kept folders are capped, oldest dropped", () => {
  const config = mkdtempSync(join(tmpdir(), "intarsia-mcp-config-"));
  for (let i = 0; i < FOLDERS_KEPT + 5; i++) keepFolder(`id${i}`, "", join(config, `f${i}`), config, 1000 + i);
  const kept = readFolders(config);
  assert.equal(Object.keys(kept).length, FOLDERS_KEPT);
  assert.equal(kept.id0, undefined);
  assert.ok(kept[`id${FOLDERS_KEPT + 4}`]);
  writeFileSync(join(config, "output-folders.json"), "{ not json");
  assert.deepEqual(readFolders(config), {});
  assert.equal(keepFolder("a", "A", join(config, "a"), config).ok, true);
});

test("a busy page does not hold intarsia_status or output_folder_set", async () => {
  const { port, link, ask, dir, mcp, config } = await relay();
  mcp.lookupMs = 150;
  const waits = [];
  const run = link.run.bind(link);
  link.run = (name, input, ms) => {
    if (name === "projects_list") waits.push(ms);
    return run(name, input, ms);
  };
  let release;
  let gate = new Promise((r) => (release = r));
  let busy = false;
  const state = { id: "p1", name: "First" };
  const p = await page(port, async (call) => {
    if (call.name === "projects_list") {
      if (busy) await gate;
      return { open: state.id, projects: [{ id: state.id, name: state.name }] };
    }
    return { files: [{ name: "pocket.nc", text: "G0\n" }], project: { ...state } };
  });
  // Nothing seen of the project yet: the fallback, and the note.
  busy = true;
  // The page answers only once let go, further down: an answer here did not wait for it.
  const none = said(await ask("tools/call", { name: "intarsia_status", arguments: {} }));
  assert.deepEqual(waits.splice(0), [150]);
  assert.equal(none.outputFolder, dir);
  assert.equal(none.outputFolderFrom, "start folder");
  assert.match(none.outputFolderNote, /busy/);
  const refused = await ask("tools/call", { name: "output_folder_set", arguments: { folder: "x" } });
  assert.equal(refused.isError, true);
  assert.match(refused.content[0].text, /busy.*Try again/);
  assert.deepEqual(readFolders(config), {});
  release();

  // A project seen before (here in an export) is taken, and said to be.
  busy = false;
  await ask("tools/call", { name: "gcode_export", arguments: { folder: "kept" } });
  busy = true;
  gate = new Promise((r) => (release = r));
  const stale = said(await ask("tools/call", { name: "intarsia_status", arguments: {} }));
  assert.equal(stale.outputFolder, join(dir, "kept"));
  assert.equal(stale.outputFolderFrom, "project");
  assert.match(stale.outputFolderNote, /last seen/);
  release();
  await p.stop();
});

test("a record that cannot be read is set aside, not written over", async () => {
  const { port, ask, dir, config } = await relay();
  const p = await filesPage(port);
  writeFileSync(join(config, "output-folders.json"), "{ not json");
  const answer = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "k" } }));
  assert.equal(answer.outputFolderRemembered, true);
  assert.match(answer.outputFolderNote, /set aside/);
  assert.equal(readFileSync(join(config, "output-folders.json.bad"), "utf8"), "{ not json");
  assert.equal(readFolders(config).p1.folder, join(dir, "k"));
  // A readable record is not set aside.
  const again = said(await ask("tools/call", { name: "gcode_export", arguments: { overwrite: true } }));
  assert.equal(again.outputFolderNote, undefined);
  writeFileSync(join(config, "output-folders.json"), "[1]");
  const set = said(await ask("tools/call", { name: "output_folder_set", arguments: { folder: "z" } }));
  assert.match(set.outputFolderNote, /set aside/);
  await p.stop();
});

test("a folder of only spaces is none given, and clears in output_folder_set; names with spaces stay", async () => {
  const { port, ask, dir, config } = await relay();
  const p = await filesPage(port);
  const blank = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "  " } }));
  assert.equal(blank.saved[0].path, join(dir, "pocket.nc"));
  assert.equal(blank.outputFolderRemembered, undefined);
  await ask("tools/call", { name: "output_folder_set", arguments: { folder: "kept" } });
  assert.ok(readFolders(config).p1);
  const cleared = said(await ask("tools/call", { name: "output_folder_set", arguments: { folder: " \t" } }));
  assert.equal(cleared.outputFolderFrom, "start folder");
  assert.deepEqual(readFolders(config), {});
  const spaced = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: "my folder" } }));
  assert.equal(spaced.saved[0].path, join(dir, "my folder", "pocket.nc"));
  await p.stop();
});

test("a project with an empty name, a folder with .., an absolute path and a folder that is a file", async () => {
  const { port, ask, dir, config } = await relay();
  const state = { id: "fresh", name: "" };
  const p = await filesPage(port, state);
  const up = said(await ask("tools/call", { name: "gcode_export", arguments: { folder: join("sub", "..", "other") } }));
  assert.equal(up.saved[0].path, join(dir, "other", "pocket.nc"));
  assert.equal(readFolders(config).fresh.folder, join(dir, "other"));
  assert.equal(said(await ask("tools/call", { name: "intarsia_status", arguments: {} })).project.name, "");
  const abs = join(dir, "abs");
  assert.equal(said(await ask("tools/call", { name: "gcode_export", arguments: { folder: abs } })).saved[0].path, join(abs, "pocket.nc"));
  writeFileSync(join(dir, "afile"), "x");
  const onFile = await ask("tools/call", { name: "gcode_export", arguments: { folder: "afile" } });
  assert.equal(onFile.isError, true);
  // Nothing was saved there: the folder kept before stays.
  assert.equal(readFolders(config).fresh.folder, abs);
  await p.stop();
});

test("each environment variable is read by its new name, else by its old one, and the new wins", () => {
  for (const name of ["APP", "PORT", "OUT", "TOKEN", "CONFIG"]) {
    assert.equal(envVar({ [`INLAY_MCP_${name}`]: "old" }, name), "old");
    assert.equal(envVar({ [`INTARSIA_MCP_${name}`]: "new" }, name), "new");
    assert.equal(envVar({ [`INLAY_MCP_${name}`]: "old", [`INTARSIA_MCP_${name}`]: "new" }, name), "new");
    assert.equal(envVar({}, name), undefined);
  }
  const token = "a".repeat(20);
  const oldOnly = readOptions([], { INLAY_MCP_APP: "https://old.example/", INLAY_MCP_PORT: "8001", INLAY_MCP_OUT: "o-old", INLAY_MCP_TOKEN: token });
  assert.deepEqual([oldOnly.app, oldOnly.port, oldOnly.token], ["https://old.example/", 8001, token]);
  assert.ok(oldOnly.out.endsWith("o-old"));
  const both = readOptions([], { INLAY_MCP_APP: "https://old.example/", INTARSIA_MCP_APP: "https://new.example/", INLAY_MCP_PORT: "8001", INTARSIA_MCP_PORT: "8002" });
  assert.deepEqual([both.app, both.port], ["https://new.example/", 8002]);
  assert.match(readOptions([], { INTARSIA_MCP_TOKEN: "short" }).error, /INTARSIA_MCP_TOKEN/);
  assert.equal(configDir({ INLAY_MCP_CONFIG: "/old" }), "/old");
  assert.equal(configDir({ INLAY_MCP_CONFIG: "/old", INTARSIA_MCP_CONFIG: "/new" }), "/new");
});

test("the config folder is the new one; the old one's files are taken over once, never changed", () => {
  const root = mkdtempSync(join(tmpdir(), "inlay-mcp-home-"));
  const env = { XDG_CONFIG_HOME: root };
  const fresh = join(root, "intarsia-mcp");
  const old = join(root, "inlay-cam-mcp");

  // Neither: the new folder's name, and nothing is made.
  assert.equal(configDir(env, "linux", root), fresh);
  assert.equal(existsSync(fresh) || existsSync(old), false);

  // Only the old: its files are copied, and it stays as it was.
  mkdirSync(old);
  writeFileSync(join(old, "token"), "old-token-0123456789\n");
  writeFileSync(join(old, "output-folders.json"), "{}");
  assert.equal(configDir(env, "linux", root), fresh);
  assert.equal(readFileSync(join(fresh, "token"), "utf8"), "old-token-0123456789\n");
  assert.equal(readFileSync(join(old, "token"), "utf8"), "old-token-0123456789\n");
  assert.ok(existsSync(join(fresh, "output-folders.json")));
  assert.equal(pairingToken(null, configDir(env, "linux", root)), "old-token-0123456789");

  // Both: the new one wins, and what the old one gains later is not copied.
  writeFileSync(join(fresh, "token"), "new-token-0123456789\n");
  writeFileSync(join(old, "later"), "x");
  assert.equal(configDir(env, "linux", root), fresh);
  assert.equal(readFileSync(join(fresh, "token"), "utf8"), "new-token-0123456789\n");
  assert.equal(existsSync(join(fresh, "later")), false);

  // The other platforms name the same two folders.
  assert.equal(configDir({ APPDATA: root }, "win32", root), join(root, "intarsia-mcp"));
  assert.equal(configDir({}, "darwin", root), join(root, "Library", "Application Support", "intarsia-mcp"));
});

test("the probe is answered at the new path and at the old, and an old copy is recognised", async () => {
  const { port } = await relay();
  const get = async (path) => (await fetch(`http://127.0.0.1:${port}${path}`)).json();
  assert.deepEqual(await get("/intarsia-mcp"), { app: "intarsia-mcp", version: "9.9.9" });
  assert.deepEqual(await get("/inlay-cam-mcp"), { app: "inlay-cam-mcp", version: "9.9.9" });
  assert.deepEqual(await probeRelay(port, GIVE_UP_MS), { app: "intarsia-mcp", version: "9.9.9" });

  // A copy from before the rename answers only the old path.
  const oldCopy = createServer((req, res) => {
    if (req.url === "/inlay-cam-mcp") res.end(JSON.stringify({ app: "inlay-cam-mcp", version: "0.1.0" }));
    else res.writeHead(404).end("{}");
  });
  await new Promise((r) => oldCopy.listen(0, "127.0.0.1", r));
  after(() => oldCopy.close());
  assert.deepEqual(await probeRelay(oldCopy.address().port, GIVE_UP_MS), { app: "inlay-cam-mcp", version: "0.1.0" });

  // Another program is not a copy.
  const other = createServer((req, res) => res.end(JSON.stringify({ app: "something" })));
  await new Promise((r) => other.listen(0, "127.0.0.1", r));
  after(() => other.close());
  assert.equal(await probeRelay(other.address().port, GIVE_UP_MS), null);
});

/** A config home with an old folder holding a token; the names in it. */
function oldHome() {
  const root = mkdtempSync(join(tmpdir(), "inlay-mcp-home-"));
  const old = join(root, "inlay-cam-mcp");
  mkdirSync(old);
  writeFileSync(join(old, "token"), "old-token-0123456789\n");
  return { root, old, fresh: join(root, "intarsia-mcp"), env: { XDG_CONFIG_HOME: root } };
}

test("an old path that is a file is not taken over", () => {
  const root = mkdtempSync(join(tmpdir(), "inlay-mcp-home-"));
  writeFileSync(join(root, "inlay-cam-mcp"), "not a folder");
  assert.equal(configDir({ XDG_CONFIG_HOME: root }, "linux", root), join(root, "intarsia-mcp"));
  assert.deepEqual(readdirSync(root), ["inlay-cam-mcp"]);
});

test("a copy that fails leaves no new folder and no temporary one, and the old folder is answered", () => {
  const { root, old, env } = oldHome();
  const fs = {
    cpSync: (from, to) => {
      mkdirSync(to);
      writeFileSync(join(to, "half"), "x");
      throw new Error("disk full");
    },
    renameSync,
    rmSync: (path, options) => rmSync(path, options),
  };
  assert.equal(configDir(env, "linux", root, fs), old);
  assert.deepEqual(readdirSync(root), ["inlay-cam-mcp"]);
  assert.equal(readFileSync(join(old, "token"), "utf8"), "old-token-0123456789\n");
});

test("a new folder that appears between the copy and the rename wins, and the temporary folder is gone", () => {
  const { root, old, fresh, env } = oldHome();
  const fs = {
    cpSync,
    renameSync: (from, to) => {
      // Another copy of the server is faster.
      mkdirSync(to);
      writeFileSync(join(to, "token"), "other-token-0123456789\n");
      return renameSync(from, to);
    },
    rmSync: (path, options) => rmSync(path, options),
  };
  assert.equal(configDir(env, "linux", root, fs), fresh);
  assert.equal(readFileSync(join(fresh, "token"), "utf8"), "other-token-0123456789\n");
  assert.deepEqual(readdirSync(root).sort(), ["inlay-cam-mcp", "intarsia-mcp"]);
  assert.equal(readFileSync(join(old, "token"), "utf8"), "old-token-0123456789\n");
});

test("a new folder that exists, even empty, is used as it is", () => {
  const { root, fresh, env } = oldHome();
  mkdirSync(fresh);
  assert.equal(configDir(env, "linux", root), fresh);
  assert.deepEqual(readdirSync(fresh), []);
});

test("a bad token is reported under the name of the variable that was read", () => {
  assert.match(readOptions([], { INTARSIA_MCP_TOKEN: "short" }).error, /^INTARSIA_MCP_TOKEN must/);
  assert.match(readOptions([], { INLAY_MCP_TOKEN: "short" }).error, /^INLAY_MCP_TOKEN must/);
  assert.match(readOptions([], { INLAY_MCP_TOKEN: "short", INTARSIA_MCP_TOKEN: "short2" }).error, /^INTARSIA_MCP_TOKEN must/);
});

/** A server on `port` standing for what holds it. */
async function holder(handler) {
  for (;;) {
    const server = createServer(handler);
    const port = nextPort++;
    // Taken by another run of these tests: the next one.
    const got = await new Promise((r) => server.once("error", () => r(false)).listen(port, "127.0.0.1", () => r(true)));
    if (!got) continue;
    after(() => server.close());
    return port;
  }
}

test("a port held by an old copy, or by another program, is said so", async () => {
  const oldPort = await holder((req, res) => {
    if (req.url === "/inlay-cam-mcp") res.end(JSON.stringify({ app: "inlay-cam-mcp", version: "0.1.0" }));
    else res.writeHead(500).end("{}");
  });
  const oldLink = new SharedLink({ port: oldPort, token: TOKEN, retryMs: 100 });
  open.push(oldLink);
  await oldLink.start();
  await until(() => /older copy/.test(oldLink.error), "the holder to be known for an older copy");
  assert.equal(oldLink.role, "none");
  assert.match(oldLink.error, /older copy of this server from before the rename/);
  assert.match(oldLink.error, /another --port/);

  const otherPort = await holder((req, res) => res.writeHead(404).end("{}"));
  const otherLink = new SharedLink({ port: otherPort, token: TOKEN, retryMs: 100 });
  open.push(otherLink);
  await otherLink.start();
  assert.equal(otherLink.role, "none");
  assert.match(otherLink.error, /in use by another program/);
  assert.doesNotMatch(otherLink.error, /older copy/);
});

test("a call by a tool's old name is refused at once, naming the new one", async () => {
  const { ask } = await relay();
  const names = (await ask("tools/list")).tools.map((t) => t.name);
  for (const [old, now] of [["inlay_status", "intarsia_status"], ["inlay_open", "intarsia_open"], ["inlay_run", "intarsia_run"]]) {
    assert.equal(names.includes(old), false);
    const answer = await ask("tools/call", { name: old, arguments: { name: "project_get" } });
    assert.equal(answer.isError, true);
    assert.equal(answer.content[0].text, `${old} is now ${now}.`);
  }
  // Any other name still goes to the page.
  assert.doesNotMatch((await ask("tools/call", { name: "inlay_other", arguments: {} })).content[0].text, /is now/);
});
