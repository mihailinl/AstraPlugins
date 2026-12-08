# Плагіни нативних віджетів

> Переклад. Джерело істини — [docs/en](../en/native-widget-plugins.md); за розбіжності відповідає англійська версія.

Плагін нативних віджетів оголошує `native_widgets = true` у розділі
`[capabilities]` свого `plugin.toml` і перелічує свої віджети в
`[[native_widgets]]`. Після цього він малює маленькі живі віджети — таймер,
лічильник, індикатор, обкладинку — на панелі завдань Astra та в острові. Він не
надсилає ні HTML, ні пікселів: він надсилає **дерева будівельних блоків GPUI у
вигляді даних** — блоки, текст, зображення, іконки, контури, лінії прогресу та
годинники, зібрані в кожному SDK під власними іменами GPUI, — а Astra малює їх
за допомогою GPUI, того самого рушія, що малює її власні картки.

## Що робить Astra, щоб цього не робив плагін

- **Малювання.** Панель завдань малює дерево сама, за ціною однієї своєї
  картки. Плагін не відкриває вікон, а його віджет обрізається по своєму місцю.
- **Розміщення і згода.** Віджет з'являється лише там, куди його поставила
  людина. Налаштування → Панель завдань Astra показують його як «віджет ·
  плагін» (`Water · My Widgets`), вимкненим, доки людина його не ввімкне. Там
  перелічено лише віджет, що має формат панелі.
- **Рух.** `clock` показує поточний час, `progress` зі швидкістю `per_second`
  іде сам, `pulse` і `spin` повторюються по колу, а вигляди `hover` і `active`
  застосовуються під вказівником. Рухомі частини завмирають, доки панель завдань
  не видно, і коли система просить зменшити рух.
- **Перевірка.** Кожне дерево звіряється з маніфестом і межами нижче. Віджет,
  що порушив правило, відхиляється цілком, а причина пишеться у власний лог
  плагіна; інші віджети плагіна й далі показуються.
- **Кліки.** До плагіна доходить лише дія, яку поточні дерева віджета
  пропонують для цього жесту. `flyout` не доходить ніколи: спливну картку Astra
  відкриває сама.

Тож плагін збирає дерево, коли змінюються його дані, і відповідає на кліки.

## Створіть плагін віджетів

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` може бути також `python` або `typescript`. Заготовка малює один
віджет — таймер фокусу на `bar.m` з `flyout`, — клік запускає і зупиняє його.
Запустіть у проєкті `astra-plugin dev`: він підвантажує плагін в Astra, друкує
кожен віджет так, як його називають налаштування, і транслює лог плагіна, де
пояснюється відхилене дерево. Увімкніть віджет у Налаштування → Панель завдань
Astra → На панелі; кожне перезавантаження перемальовує його там.

Astra, старша за випуск, у якому з'явилися нативні віджети, не може прочитати
такий маніфест: `[capabilities]` — закритий набір, і незнайомий ключ відхиляє
весь маніфест. Коли цей випуск вийде, вкажіть його в `min_astra_version` у
розділі `[plugin]`.

## Маніфест

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| Ключ | Правило |
|---|---|
| `id` | 1–32 малі латинські літери, цифри або дефіси, унікальний у плагіні; під ним віджет і надсилається |
| `name` | 1–40 символів: як налаштування називають віджет |
| `formats` | дерева, які малює віджет, з таблиці нижче; хоча б одне не `flyout` |

Плагін перелічує не більше 16 віджетів. Кожен формат — це розмір:

| Формат | Де показується | Розмір, логічні пікселі |
|---|---|---|
| `bar.s` | панель завдань | 48 × 48 |
| `bar.m` | панель завдань | 120 × 48 |
| `bar.l` | панель завдань | 240 × 48 |
| `island.s` | віджет на головній панелі острова: 2 × 2 її клітинки | 124 × 128 |
| `island.m` | те саме, 4 × 2 клітинки | 256 × 128 |
| `island.l` | те саме, 4 × 4 клітинки | 256 × 264 |
| `flyout` | картка, що відкривається кліком із дією `flyout`: над віджетом на панелі завдань, поруч із ним на острові | ширина 320; висота — `h` його кореня, 80–480 (240 без нього); що не вміщується, обрізається |

Панель завдань малює одне дерево панелі на віджет: `bar.m`, якщо воно є, інакше
`bar.l`, інакше `bar.s`. Дерево для формату, якого маніфест не перелічує для
цього віджета, відхиляє віджет.

## Публікація: весь набір цілком

Кожен SDK тримає видавця й обслуговує з нього довготривалий потік Astra
`NativeWidgetSubscribe`: останній набір одразу, потім знову при кожній
публікації.

| SDK | Видавець | Публікація |
|---|---|---|
| Rust | поверніть його з `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` | `publisher.publish([widget])` |
| Python | `self.native_widgets`, у кожного `Plugin` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets` або `nativeWidgets: { publisher, action }` об'єктної форми | `publisher.publish([widget])` |

