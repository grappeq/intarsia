// The row of switches above the stock's 3D view. It never wraps: what does not fit stands under the button "More" at its end
// (switchFit.ts). Which switches there are is switchList.ts.

import { useId, useLayoutEffect, useRef, useState } from "react";
import { useDismiss } from "./Layers";
import { howManyFit, menuLeft } from "./switchFit";
import type { SwitchId, ViewSwitch } from "./switchList";
import "./viewSwitches.css";

/** The paths of each switch's picture, in a box of 16 by 16. */
const PICTURES: Record<SwitchId, React.ReactNode> = {
  stock: <path d="M2 5l6-3 6 3v6l-6 3-6-3zM2 5l6 3 6-3M8 8v6" />,
  path: <path d="M2 3h9a2 2 0 010 5H5a2 2 0 000 5h9" />,
  compare: (
    <>
      <circle cx="6" cy="8" r="4.3" />
      <circle cx="10" cy="8" r="4.3" />
    </>
  ),
  dimensions: <path d="M2 4v8M14 4v8M2 8h12M4.5 6L2 8l2.5 2M11.5 6L14 8l-2.5 2" />,
  clearances: <path d="M2 3h12v10H2zM2 8l5-5M2 13L12 3M7 13l7-7" />,
  part: (
    <>
      <path d="M3 13V6l3-3h7v7l-3 3z" />
      <circle cx="8" cy="8" r="1.8" />
    </>
  ),
  chucks: <path d="M2 3h4v10H2zM6 5h3v2H6zM6 9h3v2H6zM9 8h5" />,
  air: <path d="M2 12L5 4h6l3 8" strokeDasharray="2.5 2.5" />,
  tool: <path d="M5.5 2h5v5h-5zM6.5 7v5L8 14l1.5-2V7M6.5 11l3-2" />,
  firstTop: <path d="M13 3v10L3 8z" />,
};

const Picture = ({ id }: { id: SwitchId }) => (
  <svg viewBox="0 0 16 16" aria-hidden="true">
    {PICTURES[id]}
  </svg>
);

/** One button of the row. `whyId`: where its reason is said, when it has one. */
function Button({ item, whyId }: { item: ViewSwitch; whyId?: string }) {
  const full = item.name !== item.label;
  return (
    <button
      type="button"
      className="view-switch"
      aria-pressed={item.on}
      disabled={item.disabled}
      aria-label={full ? item.name : undefined}
      title={full ? item.name : undefined}
      aria-describedby={item.why ? whyId : undefined}
      onClick={() => item.set(!item.on)}
    >
      <Picture id={item.id} />
      {item.label}
    </button>
  );
}

/** The button "More" and, while `open`, the menu of the switches that did not fit. */
export function MoreSwitches({ rest, open, toggle }: { rest: ViewSwitch[]; open: boolean; toggle: () => void }) {
  return (
    <>
      <button type="button" className="view-switch view-more" aria-expanded={open} onClick={toggle}>
        More {rest.length} ▾
      </button>
      {open && (
        <div className="view-menu" role="group" aria-label="More switches">
          {rest.map((item) => (
            <label key={item.id} className={item.disabled ? "off" : undefined}>
              <input type="checkbox" checked={item.on} disabled={item.disabled} onChange={(e) => item.set(e.target.checked)} />
              <Picture id={item.id} />
              <span>
                {item.name}
                {item.why && <small>{item.why}</small>}
              </span>
            </label>
          ))}
        </div>
      )}
    </>
  );
}

export function ViewSwitches({ items }: { items: ViewSwitch[] }) {
  const row = useRef<HTMLDivElement>(null);
  const ghost = useRef<HTMLDivElement>(null);
  const wrap = useRef<HTMLSpanElement>(null);
  const [fit, setFit] = useState(items.length);
  const [open, setOpen] = useState(false);
  const whyId = useId();
  const shown = items.slice(0, fit);
  const rest = items.slice(fit);
  const unfit = items.find((item) => item.why);
  const offered = items.map((item) => item.id).join(" ");

  useDismiss(wrap, open && rest.length > 0, (byKey) => {
    setOpen(false);
    if (byKey) wrap.current?.querySelector<HTMLElement>(".view-more")?.focus();
  });
  // All fit again: the menu is closed when there is one next.
  if (open && rest.length === 0) setOpen(false);

  // By the widths of a hidden copy of the whole row, so that they are known of the switches not shown too. Again as the view's
  // width changes, and the copy's own, as the fonts come.
  useLayoutEffect(() => {
    const [bar, copy] = [row.current, ghost.current];
    if (!bar || !copy) return;
    const measure = () => {
      const widths = [...copy.children].map((child) => child.getBoundingClientRect().width);
      const more = widths.pop() ?? 0;
      setFit(howManyFit(widths, more, parseFloat(getComputedStyle(copy).columnGap) || 0, bar.clientWidth));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(bar);
    observer.observe(copy);
    return () => observer.disconnect();
  }, [offered]);

  // The menu under its button, within the row, which is within the screen.
  useLayoutEffect(() => {
    const menu = wrap.current?.querySelector<HTMLElement>(".view-menu");
    const button = wrap.current?.querySelector<HTMLElement>(".view-more");
    if (menu && button && row.current) menu.style.left = `${menuLeft(button.offsetLeft + button.offsetWidth, menu.offsetWidth, row.current.clientWidth)}px`;
  });

  return (
    <div className="view-switches">
      <div className="view-row" ref={row} role="group" aria-label="What the 3D view shows">
        {shown.map((item) => (
          <Button key={item.id} item={item} whyId={whyId} />
        ))}
        {rest.length > 0 && (
          <span ref={wrap} className="view-more-wrap">
            <MoreSwitches rest={rest} open={open} toggle={() => setOpen(!open)} />
          </span>
        )}
        <div className="view-ghost" aria-hidden="true">
          <div ref={ghost}>
            {items.map((item) => (
              <button key={item.id} type="button" className="view-switch" aria-pressed={item.on} tabIndex={-1}>
                <Picture id={item.id} />
                {item.label}
              </button>
            ))}
            <button type="button" className="view-switch view-more" tabIndex={-1}>
              More {items.length} ▾
            </button>
          </div>
        </div>
      </div>
      {unfit && (
        <p className="view-why muted" id={whyId}>
          {unfit.name}: {unfit.why}
        </p>
      )}
    </div>
  );
}
