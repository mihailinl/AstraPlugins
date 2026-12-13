# Focus Timer

A 25-minute focus timer that sits on Astra's taskbar and on the island's Home.

## What it does

It puts one widget on the bar, 120 × 48: a ring with a play or pause sign in
it, the time left as `mm:ss`, and the word *Focus*. On the island's Home it is a
dial with the time left in its middle, in two sizes the person picks there: 2 × 2
cells (124 × 128) or 4 × 2 (256 × 128, with the timer's state and what a click
does next).

- **Click it** to start the timer, and again to pause it. The ring empties as
  the time runs out. At `00:00` it stops; the next click starts a fresh 25
  minutes.
- **Scroll over it while it is paused** to change the time left: a minute per
  notch, up adds, down takes away, from `00:00` to `99:00`. Scrolling while it
  runs does nothing.

The timer lives in the plugin's memory. Restarting Astra or the plugin starts
it again from 25 minutes, paused. It makes no sound and shows no notification
when the time is up.

## What it needs

An Astra whose taskbar draws plugin widgets (the `native_widgets` capability).
An older Astra refuses the manifest. Nothing else: no network, no files, no
account.

After installing it, turn the widget on in **Settings → Astra taskbar → On the
bar**, or put it on the island's Home: right-click Home, **Add**, *Focus timer*.

## Capabilities it asks for, and why

| Capability | What it allows | Why this plugin asks |
|---|---|---|
| `native_widgets` | The plugin sends widget trees that Astra draws on its taskbar, and receives clicks and wheel turns on them | The timer *is* the widget |

It asks for no permissions: it calls nothing on Astra. It does not read your
conversations, does not run code in the Astra window and does not open a socket.

As with every Astra plugin, the binary runs as a normal program with your user
account's privileges. The capability above says what Astra will *route to it*;
it is not a sandbox.

## Build it yourself

```bash
cd examples/focus-timer
cargo build --release
cargo test                    # the timer, the ring's arc and the tree
astra-plugin build            # produces focus-timer-<version>-<target>.astraplugin
```

To develop against a running Astra:

```bash
astra-plugin dev .
```

## Files

- `src/main.rs` — the whole plugin: the timer, the widget's tree, the two hooks
  (`native_widgets` and `native_widget_action`) and the task that sends the
  widget again every second while the timer runs.
- `icon.svg` — the store icon, hand-drawn SVG.

MPL-2.0 licensed.
