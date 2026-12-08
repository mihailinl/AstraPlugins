# Native widget plugins

A native widget plugin declares `native_widgets = true` in the `[capabilities]`
section of its `plugin.toml` and lists its widgets in `[[native_widgets]]`. It
then draws small live widgets — a timer, a counter, a gauge, a cover — on
Astra's taskbar and in the island. It sends no HTML and no pixels: it sends
**trees of GPUI's building blocks as data** — boxes, text, pictures, icons,
paths, progress lines and clocks, built in each SDK with GPUI's own names — and
Astra draws them with GPUI, the engine that draws its own cards.

## What Astra does, so the plugin does not

- **Drawing.** The taskbar draws the tree itself, at the cost of one of its own
  cards. The plugin opens no window, and its widget is clipped to its slot.
- **Placement and consent.** A widget shows only where the person put it.
  Settings → Astra taskbar lists it as «widget · plugin» (`Water · My Widgets`),
  off until they turn it on. Only a widget with a bar format is listed there.
- **Motion.** A `clock` keeps the time, a `progress` with a `per_second` rate
  runs on by itself, `pulse` and `spin` loop, and `hover` and `active` looks
  apply under the pointer. Moving parts stop while the taskbar is out of sight
  and when the system asks for reduced motion.
- **Checking.** Every tree is held against the manifest and the limits below. A
  widget that breaks a rule is refused whole and the reason goes into the
  plugin's own log; the plugin's other widgets still show.
- **Clicks.** Only an action the widget's current trees offer for that gesture
  reaches the plugin. `flyout` never does: Astra opens the flyout itself.

So the plugin builds a tree when its data changes, and answers clicks.

## Start a widget plugin

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` may also be `python` or `typescript`. The scaffold draws one widget, a
focus timer on `bar.m` with a `flyout`, and a click starts and stops it. Run
`astra-plugin dev` in the project: it sideloads the plugin, prints each widget
as Settings names it, and streams the plugin's log, where a refused tree is
explained. Turn the widget on in Settings → Astra taskbar → On the bar; every
reload redraws it there.

An Astra older than the release that adds native widgets cannot read such a
manifest: `[capabilities]` is a closed set, and a key it does not know refuses
the whole manifest. Once that release ships, set `min_astra_version` in
`[plugin]` to it.

## The manifest

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| Key | Rule |
|---|---|
| `id` | 1–32 lowercase letters, digits or hyphens, unique in the plugin; the widget is sent under it |
| `name` | 1–40 characters: what Settings calls the widget |
| `formats` | the trees the widget draws, from the table below; at least one that is not `flyout` |

A plugin lists at most 16 widgets. Each format is a size:

| Format | Where it shows | Size, logical pixels |
|---|---|---|
| `bar.s` | the taskbar | 48 × 48 |
| `bar.m` | the taskbar | 120 × 48 |
| `bar.l` | the taskbar | 240 × 48 |
| `island.s` | a widget on the Home of the island's panel: 2 × 2 of its cells | 124 × 128 |
| `island.m` | the same, 4 × 2 cells | 256 × 128 |
| `island.l` | the same, 4 × 4 cells | 256 × 264 |
| `flyout` | a card opened by a click whose action is `flyout`: above the widget on the taskbar, beside it on the island | 320 wide; its root's `h` high, 80–480 (240 without one); what does not fit is cut off |

The taskbar draws one bar tree per widget: `bar.m` if there is one, else
`bar.l`, else `bar.s`. A tree for a format the manifest does not list for that
widget refuses the widget.

## Publishing: the whole set

Every SDK keeps a publisher and serves Astra's long-lived
`NativeWidgetSubscribe` stream from it: the latest set at once, then again on
every publish.

| SDK | The publisher | Publish |
|---|---|---|
| Rust | return it from `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` | `publisher.publish([widget])` |
| Python | `self.native_widgets`, on every `Plugin` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets`, or the object form's `nativeWidgets: { publisher, action }` | `publisher.publish([widget])` |

**Every publish is the WHOLE set.** A widget you leave out shows nothing until
you send it again. A widget is its id and one tree per format —
`Widget::new("water").bar_s(tree).flyout(tree)` (Python `Widget("water")`,
TypeScript `new Widget("water").barS(tree)`), plus the pictures it shows. Astra
reads at most about ten sets a second; publishing faster is harmless, because
the publisher keeps only the latest.

