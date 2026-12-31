// Whether "Show first top" is on: the triangle that marks, on a bar on the 4th axis, the side that was up before any turn, in the 3D
// views, one switch for all. On until it is switched off.

import { useSyncExternalStore } from "react";
import { createViewSwitch } from "./viewSwitch";

/** Where the browser keeps the choice. */
export const FIRST_TOP_VIEW_KEY = "inlay.firstTopShown";

export const createFirstTopView = (storage: () => Pick<Storage, "getItem" | "setItem">) => createViewSwitch(FIRST_TOP_VIEW_KEY, true, storage);

/** The one choice there is for the page. */
export const firstTopView = createFirstTopView(() => localStorage);

export const useFirstTopShown = (): boolean => useSyncExternalStore(firstTopView.hear, firstTopView.get, firstTopView.get);
