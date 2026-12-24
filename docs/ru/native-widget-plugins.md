# Плагины нативных виджетов

> Перевод. Источник истины — [docs/en](../en/native-widget-plugins.md); при расхождении верна английская версия.

Плагин нативных виджетов объявляет `native_widgets = true` в разделе
`[capabilities]` своего `plugin.toml` и перечисляет свои виджеты в
`[[native_widgets]]`. После этого он рисует маленькие живые виджеты — таймер,
счётчик, индикатор, обложку — на панели задач Astra и в острове. Он не
отправляет ни HTML, ни пиксели: он отправляет **деревья строительных блоков GPUI
в виде данных** — блоки, текст, картинки, иконки, контуры, линии прогресса и
часы, собранные в каждом SDK под собственными именами GPUI, — а Astra рисует их
с помощью GPUI, того же движка, что рисует её собственные карточки.

## Что делает Astra, чтобы этого не делал плагин

- **Отрисовка.** Панель задач рисует дерево сама, по цене одной своей карточки.
  Плагин не открывает окон, а его виджет обрезается по своему месту.
- **Размещение и согласие.** Виджет появляется только там, куда его поставил
  человек. Настройки → Панель задач Astra показывают его как «виджет · плагин»
  (`Water · My Widgets`), выключенным, пока человек его не включит. Там
  перечислен только виджет, у которого есть формат панели.
- **Движение.** `clock` показывает текущее время, `progress` со скоростью
  `per_second` идёт сам, `pulse` и `spin` повторяются по кругу, а виды `hover` и
  `active` применяются под указателем. Движущиеся части замирают, пока панель
  задач не видна, и когда система просит уменьшить движение.
- **Проверка.** Каждое дерево сверяется с манифестом и с пределами ниже. Виджет,
  нарушивший правило, отклоняется целиком, а причина пишется в собственный лог
  плагина; остальные виджеты плагина продолжают показываться.
- **Щелчки.** До плагина доходит только действие, которое текущие деревья
  виджета предлагают для этого жеста. `flyout` не доходит никогда: всплывающую
  карточку Astra открывает сама.

Так что плагин собирает дерево, когда меняются его данные, и отвечает на
щелчки.

## Создайте плагин виджетов

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` может быть и `python` или `typescript`. Заготовка рисует один виджет —
таймер фокуса на `bar.m` с `flyout`, — щелчок запускает и останавливает его.
Запустите в проекте `astra-plugin dev`: он подгружает плагин в Astra, печатает
каждый виджет так, как его называют настройки, и транслирует лог плагина, где
объясняется отклонённое дерево. Включите виджет в Настройки → Панель задач
Astra → На панели; каждая перезагрузка перерисовывает его там.

Astra старше выпуска, в котором появились нативные виджеты, не может прочитать
такой манифест: `[capabilities]` — закрытый набор, и незнакомый ключ отклоняет
весь манифест. Когда этот выпуск выйдет, укажите его в `min_astra_version` в
разделе `[plugin]`.

## Манифест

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
| `id` | 1–32 строчные латинские буквы, цифры или дефисы, уникален в плагине; под ним виджет и отправляется |
| `name` | 1–40 символов: как настройки называют виджет |
| `formats` | деревья, которые рисует виджет, из таблицы ниже; хотя бы одно не `flyout` |

Плагин перечисляет не больше 16 виджетов. Каждый формат — это размер:

| Формат | Где показывается | Размер, логические пиксели |
|---|---|---|
| `bar.s` | панель задач | 48 × 48 |
| `bar.m` | панель задач | 120 × 48 |
| `bar.l` | панель задач | 240 × 48 |
| `island.s` | виджет на главной панели острова: 2 × 2 её клетки | 124 × 128 |
| `island.m` | то же, 4 × 2 клетки | 256 × 128 |
| `island.l` | то же, 4 × 4 клетки | 256 × 264 |
| `flyout` | карточка, открываемая щелчком с действием `flyout`: над виджетом на панели задач, рядом с ним на острове | ширина 320; высота — `h` его корня, 80–480 (240 без него); что не помещается, обрезается |

Панель задач рисует одно дерево панели на виджет: `bar.m`, если оно есть, иначе
`bar.l`, иначе `bar.s`. Дерево для формата, которого манифест не перечисляет
для этого виджета, отклоняет виджет.

## Публикация: весь набор целиком

Каждый SDK держит издателя и обслуживает из него долгоживущий поток Astra
`NativeWidgetSubscribe`: последний набор сразу, затем снова при каждой
публикации.

| SDK | Издатель | Публикация |
|---|---|---|
| Rust | верните его из `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` | `publisher.publish([widget])` |
| Python | `self.native_widgets`, у каждого `Plugin` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets` или `nativeWidgets: { publisher, action }` объектной формы | `publisher.publish([widget])` |

