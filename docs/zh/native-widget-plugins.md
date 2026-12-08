> **本文档为翻译版本。** 权威来源是 [docs/en](../en/native-widget-plugins.md)。如与英文版有出入，以英文版为准。

# 原生小组件插件

原生小组件插件在其 `plugin.toml` 的 `[capabilities]` 部分声明
`native_widgets = true`，并在 `[[native_widgets]]` 中列出它的小组件。之后它就能在
Astra 的任务栏和灵动岛上绘制小而鲜活的小组件——计时器、计数器、仪表、封面。它不发送
HTML，也不发送像素：它发送的是**以数据形式表达的 GPUI 构件树**——方框、文本、图片、
图标、路径、进度线和时钟，在每个 SDK 中都用 GPUI 自己的名字搭建——Astra 再用 GPUI，
也就是绘制它自己卡片的同一个引擎，把它们画出来。

## Astra 会替插件做的事

- **绘制。** 任务栏自己绘制这棵树，开销相当于它自己的一张卡片。插件不打开任何窗口，
  它的小组件会被裁剪在自己的位置里。
- **摆放与同意。** 小组件只出现在用户放置它的地方。设置 → Astra 任务栏 把它列为
  «小组件 · 插件»（`Water · My Widgets`），在用户打开之前一直是关闭的。只有带有任务栏
  格式的小组件才会列在那里。
- **动效。** `clock` 自己保持时间，带 `per_second` 速率的 `progress` 自己往前走，
  `pulse` 和 `spin` 循环播放，`hover` 和 `active` 外观在指针下立即生效。任务栏不在
  视野中时，以及系统要求减少动效时，运动的部分会停下。
- **检查。** 每棵树都会对照清单和下面的限制进行检查。违反规则的小组件会被整个拒绝，
  原因写入插件自己的日志；插件的其他小组件照常显示。
- **点击。** 只有小组件当前的树为该手势提供的动作才会到达插件。`flyout` 永远不会到达：
  Astra 自己打开弹出卡片。

所以插件只需在数据变化时搭建一棵树，并响应点击。

## 创建小组件插件

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` 也可以是 `python` 或 `typescript`。脚手架绘制一个小组件：`bar.m` 上的专注
计时器，带一个 `flyout`，点击即可开始和停止。在项目中运行 `astra-plugin dev`：它会
侧载插件，按设置中的名称打印每个小组件，并持续输出插件的日志，被拒绝的树的原因就写在
那里。在 设置 → Astra 任务栏 → 在栏上显示 中打开这个小组件；每次重新加载都会在那里
重绘它。

比引入原生小组件的那个版本更早的 Astra 无法读取这样的清单：`[capabilities]` 是封闭
集合，它不认识的键会让整个清单被拒绝。那个版本发布后，把 `[plugin]` 中的
`min_astra_version` 设为它。

## 清单

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| 键 | 规则 |
|---|---|
| `id` | 1–32 个小写字母、数字或连字符，在插件内唯一；小组件以它为 id 发送 |
| `name` | 1–40 个字符：设置中对这个小组件的称呼 |
| `formats` | 小组件绘制的树，取自下表；至少有一个不是 `flyout` |

一个插件最多列出 16 个小组件。每种格式就是一种尺寸：

| 格式 | 显示位置 | 尺寸（逻辑像素） |
|---|---|---|
| `bar.s` | 任务栏 | 48 × 48 |
| `bar.m` | 任务栏 | 120 × 48 |
| `bar.l` | 任务栏 | 240 × 48 |
| `island.s` | 灵动岛面板主页上的小组件：占 2 × 2 个格子 | 124 × 128 |
| `island.m` | 同上，4 × 2 个格子 | 256 × 128 |
| `island.l` | 同上，4 × 4 个格子 | 256 × 264 |
| `flyout` | 由动作为 `flyout` 的点击打开的卡片：在任务栏上位于小组件上方，在灵动岛上位于其旁边 | 宽 320；高度为其根节点的 `h`，80–480（没有时为 240）；放不下的部分会被裁掉 |

任务栏为每个小组件绘制一棵任务栏树：有 `bar.m` 就用它，否则用 `bar.l`，再否则用
`bar.s`。如果某棵树的格式没有在清单中为这个小组件列出，这个小组件就会被拒绝。

## 发布：每次都是完整集合

每个 SDK 都持有一个发布器，并从中提供 Astra 长期存在的 `NativeWidgetSubscribe` 流：
立即发送最新的集合，之后每次发布再发送一次。

| SDK | 发布器 | 发布 |
|---|---|---|
| Rust | 从 `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` 返回它 | `publisher.publish([widget])` |
| Python | 每个 `Plugin` 上都有的 `self.native_widgets` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets`，或对象形式中的 `nativeWidgets: { publisher, action }` | `publisher.publish([widget])` |

