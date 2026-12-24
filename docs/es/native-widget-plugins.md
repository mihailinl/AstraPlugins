> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../en/native-widget-plugins.md) es la referencia autorizada.

# Plugins de widgets nativos

Un plugin de widgets nativos declara `native_widgets = true` en la sección
`[capabilities]` de su `plugin.toml` y lista sus widgets en
`[[native_widgets]]`. A partir de ahí dibuja pequeños widgets vivos — un
temporizador, un contador, un indicador, una portada — en la barra de tareas de
Astra y en la isla. No envía HTML ni píxeles: envía **árboles de los bloques de
construcción de GPUI como datos** — cajas, texto, imágenes, iconos, trazados,
líneas de progreso y relojes, construidos en cada SDK con los propios nombres de
GPUI — y Astra los dibuja con GPUI, el motor que dibuja sus propias tarjetas.

## Lo que hace Astra para que el plugin no tenga que hacerlo

- **Dibujar.** La barra de tareas dibuja el árbol por sí misma, al coste de una
  de sus propias tarjetas. El plugin no abre ninguna ventana, y su widget se
  recorta a su hueco.
- **Ubicación y consentimiento.** Un widget solo aparece donde la persona lo
  puso. Ajustes → Barra de tareas de Astra lo lista como «widget · plugin»
  (`Water · My Widgets`), apagado hasta que la persona lo enciende. Allí solo
  aparece un widget con un formato de barra.
- **Movimiento.** Un `clock` mantiene la hora, un `progress` con un ritmo
  `per_second` avanza por sí solo, `pulse` y `spin` se repiten en bucle, y los
  aspectos `hover` y `active` se aplican bajo el puntero. Las partes móviles se
  detienen mientras la barra de tareas no está a la vista y cuando el sistema
  pide movimiento reducido.
- **Comprobación.** Cada árbol se contrasta con el manifiesto y los límites de
  abajo. Un widget que rompe una regla se rechaza entero y el motivo va al log
  propio del plugin; los demás widgets del plugin siguen mostrándose.
- **Clics.** Solo llega al plugin una acción que los árboles actuales del widget
  ofrecen para ese gesto. `flyout` nunca llega: Astra abre el flyout por sí
  mismo.

Así que el plugin construye un árbol cuando cambian sus datos, y responde a los
clics.

## Crear un plugin de widgets

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` también puede ser `python` o `typescript`. El andamiaje dibuja un
widget, un temporizador de concentración en `bar.m` con un `flyout`, y un clic
lo arranca y lo para. Ejecuta `astra-plugin dev` en el proyecto: carga el plugin
por sideload, imprime cada widget tal como lo nombran los Ajustes y transmite el
log del plugin, donde se explica un árbol rechazado. Enciende el widget en
Ajustes → Barra de tareas de Astra → En la barra; cada recarga lo vuelve a
dibujar allí.

Un Astra anterior a la versión que introduce los widgets nativos no puede leer
un manifiesto así: `[capabilities]` es un conjunto cerrado, y una clave que no
conoce hace que se rechace el manifiesto entero. En cuanto salga esa versión,
pon `min_astra_version` en `[plugin]` a ella.

## El manifiesto

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| Clave | Regla |
|---|---|
| `id` | 1–32 letras minúsculas, dígitos o guiones, único en el plugin; el widget se envía con él |
| `name` | 1–40 caracteres: cómo llaman los Ajustes al widget |
| `formats` | los árboles que dibuja el widget, de la tabla de abajo; al menos uno que no sea `flyout` |

Un plugin lista como mucho 16 widgets. Cada formato es un tamaño:

| Formato | Dónde aparece | Tamaño, píxeles lógicos |
|---|---|---|
| `bar.s` | la barra de tareas | 48 × 48 |
| `bar.m` | la barra de tareas | 120 × 48 |
| `bar.l` | la barra de tareas | 240 × 48 |
| `island.s` | un widget en el Inicio del panel de la isla: 2 × 2 de sus celdas | 124 × 128 |
| `island.m` | lo mismo, 4 × 2 celdas | 256 × 128 |
| `island.l` | lo mismo, 4 × 4 celdas | 256 × 264 |
| `flyout` | una tarjeta abierta por un clic cuya acción es `flyout`: encima del widget en la barra de tareas, a su lado en la isla | 320 de ancho; tan alta como el `h` de su raíz, 80–480 (240 sin él); lo que no cabe se recorta |

La barra de tareas dibuja un árbol de barra por widget: `bar.m` si lo hay, si no
`bar.l`, si no `bar.s`. Un árbol para un formato que el manifiesto no lista para
ese widget hace que se rechace el widget.

## Publicar: el conjunto completo

Cada SDK mantiene un publicador y sirve desde él el stream de larga duración
`NativeWidgetSubscribe` de Astra: el conjunto más reciente de inmediato y luego
otra vez en cada publicación.

| SDK | El publicador | Publicar |
|---|---|---|
| Rust | devuélvelo desde `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` | `publisher.publish([widget])` |
| Python | `self.native_widgets`, en todo `Plugin` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets`, o `nativeWidgets: { publisher, action }` de la forma de objeto | `publisher.publish([widget])` |

