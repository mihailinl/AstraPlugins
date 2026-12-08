> **Übersetzung.** Dies ist eine Übersetzung. Bei Abweichungen ist [`docs/en`](../en/native-widget-plugins.md) maßgeblich.

# Native-Widget-Plugins

Ein Native-Widget-Plugin deklariert `native_widgets = true` im Abschnitt
`[capabilities]` seiner `plugin.toml` und listet seine Widgets in
`[[native_widgets]]`. Dann zeichnet es kleine, lebendige Widgets — einen Timer,
einen Zähler, eine Anzeige, ein Cover — auf Astras Taskleiste und in der Insel.
Es schickt weder HTML noch Pixel: Es schickt **Bäume aus GPUIs Bausteinen als
Daten** — Boxen, Text, Bilder, Icons, Pfade, Fortschrittslinien und Uhren, in
jedem SDK mit GPUIs eigenen Namen gebaut —, und Astra zeichnet sie mit GPUI, der
Engine, die auch seine eigenen Karten zeichnet.

## Was Astra übernimmt, damit das Plugin es nicht tun muss

- **Zeichnen.** Die Taskleiste zeichnet den Baum selbst, zu den Kosten einer
  ihrer eigenen Karten. Das Plugin öffnet kein Fenster, und sein Widget wird auf
  seinen Platz zugeschnitten.
- **Platzierung und Einwilligung.** Ein Widget erscheint nur dort, wo die Person
  es hingesetzt hat. Einstellungen → Astra-Taskleiste listet es als
  «Widget · Plugin» (`Water · My Widgets`), ausgeschaltet, bis sie es
  einschaltet. Dort steht nur ein Widget mit einem Leistenformat.
- **Bewegung.** Eine `clock` hält die Uhrzeit aktuell, ein `progress` mit einer
  `per_second`-Rate läuft von selbst weiter, `pulse` und `spin` laufen in
  Schleife, und die Looks `hover` und `active` greifen unter dem Zeiger. Bewegte
  Teile halten an, solange die Taskleiste nicht zu sehen ist und wenn das System
  um reduzierte Bewegung bittet.
- **Prüfen.** Jeder Baum wird gegen das Manifest und die Grenzen unten gehalten.
  Ein Widget, das eine Regel bricht, wird ganz abgelehnt, und der Grund landet
  im eigenen Log des Plugins; seine anderen Widgets erscheinen weiter.
- **Klicks.** Nur eine Aktion, die die aktuellen Bäume des Widgets für diese
  Geste anbieten, erreicht das Plugin. `flyout` nie: Astra öffnet das Flyout
  selbst.

Das Plugin baut also einen Baum, wenn sich seine Daten ändern, und beantwortet
Klicks.

## Ein Widget-Plugin anlegen

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` kann auch `python` oder `typescript` sein. Das Gerüst zeichnet ein
Widget, einen Fokus-Timer auf `bar.m` mit einem `flyout`, und ein Klick startet
und stoppt ihn. Führe im Projekt `astra-plugin dev` aus: Es lädt das Plugin per
Sideload, gibt jedes Widget so aus, wie die Einstellungen es nennen, und streamt
das Log des Plugins, in dem ein abgelehnter Baum erklärt wird. Schalte das Widget
unter Einstellungen → Astra-Taskleiste → In der Leiste ein; jedes Neuladen
zeichnet es dort neu.

Ein Astra, das älter ist als das Release, das native Widgets einführt, kann ein
solches Manifest nicht lesen: `[capabilities]` ist eine geschlossene Menge, und
ein Schlüssel, den es nicht kennt, lässt das ganze Manifest ablehnen. Sobald
dieses Release erschienen ist, setze `min_astra_version` in `[plugin]` darauf.

## Das Manifest

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| Schlüssel | Regel |
|---|---|
| `id` | 1–32 Kleinbuchstaben, Ziffern oder Bindestriche, eindeutig im Plugin; unter ihr wird das Widget gesendet |
| `name` | 1–40 Zeichen: wie die Einstellungen das Widget nennen |
| `formats` | die Bäume, die das Widget zeichnet, aus der Tabelle unten; mindestens einer, der nicht `flyout` ist |

Ein Plugin listet höchstens 16 Widgets. Jedes Format ist eine Größe:

| Format | Wo es erscheint | Größe, logische Pixel |
|---|---|---|
| `bar.s` | die Taskleiste | 48 × 48 |
| `bar.m` | die Taskleiste | 120 × 48 |
| `bar.l` | die Taskleiste | 240 × 48 |
| `island.s` | ein Widget auf der Startseite des Insel-Panels: 2 × 2 ihrer Zellen | 124 × 128 |
| `island.m` | ebenso, 4 × 2 Zellen | 256 × 128 |
| `island.l` | ebenso, 4 × 4 Zellen | 256 × 264 |
| `flyout` | eine Karte, geöffnet durch einen Klick, dessen Aktion `flyout` ist: über dem Widget in der Taskleiste, daneben auf der Insel | 320 breit; so hoch wie das `h` seiner Wurzel, 80–480 (240 ohne); was nicht passt, wird abgeschnitten |

Die Taskleiste zeichnet einen Leistenbaum pro Widget: `bar.m`, wenn es einen
gibt, sonst `bar.l`, sonst `bar.s`. Ein Baum für ein Format, das das Manifest
für dieses Widget nicht listet, lässt das Widget ablehnen.

## Veröffentlichen: die ganze Menge

Jedes SDK hält einen Publisher und bedient daraus Astras langlebigen
`NativeWidgetSubscribe`-Stream: sofort die neueste Menge, danach erneut bei jeder
Veröffentlichung.

| SDK | Der Publisher | Veröffentlichen |
|---|---|---|
| Rust | gib ihn aus `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` zurück | `publisher.publish([widget])` |
| Python | `self.native_widgets`, an jedem `Plugin` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets` oder `nativeWidgets: { publisher, action }` der Objektform | `publisher.publish([widget])` |

