// What is kept and shared by all projects, and where (the Storage page). The header's
// Tools tab shows the tools; its Settings tab the materials and profiles they
// refer to, the machine, and what a new step starts with: a list of the six
// on the left, the one picked on the right, as the tools are shown.

import { useState, useSyncExternalStore, type ReactNode } from "react";
import { DEFAULT_PORT, STATUS_TEXT, getLink, setPrefs, subscribeLink, validPort, validToken } from "../agent/link";
import type { Machine, Setup } from "../core/types";
import { DEFAULT_SETUP, FEED_MATERIALS, MACHINE_HOLDING, MACHINE_PRESETS, MAX_TOOL_CHANGE_SECONDS, SETUP_LIMITS, allMaterials, fmt, mergeSetup, sameSetup, withMachineChange, type SetupNumberKey } from "../state/model";
import { useApp, useDispatch, type SettingsPage } from "../state/store";
import { AxisSettings, MissingLine } from "./AxisSettings";
import { Num, PageHead } from "./Cells";
import { HELP } from "./help";
import { MaterialsPage } from "./MaterialsView";
import { ProfilesPage } from "./ProfilesView";
import { StoragePage } from "./StorageView";
import { keptText, placeName } from "../storage/places";
import { ToolsArea } from "./ToolsView";

export function SettingsView() {
  const { settingsPage, lists, machine, defaults, home } = useApp();
  const dispatch = useDispatch();
  const agent = useSyncExternalStore(subscribeLink, getLink);
  if (settingsPage === "tools") return <ToolsArea />;

  const materials = allMaterials(lists);
  const unknown = materials.filter((m) => !FEED_MATERIALS.some((f) => f.value === m.value) && !lists.materials?.find((i) => i.key === m.value)?.feedsAs).length;
  const profiles = lists.profiles ?? [];
  const changed = (Object.keys(SETUP_LIMITS) as SetupNumberKey[]).filter((key) => defaults[key] !== DEFAULT_SETUP[key]).length + (defaults.rampByMaterial !== DEFAULT_SETUP.rampByMaterial ? 1 : 0) + (!!defaults.helix !== !!DEFAULT_SETUP.helix ? 1 : 0);
  const pages: { id: SettingsPage; label: string; summary: string }[] = [
    { id: "materials", label: "Materials", summary: `${materials.length} materials${unknown > 0 ? `, ${unknown} without suggestions` : ""}` },
    { id: "profiles", label: "Profiles", summary: profiles.length === 0 ? "none: plain settings only" : profiles.map((p) => p.label).join(", ") },
    { id: "machine", label: "Machine", summary: `${machine.name}, ${fmt(machine.travel[0])} × ${fmt(machine.travel[1])} mm` },
    { id: "defaults", label: "Toolpath defaults", summary: changed === 0 ? "the app's values" : `${changed} of your own` },
    { id: "storage", label: "Storage", summary: home === "server" ? "on this server" : `in ${placeName(home)}` },
    { id: "agent", label: "Agent", summary: STATUS_TEXT[agent.status].toLowerCase() },
  ];
  return (
    <div className="settings-split">
      <nav className="set-nav" aria-label="Settings">
        {pages.map((page) => (
          <button key={page.id} aria-current={settingsPage === page.id ? "page" : undefined} onClick={() => dispatch({ type: "setView", view: "settings", page: page.id })}>
            <b>{page.label}</b>
            <span>{page.summary}</span>
          </button>
        ))}
        <p className="set-nav-foot">
          {keptText(home)}
        </p>
        <p className="set-nav-foot">
          {/* What comes with the app under licences of its own, the reader of STEP files first. Beside the page, wherever it is served from. */}
          <a href="licences/NOTICES.txt" target="_blank" rel="noreferrer">
            Licences
          </a>
        </p>
      </nav>
      <main className="tool-pane">
        <div className="card set-card">{settingsPage === "materials" ? <MaterialsPage /> : settingsPage === "profiles" ? <ProfilesPage /> : settingsPage === "machine" ? <MachinePage /> : settingsPage === "storage" ? <StoragePage /> : settingsPage === "agent" ? <AgentPage /> : <DefaultsPage />}</div>
      </main>
    </div>
  );
}

/** One setting on one line: its name, its field, and what it does. */
function Row(props: { label: string; what: ReactNode; children: ReactNode; own?: ReactNode }) {
  return (
    <tr>
      <th scope="row">{props.label}</th>
      <td className="set-val">{props.children}</td>
      <td className="set-what">
        {props.what}
        {props.own}
      </td>
    </tr>
  );
}