**Cada publicación es el conjunto COMPLETO.** Un widget que dejes fuera no
muestra nada hasta que lo vuelvas a enviar. Un widget es su id y un árbol por
formato — `Widget::new("water").bar_s(tree).flyout(tree)` (Python
`Widget("water")`, TypeScript `new Widget("water").barS(tree)`) — más las
imágenes que muestra. Astra lee como mucho unos diez conjuntos por segundo;
publicar más deprisa no hace daño, porque el publicador solo guarda el último.

Nada tiene que reenviarse cada segundo. Un `clock` muestra la hora por sí solo.
Un `progress` con `per_second` avanza desde el momento en que Astra recibió su
árbol: un widget reenviado sin cambios sigue contando, y uno cambiado empieza
desde su nuevo `value`. `pulse` y `spin` se repiten en bucle. Así, un
temporizador de 25 minutos es una publicación al arrancar y otra al parar.

## El vocabulario

Los constructores usan los nombres de GPUI: snake_case en Rust y Python,
camelCase en TypeScript (`items_center` es `itemsCenter`). Los nombres de abajo
son los que lleva el árbol como JSON. Una clave que Astra no conoce hace que se
rechace el árbol, así que una errata se nota enseguida.

### Elementos

| Elemento | Constructor | Qué es |
|---|---|---|
| `div` | `div()` | una caja, y el único elemento con hijos. `flex()` los dispone en fila, `flex_col()` en columna; sin ninguno se apilan. Solo ella acepta `hover`, `active`, `on_click` y `on_wheel` |
| `text` | `text("…")` | hasta 200 caracteres |
| `img` | `img("cover")` | una imagen que lleva el widget, por su nombre. `object_cover()` (por defecto), `object_contain()` u `object_fill()` |
| `icon` | `icon("droplet")` | uno de los iconos de Astra, de 16 px salvo que se le dé tamaño, teñido por `text_color` |
| `canvas` | `canvas()` | trazados en sintaxis de trazado SVG (`M L H V C Q A Z`, absolutos o relativos) en sus propios píxeles, desde su esquina superior izquierda: `fill(d, paint)`, `stroke(d, width, paint)`, `dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | una línea llena hasta un `value` de 0 a 1. `fill(paint)` pinta la parte llena y su propio `bg` la pista; `per_second(rate)` añade `rate` de la línea por segundo (negativo cuenta hacia atrás). Ancho completo y 4 px de alto salvo que se le dé tamaño |
| `clock` | `clock("%H:%M")` | la hora local, en un formato strftime de hasta 32 caracteres |

Todo elemento acepta un estilo. `div`, `text`, `img` e `icon` aceptan
`pulse(ms)`: la opacidad respira una vez cada `ms`. Un `icon` acepta `spin(ms)`:
una vuelta cada `ms`. Ambos van de 200 a 20000.

### Claves de estilo

| Grupo | Claves, como las nombra el árbol | Llamadas del constructor |
|---|---|---|
| Disposición | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| Espaciado | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | los mismos nombres, en píxeles |
| Tamaño | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | los mismos nombres, con una longitud; `size(l)` fija ambos lados; `w_full()`, `h_full()`, `size_full()` |
| Posición | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`, y luego los lados, con una longitud |
| Aspecto | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| Texto | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()` (una línea, cortada con puntos suspensivos), `line_clamp(2)` |

El estilo de texto de una caja vale también para sus hijos: `text_color` en un
`div` colorea el texto que contiene.

### Longitudes

Una longitud es un número de píxeles lógicos (hasta 2000), una parte del padre o
`"auto"`. En los constructores: `w(120)`, `w(relative(0.5))` — enviado como
`"50%"` —, `w(relative(1.0))` o `w_full()` — enviado como `"full"` — y
`w(auto())`, tanto como necesite el contenido. El relleno, los márgenes, `gap`,
`rounded` y `border` son píxeles sin más.

### Colores

Un color es `#rgb`, `#rrggbb`, `#rrggbbaa` o uno de los propios de Astra, que
siguen su tema: `ink`, `ink_muted`, `bg`, `hairline`, `track`, `success`,
`warning`, `danger`, `info`. Donde se acepta un relleno — `bg`, el `fill` de un
progress, un trazado de canvas — también puede ser un degradado recto,
`linear_gradient(angle, from, to)` (TypeScript `linearGradient`), con el ángulo
en grados tal como lo lee CSS: 0 apunta hacia arriba, 90 hacia la derecha.