**Каждая публикация — это ВЕСЬ набор.** Виджет, который вы не включили, ничего
не показывает, пока вы не отправите его снова. Виджет — это его id и по дереву
на каждый формат — `Widget::new("water").bar_s(tree).flyout(tree)` (в Python
`Widget("water")`, в TypeScript `new Widget("water").barS(tree)`), — плюс
картинки, которые он показывает. Astra читает не больше примерно десяти наборов
в секунду; публиковать чаще не вредно, потому что издатель хранит только
последний.

Ничего не нужно переотправлять каждую секунду. `clock` показывает время сам.
`progress` с `per_second` идёт с момента, когда Astra получила его дерево:
виджет, отправленный снова без изменений, продолжает отсчёт, а изменённый
начинает со своего нового `value`. `pulse` и `spin` повторяются по кругу. Так что
25-минутный таймер — это одна публикация при старте и одна при остановке.

## Словарь

Построители используют имена GPUI: snake_case в Rust и Python, camelCase в
TypeScript (`items_center` — это `itemsCenter`). Ниже — имена, которые дерево
несёт в JSON. Незнакомый Astra ключ отклоняет дерево, так что опечатка видна
сразу.

### Элементы

| Элемент | Построитель | Что это |
|---|---|---|
| `div` | `div()` | блок и единственный элемент с детьми. `flex()` раскладывает их в строку, `flex_col()` — в столбец; без того и другого они идут друг под другом. Только он принимает `hover`, `active`, `on_click` и `on_wheel` |
| `text` | `text("…")` | до 200 символов |
| `img` | `img("cover")` | картинка, которую несёт виджет, по её имени. `object_cover()` (по умолчанию), `object_contain()` или `object_fill()` |
| `icon` | `icon("droplet")` | одна из иконок Astra, 16 px, если размер не задан, окрашенная `text_color` |
| `canvas` | `canvas()` | контуры в синтаксисе путей SVG (`M L H V C Q A Z`, абсолютные или относительные) в собственных пикселях, от левого верхнего угла: `fill(d, paint)`, `stroke(d, width, paint)`, `dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | линия, заполненная до `value` от 0 до 1. `fill(paint)` красит заполненную часть, а собственный `bg` — дорожку; `per_second(rate)` добавляет `rate` линии в секунду (отрицательное значение считает вниз). Во всю ширину и высотой 4 px, если размер не задан |
| `clock` | `clock("%H:%M")` | местное время в формате strftime длиной до 32 символов |

Каждый элемент принимает стиль. `div`, `text`, `img` и `icon` принимают
`pulse(ms)`: непрозрачность «дышит» раз в `ms`. `icon` принимает `spin(ms)`:
один оборот за `ms`. Оба — от 200 до 20000.

### Ключи стиля

| Группа | Ключи, как их называет дерево | Вызовы построителя |
|---|---|---|
| Раскладка | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| Отступы | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | те же имена, в пикселях |
| Размер | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | те же имена, с длиной; `size(l)` задаёт обе стороны; `w_full()`, `h_full()`, `size_full()` |
| Положение | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`, затем стороны, с длиной |
| Вид | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| Текст | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()` (одна строка, обрезанная многоточием), `line_clamp(2)` |

Текстовый стиль блока действует и на его детей: `text_color` у `div` красит
текст внутри него.

### Длины

Длина — это число логических пикселей (до 2000), доля родителя или `"auto"`. В
построителях: `w(120)`, `w(relative(0.5))` — отправляется как `"50%"`, —
`w(relative(1.0))` или `w_full()` — отправляется как `"full"`, — и `w(auto())`,
сколько нужно содержимому. Внутренние отступы, поля, `gap`, `rounded` и `border`
— просто пиксели.

### Цвета

Цвет — это `#rgb`, `#rrggbb`, `#rrggbbaa` или один из собственных цветов Astra,
которые следуют её теме: `ink`, `ink_muted`, `bg`, `hairline`, `track`,
`success`, `warning`, `danger`, `info`. Там, где принимается заливка, — `bg`,
`fill` у progress, контур canvas, — это может быть и прямой градиент
`linear_gradient(angle, from, to)` (в TypeScript `linearGradient`), с углом в
градусах, как его читает CSS: 0 смотрит вверх, 90 — вправо.

