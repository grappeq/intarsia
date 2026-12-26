# intarsia-mcp

Lets an AI agent, such as Claude Code, work in [Intarsia](https://grappeq.github.io/intarsia/).
This is a [Model Context Protocol](https://modelcontextprotocol.io) server that the agent
starts on your computer. The Intarsia page open in your browser connects to it on
`127.0.0.1` and runs each call there, in front of you: the project the agent changes is the
one on your screen, saved as your own changes are.

Nothing goes anywhere but your own computer, except what the agent reads, which goes to the
agent's model provider like everything else it reads. The server has no dependencies beyond
Node.js and makes no requests of its own.

## Setting up

You need [Node.js](https://nodejs.org/) 20 or newer, and Chrome, Edge or Firefox.

**1. Add the server to the agent.** For Claude Code:

```bash
claude mcp add --scope user intarsia -- npx -y github:grappeq/intarsia
```

`--scope user` has it in every project; leave it out for this one only. `npx` fetches the
server from GitHub the first time, which takes a moment. To stay on one version, name a
commit: `github:grappeq/intarsia#<commit>`, with the commit's full hash from GitHub.

Any other agent that starts MCP servers over stdio takes the same command: `npx` with the
arguments `-y` and `github:grappeq/intarsia`.

**2. Ask the agent to open Intarsia.** It calls `intarsia_open`, which opens the app in your
default browser with the pairing in its address. The first time:

- the page asks whether an agent may work in it: allow it;
- Chrome, Edge and Firefox ask whether the site may reach apps on this device: allow it,
  that is this server.

The browser keeps the pairing, so this is done once. A chip in the app's top bar says where
the connection stands, and Settings, Agent switches it off.

To pair by hand, when the agent cannot open your browser:

```bash
npx -y github:grappeq/intarsia --pair
```

prints the port, the token and a link. Open the link once in the browser you use Intarsia
in, or enter the port and token under Settings, Agent.

Safari does not let a page from the web reach the computer it runs on. Use Intarsia served
from this computer there (see `--app`).

## Options

The old `INLAY_MCP_…` names of the environment variables are still read.

| Option | Environment | What |
|---|---|---|
| `--app <url>` | `INTARSIA_MCP_APP` | The Intarsia page to open and to let connect. Default: the hosted app. A page on this computer (`localhost`, `127.0.0.1`) may always connect |
| `--port <number>` | `INTARSIA_MCP_PORT` | The port on `127.0.0.1` the page connects to. Default 7391 |
| `--out <folder>` | `INTARSIA_MCP_OUT` | Where exported files are written unless a call names a folder or the open project has a kept one (see Where files go). Default: the folder the agent was started in |
| | `INTARSIA_MCP_TOKEN` | A pairing token of your own, in place of the one kept in the config folder |
| `--pair` | | Print the port, the token and a pairing link, and exit |

Options go after the package in the agent's setting:

```bash
claude mcp add intarsia -- npx -y github:grappeq/intarsia --app https://tools.example/
```

The token is made on the first run and kept in `%APPDATA%\intarsia-mcp` on Windows,
`~/Library/Application Support/intarsia-mcp` on macOS, and `$XDG_CONFIG_HOME/intarsia-mcp`
or `~/.config/intarsia-mcp` elsewhere. A folder left by inlay-cam-mcp is taken over the first time.

## Coming from inlay-cam

The app and this server were called inlay-cam and inlay-cam-mcp before.

- **Add the server again** under its new name, as in step 1, and remove the old one
  (`claude mcp remove inlay-cam`).
- **The tools** `inlay_status`, `inlay_open` and `inlay_run` are now `intarsia_status`,
  `intarsia_open` and `intarsia_run`. Every other tool keeps its name.
- **Rules that allow tools by name**, such as `mcp__inlay-cam__*`, need the new server name.
- **Kept as they were**: the pairing token, the folders files go to, and the old `INLAY_MCP_…`
  variables.

## The tools

The server has four tools of its own:

| Tool | What |
|---|---|
| `intarsia_status` | Whether a page is connected, which commands it has, where files are written now and where that comes from, the open project, and the pairing link |
| `intarsia_open` | Opens the app paired with this server, and waits for it to connect |
| `output_folder_set` | Sets or clears the folder the open project's files go to, without exporting |
| `intarsia_run` | Runs any of the page's commands by name |

Every command of the connected page is a tool beside them. The page says which it has when
it connects, so a newer page brings its new tools without a new server. The server remembers
the list, and offers it at the next start before a page has connected. Before any page ever
has, it offers the list it was shipped with: the page's commands of the same version
(`mcp/src/commands.json`).

| Tool | What |
|---|---|
| `project_get` | The stock, the shapes with their ids and places, the steps and what each still lacks |
| `projects_list`, `project_open`, `project_new`, `project_rename` | The kept projects, and the folders they are filed in |
| `project_move` | Files a kept project in a folder, or in none |
| `project_save`, `project_load` | A project as a file on disk, with its 3D models inside |
| `model_import`, `model_place`, `model_scale`, `model_remove` | A STEP file's part in the stock: brought in, moved, turned, stood on another side, made another size, made to be one body of a file with several, taken away |
| `stock_set` | The stock's size, thickness, material and colour, and how the material is held: on the bed, or as a bar on the 4th axis |
| `machine_get`, `machine_set` | The machine's collet and housing sizes and 4th-axis module sizes; changed only once the user allows it |
| `bar_reach` | How deep a tool reaches along a bar on the 4th axis, and how far to stick it out |
| `check_set` | The smallest difference from a 3D part that the check says, 0.01 to 1 mm |
| `drawing_import` | An SVG or DXF drawing, text or binary, from disk onto the stock; `joinGap` joins wider gaps |
| `shape_add` | A circle, rectangle, ellipse, polygon or outline |
| `shapes_move`, `shapes_rotate`, `shapes_scale`, `shapes_mirror`, `shapes_duplicate`, `shapes_remove` | Shapes, by id |
| `shapes_offset` | New shapes a distance outside or inside shapes, at most 1000 mm, corners round, on the layer the page draws on, which the answer names; the originals stay |
| `history_undo`, `history_redo` | The drawing's undo history |
| `tools_list`, `tool_get` | The user's tools and their cutting rows, to read |
| `tool_log_cut` | What came of a real cut, logged with a cutting row; with `entry`, an entry of the log corrected in place |
| `step_log_run` | A run of one step's files logged with every cutting row that cut in them: running minutes, the numbers, and the project, step and files it came from |
| `tool_row_set` | A cutting row's numbers changed, once the user allows it |
| `materials_list` | The materials with their ramp angles, the user's own or the built-in ones, and which ones the open project cuts |
| `material_ramp_set` | The ramp angles of several materials set, or taken away (a built-in material then has its built-in angle again), once the user allows it |
| `step_settings` | The settings of each type of step, with their defaults and what they mean, and the setup every step has (tabs, ramp angle, whether it goes by material and whether it goes down round a helix, finishing allowance, heights) with its limits, and how a contour's or flat inlay's tabs are set: evenly, kept off edges kept free, or only those placed by hand |
| `defaults_get` | The toolpath defaults a new step starts with, the app's own, and the project's setup with the steps of old files that are cut with it, to read |
| `defaults_set` | The toolpath defaults changed, or put back to the app's own, once the user allows it |
| `project_setup_set` | The project's setup changed: what steps with no setup of their own are cut with |
| `step_add`, `step_update`, `step_move`, `step_remove` | Inlays, operations (among them finishing a 3D part's slopes and curves with a ball end mill) and steps done by hand (glue-up, sawing off, turn over); `task` and `setup` set what a step cuts and how |
| `step_build` | One step's files made and simulated, and a V-carve inlay's fit |
| `timeline_build` | The stock taken through the whole list, and the files as they are run |
| `gcode_export` | The G-code files written to disk |
| `drawing_render`, `stock_render` | Pictures: the drawing with shape ids, and the cut stock from above (`from: "below"` for the underside after a turn over), with `against` the difference from the 3D parts in colour |
| `view_show` | Turns the page to a view, a step or a stage |

What a command does and takes is in its description, which the agent reads; the commands
themselves are in `web/src/agent/commands.ts`.

- **Changes to the drawing** are each one step of the app's undo history.
- **Every change to the project** is checked by the core before it is made, as a project
  file is when it is written. A key a command does not take is refused by name.
- **Cutting numbers are the user's own.** `tool_row_set` changes a row only when the user
  allows it in the page, which shows the change and what the feeds model says of it. A
  number over the machine's top speed is refused. `tool_log_cut` adds to a row's log,
  or corrects an entry of it in place, without asking, as the user would after a cut; it
  never takes an entry out. `step_log_run` adds one entry to each row that ran in a step's
  files, at the numbers the step cut at, without asking either. All three
  check the tool and the list as the tool sheet does, take a dry run (`step_log_run`'s still
  makes the step's files when those shown are out of date), and are saved as the user's own changes are: on a
  server, through the same merge with changes made elsewhere.
- **Ramp angles are the user's own too.** `materials_list` reads the materials' ramp angles;
  `material_ramp_set` sets or takes away several at once, only when the user allows it in
  the page, which names each change. They matter to steps that ramp by material, and files
  made before are out of date where a material the project cuts changed. Materials have
  built-in angles that the library never holds; a project made before them keeps its own
  rule, which `materials_list` says.
- **The toolpath defaults are the user's own as well.** They are kept for every project,
  not in the open one, so `defaults_set` changes them only when the user allows it in the
  page, which names each setting. Only steps added afterwards start with them.
  `defaults_get` reads them without asking. `project_setup_set` changes the project's own
  setup, which only steps of old files fall back on, as any change to the project is made.
- **A file the simulation found problems in** is not written by `gcode_export` unless asked
  for, and is named in its answer.

## Where files go

`gcode_export` and `project_save` write to, in this order:

1. The `folder` of the call, absolute or relative to `--out` (or the folder the agent was
   started in).
2. The folder kept for the open project.
3. `--out`.
4. The folder the agent was started in.

A folder given in a call that saved at least one file is kept for the open project, so the
next call needs none. `intarsia_status` answers `outputFolder` and `outputFolderFrom`
(`project`, `--out` or `start folder`) and the open project's id and name.
`output_folder_set` sets the project's folder (made when the first file is written) or
clears it, with no folder or `null`.

- **Kept here, not in the project.** The folders are in `output-folders.json` in the
  server's config folder, beside the pairing token, as the project's id and an absolute
  folder. The project file goes between computers and people, and one computer's folder is
  wrong on another; the page runs in a browser, which has no folders. A project copied or
  renamed keeps its id and so its folder; a new project has none. At most 300 are kept,
  the ones used longest ago dropped.
- **The server asks the page which project is open** (`projects_list`) for `intarsia_status`
  and `output_folder_set`; an export answers the project's id and name itself. With no page,
  or none that answers, the folder is `--out` or the start folder.
- **A kept folder that cannot be written to** fails the call, with `outputFolderProblem`
  naming it and saying to give another folder or clear it. It is not replaced by another.
- **A page busy with a long build** answers the project lookup late: `intarsia_status` waits
  3 s, then says so in `outputFolderNote` and uses the project last seen, else `--out` or
  the start folder; `output_folder_set` is refused until the build is done.
- **A record that cannot be read** is set aside as `output-folders.json.bad` and a new one
  begun, which the answer says. With several servers on one config folder, a folder may
  have to be given again.
- **Keeping the folder never fails a call.** If it cannot be kept, the files are written
  all the same and the answer says the folder was not remembered.

## Several agents

Any number of copies of the server can share one page. The first to start holds the port;
one that finds the port taken by another intarsia-mcp with the same token sends its calls
through that one, and takes the port over when it stops. Calls from several agents run one
after another in the page.

## How it works

```
agent  <-- MCP over stdin/stdout -->  intarsia-mcp  <-- HTTP on 127.0.0.1 -->  the page
```

The page calls the server, never the other way round: it says hello with the token and its
commands, then asks for the next command to run, a request the server holds until there is
one. A page that stops asking is gone. The server answers only requests whose `Host` is this
computer, and only pages from the hosted app, from this computer, or from `--app`.

To try a change from a clone: `node /path/to/intarsia/mcp/bin/intarsia-mcp.js` in place of
`npx -y github:grappeq/intarsia`, and `npm test` at the repository's root for its tests.