**Jede Veröffentlichung ist die GANZE Menge.** Ein Widget, das du weglässt,
zeigt nichts, bis du es wieder sendest. Ein Widget ist seine ID und ein Baum pro
Format — `Widget::new("water").bar_s(tree).flyout(tree)` (Python
`Widget("water")`, TypeScript `new Widget("water").barS(tree)`) — plus die
Bilder, die es zeigt. Astra liest höchstens etwa zehn Mengen pro Sekunde;
schneller zu veröffentlichen schadet nicht, weil der Publisher nur die neueste
behält.

Nichts muss jede Sekunde neu gesendet werden. Eine `clock` zeigt die Uhrzeit von
selbst. Ein `progress` mit `per_second` läuft ab dem Moment weiter, in dem Astra
seinen Baum erhalten hat: Ein unverändert erneut gesendetes Widget zählt weiter,
ein geändertes beginnt bei seinem neuen `value`. `pulse` und `spin` laufen in
Schleife. Ein 25-Minuten-Timer ist also eine Veröffentlichung beim Start und eine
beim Stopp.

## Das Vokabular

Die Builder verwenden GPUIs Namen: snake_case in Rust und Python, camelCase in
TypeScript (`items_center` ist `itemsCenter`). Die Namen unten sind die, die der
Baum als JSON trägt. Ein Schlüssel, den Astra nicht kennt, lässt den Baum
ablehnen, sodass ein Tippfehler sofort auffällt.

### Elemente

| Element | Builder | Was es ist |
|---|---|---|
| `div` | `div()` | eine Box und das einzige Element mit Kindern. `flex()` ordnet sie in einer Zeile an, `flex_col()` in einer Spalte; ohne beides stapeln sie sich. Nur sie nimmt `hover`, `active`, `on_click` und `on_wheel` |
| `text` | `text("…")` | bis zu 200 Zeichen |
| `img` | `img("cover")` | ein Bild, das das Widget mitträgt, über seinen Namen. `object_cover()` (Standard), `object_contain()` oder `object_fill()` |
| `icon` | `icon("droplet")` | eines von Astras Icons, 16 px, wenn nicht anders bemessen, eingefärbt mit `text_color` |
| `canvas` | `canvas()` | Pfade in SVG-Pfadsyntax (`M L H V C Q A Z`, absolut oder relativ) in seinen eigenen Pixeln, ab seiner linken oberen Ecke: `fill(d, paint)`, `stroke(d, width, paint)`, `dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | eine Linie, gefüllt bis zu einem `value` von 0 bis 1. `fill(paint)` färbt den gefüllten Teil und sein eigenes `bg` die Spur; `per_second(rate)` fügt pro Sekunde `rate` der Linie hinzu (negativ zählt herunter). Volle Breite und 4 px hoch, wenn nicht anders bemessen |
| `clock` | `clock("%H:%M")` | die lokale Uhrzeit, in einem strftime-Format von bis zu 32 Zeichen |

Jedes Element nimmt einen Stil. `div`, `text`, `img` und `icon` nehmen
`pulse(ms)`: Die Deckkraft atmet einmal alle `ms`. Ein `icon` nimmt `spin(ms)`:
eine Drehung alle `ms`. Beide gehen von 200 bis 20000.

### Stilschlüssel

| Gruppe | Schlüssel, wie der Baum sie nennt | Builder-Aufrufe |
|---|---|---|
| Layout | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| Abstände | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | dieselben Namen, in Pixeln |
| Größe | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | dieselben Namen, mit einer Länge; `size(l)` setzt beide Seiten; `w_full()`, `h_full()`, `size_full()` |
| Position | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`, dann die Seiten, mit einer Länge |
| Aussehen | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| Text | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()` (eine Zeile, mit Auslassungspunkten gekürzt), `line_clamp(2)` |

Der Textstil einer Box gilt auch für ihre Kinder: `text_color` an einem `div`
färbt den Text darin.

### Längen

Eine Länge ist eine Zahl logischer Pixel (bis 2000), ein Anteil am Elternelement
oder `"auto"`. In den Buildern: `w(120)`, `w(relative(0.5))` — gesendet als
`"50%"` —, `w(relative(1.0))` oder `w_full()` — gesendet als `"full"` — und
`w(auto())`, so viel, wie der Inhalt braucht. Innenabstände, Ränder, `gap`,
`rounded` und `border` sind einfache Pixel.

### Farben

Eine Farbe ist `#rgb`, `#rrggbb`, `#rrggbbaa` oder eine von Astras eigenen, die
seinem Theme folgen: `ink`, `ink_muted`, `bg`, `hairline`, `track`, `success`,
`warning`, `danger`, `info`. Wo eine Füllung genommen wird — `bg`, das `fill`
eines progress, ein Canvas-Pfad —, darf sie auch ein gerader Verlauf sein,
`linear_gradient(angle, from, to)` (TypeScript `linearGradient`), mit dem Winkel
in Grad, wie CSS ihn liest: 0 zeigt nach oben, 90 nach rechts.

