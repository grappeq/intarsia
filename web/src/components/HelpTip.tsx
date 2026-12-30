// The one way the app shows help on demand: a small "?" beside a label. Its
// card shows while the mark is pointed at or has the focus; a click keeps it
// open until Escape, a click elsewhere or scrolling.

import { useEffect, useId, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { placeCard, type Placed } from "../model/tipPlace";
import { HELP, type HelpEntry, type HelpTopic } from "./help";

/** `picture` is one drawn from what is on the screen, for an entry that has none of its own. */
export function HelpTip({ topic, picture }: { topic: HelpTopic; picture?: ReactNode }) {
  return <Tip entry={picture ? { ...HELP[topic], picture } : HELP[topic]} />;
}

/**
 * A mark with a card of its own, shown the same way. `mark` is what stands
 * in place of the "?", `label` what it is called, `className` its look.
 */
export function Tip({ entry, mark: shown = "?", label, className = "help-mark" }: { entry: HelpEntry; mark?: ReactNode; label?: string; className?: string }) {
  const [open, setOpen] = useState<false | "shown" | "pinned">(false);
  const [place, setPlace] = useState<Placed | null>(null);
  const mark = useRef<HTMLButtonElement>(null);
  const card = useRef<HTMLSpanElement>(null);
  const id = useId();

  // Placed once it is drawn, so that its own size is known (`placeCard`).
  useLayoutEffect(() => {
    if (!open || !mark.current || !card.current) return setPlace(null);
    const at = mark.current.getBoundingClientRect();
    const size = card.current.getBoundingClientRect();
    setPlace(placeCard(at, size, { width: window.innerWidth, height: window.innerHeight }, !!entry.body));
  }, [open, entry.body === undefined]);

  useEffect(() => {
    if (!open) return;
    const close = () => setOpen(false);
    // A card too high for the window scrolls within itself: that neither moves it nor leaves it.
    const within = (e: Event) => e.target instanceof Node && !!card.current?.contains(e.target);
    const scrolled = (e: Event) => {
      if (!within(e)) close();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // A card kept open is what Escape closes, before anything else it would do.
      if (open === "pinned") e.stopPropagation();
      close();
    };
    const outside = (e: PointerEvent) => {
      if (!mark.current?.contains(e.target as Node) && !(entry.body && within(e))) close();
    };
    // The card is placed against the window, so it cannot follow what scrolls under it.
    window.addEventListener("scroll", scrolled, true);
    window.addEventListener("resize", close);
    document.addEventListener("keydown", key, true);
    document.addEventListener("pointerdown", outside);
    return () => {
      window.removeEventListener("scroll", scrolled, true);
      window.removeEventListener("resize", close);
      document.removeEventListener("keydown", key, true);
      document.removeEventListener("pointerdown", outside);
    };
  }, [open, entry.body === undefined]);

  return (
    <>
      <button
        ref={mark}
        type="button"
        className={className}
        aria-label={label ?? `About: ${entry.title}`}
        aria-expanded={open !== false}
        aria-describedby={open ? id : undefined}
        onPointerEnter={(e) => e.pointerType === "mouse" && setOpen((now) => now || "shown")}
        onPointerLeave={() => setOpen((now) => (now === "pinned" ? now : false))}
        onFocus={() => setOpen((now) => now || "shown")}
        onBlur={() => setOpen(false)}
        onClick={(e) => {
          // Inside a label, a click would otherwise go on to the label's field.
          e.preventDefault();
          setOpen((now) => (now === "pinned" ? false : "pinned"));
        }}
      >
        {shown}
      </button>
      {open && (
        <span
          ref={card}
          id={id}
          role="tooltip"
          // A press on a card that can be scrolled leaves the focus on the mark: losing it would close the card.
          onMouseDown={entry.body ? (e) => e.preventDefault() : undefined}
          className={entry.body ? "help-card card-tip" : `help-card${entry.picture ? " with-picture" : ""}${entry.stacked ? " stacked" : ""}`}
          style={place ? place : { left: 0, top: 0, visibility: "hidden" }}
        >
          {entry.picture}
          {entry.body ?? (
            <span>
              <strong>{entry.title}</strong>
              {entry.stacked ? <span>{entry.text}</span> : entry.text}
            </span>
          )}
        </span>
      )}
    </>
  );
}
