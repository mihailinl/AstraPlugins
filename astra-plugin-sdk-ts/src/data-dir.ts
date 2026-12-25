// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// Copyright (C) 2026 Minice — https://minice.ai

/**
 * The folder for what a plugin saves: `ctx.dataDir()`.
 *
 * An update replaces the plugin's own folder, which is also its working
 * directory, so a sign-in or a history written there is gone with the next
 * version. Astra names a folder that updates leave alone in
 * `ASTRA_PLUGIN_DATA_DIR`. An Astra that predates it names none, and then the
 * folder is `astra-plugin-data/<plugin id>` among the user's local data:
 *
 * - Windows: `%LOCALAPPDATA%\astra-plugin-data\<id>`
 * - macOS: `~/Library/Application Support/astra-plugin-data/<id>`
 * - Linux: `~/.local/share/astra-plugin-data/<id>` (Astra passes no
 *   `XDG_DATA_HOME` on)
 *
 * What was saved in that place moves over on the first start under an Astra
 * that names a folder. All three SDKs do the same, with the same paths.
 */

import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

/** Environment variable naming the folder Astra keeps for this plugin. */
export const PLUGIN_DATA_DIR_ENV = "ASTRA_PLUGIN_DATA_DIR";

/** The folder, there and ready to be written to. */
export function resolveDataDir(pluginId: string): string {
  const named = process.env[PLUGIN_DATA_DIR_ENV] ?? "";
  const own = ownPlace(pluginId);
  if (!path.isAbsolute(named)) {
    if (own === null) throw new Error(`no folder can be named after the plugin id ${JSON.stringify(pluginId)}`);
    makeDataDir(own);
    return own;
  }
  const given = path.normalize(named);
  makeDataDir(given);
  return own === null || own === given ? given : moveOver(own, given);
}

/**
 * Bring what was saved in `own` to `given`, and say which of the two to use.
 *
 * The whole folder in one rename, so there is never half of it in each. Only
 * into an empty one: files already in `given` are the newer ones. If it cannot
 * be moved (another disk, a file held open on Windows), the plugin goes on with
 * the folder that has its data, and the next start tries again.
 */
function moveOver(own: string, given: string): string {
  if (isEmpty(own) || !isEmpty(given)) return given;
  try {
    fs.rmdirSync(given);
    fs.renameSync(own, given);
    return given;
  } catch {
    makeDataDir(given); // the empty folder goes back: Astra made it
    return own;
  }
}

/** Nothing in it, or not there. */
function isEmpty(folder: string): boolean {
  try {
    return fs.readdirSync(folder).length === 0;
  } catch {
    return true;
  }
}

/** Create `folder` if it is missing, for this user alone. */
export function makeDataDir(folder: string): void {
  if (fs.existsSync(folder)) return;
  fs.mkdirSync(path.dirname(folder), { recursive: true });
  fs.mkdirSync(folder, { recursive: true, mode: 0o700 });
}

function ownPlace(pluginId: string): string | null {
  if (["", ".", ".."].includes(pluginId) || /[/\\:\0]/.test(pluginId)) return null;
  return path.join(localData(), "astra-plugin-data", pluginId);
}

function localData(): string {
  const home = os.homedir();
  if (process.platform === "win32") {
    const named = process.env.LOCALAPPDATA ?? "";
    return path.isAbsolute(named) ? named : path.join(home, "AppData", "Local");
  }
  if (process.platform === "darwin") return path.join(home, "Library", "Application Support");
  return path.join(home, ".local", "share");
}
