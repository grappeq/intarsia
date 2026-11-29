// What is given out with the app must say what comes with it under a licence
// of its own. The notice is a text that nothing writes anew when a library's
// version is raised: this holds it to package.json, and the licence texts
// beside it to those the libraries come with.

import { existsSync, readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

// With the line ends of whatever machine this runs on made one: a licence's text is the same text either way.
const read = (path) => readFileSync(new URL(path, import.meta.url), "utf8").replace(/\r\n/g, "\n");
const pkg = JSON.parse(read("../package.json"));
const version = pkg.dependencies["occt-wasm"];
const notices = read("../public/licences/NOTICES.txt");
const flat = notices.replace(/\s+/g, " ");

describe("the notices given out with the app", () => {
  it("name the reader's two files by the version the app is built with", () => {
    expect(version).toMatch(/^\d+\.\d+\.\d+$/);
    expect(notices).toContain(`assets/occt-wasm-${version}.wasm`);
    expect(notices).toContain(`assets/occt-wasm-${version}.js`);
    expect(flat).toContain(`occt-wasm, version ${version}`);
    // No other version is named beside it.
    expect(new Set(notices.match(/occt-wasm-\d+\.\d+\.\d+/g))).toEqual(new Set([`occt-wasm-${version}`]));
  });

  it("say whose the reader is, under which licence, where its text and its source are, and how it is replaced", () => {
    for (const said of [
      "OpenCASCADE Technology",
      "OPEN CASCADE SAS",
      "GNU Lesser General Public License, version 2.1",
      "LGPL-2.1.txt",
      "OCCT_LGPL_EXCEPTION.txt",
      "https://www.npmjs.com/package/occt-wasm",
      "https://github.com/andymai/occt-wasm",
      "https://github.com/Open-Cascade-SAS/OCCT",
      "a build of your own",
      // The compressed files beside the library would otherwise be what a browser gets.
      "Take away the .br and .gz files",
    ]) {
      expect(flat, said).toContain(said);
    }
  });

  it("come with the LGPL's text, whole", () => {
    const text = read("../public/licences/LGPL-2.1.txt");
    expect(text).toContain("GNU LESSER GENERAL PUBLIC LICENSE");
    expect(text).toContain("Version 2.1, February 1999");
    expect(text).toContain("END OF TERMS AND CONDITIONS");
    expect(text.trimEnd().endsWith("That's all there is to it!")).toBe(true);
    expect(text.length).toBeGreaterThan(26000);
  });

  it("name every library the app is built into, each with the licence text it comes with", () => {
    // What package.json says the app is made of, and where each one's notice is.
    const told = {
      "occt-wasm": { named: "occt-wasm" },
      react: { named: "React", text: "MIT-React.txt", from: "../node_modules/react/LICENSE" },
      "react-dom": { named: "React", text: "MIT-React.txt", from: "../node_modules/react-dom/LICENSE" },
      three: { named: "three.js", text: "MIT-three.txt", from: "../node_modules/three/LICENSE" },
      "@fontsource/ibm-plex-sans": { named: "IBM Plex Sans", text: "OFL-IBM-Plex-Sans.txt", from: "../node_modules/@fontsource/ibm-plex-sans/LICENSE" },
    };
    // A library added to the app and not to the notices fails here.
    expect(Object.keys(pkg.dependencies).sort()).toEqual(Object.keys(told).sort());
    for (const [name, { named, text, from }] of Object.entries(told)) {
      expect(flat, name).toContain(named);
      if (!text) continue;
      expect(flat, name).toContain(text);
      const given = read(`../public/licences/${text}`);
      expect(given.length, text).toBeGreaterThan(500);
      // As the library has it, where the library is at hand: its licence raised or its years changed shows here.
      if (existsSync(new URL(from, import.meta.url))) expect(given, `${text} is not what ${name} comes with`).toBe(read(from));
    }
  });
});
