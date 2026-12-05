// The form a step's "Log a run…" opens: the step's files with the rows that ran in them, their minutes, and how the run went.
// What it holds and logs is worked out in state/runForm.ts; the tool list is written as step_log_run writes it.

import { useEffect, useId, useRef, useState, useSyncExternalStore } from "react";
import { host } from "../agent/host";
import type { Project, Step } from "../core/types";
import { OUTCOMES, materialLabel, today } from "../state/model";
import { entriesSaid, fileMinutes, formRun, formStays, minutesShown, formSaid, hasField, rowCause, rowId, runSaid, shownMinutes, startForm, type RunForm } from "../state/runForm";
import { RunNotKept, RunRefused, filesMissing, makeStepFiles, refusedSaid, shownFor, stepRun, writeRun, type StepRun } from "../state/stepRun";
import { message, useApp, useDispatch } from "../state/store";
import { tasks } from "../state/tasks";
import { GCODE, isCancelled } from "../state/work";
import { useEscape } from "../util/files";
import { BusyButton } from "./Progress";

/**
 * The menu's "Log a run…": the step's files, those on screen or made first (as the menu's own work, `mine` of `useStepFiles`, under
 * a task of its own while they are made), then the form. A part that cannot be made or whose simulation found problems is said,
 * and no form opens.
 */
export function useLogRun(mine: (work: () => Promise<void>) => Promise<void>) {
  const { notice } = useApp();
  const dispatch = useDispatch();
  const shownNotice = useRef(notice);
  shownNotice.current = notice;
  const logRun = (step: Step) =>
    mine(async () => {
      const bound = host();
      const notLogged = (why: string) => dispatch({ type: "notice", notice: { kind: "error", text: runSaid.notLogged(step.name, why) } });
      if (!bound) return notLogged("The page is not ready.");
      const missing = shownFor(bound.state(), step) ? null : filesMissing(bound.state(), step);
      if (missing) return notLogged(missing);
      let made: StepRun;
      try {
        const make = () => tasks.run({ key: GCODE, label: `Making the files of "${step.name}"`, cover: true, heavy: true, view: "design" }, () => makeStepFiles(bound, step, "user"));
        made = await stepRun(bound, step, make);
      } catch (e) {
        // Called off: nothing is said.
        if (isCancelled(e)) throw e;
        return notLogged(message(e));
      }
      const refused = refusedSaid(made.files);
      if (refused) return notLogged(refused);
      // A run refused before is not said behind the form.
      if (shownNotice.current && runSaid.isRefusal(shownNotice.current)) dispatch({ type: "notice", notice: null });
      open({ run: made, project: bound.state().project });
    });
  return { logRun };
}

// The run whose form is open, with the project as it was then. Kept outside the panel, which the step opened to make its files
// replaces.
let opened: { run: StepRun; project: Project } | null = null;
const listeners = new Set<() => void>();
const open = (next: typeof opened) => {
  opened = next;
  for (const listener of [...listeners]) listener();
};
const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => void listeners.delete(listener);
};

/** The form of the run asked for from a step's menu, while it is open, over the page. Mounted once, by the app. */
export function LogRunHost() {
  const now = useSyncExternalStore(subscribe, () => opened);
  const { project } = useApp();
  // Another project opened, the step gone or the project changed but for logs: the form was of what was, and closes.
  const stays = now !== null && formStays(now.project, project, now.run.step.id);
  useEffect(() => {
    if (now && !stays) open(null);
  }, [now, stays]);
  if (!now || !stays) return null;
  return <LogRunDialog key={now.run.step.id} run={now.run} onClose={() => open(null)} />;
}