Nothing has to be re-sent every second. A `clock` shows the time on its own. A
`progress` with `per_second` runs on from when Astra received its tree: a widget
sent again unchanged keeps counting, and a changed one starts from its new
`value`. `pulse` and `spin` loop. So a 25-minute timer is one publish when it
starts and one when it stops.

## The vocabulary

The builders use GPUI's names: snake_case in Rust and Python, camelCase in
TypeScript (`items_center` is `itemsCenter`). The names below are the ones the
tree carries as JSON. A key Astra does not know refuses the tree, so a
misspelling shows up at once.

### Elements

| Element | Builder | What it is |
|---|---|---|
| `div` | `div()` | a box, and the only element with children. `flex()` lays them out in a row, `flex_col()` in a column; without either they stack. It alone takes `hover`, `active`, `on_click` and `on_wheel` |
| `text` | `text("…")` | up to 200 characters |
| `img` | `img("cover")` | a picture the widget carries, by its name. `object_cover()` (the default), `object_contain()` or `object_fill()` |
| `icon` | `icon("droplet")` | one of Astra's icons, 16 px unless sized, tinted by `text_color` |
| `canvas` | `canvas()` | paths in SVG path syntax (`M L H V C Q A Z`, absolute or relative) in its own pixels, from its top-left: `fill(d, paint)`, `stroke(d, width, paint)`, `dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | a line filled to a `value` from 0 to 1. `fill(paint)` paints the filled part and its own `bg` the track; `per_second(rate)` adds `rate` of the line a second (negative counts down). Full width and 4 px high unless sized |
| `clock` | `clock("%H:%M")` | the local time, in a strftime format of up to 32 characters |

Every element takes a style. `div`, `text`, `img` and `icon` take
`pulse(ms)`: the opacity breathes once every `ms`. An `icon` takes `spin(ms)`:
one turn every `ms`. Both run from 200 to 20000.

### Style keys

| Group | Keys, as the tree names them | Builder calls |
|---|---|---|
| Layout | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| Spacing | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | the same names, in pixels |
| Size | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | the same names, with a length; `size(l)` sets both sides; `w_full()`, `h_full()`, `size_full()` |
| Position | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`, then the sides, with a length |
| Look | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| Text | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()` (one line, cut with an ellipsis), `line_clamp(2)` |

A box's text style is its children's too: `text_color` on a `div` colours the
text inside it.

### Lengths

A length is a number of logical pixels (up to 2000), a share of the parent, or
`"auto"`. In the builders: `w(120)`, `w(relative(0.5))` — sent as `"50%"` —
`w(relative(1.0))` or `w_full()` — sent as `"full"` — and `w(auto())`, as much
as the content needs. Padding, margins, `gap`, `rounded` and `border` are plain
pixels.

### Colours

A colour is `#rgb`, `#rrggbb`, `#rrggbbaa`, or one of Astra's own, which follow
its theme: `ink`, `ink_muted`, `bg`, `hairline`, `track`, `success`, `warning`,
`danger`, `info`. Where a fill is taken — `bg`, a progress's `fill`, a canvas
path — it may also be a straight gradient,
`linear_gradient(angle, from, to)` (TypeScript `linearGradient`), with the angle
in degrees as CSS reads it: 0 points up, 90 to the right.

A flyout and a widget on the island are drawn on Astra's own card, in its theme, and
their text is `ink` unless a tree says otherwise, so the tokens read well there.
On the bar the widget paints its own background, and the tokens are the bar's.

### Hover, pressed, keys

`hover(look)` and `active(look)` on a `div` give it another look under the
pointer and while pressed: `.hover(|s| s.opacity(0.9))` in Rust,
`.hover(lambda s: s.opacity(0.9))` in Python, `.hover((s) => s.opacity(0.9))`
in TypeScript. `key(name)` names an element so it stays the same element from
one tree to the next; it is optional and changes nothing in how this release
draws it. A key, an action and an icon name are letters, digits and `_ - . :`,
up to 64 characters.

### Icons

The names, without `.svg`: `alert-triangle`, `app-window`, `bell`, `briefcase`,
`check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`,
`clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`,
`cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`,
`copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`,
`info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`,
`monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`,
`plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`,
`skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`,
`volume-off`, `widgets`, `wind`, `x-circle`, `zap`. A name the set does not
have draws as an empty 16 px space.