**每次发布都是完整集合。** 你漏掉的小组件在你再次发送之前什么也不显示。一个小组件由
它的 id 和每种格式各一棵树组成——`Widget::new("water").bar_s(tree).flyout(tree)`
（Python 为 `Widget("water")`，TypeScript 为 `new Widget("water").barS(tree)`）——
再加上它显示的图片。Astra 每秒最多读取约十个集合；发布得更快也无妨，因为发布器只保留
最新的那个。

没有什么需要每秒重发。`clock` 自己显示时间。带 `per_second` 的 `progress` 从 Astra
收到它的树那一刻起往前走：原样重发的小组件继续计数，改变了的则从新的 `value` 开始。
`pulse` 和 `spin` 循环播放。所以一个 25 分钟的计时器，开始时发布一次，停止时再发布
一次就够了。

## 词汇表

构建器使用 GPUI 的名字：Rust 和 Python 用 snake_case，TypeScript 用 camelCase
（`items_center` 即 `itemsCenter`）。下面的名字是树在 JSON 中携带的名字。Astra 不认识
的键会让这棵树被拒绝，所以拼写错误会立刻暴露。

### 元素

| 元素 | 构建器 | 是什么 |
|---|---|---|
| `div` | `div()` | 一个方框，也是唯一能有子元素的元素。`flex()` 把子元素排成一行，`flex_col()` 排成一列；两者都没有时子元素依次堆叠。只有它接受 `hover`、`active`、`on_click` 和 `on_wheel` |
| `text` | `text("…")` | 最多 200 个字符 |
| `img` | `img("cover")` | 小组件随身携带的一张图片，按名字引用。`object_cover()`（默认）、`object_contain()` 或 `object_fill()` |
| `icon` | `icon("droplet")` | Astra 的一个图标，未设尺寸时为 16 px，颜色取自 `text_color` |
| `canvas` | `canvas()` | 用 SVG 路径语法（`M L H V C Q A Z`，绝对或相对）写的路径，以它自己的像素、从左上角起算：`fill(d, paint)`、`stroke(d, width, paint)`、`dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | 一条填充到 `value`（0 到 1）的线。`fill(paint)` 给已填充部分上色，它自己的 `bg` 给轨道上色；`per_second(rate)` 每秒增加线长的 `rate`（负数则倒数）。未设尺寸时占满宽度、高 4 px |
| `clock` | `clock("%H:%M")` | 本地时间，格式为最多 32 个字符的 strftime |

每个元素都接受样式。`div`、`text`、`img` 和 `icon` 接受 `pulse(ms)`：不透明度每 `ms`
呼吸一次。`icon` 接受 `spin(ms)`：每 `ms` 转一圈。两者的范围都是 200 到 20000。

### 样式键

| 分组 | 树中的键名 | 构建器调用 |
|---|---|---|
| 布局 | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| 间距 | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | 同名，单位为像素 |
| 尺寸 | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | 同名，取一个长度；`size(l)` 同时设置两边；`w_full()`, `h_full()`, `size_full()` |
| 定位 | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`，然后用长度设置各边 |
| 外观 | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| 文本 | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()`（单行，以省略号截断）, `line_clamp(2)` |

方框的文本样式也作用于它的子元素：`div` 上的 `text_color` 会给其中的文本上色。

### 长度

长度可以是逻辑像素数（最多 2000）、父元素的一个比例，或 `"auto"`。在构建器中：
`w(120)`、`w(relative(0.5))`——发送为 `"50%"`——、`w(relative(1.0))` 或 `w_full()`
——发送为 `"full"`——以及 `w(auto())`，即内容需要多少就占多少。内边距、外边距、`gap`、
`rounded` 和 `border` 都是普通像素。

### 颜色

颜色可以是 `#rgb`、`#rrggbb`、`#rrggbbaa`，或 Astra 自己的、跟随其主题的颜色：`ink`、
`ink_muted`、`bg`、`hairline`、`track`、`success`、`warning`、`danger`、`info`。在接受
填充的地方——`bg`、progress 的 `fill`、canvas 路径——也可以用直线渐变
`linear_gradient(angle, from, to)`（TypeScript 为 `linearGradient`），角度以度为单位，
按 CSS 的方式理解：0 指向上方，90 指向右方。

