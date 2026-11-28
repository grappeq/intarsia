import { Fragment } from "react";
import { EDIT_KEYS, GESTURES, type KeyGroup } from "./editKeys";

const isGesture = (cap: string) => (GESTURES as readonly string[]).includes(cap);

/** What the mouse and the keys do, as key caps and gestures with a few words beside each. */
export function KeysHelp({ groups = EDIT_KEYS, only }: { groups?: KeyGroup[]; only?: string[] }) {
  // In the order asked for: what is being done comes first.
  const shown = only ? only.flatMap((title) => groups.filter((g) => g.title === title)) : groups;
  return (
    <div className="keys-help">
      {shown.map((group) => (
        <section key={group.title}>
          <h4>{group.title}</h4>
          <dl>
            {group.rows.map((row) => (
              <Fragment key={row.what + row.keys.join("|")}>
                <dt>
                  {row.keys.map((together, i) => (
                    <Fragment key={together.join("+")}>
                      {i > 0 && <span className="or">or</span>}
                      {together.map((cap, k) => (
                        <Fragment key={cap}>
                          {k > 0 && <span className="plus">+</span>}
                          {isGesture(cap) ? <span className="gesture">{cap}</span> : <kbd>{cap}</kbd>}
                        </Fragment>
                      ))}
                    </Fragment>
                  ))}
                </dt>
                <dd>{row.what}</dd>
              </Fragment>
            ))}
          </dl>
        </section>
      ))}
    </div>
  );
}