## Clicks and the wheel

| Hook | Requirement | What it does |
|---|---|---|
| `NativeWidgetSubscribe` | required | the stream of whole sets; the SDK serves it from your publisher |
| `NativeWidgetAction` | optional | a click or a wheel turn on one of your widgets |

`on_click("add")` on a `div` sends `add` to the plugin when it is clicked;
`on_wheel("turn")` sends `turn` with a value, the notches the wheel turned —
positive up, negative down. The hook gets the widget's id, the action and the
value (none for a click): `native_widget_action(&self, ctx, action:
WidgetAction)` in Rust, `native_widget_action(self, action)` in Python,
`nativeWidgetAction(action)` or the object form's `nativeWidgets.action` in
TypeScript. Usually it changes the plugin's state and publishes again.

**`flyout` is Astra's.** `on_click("flyout")` opens the widget's `flyout` tree
in a card above it and never reaches the plugin. Clicks inside the flyout reach
the plugin like any other.

**The innermost element takes a click.** A `div` with `on_click` inside another
`div` with `on_click` gets the click alone: a play button inside a card that
opens the `flyout` only plays. The wheel works the same way, and a widget, or a
part of one, with no `on_wheel` ignores the wheel.

## Pictures

`img("cover")` names a picture, and `image("cover", bytes)` on the widget
attaches it. There is no URL: the picture travels with the widget, so a cover
the plugin downloads is sent as its bytes. A picture is PNG, JPEG or WebP, read
by its bytes — GIF is refused — at most 512 px a side and 1 MiB; a widget
carries at most 8, together at most 2 MiB. An `img` whose name is not attached
refuses the tree.

## Limits, and what breaking one does

| What | Limit |
|---|---|
| One tree | 300 elements, 24 levels deep |
| One widget's trees, as sent | 64 KiB |
| A text | 200 characters |
| Pictures | 8 a widget, 1 MiB and 512 px a side each, 2 MiB together |
| A canvas | 1 to 32 paths; a path's `d` at most 8 KiB and 512 commands; a stroke more than 0 and at most 64 px; a dash pattern of at most 8 lengths of 0–512 px that add up to 2 px or more, and no more than 4096 dashes along the path |
| A progress | `value` 0 to 1, `per_second` −10 to 10 |
| Lengths, padding, `gap`, `rounded`, `border` | at most 2000 px |
| `pulse`, `spin` | 200 to 20000 ms |
| All of a plugin's widgets together | 4 MiB, trees and pictures |
| Sets read | about ten a second; the latest wins |
| Widgets in the manifest | 16 |

A widget that breaks any rule — a limit, a key Astra does not know, a format the
manifest does not list, a `progress` of `1.2` — is refused whole and shows
nothing; the plugin's other widgets are not affected. The reason is written into
the plugin's log once, saying where in the tree:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` prints the log as it grows; Plugins → Logs in Astra shows it
too.

## A widget in each SDK

One water counter, the same in all three: a drop and the day's count on
`bar.s`; a click opens the flyout, the wheel changes the count, and the
flyout's button adds a glass.

### Rust

