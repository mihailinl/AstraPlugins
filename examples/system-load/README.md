# System Load

Your computer's load on Astra's taskbar: the CPU with a sparkline, and memory.
Click it for a minute of CPU history, memory in gigabytes and the system disk.

## What it does

It puts one widget on the bar, 240 × 48:

- **CPU** — how busy the processor is now, and a sparkline of the last 40
  seconds.
- **RAM** — the share of memory in use, with a bar.

**Click it** and Astra opens a card above it, 320 wide:

- the time, and **CPU, last minute** — the processor's last 60 seconds as a
  larger graph;
- **Memory** — in use and in all, as *13.1 of 32 GB*;
- **Disk** — how full the drive the system runs from is (`C:` on Windows, `/`
  elsewhere).

The numbers come from Node itself, sampled once a second: the CPU from the time
counters every core reports, memory as the system reports it free, the disk
from `statfs`. If Node cannot read the disk (it needs Node 18.15 or newer), the
Disk line is left out rather than guessed. There is no GPU meter: Node cannot
measure one without an extra dependency.

The history starts when the plugin starts; nothing is stored.

## What it needs

- **Node 20+** on the machine running Astra (`runtimes = ["node"]`). No other
  dependency, no network, no files, no account.
- An Astra whose taskbar draws plugin widgets (the `native_widgets` capability).
  An older Astra refuses the manifest.

After installing it, turn the widget on in **Settings → Astra taskbar → On the
bar**.

## Capabilities it asks for, and why

| | Value | Why |
|---|---|---|
| `[capabilities]` | `native_widgets` | The plugin sends the bar's tree and the card's tree; Astra draws both, and opens the card on a click by itself |
| `[permissions]` | none | It calls nothing on Astra. Reading the machine's own load is not a host call |

As with every Astra plugin, it runs as a normal program with your user
account's privileges. The capability above says what Astra will *route to it*;
it is not a sandbox.

## Build it yourself

```bash
cd examples/system-load
bun install
bun run typecheck
bun run test
bun run build          # dist/index.js, what plugin.toml runs
astra-plugin build     # produces system-load-<version>-noarch.astraplugin
```

It needs an `astra-plugin-sdk` that has native widgets. Until that release is
on npm, build against the SDK in this repository: pack it
(`cd astra-plugin-sdk-ts && bun install && bun run build && bun pm pack`) and
point the example at the tarball with an `"overrides"` entry in
`package.json`, as this repository's CI does.

## Files

- `src/plugin.ts` — the whole plugin: the sampler, the two trees, the
  publisher.
- `src/index.ts` — the entrypoint, two lines.
- `test/plugin.test.mjs` — the plugin through the SDK's harness, and the trees
  for a fixed reading: the design, and Astra's limits.
- `icon.svg` — the store icon, hand-drawn SVG.

MPL-2.0 licensed.
