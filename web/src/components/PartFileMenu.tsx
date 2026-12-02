// "Its file ▾" in the drawing's toolbar, while one part alone is selected:
// what only a part has, for its STEP file. A new version of the file, its
// shapes written anew, and which of the file's bodies it is.

import { useRef, useState } from "react";
import type { Design, PlacedModel } from "../core/types";
import { bodyCount } from "../model/bodies";
import { partLayer } from "../model/features";
import { ofBody } from "../model/place";
import { fmt } from "../state/model";
import { NOT_READ, partFileGreyed } from "../state/arrangeParts";
import { focusSoon, useDismiss, walkMenu } from "./Layers";
import { usePartFile } from "./partFile";

export function PartFileMenu({ design, model }: { design: Design; model: PlacedModel }) {
  const { parts, margin, isWriting, read, rewrite, replace } = usePartFile(design);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLSpanElement>(null);
  const back = () => focusSoon(() => wrap.current?.querySelector("button"));
  useDismiss(wrap, open, (byKey) => {
    setOpen(false);
    if (byKey) back();
  });
  const done = (act: () => void) => () => {
    setOpen(false);
    back();
    act();
  };
  const part = parts.get(model.fingerprint);
  const bodies = part ? bodyCount(part) : 1;
  const writing = isWriting(model);
  const had = parts.has(model.fingerprint);
  const grey = partFileGreyed({ read: had, writing, hasShapes: !!partLayer(design, model.id) });
  return (
    <span className="tool-menu" ref={wrap}>
      <button type="button" className="tool part-file" aria-haspopup="menu" aria-expanded={open} title={`What only a part has: its STEP file, ${model.name}`} onClick={() => setOpen(!open)}>
        Its file ▾
      </button>
      {open && (
        <div className="menu-items layer-menu part-file-menu" role="menu" aria-label={`The STEP file of ${model.name}`} onKeyDown={walkMenu}>
          <button type="button" role="menuitem" disabled={!!grey.replace} title={grey.replace ?? "Bring a new version of this part's STEP file: its shapes are matched to the old, and steps keep those found again"} onClick={done(() => void replace(model))}>
            New version of the file…
          </button>
          <button
            type="button"
            role="menuitem"
            disabled={!!grey.write}
            title={grey.write ?? `Work out the part's shapes again, open areas ${fmt(margin)} mm into the waste`}
            onClick={done(() => rewrite(model, "shapes"))}
          >
            {grey.writeLabel}
          </button>
          {part && bodies > 1 && (
            <>
              <hr />
              <span className="menu-heading" id={`bodies-${model.id}`}>
                Body
              </span>
              <div className="menu-group" role="group" aria-labelledby={`bodies-${model.id}`}>
                {[undefined, ...Array.from({ length: bodies }, (_, body) => body)].map((body) => (
                  <button
                    key={body ?? "all"}
                    type="button"
                    role="menuitemradio"
                    aria-checked={model.body === body}
                    disabled={!read(model) || model.body === body}
                    title={read(model) || writing ? undefined : NOT_READ}
                    onClick={done(() => rewrite(model, "body", (m) => ofBody(m, body, part)))}
                  >
                    {body === undefined ? `All ${bodies} together` : `${body + 1} of ${bodies}`}
                  </button>
                ))}
              </div>
            </>
          )}
        </div>
      )}
    </span>
  );
}