<!-- doctest: illustrative reason="the plugin's impl block only; the scaffold from astra-plugin new has the rest" -->
```rust
use std::sync::atomic::{AtomicU32, Ordering};

use astra_plugin_sdk::native_widget::*;
use astra_plugin_sdk::prelude::*;

const GOAL: u32 = 8;

#[derive(Default)]
struct MyWidgets {
    glasses: AtomicU32,
    widgets: NativeWidgetPublisher,
}

#[astra::plugin]
impl MyWidgets {
    #[hook]
    fn native_widgets(&self) -> Option<NativeWidgetPublisher> {
        Some(self.widgets.clone())
    }

    #[hook]
    async fn on_start(&self, _ctx: &PluginContext) -> anyhow::Result<()> {
        self.widgets.publish([self.water()]);
        Ok(())
    }

    #[hook]
    async fn native_widget_action(
        &self,
        _ctx: &PluginContext,
        action: WidgetAction,
    ) -> anyhow::Result<()> {
        let now = self.glasses.load(Ordering::Relaxed);
        let next = match (action.action.as_str(), action.value) {
            ("add", _) => now + 1,
            ("turn", Some(notches)) => (f64::from(now) + notches).clamp(0.0, 99.0) as u32,
            _ => return Ok(()),
        };
        self.glasses.store(next.min(99), Ordering::Relaxed);
        self.widgets.publish([self.water()]);
        Ok(())
    }

    fn water(&self) -> Widget {
        let glasses = self.glasses.load(Ordering::Relaxed);
        let bar = div()
            .size_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(2.0)
            .bg(linear_gradient(180.0, "#38bdf8", "#2563eb"))
            .hover(|s| s.opacity(0.9))
            .on_click("flyout")
            .on_wheel("turn")
            .child(icon("droplet").size(16.0).text_color("#ffffff"))
            .child(text(glasses.to_string()).text_size(12.0).font_weight(600).text_color("#ffffff"));
        let flyout = div()
            .h(180.0)
            .p(16.0)
            .flex_col()
            .gap(12.0)
            .child(text("Water today").text_size(16.0).font_weight(600))
            .child(text(format!("{glasses} of {GOAL} glasses")).text_color("ink_muted"))
            // A value over 1 refuses the tree: keep it in range.
            .child(progress((glasses as f32 / GOAL as f32).min(1.0)).fill("info").h(6.0).rounded_full())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(6.0)
                    .h(32.0)
                    .rounded(8.0)
                    .bg("info")
                    .active(|s| s.opacity(0.8))
                    .on_click("add")
                    .child(icon("plus").size(14.0).text_color("#ffffff"))
                    .child(text("A glass").text_color("#ffffff")),
            );
        Widget::new("water").bar_s(bar).flyout(flyout)
    }
}
```

### Python

<!-- doctest: illustrative reason="shows the publish and action calls; the scaffold from astra-plugin new has the rest" -->
```python
from astra_plugin_sdk import Plugin, Widget, div, icon, linear_gradient, progress, text

GOAL = 8


class MyWidgets(Plugin):
    glasses = 0

    async def on_start(self):
        self.native_widgets.publish([self.water()])

    async def native_widget_action(self, action):
        if action.action == "add":
            self.glasses = min(99, self.glasses + 1)
        elif action.action == "turn" and action.value is not None:
            self.glasses = max(0, min(99, self.glasses + round(action.value)))
        else:
            return
        self.native_widgets.publish([self.water()])

    def water(self):
        bar = (
            div()
            .size_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(2)
            .bg(linear_gradient(180, "#38bdf8", "#2563eb"))
            .hover(lambda s: s.opacity(0.9))
            .on_click("flyout")
            .on_wheel("turn")
            .child(icon("droplet").size(16).text_color("#ffffff"))
            .child(text(str(self.glasses)).text_size(12).font_weight(600).text_color("#ffffff"))
        )
        flyout = (
            div()
            .h(180)
            .p(16)
            .flex_col()
            .gap(12)
            .child(text("Water today").text_size(16).font_weight(600))
            .child(text(f"{self.glasses} of {GOAL} glasses").text_color("ink_muted"))
            # A value over 1 refuses the tree: keep it in range.
            .child(progress(min(self.glasses / GOAL, 1.0)).fill("info").h(6).rounded_full())
            .child(
                div()
                .flex()
                .items_center()
                .justify_center()
                .gap(6)
                .h(32)
                .rounded(8)
                .bg("info")
                .active(lambda s: s.opacity(0.8))
                .on_click("add")
                .child(icon("plus").size(14).text_color("#ffffff"))
                .child(text("A glass").text_color("#ffffff"))
            )
        )
        return Widget("water").bar_s(bar).flyout(flyout)


if __name__ == "__main__":
    MyWidgets().run()
```

### TypeScript

