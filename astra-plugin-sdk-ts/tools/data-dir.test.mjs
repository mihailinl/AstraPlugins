// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

/** `ctx.dataDir()`: the folder an update of the plugin leaves alone. */

import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, test } from "node:test";

const require = createRequire(import.meta.url);
const dist = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "dist");
const { Plugin, PLUGIN_DATA_DIR_ENV } = require(path.join(dist, "index.js"));
const { Harness } = require(path.join(dist, "testing", "index.js"));

const VARS = ["HOME", "USERPROFILE", "LOCALAPPDATA", PLUGIN_DATA_DIR_ENV];
const before = Object.fromEntries(VARS.map((name) => [name, process.env[name]]));
let home;

beforeEach(() => {
  home = fs.mkdtempSync(path.join(os.tmpdir(), "astra-data-dir-"));
  process.env.HOME = process.env.USERPROFILE = home;
  process.env.LOCALAPPDATA = path.join(home, "local");
  delete process.env[PLUGIN_DATA_DIR_ENV];
});
afterEach(() => {
  for (const [name, value] of Object.entries(before)) {
    if (value === undefined) delete process.env[name];
    else process.env[name] = value;
  }
  fs.rmSync(home, { recursive: true, force: true });
});

const own = () => {
  const base = { win32: "local", darwin: "Library/Application Support" }[process.platform];
  return path.join(home, base ?? ".local/share", "astra-plugin-data", "my-plugin");
};
/** A plugin as a fresh process starts it. */
const ctx = (pluginId = "my-plugin") => {
  const plugin = new Plugin();
  plugin.pluginId = pluginId; // what `run()` does
  return plugin.ctx();
};
const save = (dir, text) => fs.writeFileSync(path.join(dir, "state.json"), text);
const saved = (dir) => fs.readFileSync(path.join(dir, "state.json"), "utf8");

test("without a named folder it is among the user's data", () => {
  for (const named of [undefined, "", "relative/dir"]) {
    if (named !== undefined) process.env[PLUGIN_DATA_DIR_ENV] = named;
    assert.equal(ctx().dataDir(), own());
    assert.ok(fs.statSync(own()).isDirectory());
  }
  if (process.platform !== "win32") assert.equal(fs.statSync(own()).mode & 0o777, 0o700);
});

test("what was saved before moves to the named folder, once", () => {
  save(ctx().dataDir(), "chats");
  const given = path.join(home, "plugin-data", "files");
  fs.mkdirSync(given, { recursive: true });
  process.env[PLUGIN_DATA_DIR_ENV] = given;
  assert.equal(ctx().dataDir(), given);
  assert.equal(saved(given), "chats");
  assert.ok(!fs.existsSync(own()));
  // The person went back to an older Astra and saved there: the named folder is the one in use.
  fs.mkdirSync(own(), { recursive: true });
  save(own(), "older");
  assert.equal(ctx().dataDir(), given);
  assert.deepEqual([saved(given), saved(own())], ["chats", "older"]);
});

test("what cannot be moved stays in use where it is", (t) => {
  save(ctx().dataDir(), "chats");
  const given = path.join(home, "files");
  process.env[PLUGIN_DATA_DIR_ENV] = given;
  t.mock.method(fs, "renameSync", () => {
    throw Object.assign(new Error("cross-device link"), { code: "EXDEV" });
  });
  assert.equal(ctx().dataDir(), own());
  assert.ok(fs.statSync(given).isDirectory());
  t.mock.restoreAll(); // the next start, when nothing holds it
  assert.equal(ctx().dataDir(), given);
  assert.equal(saved(given), "chats");
});

test("an id never leads out of the folder", () => {
  for (const id of ["", ".", "..", "../x", "a/b", "a\\b", "C:"]) {
    delete process.env[PLUGIN_DATA_DIR_ENV];
    assert.throws(() => ctx(id).dataDir(), /no folder can be named/);
    process.env[PLUGIN_DATA_DIR_ENV] = path.join(home, "files");
    assert.equal(ctx(id).dataDir(), path.join(home, "files"));
  }
});

class Keeper extends Plugin {
  async onStart(context) {
    fs.appendFileSync(path.join(context.dataDir(), "starts"), "x");
  }
}

test("a harness has a data folder of its own", async () => {
  const starts = (dir) => fs.readFileSync(path.join(dir, "starts"), "utf8");
  const one = await Harness.create(new Keeper()).start();
  const two = await Harness.create(new Keeper()).start();
  const [first, second] = [one, two].map((h) => h.plugin.ctx().dataDir());
  assert.deepEqual([starts(first), starts(second)], ["x", "x"]);
  assert.ok(first.startsWith(os.tmpdir()));
  await one.shutdown();
  await two.shutdown();
  assert.ok(!fs.existsSync(first));
  const mine = path.join(home, "mine");
  for (let i = 0; i < 2; i++) {
    const h = await Harness.create(new Keeper()).withDataDir(mine).start();
    await h.shutdown();
  }
  assert.equal(starts(mine), "xx");
});