export function LogRunDialog({ run, onClose }: { run: StepRun; onClose: () => void }) {
  const { lists } = useApp();
  const dispatch = useDispatch();
  useEscape(onClose);
  const name = run.step.name;
  const [form, setForm] = useState<RunForm>(() => startForm(today()));
  const [saving, setSaving] = useState(false);
  const set = (change: Partial<RunForm>) => setForm((f) => ({ ...f, ...change }));
  const group = useId();
  const plan = formRun(run.files, form);
  const profileLabel = (key: string) => lists.profiles?.find((p) => p.key === key)?.label ?? key;

  const log = async () => {
    const bound = host();
    if (!plan.ok || !bound || saving) return;
    setSaving(true);
    try {
      const written = await writeRun(bound, plan.logged, formSaid(form, run.out.project.name, name));
      dispatch({ type: "notice", notice: { kind: "info", text: runSaid.logged(name, written.length) } });
    } catch (e) {
      dispatch({ type: "notice", notice: { kind: "error", text: e instanceof RunNotKept ? runSaid.notKept(name) : runSaid.notLogged(name, e instanceof RunRefused ? e.message : message(e)) } });
    }
    onClose();
  };

  // Closed by a press on the backdrop that began there: not by one in a field dragged out onto it.
  const pressed = useRef(false);
  return (
    <div className="backdrop" onPointerDown={(e) => (pressed.current = e.target === e.currentTarget)} onClick={(e) => pressed.current && e.target === e.currentTarget && onClose()}>
      <div className="dialog wide log-run" role="dialog" aria-modal="true" aria-label={`Log a run of "${name}"`} onClick={(e) => e.stopPropagation()}>
        <h2>Log a run of "{name}"</h2>
        <div className="log-form">
          {run.files.map((file) => {
            const ticked = !form.off.includes(file.part);
            return (
              <div key={file.part}>
                <label className="check">
                  <input type="checkbox" checked={ticked} onChange={() => set({ off: ticked ? [...form.off, file.part] : form.off.filter((p) => p !== file.part) })} />
                  <span>
                    <code>{file.file}</code> <span className="muted">{minutesShown(fileMinutes(file))} min</span>
                  </span>
                </label>
                {ticked && (
                  <ul className="plain run-rows">
                    {file.rows.map((r) => {
                      const id = rowId(r);
                      const shown = shownMinutes(r, form);
                      const [material, profile] = r.row.split("@");
                      return (
                        <li key={id} className={r.why ? "muted" : undefined}>
                          <span>{r.tool}</span>
                          <span className="tag">{materialLabel(material, lists)}</span>
                          {profile && <span className="tag">{profileLabel(profile)}</span>}
                          {r.changed.length > 0 && <span className="tag warn">step's own numbers</span>}
                          {hasField(r) && shown !== null ? (
                            <span className="num-in">
                              <input
                                className="cell-in"
                                type="text"
                                inputMode="decimal"
                                aria-label={`Minutes of ${r.tool}, ${r.row}, in ${file.file}`}
                                aria-invalid={plan.bad.includes(id)}
                                value={shown}
                                onChange={(e) => set({ typed: { ...form.typed, [id]: e.target.value } })}
                              />
                              <span className="unit">min</span>
                            </span>
                          ) : (
                            <span className="unit">{rowCause(r) ?? "time with the row above"}</span>
                          )}
                        </li>
                      );
                    })}
                  </ul>
                )}
              </div>
            );
          })}
          <div className="row" role="radiogroup" aria-label="How it went">
            <label className="check">
              <input type="radio" name={group} checked={form.outcome === undefined} onChange={() => set({ outcome: undefined })} />
              <span className="muted">only the run</span>
            </label>
            {(Object.keys(OUTCOMES) as (keyof typeof OUTCOMES)[]).map((key) => (
              <label key={key} className="check">
                <input type="radio" name={group} checked={form.outcome === key} onChange={() => set({ outcome: key })} />
                <span className={`mark ${OUTCOMES[key].tone}`}>
                  {OUTCOMES[key].mark} {OUTCOMES[key].text}
                </span>
              </label>
            ))}
          </div>
          <div className="row">
            <label className="field wide grow">
              <span className="field-label">What happened</span>
              <input
                type="text"
                autoFocus
                value={form.text}
                onChange={(e) => set({ text: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void log();
                  }
                }}
              />
            </label>
            <label className="field">
              <span className="field-label">Date</span>
              <input type="date" value={form.date} onChange={(e) => set({ date: e.target.value })} />
            </label>
          </div>
        </div>
        <div className="dialog-foot">
          <span className="muted">{entriesSaid(plan.logged.length)}</span>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
          <BusyButton type="button" className="primary" busy={saving} disabled={!plan.ok} onClick={() => void log()}>
            Log the run
          </BusyButton>
        </div>
      </div>
    </div>
  );
}
