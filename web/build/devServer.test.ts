import { describe, expect, it } from "vitest";
import { devServerPort, devServerUrl } from "./devServer";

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

describe("the port the dev server listens on", () => {
  it("is 5173 when PORT is not set or is empty", () => {
    expect(devServerPort({})).toBe(5173);
    expect(devServerPort({ PORT: "" })).toBe(5173);
    expect(devServerPort({ PORT: "  " })).toBe(5173);
  });
  it("is PORT when it is a whole number from 1024 to 65535", () => {
    expect(devServerPort({ PORT: "5199" })).toBe(5199);
    expect(devServerPort({ PORT: "1024" })).toBe(1024);
    expect(devServerPort({ PORT: "65535" })).toBe(65535);
    expect(devServerPort({ PORT: " 5200 " })).toBe(5200);
  });
  it("is 5173 when PORT is not a number, is out of range or is not whole", () => {
    for (const PORT of ["abc", "51x", "1023", "65536", "0", "-5200", "5200.5", "5e3", "0x1400"]) {
      expect(devServerPort({ PORT })).toBe(5173);
    }
  });
});