function Rows(props: { title: string; children: ReactNode }) {
  return (
    <section className="block">
      <h3>{props.title}</h3>
      <table className="set-table">
        <tbody>{props.children}</tbody>
      </table>
    </section>
  );
}

/** The link to an AI agent on this computer: whether it is on, and what pairs this browser with the agent's relay. */
function AgentPage() {
  const { prefs, status, detail } = useSyncExternalStore(subscribeLink, getLink);
  const [port, setPort] = useState(String(prefs.port));
  const [token, setToken] = useState(prefs.token);
  const install = "claude mcp add intarsia -- npx -y github:grappeq/intarsia";
  return (
    <>
      <PageHead title="Agent">An AI agent on this computer, such as Claude Code, can work in this app: it reads the project and changes it in front of you.</PageHead>
      <Rows title="Connection">
        <Row label="Local agent connection" what={detail ?? "Reaches this computer only. What the agent reads goes to the agent and its model provider."}>
          <label className="agent-switch">
            <input
              type="checkbox"
              checked={prefs.on}
              onChange={(e) => {
                if (e.target.checked && !prefs.accepted && !confirm("Let an AI agent on this computer read and change what this app holds? What it reads goes to the agent and its model provider.")) return;
                setPrefs({ on: e.target.checked, ...(e.target.checked ? { accepted: true } : {}) });
              }}
            />
            <span className={`agent-state ${status}`}>{STATUS_TEXT[status]}</span>
          </label>
        </Row>
      </Rows>
      <Rows title="Pairing">
        <Row label="Port" what={`Where intarsia-mcp listens on this computer. ${DEFAULT_PORT} unless it was started with another.`}>
          <input
            className="cell-in"
            type="text"
            inputMode="numeric"
            aria-label="Port"
            value={port}
            aria-invalid={!validPort(Number(port))}
            onChange={(e) => {
              setPort(e.target.value);
              if (validPort(Number(e.target.value))) setPrefs({ port: Number(e.target.value) });
            }}
          />
        </Row>
        <Row label="Token" what="Filled in when the agent opens the app. By hand: intarsia-mcp --pair prints it.">
          <input
            className="cell-in"
            type="password"
            autoComplete="off"
            aria-label="Pairing token"
            value={token}
            aria-invalid={token !== "" && !validToken(token)}
            onChange={(e) => {
              setToken(e.target.value);
              if (validToken(e.target.value)) setPrefs({ token: e.target.value });
            }}
          />
        </Row>
      </Rows>
      <Rows title="Set up the agent">
        <Row label="Claude Code" what={<code className="agent-command">{install}</code>}>
          Run once in a terminal
        </Row>
        <Row label="Then" what="It opens this app paired with it, and the connection above switches on.">
          Ask the agent to open Intarsia
        </Row>
      </Rows>
    </>
  );
}