Всплывающая карточка и виджет на острове рисуются на собственной карточке Astra, в
её теме, и текст в них — `ink`, если дерево не говорит иного, так что цвета Astra
там хорошо читаются. На панели виджет сам рисует свой фон, а цвета Astra — те же,
что у панели.

### Наведение, нажатие, ключи

`hover(look)` и `active(look)` у `div` дают ему другой вид под указателем и пока
он нажат: `.hover(|s| s.opacity(0.9))` в Rust, `.hover(lambda s: s.opacity(0.9))`
в Python, `.hover((s) => s.opacity(0.9))` в TypeScript. `key(name)` даёт
элементу имя, чтобы от дерева к дереву он оставался тем же элементом; это
необязательно и ничего не меняет в том, как его рисует этот выпуск. Ключ,
действие и имя иконки — это латинские буквы, цифры и `_ - . :`, до 64 символов.

### Иконки

Имена, без `.svg`: `alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`. Имя, которого в наборе нет, рисуется пустым
местом 16 px.

## Щелчки и колесо

| Хук | Требование | Что делает |
|---|---|---|
| `NativeWidgetSubscribe` | обязателен | поток целых наборов; SDK обслуживает его из вашего издателя |
| `NativeWidgetAction` | опционален | щелчок или поворот колеса по одному из ваших виджетов |

`on_click("add")` у `div` отправляет плагину `add`, когда по нему щёлкают;
`on_wheel("turn")` отправляет `turn` со значением — на сколько шагов повернулось
колесо: положительное вверх, отрицательное вниз. Хук получает id виджета,
действие и значение (у щелчка его нет):
`native_widget_action(&self, ctx, action: WidgetAction)` в Rust,
`native_widget_action(self, action)` в Python, `nativeWidgetAction(action)` или
`nativeWidgets.action` объектной формы в TypeScript. Обычно он меняет состояние
плагина и публикует снова.

**`flyout` принадлежит Astra.** `on_click("flyout")` открывает дерево `flyout`
виджета в карточке над ним и никогда не доходит до плагина. Щелчки внутри этой
карточки доходят до плагина, как любые другие.

**Клик получает самый внутренний элемент.** `div` с `on_click` внутри другого
`div` с `on_click` получает клик один: кнопка воспроизведения в карточке,
которая открывает `flyout`, только запускает воспроизведение. С колесом так же, а виджет или его часть без `on_wheel`
колесо игнорирует.

## Картинки

`img("cover")` называет картинку, а `image("cover", bytes)` у виджета
прикладывает её. URL нет: картинка едет вместе с виджетом, так что обложка,
которую скачал плагин, отправляется своими байтами. Картинка — это PNG, JPEG или
WebP, определяемые по байтам (GIF отклоняется), не больше 512 px по стороне и
1 MiB; виджет несёт не больше 8 картинок, вместе не больше 2 MiB. `img`, чьё имя
не приложено, отклоняет дерево.

