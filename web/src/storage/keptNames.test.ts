// The names under which data was kept before the app was renamed. Renaming one loses users' data: change them only with a move of the data.

import { describe, expect, it } from "vitest";
import { KEY } from "../agent/linkKey";
import { DB_NAME as PROJECTS_DB } from "./db";
import { DB_NAME as PLACES_DB } from "./keep";

describe("the names that data kept before the rename is found by", () => {
  it("are as they were", () => {
    expect(PROJECTS_DB).toBe("wooden-inlays");
    expect(PLACES_DB).toBe("wooden-inlays-places");
    expect(KEY).toBe("inlay-cam.agent");
  });
});