**Кожна публікація — це ВЕСЬ набір.** Віджет, який ви не включили, нічого не
показує, доки ви не надішлете його знову. Віджет — це його id і по дереву на
кожен формат — `Widget::new("water").bar_s(tree).flyout(tree)` (у Python
`Widget("water")`, у TypeScript `new Widget("water").barS(tree)`), — плюс
зображення, які він показує. Astra читає не більше приблизно десяти наборів на
секунду; публікувати частіше не шкодить, бо видавець зберігає лише останній.

Нічого не треба перенадсилати щосекунди. `clock` показує час сам. `progress` з
`per_second` іде від моменту, коли Astra отримала його дерево: віджет, надісланий
знову без змін, продовжує відлік, а змінений починає зі свого нового `value`.
`pulse` і `spin` повторюються по колу. Тож 25-хвилинний таймер — це одна
публікація на старті й одна при зупинці.

## Словник

Будівники використовують імена GPUI: snake_case у Rust і Python, camelCase у
TypeScript (`items_center` — це `itemsCenter`). Нижче — імена, які дерево несе в
JSON. Незнайомий Astra ключ відхиляє дерево, тож друкарська помилка видна
одразу.

### Елементи

| Елемент | Будівник | Що це |
|---|---|---|
| `div` | `div()` | блок і єдиний елемент із дітьми. `flex()` розкладає їх у рядок, `flex_col()` — у стовпець; без жодного з них вони йдуть одне під одним. Лише він приймає `hover`, `active`, `on_click` і `on_wheel` |
| `text` | `text("…")` | до 200 символів |
| `img` | `img("cover")` | зображення, яке несе віджет, за його іменем. `object_cover()` (типово), `object_contain()` або `object_fill()` |
| `icon` | `icon("droplet")` | одна з іконок Astra, 16 px, якщо розмір не задано, забарвлена `text_color` |
| `canvas` | `canvas()` | контури в синтаксисі шляхів SVG (`M L H V C Q A Z`, абсолютні або відносні) у власних пікселях, від лівого верхнього кута: `fill(d, paint)`, `stroke(d, width, paint)`, `dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | лінія, заповнена до `value` від 0 до 1. `fill(paint)` фарбує заповнену частину, а власний `bg` — доріжку; `per_second(rate)` додає `rate` лінії за секунду (від'ємне значення рахує вниз). На всю ширину й заввишки 4 px, якщо розмір не задано |
| `clock` | `clock("%H:%M")` | місцевий час у форматі strftime завдовжки до 32 символів |

Кожен елемент приймає стиль. `div`, `text`, `img` і `icon` приймають
`pulse(ms)`: непрозорість «дихає» раз на `ms`. `icon` приймає `spin(ms)`: один
оберт за `ms`. Обидва — від 200 до 20000.

### Ключі стилю

| Група | Ключі, як їх називає дерево | Виклики будівника |
|---|---|---|
| Розкладка | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| Відступи | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | ті самі імена, у пікселях |
| Розмір | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | ті самі імена, з довжиною; `size(l)` задає обидві сторони; `w_full()`, `h_full()`, `size_full()` |
| Положення | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`, потім сторони, з довжиною |
| Вигляд | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| Текст | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()` (один рядок, обрізаний трикрапкою), `line_clamp(2)` |

Текстовий стиль блока діє і на його дітей: `text_color` у `div` фарбує текст
усередині нього.

### Довжини

Довжина — це число логічних пікселів (до 2000), частка батька або `"auto"`. У
будівниках: `w(120)`, `w(relative(0.5))` — надсилається як `"50%"`, —
`w(relative(1.0))` або `w_full()` — надсилається як `"full"`, — і `w(auto())`,
скільки потрібно вмісту. Внутрішні відступи, поля, `gap`, `rounded` і `border` —
просто пікселі.

### Кольори

Колір — це `#rgb`, `#rrggbb`, `#rrggbbaa` або один із власних кольорів Astra, що
слідують її темі: `ink`, `ink_muted`, `bg`, `hairline`, `track`, `success`,
`warning`, `danger`, `info`. Там, де приймається заливка, — `bg`, `fill` у
progress, контур canvas, — це може бути й прямий градієнт
`linear_gradient(angle, from, to)` (у TypeScript `linearGradient`), з кутом у
градусах, як його читає CSS: 0 дивиться вгору, 90 — праворуч.