弹出卡片和灵动岛上的小组件绘制在 Astra 自己的卡片上，使用它的主题；除非树另有指定，其中的
文本都是 `ink`，所以 Astra 的颜色在那里清晰可读。在任务栏上，小组件自己绘制背景，
Astra 的颜色则是任务栏的颜色。

### 悬停、按下、键

`div` 上的 `hover(look)` 和 `active(look)` 让它在指针下和按下时换一种外观：Rust 中为
`.hover(|s| s.opacity(0.9))`，Python 中为 `.hover(lambda s: s.opacity(0.9))`，
TypeScript 中为 `.hover((s) => s.opacity(0.9))`。`key(name)` 给元素命名，让它在一棵
又一棵树之间保持为同一个元素；它是可选的，也不会改变本版本绘制它的方式。键、动作和
图标名由字母、数字和 `_ - . :` 组成，最多 64 个字符。

### 图标

名字（不含 `.svg`）：`alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`。图标集中没有的名字会被画成一块 16 px 的空白。

## 点击和滚轮

| 钩子 | 要求 | 作用 |
|---|---|---|
| `NativeWidgetSubscribe` | required | 完整集合的流；SDK 从你的发布器提供它 |
| `NativeWidgetAction` | optional | 对你某个小组件的一次点击或一次滚轮转动 |

`div` 上的 `on_click("add")` 在被点击时把 `add` 发送给插件；`on_wheel("turn")` 发送
`turn` 并附带一个值，即滚轮转过的格数——向上为正，向下为负。钩子收到小组件的 id、
动作和值（点击时没有值）：Rust 中为
`native_widget_action(&self, ctx, action: WidgetAction)`，Python 中为
`native_widget_action(self, action)`，TypeScript 中为 `nativeWidgetAction(action)`
或对象形式中的 `nativeWidgets.action`。通常它会改变插件的状态并再次发布。

**`flyout` 属于 Astra。** `on_click("flyout")` 会在小组件上方的卡片中打开它的
`flyout` 树，永远不会到达插件。弹出卡片里的点击则像其他点击一样到达插件。

**点击由最内层的元素接收。** 带 `on_click` 的 `div` 若位于另一个带 `on_click` 的
`div` 之内，只有它收到点击：打开 `flyout` 的卡片里的播放按钮只会播放。滚轮也是如此；没有 `on_wheel` 的小组件或其中的部分会忽略滚轮。

## 图片

`img("cover")` 给一张图片命名，小组件上的 `image("cover", bytes)` 则附上这张图片。
没有 URL：图片随小组件一起传送，所以插件下载的封面要以其字节发送。图片按字节识别，
必须是 PNG、JPEG 或 WebP（GIF 会被拒绝），每边最多 512 px、最大 1 MiB；一个小组件
最多携带 8 张，合计最多 2 MiB。名字没有被附上的 `img` 会让这棵树被拒绝。