/** The limits of the machine the files are checked against. */
function MachinePage() {
  const { machine } = useApp();
  const dispatch = useDispatch();
  const set = (change: Partial<Machine>) => dispatch({ type: "setMachine", machine: withMachineChange(machine, change) });
  // The name is typed freely, but an empty one is never kept.
  const [name, setName] = useState(machine.name);
  if (name.trim() !== "" && name !== machine.name && document.activeElement?.id !== "machine-name") setName(machine.name);
  const hold = MACHINE_HOLDING;
  const SMALL = 0.001;
  const isPreset = (preset: Machine) => preset.name === machine.name && preset.maxRpm === machine.maxRpm && preset.travel[0] === machine.travel[0] && preset.travel[1] === machine.travel[1];

  return (
    <>
      <PageHead title="Machine">Every file is checked against these limits before you get it. Files are written for the Carvera Community Firmware.</PageHead>
      <Rows title="Which machine">
        <Row
          label="Name"
          what={
            <span className="presets">
              Fill in for
              {MACHINE_PRESETS.map((preset) => (
                <button
                  key={preset.name}
                  type="button"
                  className="chip"
                  aria-pressed={isPreset(preset)}
                  title={`${fmt(preset.travel[0])} × ${fmt(preset.travel[1])} mm, ${preset.maxRpm} rpm`}
                  onClick={() => {
                    set({ name: preset.name, maxRpm: preset.maxRpm, travel: preset.travel });
                    setName(preset.name);
                  }}
                >
                  {preset.name}
                </button>
              ))}
            </span>
          }
        >
          <input
            id="machine-name"
            className="cell-in"
            type="text"
            aria-label="Machine name"
            value={name}
            aria-invalid={name.trim() === ""}
            onChange={(e) => {
              setName(e.target.value);
              if (e.target.value.trim() !== "") set({ name: e.target.value });
            }}
            onBlur={() => setName(machine.name)}
          />
        </Row>
      </Rows>
      <Rows title="Limits">
        <Row label="Travel" what="How far the tool can move. A file whose moves span more is refused.">
          <span className="pair">
            <Num label="Travel in X" unit="mm X" min={1} value={machine.travel[0]} onChange={(v) => v !== undefined && set({ travel: [v, machine.travel[1]] })} />
            <Num label="Travel in Y" unit="mm Y" min={1} value={machine.travel[1]} onChange={(v) => v !== undefined && set({ travel: [machine.travel[0], v] })} />
            <Num label="Travel in Z" unit="mm Z" min={SMALL} max={hold.travelZ.max} value={machine.travelZ ?? hold.travelZ.default} onChange={(v) => v !== undefined && set({ travelZ: v })} />
          </span>
        </Row>
        <Row label="Collet over the bed" what="From the bed up to the collet's underside with Z fully up. Until it is set, files are not checked against the travel in Z.">
          <Num label="Collet over the bed" unit="mm" optional min={SMALL} max={hold.holderAboveBed.max} value={machine.holderAboveBed} onChange={(v) => set({ holderAboveBed: v })} />
        </Row>
        <Row label="Spindle speed" what="Lowest and top. A tool set to turn faster than the top is refused. Suggested cutting settings keep within the two, and run wood and plastics at the top.">
          <span className="pair">
            <Num
              label="Lowest spindle speed"
              unit="to"
              min={1}
              max={machine.maxRpm}
              whole
              value={machine.minRpm}
              onChange={(v) => v !== undefined && set({ minRpm: v })}
            />
            <Num
              label="Top spindle speed"
              unit="rpm"
              min={1}
              whole
              value={machine.maxRpm}
              onChange={(v) => v !== undefined && set({ maxRpm: v, minRpm: Math.min(machine.minRpm, v) })}
            />
          </span>
        </Row>
      </Rows>
      <Rows title="Collet">
        <Row label="Size" what="The collet, which grips the tool. Until its width is set, files do not say how far a bit must stick out. The 4th axis shows the same two sizes." own={<MissingLine missing="holder" />}>
          <span className="pair">
            <Num label="Collet width" unit="mm wide" optional min={SMALL} max={hold.holderDiameter.max} value={machine.holderDiameter} onChange={(v) => set({ holderDiameter: v })} />
            <Num label="Collet height" unit="mm tall" optional min={SMALL} max={hold.holderHeight.max} value={machine.holderHeight} onChange={(v) => set({ holderHeight: v })} />
          </span>
        </Row>
        <Row label="Housing above it" what="Needs the collet's height. Empty: as wide as the collet on the bed; on the 4th axis the two sides typed under 4th axis count first, then half of this, then the Carvera Air's.">
          <Num label="Housing width" unit="mm wide" optional disabled={machine.holderHeight === undefined} min={SMALL} max={hold.spindleDiameter.max} value={machine.spindleDiameter} onChange={(v) => set({ spindleDiameter: v })} />
        </Row>
        <Row label="Grips at least" what="The least of a bit that must be inside the collet. A file that needs a bit to stick out further is refused or flagged.">
          <Num label="Grips at least" unit="mm" optional min={SMALL} max={hold.minGrip.max} value={machine.minGrip} onChange={(v) => set({ minGrip: v })} />
        </Row>
      </Rows>
      <AxisSettings />
      <Rows title="Time estimates">
        <Row label="Rapid speed" what="How fast the tool travels between cuts.">
          <Num label="Rapid speed" unit="mm/min" min={1} value={machine.rapidRate} onChange={(v) => v !== undefined && set({ rapidRate: v })} />
        </Row>
        <Row label="A tool change takes" what="Added to a file's time for each tool it loads. At 0, the time is given without tool changes.">
          <Num
            label="A tool change takes"
            unit="s"
            min={0}
            max={MAX_TOOL_CHANGE_SECONDS}
            value={machine.toolChangeSeconds ?? 0}
            onChange={(v) => v !== undefined && set({ toolChangeSeconds: v })}
          />
        </Row>
      </Rows>
      <Rows title="Tool numbers">
        <Row label="First tool number" what="A file's tools are numbered from here, in the order they are used. With a tool rack, T1 to T6 are loaded by themselves; start at 7 to be asked for each tool by hand.">
          <Num label="First tool number" min={1} max={99} whole value={machine.firstTool} onChange={(v) => v !== undefined && set({ firstTool: v })} />
        </Row>
      </Rows>
    </>
  );
}

