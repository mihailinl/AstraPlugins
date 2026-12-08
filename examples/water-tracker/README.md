# Water Tracker

Count today's glasses of water on Astra's taskbar.

## What it does

It puts one widget on the bar, 240 × 48: how many glasses you have had
(*5 of 8 glasses*), a row of eight glasses filled up to that count, and a
**+** button.

- **Click +** to count a glass. It stops at eight.
- **Scroll over the widget** to correct the count: one glass per notch, up
  adds, down takes away, between nought and eight. A touchpad's small scrolls
  add up until they make a notch.
- **At midnight** (by your computer's clock) the count goes back to nought.

**The count is kept in memory only.** Restarting Astra or the plugin starts the
day again from nought: Astra gives a plugin no folder of its own to save it in,
and this example does not invent one.

## What it needs

- **Python 3.10+** on the machine running Astra (`runtimes = ["python"]`), with
  the Astra plugin SDK. Nothing else: standard library only, no network, no
  files, no account.
- An Astra whose taskbar draws plugin widgets (the `native_widgets` capability).
  An older Astra refuses the manifest.

After installing it, turn the widget on in **Settings → Astra taskbar → On the
bar**.

## Capabilities it asks for, and why

| | Value | Why |
|---|---|---|
| `[capabilities]` | `native_widgets` | The counter *is* the widget: the plugin sends its tree, Astra draws it and sends back the clicks and the wheel turns |
| `[permissions]` | none | It calls nothing on Astra |

As with every Astra plugin, it runs as a normal program with your user
account's privileges. The capability above says what Astra will *route to it*;
it is not a sandbox.

## Run the tests

```bash
cd examples/water-tracker
pip install -e ../../astra-plugin-sdk-python pytest
python -m pytest tests -q
```

They drive the widget through the SDK's `Harness` — the first set Astra would
read, then clicks and wheel turns — with a date the test moves by hand.

## Files

- `src/plugin.py` — the whole plugin: the count, the widget's tree, the
  `native_widget_action` hook and the once-a-minute look at the date.
- `tests/test_water_tracker.py` — the widget, its actions, the new day, and
  Astra's limits on a tree.
- `icon.svg` — the store icon, hand-drawn SVG.

MPL-2.0 licensed.
