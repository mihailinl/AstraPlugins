// What ships in ui/ is what something loads: a file nothing names is weight in every download.
// Run: node --test examples/bad-apple/tests/*.test.mjs
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

test("every file in ui/ is loaded by the backend or by a script that is", () => {
  const files = readdirSync(new URL("../ui/", import.meta.url));
  const loaded = new Set();
  // Comments are not loads: a header naming a file is how the player looked used.
  const code = (path) => read(path).replace(/^\s*\/\/.*$/gm, "");
  const follow = (source) => {
    for (const name of files) {
      if (loaded.has(name) || !source.includes(`"${name}"`)) continue;
      loaded.add(name);
      if (name.endsWith(".js")) follow(code(`ui/${name}`));
    }
  };
  follow(code("src/main.rs"));
  assert.deepEqual(files.filter((name) => !loaded.has(name)), []);
});

test("the effect cleans up through the object Astra made, and never replaces it", () => {
  // Astra defines it read-only: assigning throws, and the film went on being drawn unseen.
  const source = read("ui/bad-apple-bg.js");
  assert.match(source, /if \(!window\.__astraPluginCleanup\) window\.__astraPluginCleanup = \{\};/);
  assert.equal(source.match(/__astraPluginCleanup = /g).length, 1);
});