const SETUP_ROWS: { title: string; rows: { key: SetupNumberKey; label: string; unit: string; what: string }[] }[] = [
  // What a field is, is said once: here as it is beside the field in an inlay's panel.
  {
    title: "Heights",
    rows: [
      { key: "safeHeight", label: "Travel height", unit: "mm", what: HELP.safeHeight.text },
      { key: "plungeClearance", label: "Plunge from", unit: "mm", what: HELP.plungeClearance.text },
    ],
  },
  {
    title: "Entry and finishing",
    rows: [
      { key: "rampAngle", label: "Ramp angle", unit: "°", what: HELP.rampAngle.text },
      { key: "finishAllowance", label: "Left for a finishing pass", unit: "mm", what: HELP.finishAllowance.text },
    ],
  },
  {
    title: "Tabs",
    rows: [
      { key: "tabWidth", label: "Tab width", unit: "mm", what: "Tabs hold a part to the stock until you cut it free, where an inlay has them switched on." },
      { key: "tabSpacing", label: "Tab spacing", unit: "mm", what: "An outline gets a tab about this often, and at least three where it is long enough." },
      { key: "tabThickness", label: "Tab thickness", unit: "mm", what: "Never more than half the stock." },
    ],
  },
  {
    title: "Cutting parts out",
    rows: [
      { key: "throughCut", label: "Cut past the bottom", unit: "mm", what: HELP.throughCut.text },
      { key: "cutOutBorder", label: "Board around a cut-out plug", unit: "mm", what: HELP.cutOutBorder.text },
      { key: "insertFitExtra", label: "Sharp corners: extra depth", unit: "mm", what: HELP.insertFitExtra.text },
    ],
  },
];

/** The clearances and tabs every new step starts with, inlays and operations alike. */
function DefaultsPage() {
  const { defaults } = useApp();
  const dispatch = useDispatch();
  const set = (change: Partial<Setup>) => dispatch({ type: "setDefaults", defaults: mergeSetup(defaults, change) });
  const own = !sameSetup(defaults, DEFAULT_SETUP);
  const change = (key: SetupNumberKey, v: number) => set({ [key]: v });
  // The plunge can never start above the height the tool travels at: brought down once the travel height is typed, not at each digit of it.
  const settle = () => defaults.plungeClearance > defaults.safeHeight && set({ plungeClearance: defaults.safeHeight });

  return (
    <>
      <PageHead
        title="Toolpath defaults"
        action={
          <button type="button" disabled={!own} onClick={() => dispatch({ type: "setDefaults", defaults: DEFAULT_SETUP })}>
            Back to the app's values
          </button>
        }
      >
        The clearances and tabs every new step starts with, inlays and operations alike. Each step keeps its own, so changing these does not alter steps you have already made.
      </PageHead>
      {SETUP_ROWS.map((group) => (
        <Rows key={group.title} title={group.title}>
          {group.rows.map((row) => (
            <Row
              key={row.key}
              label={row.label}
              what={row.what}
              own={
                defaults[row.key] !== DEFAULT_SETUP[row.key] && (
                  <button type="button" className="link set-own" title="Put the app's value back" onClick={() => change(row.key, DEFAULT_SETUP[row.key])}>
                    Your own. Put back the app's {fmt(DEFAULT_SETUP[row.key])}
                  </button>
                )
              }
            >
              <Num
                label={row.label}
                unit={row.unit}
                min={SETUP_LIMITS[row.key][0]}
                max={row.key === "plungeClearance" ? Math.min(SETUP_LIMITS.plungeClearance[1], defaults.safeHeight) : SETUP_LIMITS[row.key][1]}
                value={defaults[row.key]}
                onChange={(v) => v !== undefined && change(row.key, v)}
                onBlur={row.key === "safeHeight" ? settle : undefined}
              />
            </Row>
          ))}
          {group.title === "Entry and finishing" && (
            <Row label="Ramp angle by material" what={HELP.rampByMaterial.text}>
              <input type="checkbox" aria-label="Ramp angle by material" checked={defaults.rampByMaterial} onChange={(e) => set({ rampByMaterial: e.target.checked })} />
            </Row>
          )}
          {group.title === "Entry and finishing" && (
            <Row label="Helix where there is room" what={HELP.helix.text}>
              <input type="checkbox" aria-label="Helix where there is room" checked={!!defaults.helix} onChange={(e) => set({ helix: e.target.checked })} />
            </Row>
          )}
        </Rows>
      ))}
    </>
  );
}
