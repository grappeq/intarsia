// What a mode of the drawing's editing is to the screens that show it. `index.ts` lists the modes and says how one is added.

import type { ReactNode } from "react";
import type { Design } from "../../core/types";
import type { BodyDrag, HandleDrag, ModeName } from "../../state/editMode";
import type { ToolIconName } from "../icons";
import type { KeyRow } from "../editKeys";
import type { ToPicture } from "./Handle2D";
import type { ModeScene, SceneParts } from "./scene";

/** What the flat drawing gives a mode's handles. */
export interface FlatProps {
  /** How many millimetres of the picture one pixel of the screen shows. */
  pixel: number;
  /** The stock's height, mm: the picture's Y runs down from it. */
  height: number;
  toPicture: ToPicture;
}

/** How the flat drawing shows what a mode is changing, before the change is made. */
export interface Meanwhile {
  /** The `transform` of a shape, or of a part (`shape` -1), that the change moves, turns or stretches; undefined for one it
   * leaves. `of` is the part the shape is of. */
  transform(shape: number, of: number | undefined): string | undefined;
  /** Whether a part's own shapes are left out, what stands for it being drawn. */
  hides(part: number | undefined): boolean;
  /** What is drawn in a part's place, a path of the picture with its class; null for the part drawn as ever. */
  stands(part: number): { d: string; className: string } | null;
}

/** A mode as it is now, to one screen. */
export interface ModeNow {
  /** Why it cannot be turned on, which greys its button and its key; null when it can. */
  why: string | null;
  /** It is waiting for a click that only the 3D view can take, which the drawing then shows. */
  wants3d: boolean;
  /** All the mode draws in 3D depends on, in one line: another line and the view draws again. */
  looks: string;
  /** The toolbar's second row while the mode is on, in place of the place and size. */
  row(withParts: boolean): ReactNode;
  /** The handles in the flat drawing, while the mode is on and the drawing is edited. */
  flat(view: FlatProps): ReactNode;
  /** What the flat drawing shows meanwhile. A hook: the flat drawing calls it on every render, of every mode, on or off. */
  useMeanwhile(): Meanwhile;
  /** Makes the mode's scene in the 3D view, on or off; it reads the mode as the caller last had it. */
  scene(parts: SceneParts): ModeScene;
  /** A drag of what is selected: while the mode is on, a press on it that moves begins this, in the flat drawing and in 3D,
   * in place of the plain move and of the orbit. The kit moves, releases and cancels what it gives, as it does a handle's drag,
   * and calls none of it for a press let go at once, which is a click as ever. It calls `ended` if it ends by itself. Null drags
   * nothing. Left out where such a press is the mode's in no way. */
  drag?(at: BodyDrag, ended: () => void): HandleDrag | null;
  /** The flat drawing keeps the selection's frame while the mode is on; left out, the frame is hidden. */
  keepsFrame?: boolean;
}

export interface Mode {
  name: ModeName;
  /** The letter that turns it on and off, in lower case; left out for a mode that has none. */
  key?: string;
  /** Its name on its button and in the key list. */
  title: string;
  /** What its button's group is called: modes of one group, listed one after another, stand in one. */
  group: string;
  icon: ToolIconName;
  /** Its rows of the key list, shown under `title` while it is on. */
  keys: KeyRow[];
  /** Told when its button turns it on, before anything is drawn for it. */
  chosen?(page: { putToolAway(): void; clearSelection(): void }): void;
  /** What Escape does before the mode ends: true where there was a step of the mode's own to take back. */
  escape?(): boolean;
  /** The drawing has gone over to the 3D view, or back from it. */
  viewed?(solid: boolean): void;
  /** A hook: the mode as it is now. */
  use(design: Design): ModeNow;
}