Un flyout y un widget de la isla se dibujan sobre la propia tarjeta de Astra,
con su tema, y su texto es `ink` salvo que un árbol diga otra cosa, así que los
colores de Astra se leen bien allí. En la barra el widget pinta su propio fondo,
y los colores de Astra son los de la barra.

### Hover, pulsado, claves

`hover(look)` y `active(look)` en un `div` le dan otro aspecto bajo el puntero y
mientras está pulsado: `.hover(|s| s.opacity(0.9))` en Rust,
`.hover(lambda s: s.opacity(0.9))` en Python, `.hover((s) => s.opacity(0.9))`
en TypeScript. `key(name)` nombra un elemento para que siga siendo el mismo
elemento de un árbol al siguiente; es opcional y no cambia nada en cómo lo
dibuja esta versión. Una clave, una acción y un nombre de icono son letras,
dígitos y `_ - . :`, hasta 64 caracteres.

### Iconos

Los nombres, sin `.svg`: `alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`. Un nombre que el conjunto no tiene se dibuja
como un espacio vacío de 16 px.

## Clics y la rueda

| Hook | Requisito | Qué hace |
|---|---|---|
| `NativeWidgetSubscribe` | required | el stream de conjuntos completos; el SDK lo sirve desde tu publicador |
| `NativeWidgetAction` | optional | un clic o un giro de la rueda sobre uno de tus widgets |

`on_click("add")` en un `div` envía `add` al plugin cuando se hace clic en él;
`on_wheel("turn")` envía `turn` con un valor, las muescas que giró la rueda —
positivo hacia arriba, negativo hacia abajo. El hook recibe el id del widget, la
acción y el valor (ninguno en un clic):
`native_widget_action(&self, ctx, action: WidgetAction)` en Rust,
`native_widget_action(self, action)` en Python, `nativeWidgetAction(action)` o
`nativeWidgets.action` de la forma de objeto en TypeScript. Normalmente cambia el
estado del plugin y vuelve a publicar.

**`flyout` es de Astra.** `on_click("flyout")` abre el árbol `flyout` del widget
en una tarjeta encima de él y nunca llega al plugin. Los clics dentro del flyout
llegan al plugin como cualquier otro.

**El clic lo recibe el elemento más interior.** Un `div` con `on_click` dentro
de otro `div` con `on_click` recibe el clic él solo: un botón de reproducir
dentro de una tarjeta que abre el `flyout` solo reproduce. La rueda funciona
igual, y un widget, o una parte de uno, sin `on_wheel` ignora la rueda.

## Imágenes

`img("cover")` nombra una imagen, e `image("cover", bytes)` en el widget la
adjunta. No hay URL: la imagen viaja con el widget, así que una portada que
descarga el plugin se envía como sus bytes. Una imagen es PNG, JPEG o WebP,
reconocida por sus bytes — GIF se rechaza —, de como mucho 512 px por lado y
1 MiB; un widget lleva como mucho 8, juntas como mucho 2 MiB. Un `img` cuyo
nombre no está adjunto hace que se rechace el árbol.