<!-- doctest: illustrative reason="shows the publish and action calls; the scaffold from astra-plugin new has the rest" -->
```typescript
import {
  plugin, NativeWidgetPublisher, Widget, div, icon, linearGradient, progress, text,
} from "astra-plugin-sdk";

const GOAL = 8;
const widgets = new NativeWidgetPublisher();
let glasses = 0;

function water(): Widget {
  const bar = div()
    .sizeFull()
    .flexCol()
    .itemsCenter()
    .justifyCenter()
    .gap(2)
    .bg(linearGradient(180, "#38bdf8", "#2563eb"))
    .hover((s) => s.opacity(0.9))
    .onClick("flyout")
    .onWheel("turn")
    .child(icon("droplet").size(16).textColor("#ffffff"))
    .child(text(String(glasses)).textSize(12).fontWeight(600).textColor("#ffffff"));
  const flyout = div()
    .h(180)
    .p(16)
    .flexCol()
    .gap(12)
    .child(text("Water today").textSize(16).fontWeight(600))
    .child(text(`${glasses} of ${GOAL} glasses`).textColor("ink_muted"))
    // A value over 1 refuses the tree: keep it in range.
    .child(progress(Math.min(glasses / GOAL, 1)).fill("info").h(6).roundedFull())
    .child(
      div()
        .flex()
        .itemsCenter()
        .justifyCenter()
        .gap(6)
        .h(32)
        .rounded(8)
        .bg("info")
        .active((s) => s.opacity(0.8))
        .onClick("add")
        .child(icon("plus").size(14).textColor("#ffffff"))
        .child(text("A glass").textColor("#ffffff")),
    );
  return new Widget("water").barS(bar).flyout(flyout);
}

export const app = plugin({
  nativeWidgets: {
    publisher: widgets,
    action: (action) => {
      if (action.action === "add") glasses = Math.min(99, glasses + 1);
      else if (action.action === "turn" && action.value !== undefined) {
        glasses = Math.max(0, Math.min(99, glasses + Math.round(action.value)));
      } else return;
      widgets.publish([water()]);
    },
  },
  onStart: () => widgets.publish([water()]),
});

if (require.main === module) app.run();
```

What travels is JSON. The bar tree above, with three glasses, is this (an SDK
may order the keys or spell the numbers differently):

<!-- doctest: json -->
```json
{
  "v": 1,
  "trees": {
    "bar.s": {
      "type": "div",
      "style": {
        "w": "full", "h": "full", "direction": "col", "items": "center",
        "justify": "center", "gap": 2,
        "bg": { "angle": 180, "from": "#38bdf8", "to": "#2563eb" }
      },
      "hover": { "opacity": 0.9 },
      "on_click": "flyout",
      "on_wheel": "turn",
      "children": [
        { "type": "icon", "name": "droplet",
          "style": { "w": 16, "h": 16, "text_color": "#ffffff" } },
        { "type": "text", "text": "3",
          "style": { "text_size": 12, "font_weight": 600, "text_color": "#ffffff" } }
      ]
    }
  }
}
```

## Testing

`astra-plugin test` probes both hooks. `NativeWidgetSubscribe` must send its
first set at once, and every tree in it must be JSON of the shape
`{"v":1,"trees":{…}}`. `NativeWidgetAction` is sent a click for a widget no
manifest declares: answering it, or refusing it with `NOT_FOUND`,
`INVALID_ARGUMENT` or `FAILED_PRECONDITION`, passes; hanging or failing any
other way does not. The probe does not check the vocabulary — Astra does, so
read the log `astra-plugin dev` prints.

The SDK harnesses read the set the plugin last published, after `on_start`:

| SDK | The set | An action |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`, a `PluginNativeWidgets`: `.widgets[i].id` and `.widgets[i].tree_json`, a string; or `widget.tree_json()` on the SDK's `Widget` | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`, a `PluginNativeWidgets`: `.widgets[i].id` and `.widgets[i].tree_json`, a string (the SDK's `Widget` has a `tree_json()` method instead) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`: `{ widgets: [{ id, treeJson, … }] }`, `treeJson` a string | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

<!-- doctest: illustrative reason="a test module for the Python example above, which it does not import" -->
```python
import json

from astra_plugin_sdk.testing import Harness


def test_the_wheel_changes_the_count():
    with Harness(MyWidgets()) as h:
        h.native_widget_action("water", "turn", 2)
        h.native_widget_action("water", "add")
        widgets = h.native_widgets().widgets
    tree = json.loads(widgets[0].tree_json)
    assert widgets[0].id == "water"
    assert tree["trees"]["bar.s"]["children"][1]["text"] == "3"
```

## Things that are easy to get wrong

- **Keep values in range.** A `progress` of `1.2`, a `text` of 201 characters or
  an `opacity` of `2` refuses the whole widget, not just that element.
- **Send the whole set every time.** Publishing one widget of two hides the
  other.
- **Do not re-send to animate.** A `progress` with `per_second` or a `clock`
  moves by itself; a new tree every second only adds work.
- **Name icons from the list.** `play` and `pause` are not icons; `media-play`
  and `media-pause` are.
- **Remember the person turns it on.** A widget that never appears is usually
  off in Settings → Astra taskbar, not broken.
