// Whether "Show chucks" is on: what holds a bar on the 4th axis (the chucks, their jaws, the tailstock) and its names, drawn in the
// 3D views, one switch for all. Off until it is switched on.

import { useSyncExternalStore } from "react";
import { createViewSwitch } from "./viewSwitch";

/** Where the browser keeps the choice. */
export const CHUCKS_VIEW_KEY = "inlay.chucksShown";

export const createChucksView = (storage: () => Pick<Storage, "getItem" | "setItem">) => createViewSwitch(CHUCKS_VIEW_KEY, false, storage);

/** The one choice there is for the page. */
export const chucksView = createChucksView(() => localStorage);

export const useChucksShown = (): boolean => useSyncExternalStore(chucksView.hear, chucksView.get, chucksView.get);