Спливна картка і віджет на острові малюються на власній картці Astra, в її темі, і
текст у них — `ink`, якщо дерево не каже іншого, тож кольори Astra там добре
читаються. На панелі віджет сам малює свій фон, а кольори Astra — ті самі, що в
панелі.

### Наведення, натискання, ключі

`hover(look)` і `active(look)` у `div` дають йому інший вигляд під вказівником і
поки він натиснутий: `.hover(|s| s.opacity(0.9))` у Rust,
`.hover(lambda s: s.opacity(0.9))` у Python, `.hover((s) => s.opacity(0.9))` у
TypeScript. `key(name)` дає елементу ім'я, щоб від дерева до дерева він
залишався тим самим елементом; це необов'язково й нічого не змінює в тому, як
його малює цей випуск. Ключ, дія та ім'я іконки — це латинські літери, цифри і
`_ - . :`, до 64 символів.

### Іконки

Імена, без `.svg`: `alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`. Ім'я, якого в наборі немає, малюється порожнім
місцем 16 px.

## Кліки і коліщатко

| Хук | Вимога | Що робить |
|---|---|---|
| `NativeWidgetSubscribe` | обов'язковий | потік цілих наборів; SDK обслуговує його з вашого видавця |
| `NativeWidgetAction` | опціональний | клік або поворот коліщатка на одному з ваших віджетів |

`on_click("add")` у `div` надсилає плагіну `add`, коли по ньому клацають;
`on_wheel("turn")` надсилає `turn` зі значенням — на скільки кроків повернулося
коліщатко: додатне вгору, від'ємне вниз. Хук отримує id віджета, дію та значення
(у кліку його немає): `native_widget_action(&self, ctx, action: WidgetAction)` у
Rust, `native_widget_action(self, action)` у Python, `nativeWidgetAction(action)`
або `nativeWidgets.action` об'єктної форми в TypeScript. Зазвичай він змінює стан
плагіна й публікує знову.

**`flyout` належить Astra.** `on_click("flyout")` відкриває дерево `flyout`
віджета в картці над ним і ніколи не доходить до плагіна. Кліки всередині цієї
картки доходять до плагіна, як будь-які інші.

**Клік отримує найглибший елемент.** `div` з `on_click` усередині іншого `div`
з `on_click` отримує клік сам: кнопка відтворення в картці, яка відкриває
`flyout`, лише вмикає відтворення. З коліщатком так само, а віджет або його частина без `on_wheel`
коліщатко ігнорує.

## Зображення

`img("cover")` називає зображення, а `image("cover", bytes)` у віджета додає
його. URL немає: зображення їде разом із віджетом, тож обкладинка, яку завантажив
плагін, надсилається своїми байтами. Зображення — це PNG, JPEG або WebP, що
визначаються за байтами (GIF відхиляється), не більше 512 px по стороні та
1 MiB; віджет несе не більше 8 зображень, разом не більше 2 MiB. `img`, чиє ім'я
не додано, відхиляє дерево.