Ein Flyout und ein Widget auf der Insel werden auf Astras eigener Karte gezeichnet, in
seinem Theme, und ihr Text ist `ink`, solange ein Baum nichts anderes sagt; die
Farben Astras lesen sich dort also gut. Auf der Leiste malt das Widget seinen
eigenen Hintergrund, und die Farben Astras sind die der Leiste.

### Hover, gedrückt, Keys

`hover(look)` und `active(look)` an einem `div` geben ihm ein anderes Aussehen
unter dem Zeiger und während es gedrückt ist: `.hover(|s| s.opacity(0.9))` in
Rust, `.hover(lambda s: s.opacity(0.9))` in Python,
`.hover((s) => s.opacity(0.9))` in TypeScript. `key(name)` benennt ein Element,
damit es von einem Baum zum nächsten dasselbe Element bleibt; es ist optional und
ändert nichts daran, wie dieses Release es zeichnet. Ein Key, eine Aktion und ein
Icon-Name bestehen aus Buchstaben, Ziffern und `_ - . :`, bis zu 64 Zeichen.

### Icons

Die Namen, ohne `.svg`: `alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`. Ein Name, den die Menge nicht hat, wird als
leerer 16-px-Platz gezeichnet.

## Klicks und das Mausrad

| Hook | Anforderung | Was er tut |
|---|---|---|
| `NativeWidgetSubscribe` | required | der Stream ganzer Mengen; das SDK bedient ihn aus deinem Publisher |
| `NativeWidgetAction` | optional | ein Klick oder eine Mausraddrehung auf einem deiner Widgets |

`on_click("add")` an einem `div` sendet `add` an das Plugin, wenn es angeklickt
wird; `on_wheel("turn")` sendet `turn` mit einem Wert, den Rasten, um die sich
das Rad gedreht hat — positiv nach oben, negativ nach unten. Der Hook bekommt die
ID des Widgets, die Aktion und den Wert (keinen bei einem Klick):
`native_widget_action(&self, ctx, action: WidgetAction)` in Rust,
`native_widget_action(self, action)` in Python, `nativeWidgetAction(action)`
oder `nativeWidgets.action` der Objektform in TypeScript. Meist ändert er den
Zustand des Plugins und veröffentlicht erneut.

**`flyout` gehört Astra.** `on_click("flyout")` öffnet den `flyout`-Baum des
Widgets in einer Karte darüber und erreicht das Plugin nie. Klicks im Flyout
erreichen das Plugin wie alle anderen.

**Den Klick bekommt das innerste Element.** Ein `div` mit `on_click` in einem
anderen `div` mit `on_click` bekommt den Klick allein: Ein Abspielknopf in einer
Karte, die den `flyout` öffnet, spielt nur ab. Mit dem Rad ist es genauso, und ein Widget oder ein Teil davon ohne
`on_wheel` ignoriert das Rad.

## Bilder

`img("cover")` benennt ein Bild, und `image("cover", bytes)` am Widget hängt es
an. Es gibt keine URL: Das Bild reist mit dem Widget, ein Cover, das das Plugin
herunterlädt, wird also als seine Bytes gesendet. Ein Bild ist PNG, JPEG oder
WebP, an seinen Bytes erkannt — GIF wird abgelehnt —, höchstens 512 px pro Seite
und 1 MiB; ein Widget trägt höchstens 8, zusammen höchstens 2 MiB. Ein `img`,
dessen Name nicht angehängt ist, lässt den Baum ablehnen.

