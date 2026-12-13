import { describe, expect, it } from "vitest";
import { devServerUrl } from "./devServer";

describe("the server the dev server passes /api on to", () => {
  it("is INTARSIA_SERVER", () => {
    expect(devServerUrl({ INTARSIA_SERVER: "http://localhost:8000" })).toBe("http://localhost:8000");
  });
  it("is INLAY_SERVER, the old name, when the new is not set or is empty", () => {
    expect(devServerUrl({ INLAY_SERVER: "http://localhost:9000" })).toBe("http://localhost:9000");
    expect(devServerUrl({ INTARSIA_SERVER: "", INLAY_SERVER: "http://localhost:9000" })).toBe("http://localhost:9000");
  });
  it("is the new name when both are set, and none when neither is", () => {
    expect(devServerUrl({ INTARSIA_SERVER: "a", INLAY_SERVER: "b" })).toBe("a");
    expect(devServerUrl({})).toBeUndefined();
  });
});