## Межі і що буває, якщо порушити одну з них

| Що | Межа |
|---|---|
| Одне дерево | 300 елементів, 24 рівні вкладеності |
| Дерева одного віджета, як надіслано | 64 KiB |
| Текст | 200 символів |
| Зображення | 8 на віджет, кожне 1 MiB і 512 px по стороні, разом 2 MiB |
| canvas | від 1 до 32 контурів; `d` контуру не більше 8 KiB і 512 команд; обведення більше 0 і не більше 64 px; шаблон штрихів — не більше 8 довжин по 0–512 px, сумою від 2 px, і не більше 4096 штрихів уздовж контуру |
| progress | `value` від 0 до 1, `per_second` від −10 до 10 |
| Довжини, відступи, `gap`, `rounded`, `border` | не більше 2000 px |
| `pulse`, `spin` | від 200 до 20000 ms |
| Усі віджети плагіна разом | 4 MiB, дерева й зображення |
| Читання наборів | близько десяти на секунду; перемагає останній |
| Віджети в маніфесті | 16 |

Віджет, що порушив будь-яке правило — межу, незнайомий Astra ключ, формат, якого
немає в маніфесті, `progress` зі значенням `1.2`, — відхиляється цілком і нічого
не показує; інших віджетів плагіна це не зачіпає. Причина один раз пишеться в
лог плагіна із зазначенням місця в дереві:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` друкує лог у міру зростання; в Astra його показують і
Плагіни → Логи.

## Віджет у кожному SDK

Той самий лічильник води в усіх трьох: крапля і рахунок за день на `bar.s`; клік
відкриває картку, коліщатко змінює рахунок, а кнопка в картці додає склянку.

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

Передається JSON. Дерево панелі вище з трьома склянками виглядає так (SDK може
розставити ключі в іншому порядку або записати числа інакше):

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

## Тестування

`astra-plugin test` перевіряє обидва хуки. `NativeWidgetSubscribe` має одразу
надіслати перший набір, і кожне дерево в ньому має бути JSON виду
`{"v":1,"trees":{…}}`. `NativeWidgetAction` отримує клік по віджету, який не
оголошено в жодному маніфесті: відповісти або відмовити з `NOT_FOUND`,
`INVALID_ARGUMENT` чи `FAILED_PRECONDITION` — проходить; зависнути або впасти
інакше — ні. Проба не перевіряє словник — це робить Astra, — тому читайте лог,
який друкує `astra-plugin dev`.

Тестові обв'язки SDK читають набір, який плагін опублікував останнім, після
`on_start`:

| SDK | Набір | Дія |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`, це `PluginNativeWidgets`: `.widgets[i].id` і `.widgets[i].tree_json` — рядок; або `widget.tree_json()` у `Widget` з SDK | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`, це `PluginNativeWidgets`: `.widgets[i].id` і `.widgets[i].tree_json` — рядок (у `Widget` з SDK натомість є метод `tree_json()`) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`: `{ widgets: [{ id, treeJson, … }] }`, `treeJson` — рядок | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## Де легко помилитися

- **Тримайте значення в межах.** `progress` зі значенням `1.2`, `text` із 201
  символу чи `opacity`, що дорівнює `2`, відхиляють увесь віджет, а не лише цей
  елемент.
- **Надсилайте весь набір щоразу.** Опублікуєте один віджет із двох — другий
  зникне.
- **Не перенадсилайте заради анімації.** `progress` з `per_second` або `clock`
  рухаються самі; нове дерево щосекунди лише додає роботи.
- **Беріть імена іконок зі списку.** `play` і `pause` — не іконки; `media-play`
  і `media-pause` — іконки.
- **Пам'ятайте, що вмикає людина.** Віджет, який так і не з'явився, зазвичай
  вимкнений у Налаштування → Панель завдань Astra, а не зламаний.