## Grenzen und was es kostet, eine zu brechen

| Was | Grenze |
|---|---|
| Ein Baum | 300 Elemente, 24 Ebenen tief |
| Die Bäume eines Widgets, wie gesendet | 64 KiB |
| Ein Text | 200 Zeichen |
| Bilder | 8 pro Widget, je 1 MiB und 512 px pro Seite, 2 MiB zusammen |
| Ein Canvas | 1 bis 32 Pfade; das `d` eines Pfads höchstens 8 KiB und 512 Befehle; ein Strich über 0 und höchstens 64 px breit; ein Strichmuster aus höchstens 8 Längen von 0–512 px, die zusammen 2 px oder mehr ergeben, und nicht mehr als 4096 Striche entlang des Pfads |
| Ein progress | `value` 0 bis 1, `per_second` −10 bis 10 |
| Längen, Innenabstände, `gap`, `rounded`, `border` | höchstens 2000 px |
| `pulse`, `spin` | 200 bis 20000 ms |
| Alle Widgets eines Plugins zusammen | 4 MiB, Bäume und Bilder |
| Gelesene Mengen | etwa zehn pro Sekunde; die neueste gewinnt |
| Widgets im Manifest | 16 |

Ein Widget, das irgendeine Regel bricht — eine Grenze, einen Schlüssel, den Astra
nicht kennt, ein Format, das das Manifest nicht listet, ein `progress` von
`1.2` —, wird ganz abgelehnt und zeigt nichts; die anderen Widgets des Plugins
sind nicht betroffen. Der Grund wird einmal ins Log des Plugins geschrieben, mit
der Stelle im Baum:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` gibt das Log aus, während es wächst; Plugins → Protokolle in
Astra zeigt es auch.

## Ein Widget in jedem SDK

Ein Wasserzähler, in allen dreien gleich: ein Tropfen und die Zahl des Tages auf
`bar.s`; ein Klick öffnet das Flyout, das Mausrad ändert die Zahl, und der Knopf
im Flyout fügt ein Glas hinzu.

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

Was reist, ist JSON. Der Leistenbaum oben sieht mit drei Gläsern so aus (ein SDK
kann die Schlüssel anders ordnen oder die Zahlen anders schreiben):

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

## Testen

`astra-plugin test` prüft beide Hooks. `NativeWidgetSubscribe` muss seine erste
Menge sofort senden, und jeder Baum darin muss JSON der Form
`{"v":1,"trees":{…}}` sein. `NativeWidgetAction` bekommt einen Klick für ein
Widget, das kein Manifest deklariert: Ihn zu beantworten oder mit `NOT_FOUND`,
`INVALID_ARGUMENT` oder `FAILED_PRECONDITION` abzulehnen, besteht; Hängen oder
ein anderes Scheitern nicht. Die Probe prüft das Vokabular nicht — das tut
Astra —, lies also das Log, das `astra-plugin dev` ausgibt.

Die Harnesses der SDKs lesen die Menge, die das Plugin zuletzt veröffentlicht
hat, nach `on_start`:

| SDK | Die Menge | Eine Aktion |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`, ein `PluginNativeWidgets`: `.widgets[i].id` und `.widgets[i].tree_json`, ein String; oder `widget.tree_json()` am `Widget` des SDK | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`, ein `PluginNativeWidgets`: `.widgets[i].id` und `.widgets[i].tree_json`, ein String (das `Widget` des SDK hat stattdessen eine Methode `tree_json()`) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`: `{ widgets: [{ id, treeJson, … }] }`, `treeJson` ein String | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## Typische Fehler

- **Werte im Bereich halten.** Ein `progress` von `1.2`, ein `text` mit 201
  Zeichen oder eine `opacity` von `2` lässt das ganze Widget ablehnen, nicht nur
  dieses Element.
- **Jedes Mal die ganze Menge senden.** Ein Widget von zweien zu
  veröffentlichen, blendet das andere aus.
- **Nicht zum Animieren neu senden.** Ein `progress` mit `per_second` oder eine
  `clock` bewegt sich von selbst; ein neuer Baum jede Sekunde macht nur Arbeit.
- **Icons aus der Liste nehmen.** `play` und `pause` sind keine Icons;
  `media-play` und `media-pause` schon.
- **Daran denken, dass die Person es einschaltet.** Ein Widget, das nie
  erscheint, ist meist unter Einstellungen → Astra-Taskleiste ausgeschaltet,
  nicht kaputt.