## 限制，以及违反时会发生什么

| 对象 | 限制 |
|---|---|
| 一棵树 | 300 个元素，24 层深 |
| 一个小组件的所有树（按发送时） | 64 KiB |
| 一段文本 | 200 个字符 |
| 图片 | 每个小组件 8 张，每张 1 MiB、每边 512 px，合计 2 MiB |
| 一个 canvas | 1 到 32 条路径；一条路径的 `d` 最多 8 KiB、512 条命令；描边宽度大于 0 且最多 64 px；虚线模式最多 8 个 0–512 px 的长度，总和至少 2 px，沿路径最多 4096 段 |
| 一个 progress | `value` 为 0 到 1，`per_second` 为 −10 到 10 |
| 长度、内边距、`gap`、`rounded`、`border` | 最多 2000 px |
| `pulse`, `spin` | 200 到 20000 ms |
| 一个插件的全部小组件 | 树和图片合计 4 MiB |
| 读取的集合 | 每秒约十个；以最新的为准 |
| 清单中的小组件 | 16 |

违反任何规则——超出限制、Astra 不认识的键、清单没有列出的格式、值为 `1.2` 的
`progress`——的小组件会被整个拒绝，什么也不显示；插件的其他小组件不受影响。原因会写入
插件的日志一次，并指出在树中的位置：

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` 会随着日志增长打印它；Astra 中的 插件 → 日志 也会显示。

## 每个 SDK 中的小组件

三者中是同一个喝水计数器：`bar.s` 上显示一滴水和当天的杯数；点击打开弹出卡片，滚轮
改变杯数，弹出卡片里的按钮加一杯。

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

传送的是 JSON。上面的任务栏树在三杯时是这样的（不同 SDK 的键顺序或数字写法可能
不同）：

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

## 测试

`astra-plugin test` 会探测这两个钩子。`NativeWidgetSubscribe` 必须立即发送第一个
集合，其中每棵树都必须是形如 `{"v":1,"trees":{…}}` 的 JSON。`NativeWidgetAction`
会收到一次针对任何清单都没有声明的小组件的点击：作出应答，或以 `NOT_FOUND`、
`INVALID_ARGUMENT` 或 `FAILED_PRECONDITION` 拒绝，都算通过；卡住或以其他方式失败则
不通过。这项探测不检查词汇表——那是 Astra 做的——所以请阅读 `astra-plugin dev` 打印的
日志。

各 SDK 的测试工具读取插件在 `on_start` 之后最后一次发布的集合：

| SDK | 集合 | 一个动作 |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`，一个 `PluginNativeWidgets`：`.widgets[i].id` 和 `.widgets[i].tree_json`（字符串）；或 SDK 的 `Widget` 上的 `widget.tree_json()` | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`，一个 `PluginNativeWidgets`：`.widgets[i].id` 和 `.widgets[i].tree_json`（字符串）（SDK 的 `Widget` 则有一个 `tree_json()` 方法） | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`：`{ widgets: [{ id, treeJson, … }] }`，`treeJson` 是字符串 | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## 容易出错的地方

- **让值保持在范围内。** 值为 `1.2` 的 `progress`、201 个字符的 `text` 或值为 `2` 的
  `opacity` 会让整个小组件被拒绝，而不只是那个元素。
- **每次都发送完整集合。** 两个小组件只发布一个，另一个就会消失。
- **不要为了动画而重发。** 带 `per_second` 的 `progress` 或 `clock` 会自己动；每秒发
  一棵新树只会增加工作量。
- **从列表中选图标名。** `play` 和 `pause` 不是图标；`media-play` 和 `media-pause`
  才是。
- **记住是用户来打开它。** 一个从未出现的小组件，通常不是坏了，而是在 设置 → Astra
  任务栏 中处于关闭状态。