## Пределы и что бывает, если нарушить один из них

| Что | Предел |
|---|---|
| Одно дерево | 300 элементов, 24 уровня вложенности |
| Деревья одного виджета, как отправлены | 64 KiB |
| Текст | 200 символов |
| Картинки | 8 на виджет, каждая 1 MiB и 512 px по стороне, вместе 2 MiB |
| canvas | от 1 до 32 контуров; `d` контура не больше 8 KiB и 512 команд; обводка больше 0 и не больше 64 px; шаблон штрихов — не больше 8 длин по 0–512 px, в сумме от 2 px, и не больше 4096 штрихов вдоль контура |
| progress | `value` от 0 до 1, `per_second` от −10 до 10 |
| Длины, отступы, `gap`, `rounded`, `border` | не больше 2000 px |
| `pulse`, `spin` | от 200 до 20000 ms |
| Все виджеты плагина вместе | 4 MiB, деревья и картинки |
| Чтение наборов | около десяти в секунду; побеждает последний |
| Виджеты в манифесте | 16 |

Виджет, нарушивший любое правило — предел, незнакомый Astra ключ, формат,
которого нет в манифесте, `progress` со значением `1.2`, — отклоняется целиком и
ничего не показывает; остальные виджеты плагина это не затрагивает. Причина один
раз пишется в лог плагина с указанием места в дереве:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` печатает лог по мере роста; в Astra его показывают и
Плагины → Логи.

## Виджет в каждом SDK

Один и тот же счётчик воды во всех трёх: капля и счёт за день на `bar.s`; щелчок
открывает карточку, колесо меняет счёт, а кнопка в карточке добавляет стакан.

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

Передаётся JSON. Дерево панели выше с тремя стаканами выглядит так (SDK может
расставить ключи в другом порядке или записать числа иначе):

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

## Тестирование

`astra-plugin test` проверяет оба хука. `NativeWidgetSubscribe` должен сразу
прислать первый набор, и каждое дерево в нём должно быть JSON вида
`{"v":1,"trees":{…}}`. `NativeWidgetAction` получает щелчок по виджету, который
не объявлен ни в одном манифесте: ответить или отказать с `NOT_FOUND`,
`INVALID_ARGUMENT` или `FAILED_PRECONDITION` — проходит; зависнуть или упасть
иначе — нет. Проба не проверяет словарь — это делает Astra, — поэтому читайте
лог, который печатает `astra-plugin dev`.

Тестовые обвязки SDK читают набор, который плагин опубликовал последним, после
`on_start`:

| SDK | Набор | Действие |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`, это `PluginNativeWidgets`: `.widgets[i].id` и `.widgets[i].tree_json` — строка; или `widget.tree_json()` у `Widget` из SDK | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`, это `PluginNativeWidgets`: `.widgets[i].id` и `.widgets[i].tree_json` — строка (у `Widget` из SDK вместо этого есть метод `tree_json()`) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`: `{ widgets: [{ id, treeJson, … }] }`, `treeJson` — строка | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## Где легко ошибиться

- **Держите значения в пределах.** `progress` со значением `1.2`, `text` из 201
  символа или `opacity`, равная `2`, отклоняют весь виджет, а не только этот
  элемент.
- **Отправляйте весь набор каждый раз.** Опубликуете один виджет из двух —
  второй исчезнет.
- **Не переотправляйте ради анимации.** `progress` с `per_second` или `clock`
  движутся сами; новое дерево каждую секунду только добавляет работы.
- **Берите имена иконок из списка.** `play` и `pause` — не иконки; `media-play`
  и `media-pause` — иконки.
- **Помните, что включает человек.** Виджет, который так и не появился, обычно
  выключен в Настройки → Панель задач Astra, а не сломан.