## Límites, y qué pasa al romper uno

| Qué | Límite |
|---|---|
| Un árbol | 300 elementos, 24 niveles de profundidad |
| Los árboles de un widget, tal como se envían | 64 KiB |
| Un texto | 200 caracteres |
| Imágenes | 8 por widget, 1 MiB y 512 px por lado cada una, 2 MiB juntas |
| Un canvas | de 1 a 32 trazados; el `d` de un trazado como mucho 8 KiB y 512 órdenes; un trazo de más de 0 y como mucho 64 px; un patrón de guiones de como mucho 8 longitudes de 0–512 px que sumen 2 px o más, y no más de 4096 guiones a lo largo del trazado |
| Un progress | `value` de 0 a 1, `per_second` de −10 a 10 |
| Longitudes, relleno, `gap`, `rounded`, `border` | como mucho 2000 px |
| `pulse`, `spin` | de 200 a 20000 ms |
| Todos los widgets de un plugin juntos | 4 MiB, árboles e imágenes |
| Conjuntos leídos | unos diez por segundo; gana el último |
| Widgets en el manifiesto | 16 |

Un widget que rompe cualquier regla — un límite, una clave que Astra no conoce,
un formato que el manifiesto no lista, un `progress` de `1.2` — se rechaza entero
y no muestra nada; los demás widgets del plugin no se ven afectados. El motivo
se escribe una vez en el log del plugin, diciendo en qué punto del árbol:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` imprime el log a medida que crece; Complementos → Registros
en Astra también lo muestra.

## Un widget en cada SDK

Un contador de agua, igual en los tres: una gota y la cuenta del día en `bar.s`;
un clic abre el flyout, la rueda cambia la cuenta y el botón del flyout añade un
vaso.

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

Lo que viaja es JSON. El árbol de barra de arriba, con tres vasos, es este (un
SDK puede ordenar las claves o escribir los números de otra manera):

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

## Pruebas

`astra-plugin test` sondea ambos hooks. `NativeWidgetSubscribe` debe enviar su
primer conjunto de inmediato, y cada árbol que contiene debe ser JSON con la
forma `{"v":1,"trees":{…}}`. A `NativeWidgetAction` se le envía un clic para un
widget que ningún manifiesto declara: responderlo, o rechazarlo con
`NOT_FOUND`, `INVALID_ARGUMENT` o `FAILED_PRECONDITION`, pasa; colgarse o fallar
de cualquier otra forma, no. La sonda no comprueba el vocabulario — eso lo hace
Astra —, así que lee el log que imprime `astra-plugin dev`.

Los harness de los SDK leen el conjunto que el plugin publicó por última vez,
después de `on_start`:

| SDK | El conjunto | Una acción |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`, un `PluginNativeWidgets`: `.widgets[i].id` y `.widgets[i].tree_json`, una cadena; o `widget.tree_json()` en el `Widget` del SDK | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`, un `PluginNativeWidgets`: `.widgets[i].id` y `.widgets[i].tree_json`, una cadena (el `Widget` del SDK tiene en cambio un método `tree_json()`) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`: `{ widgets: [{ id, treeJson, … }] }`, con `treeJson` una cadena | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## Errores fáciles de cometer

- **Mantén los valores en rango.** Un `progress` de `1.2`, un `text` de 201
  caracteres o una `opacity` de `2` hacen que se rechace el widget entero, no
  solo ese elemento.
- **Envía el conjunto completo cada vez.** Publicar un widget de dos oculta el
  otro.
- **No reenvíes para animar.** Un `progress` con `per_second` o un `clock` se
  mueven solos; un árbol nuevo cada segundo solo añade trabajo.
- **Nombra los iconos de la lista.** `play` y `pause` no son iconos;
  `media-play` y `media-pause` sí.
- **Recuerda que lo enciende la persona.** Un widget que nunca aparece suele
  estar apagado en Ajustes → Barra de tareas de Astra, no roto.
