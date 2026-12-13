> **これは翻訳です。** 正式な情報源は [docs/en](../en/native-widget-plugins.md) です。内容に食い違いがある場合は英語版が優先されます。

# ネイティブウィジェットプラグイン

ネイティブウィジェットプラグインは、`plugin.toml` の `[capabilities]`
セクションで `native_widgets = true` を宣言し、ウィジェットを
`[[native_widgets]]` に列挙します。すると、タイマー、カウンター、メーター、
ジャケット画像のような小さな生きたウィジェットを、Astra のタスクバーと
アイランドに描けます。送るのは HTML でもピクセルでもありません。**データと
しての GPUI の部品のツリー**、つまりボックス、テキスト、画像、アイコン、
パス、進捗ライン、時計を、各 SDK で GPUI と同じ名前を使って組み立てて送り
ます。Astra はそれを、自分のカードを描くのと同じエンジンである GPUI で描き
ます。

## プラグインがしなくてよいように Astra がすること

- **描画。** タスクバーがツリーを自分で描きます。コストは Astra 自身のカード
  1 枚分です。プラグインはウィンドウを開かず、ウィジェットはその枠の中に
  切り抜かれます。
- **配置と同意。** ウィジェットは、本人が置いた場所にだけ表示されます。
  設定 → Astra タスクバー には «ウィジェット · プラグイン»
  (`Water · My Widgets`)として一覧され、本人がオンにするまではオフです。
  そこに一覧されるのは、バーの形式を持つウィジェットだけです。
- **動き。** `clock` は時刻を保ち、`per_second` の速度を持つ `progress` は
  ひとりでに進み、`pulse` と `spin` は繰り返し、`hover` と `active` の見た目は
  ポインターの下で適用されます。タスクバーが見えていない間と、システムが
  動きを減らすよう求めているときは、動く部分は止まります。
- **検査。** すべてのツリーは、マニフェストと下の上限に照らして検査されます。
  規則を破ったウィジェットは丸ごと拒否され、理由はプラグイン自身のログに
  書かれます。プラグインのほかのウィジェットは表示されたままです。
- **クリック。** ウィジェットの現在のツリーがそのジェスチャーに対して提供する
  アクションだけがプラグインに届きます。`flyout` は決して届きません。
  Astra がフライアウトを自分で開きます。

つまりプラグインは、データが変わったときにツリーを組み立て、クリックに応える
だけです。

## ウィジェットプラグインを始める

<!-- doctest: cli -->
```bash
astra-plugin new my-widgets --lang rust --template native-widget --output ./my-widgets
```

`--lang` は `python` や `typescript` でもかまいません。ひな形はウィジェットを
1 つ描きます。`bar.m` に置く集中タイマーで、`flyout` を持ち、クリックで開始と
停止をします。プロジェクトで `astra-plugin dev` を実行すると、プラグインを
サイドロードし、各ウィジェットを設定での呼び名で表示し、プラグインのログを
流します。拒否されたツリーの理由はそこに出ます。ウィジェットは 設定 →
Astra タスクバー → バーに表示 でオンにします。再読み込みのたびにそこで描き
直されます。

ネイティブウィジェットを導入したリリースより古い Astra は、このような
マニフェストを読めません。`[capabilities]` は閉じた集合で、知らないキーが
あるとマニフェスト全体が拒否されるからです。そのリリースが出たら、`[plugin]`
の `min_astra_version` をそのリリースにしてください。

## マニフェスト

<!-- doctest: illustrative reason="a fragment of plugin.toml; [plugin] and [entry] are left out" -->
```toml
[capabilities]
native_widgets = true

[[native_widgets]]
id = "water"
name = "Water"
formats = ["bar.s", "flyout"]
```

| キー | 規則 |
|---|---|
| `id` | 小文字、数字、ハイフンで 1–32 文字。プラグイン内で一意。ウィジェットはこの id で送られます |
| `name` | 1–40 文字。設定でのウィジェットの呼び名 |
| `formats` | ウィジェットが描くツリー。下の表から選び、`flyout` 以外を少なくとも 1 つ |

1 つのプラグインが列挙できるウィジェットは最大 16 個です。形式はそれぞれ
1 つの大きさです:

| 形式 | 表示される場所 | 大きさ(論理ピクセル) |
|---|---|---|
| `bar.s` | タスクバー | 48 × 48 |
| `bar.m` | タスクバー | 120 × 48 |
| `bar.l` | タスクバー | 240 × 48 |
| `island.s` | アイランドのパネルのホームに置くウィジェット。セル 2 × 2 | 124 × 128 |
| `island.m` | 同じく、セル 4 × 2 | 256 × 128 |
| `island.l` | 同じく、セル 4 × 4 | 256 × 264 |
| `flyout` | アクションが `flyout` のクリックで開くカード。タスクバーではウィジェットの上、アイランドでは横に出る | 幅 320。高さはルートの `h`、80–480(なければ 240)。収まらない部分は切り取られます |

タスクバーはウィジェットごとにバーのツリーを 1 つ描きます。`bar.m` があれば
それを、なければ `bar.l` を、それもなければ `bar.s` を使います。マニフェストが
そのウィジェットに挙げていない形式のツリーがあると、ウィジェットは拒否され
ます。

## 公開: 毎回セット全体を

どの SDK も公開用のオブジェクト(パブリッシャー)を持ち、そこから Astra の
長寿命の `NativeWidgetSubscribe` ストリームを提供します。最新のセットをすぐに
送り、その後は公開のたびに送ります。

| SDK | パブリッシャー | 公開 |
|---|---|---|
| Rust | `#[hook] fn native_widgets(&self) -> Option<NativeWidgetPublisher>` から返す | `publisher.publish([widget])` |
| Python | すべての `Plugin` にある `self.native_widgets` | `self.native_widgets.publish([widget])` |
| TypeScript | `this.nativeWidgets`、またはオブジェクト形式の `nativeWidgets: { publisher, action }` | `publisher.publish([widget])` |

**公開は毎回、セット全体です。** 含めなかったウィジェットは、もう一度送る
まで何も表示しません。ウィジェットは id と形式ごとのツリー 1 つずつ —
`Widget::new("water").bar_s(tree).flyout(tree)`(Python では
`Widget("water")`、TypeScript では `new Widget("water").barS(tree)`)— と、
表示する画像からなります。Astra が読むのは 1 秒に約 10 セットまでです。
それより速く公開しても害はありません。パブリッシャーは最新のものしか
持たないからです。

毎秒送り直す必要があるものはありません。`clock` はひとりでに時刻を表示します。
`per_second` を持つ `progress` は、Astra がそのツリーを受け取った時点から
進みます。変わらないまま送り直されたウィジェットは数え続け、変わったものは
新しい `value` から始まります。`pulse` と `spin` は繰り返します。ですから
25 分のタイマーは、開始時に 1 回、停止時に 1 回の公開で済みます。

## 語彙

ビルダーは GPUI の名前を使います。Rust と Python では snake_case、TypeScript
では camelCase です(`items_center` は `itemsCenter`)。以下の名前は、ツリーが
JSON として運ぶ名前です。Astra が知らないキーがあるとツリーは拒否されるので、
綴りの間違いはすぐにわかります。

### 要素

| 要素 | ビルダー | 何か |
|---|---|---|
| `div` | `div()` | ボックス。子を持てる唯一の要素です。`flex()` は横一列に、`flex_col()` は縦一列に並べ、どちらもなければ積み重なります。`hover`、`active`、`on_click`、`on_wheel` を取るのはこれだけです |
| `text` | `text("…")` | 200 文字まで |
| `img` | `img("cover")` | ウィジェットが運ぶ画像を名前で指します。`object_cover()`(既定)、`object_contain()`、`object_fill()` |
| `icon` | `icon("droplet")` | Astra のアイコンの 1 つ。大きさを指定しなければ 16 px で、`text_color` で色が付きます |
| `canvas` | `canvas()` | SVG のパス構文(`M L H V C Q A Z`、絶対または相対)のパスを、自分のピクセルで左上から描きます: `fill(d, paint)`、`stroke(d, width, paint)`、`dashed(d, width, paint, dash)` |
| `progress` | `progress(0.4)` | 0 から 1 の `value` まで満たされたライン。`fill(paint)` が満たされた部分を、自身の `bg` がトラックを塗ります。`per_second(rate)` は 1 秒ごとにラインの `rate` 分を足します(負なら減っていきます)。大きさを指定しなければ幅いっぱい、高さ 4 px |
| `clock` | `clock("%H:%M")` | ローカル時刻。32 文字までの strftime 形式 |

どの要素もスタイルを取ります。`div`、`text`、`img`、`icon` は `pulse(ms)` を
取り、不透明度が `ms` ごとに 1 回呼吸します。`icon` は `spin(ms)` を取り、
`ms` ごとに 1 回転します。どちらも 200 から 20000 までです。

### スタイルのキー

| グループ | ツリーでのキー名 | ビルダーの呼び出し |
|---|---|---|
| レイアウト | `direction` (`row`, `col`), `items` (`start`, `center`, `end`, `stretch`), `justify` (`start`, `center`, `end`, `between`, `around`), `wrap`, `gap`, `flex_1`, `flex_none`, `flex_grow`, `flex_shrink_0` | `flex()`, `flex_row()`, `flex_col()`, `items_center()`, `justify_between()`, `flex_wrap()`, `gap(8)` |
| 余白 | `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl`, `mt`, `mr`, `mb`, `ml` | 同じ名前、ピクセルで |
| 大きさ | `w`, `h`, `min_w`, `min_h`, `max_w`, `max_h` | 同じ名前、長さで。`size(l)` は両辺を設定。`w_full()`, `h_full()`, `size_full()` |
| 位置 | `position` (`relative`, `absolute`), `top`, `right`, `bottom`, `left` | `relative()`, `absolute()`、続けて各辺を長さで |
| 見た目 | `rounded`, `bg`, `border`, `border_color`, `opacity` (0–1), `shadow` (`sm`, `md`, `lg`), `overflow_hidden` | `rounded(14)`, `rounded_full()`, `bg(paint)`, `border(1)`, `border_color(c)`, `opacity(0.9)`, `shadow_md()`, `overflow_hidden()` |
| テキスト | `text_size` (4–96), `line_height`, `text_color`, `font_weight` (100–900), `font` (`sans`, `mono`), `italic`, `text_align` (`left`, `center`, `right`), `truncate`, `line_clamp` | `text_size(15)`, `font_weight(600)`, `font_mono()`, `italic()`, `text_center()`, `truncate()`(1 行で、省略記号で切る), `line_clamp(2)` |

ボックスのテキストスタイルは子にも効きます。`div` に付けた `text_color` は、
その中のテキストに色を付けます。

### 長さ

長さは、論理ピクセルの数(2000 まで)、親に対する割合、または `"auto"` です。
ビルダーでは `w(120)`、`w(relative(0.5))`(`"50%"` として送られます)、
`w(relative(1.0))` または `w_full()`(`"full"` として送られます)、そして中身に
必要なだけの `w(auto())` です。パディング、マージン、`gap`、`rounded`、
`border` はただのピクセルです。

### 色

色は `#rgb`、`#rrggbb`、`#rrggbbaa`、または Astra のテーマに従う Astra 自身の
色 `ink`、`ink_muted`、`bg`、`hairline`、`track`、`success`、`warning`、
`danger`、`info` です。塗りを取る場所(`bg`、progress の `fill`、canvas の
パス)では、直線グラデーション `linear_gradient(angle, from, to)`
(TypeScript では `linearGradient`)も使えます。角度は CSS と同じ読み方の度数で、
0 が上、90 が右を指します。

フライアウトとアイランドのウィジェットは Astra 自身のカードの上に、そのテーマで描かれ、
ツリーが別の指定をしない限りテキストは `ink` です。そのため Astra の色はそこで
読みやすく見えます。バーではウィジェットが自分の背景を塗り、Astra の色はバーの
ものになります。

### ホバー、押下、キー

`div` の `hover(look)` と `active(look)` は、ポインターの下にあるときと押されて
いる間の別の見た目を与えます。Rust では `.hover(|s| s.opacity(0.9))`、Python
では `.hover(lambda s: s.opacity(0.9))`、TypeScript では
`.hover((s) => s.opacity(0.9))` です。`key(name)` は要素に名前を付け、ツリーが
変わっても同じ要素のままにします。省略でき、このリリースでの描かれ方は何も
変わりません。キー、アクション、アイコン名は、英字、数字、`_ - . :` で 64 文字
までです。

### アイコン

名前(`.svg` なし): `alert-triangle`, `app-window`, `bell`, `briefcase`, `check-circle`, `chevron-down`, `chevron-right`, `chevron-up`, `clipboard`, `clock`, `close`, `cloud`, `cloud-fog`, `cloud-lightning`, `cloud-moon`, `cloud-rain`, `cloud-sleet`, `cloud-snow`, `cloud-storm`, `cloud-sun`, `clouds`, `copy`, `droplet`, `edit`, `external`, `file`, `folder`, `home`, `image`, `info`, `map-pin`, `media-pause`, `media-play`, `message-circle`, `mic`, `monitor`, `moon`, `moon-stars`, `music`, `paperclip`, `pin`, `pin-filled`, `plus`, `refresh`, `search`, `shield`, `shield-warning`, `skip-back`, `skip-forward`, `sun`, `sunrise`, `sunset`, `terminal`, `umbrella`, `volume`, `volume-off`, `widgets`, `wind`, `x-circle`, `zap`。セットにない名前は、16 px の空白として描かれ
ます。

## クリックとホイール

| フック | 要件 | 何をするか |
|---|---|---|
| `NativeWidgetSubscribe` | required | セット全体のストリーム。SDK があなたのパブリッシャーから提供します |
| `NativeWidgetAction` | optional | あなたのウィジェットへのクリックまたはホイールの回転 |

`div` の `on_click("add")` は、クリックされたときに `add` をプラグインに送り
ます。`on_wheel("turn")` は `turn` を値と一緒に送ります。値はホイールが回った
ノッチ数で、上が正、下が負です。フックはウィジェットの id、アクション、値
(クリックならなし)を受け取ります。Rust では
`native_widget_action(&self, ctx, action: WidgetAction)`、Python では
`native_widget_action(self, action)`、TypeScript では
`nativeWidgetAction(action)` またはオブジェクト形式の `nativeWidgets.action`
です。たいていはプラグインの状態を変えて、もう一度公開します。

**`flyout` は Astra のものです。** `on_click("flyout")` はウィジェットの
`flyout` ツリーを上のカードに開き、プラグインには決して届きません。フライ
アウトの中のクリックは、ほかと同じようにプラグインに届きます。

**クリックを受け取るのは最も内側の要素です。** `on_click` を持つ `div` の中にある
`on_click` 付きの `div` だけがクリックを受け取ります。`flyout` を開くカードの中の
再生ボタンは再生するだけです。ホイールも同じで、`on_wheel` を持たないウィジェットやその一部はホイールを無視します。

## 画像

`img("cover")` が画像に名前を付け、ウィジェットの `image("cover", bytes)` が
それを添付します。URL はありません。画像はウィジェットと一緒に運ばれるので、
プラグインがダウンロードしたジャケット画像はバイト列として送ります。画像は
バイト列で判定される PNG、JPEG、WebP のいずれかで(GIF は拒否されます)、
1 辺 512 px、1 MiB まで。1 つのウィジェットが運べるのは 8 枚まで、合計
2 MiB までです。名前が添付されていない `img` があると、ツリーは拒否されます。

## 上限と、破ったときに起きること

| 対象 | 上限 |
|---|---|
| 1 つのツリー | 要素 300 個、深さ 24 階層 |
| 1 つのウィジェットのツリー(送られた形) | 64 KiB |
| テキスト | 200 文字 |
| 画像 | ウィジェットごとに 8 枚、各 1 MiB と 1 辺 512 px、合計 2 MiB |
| canvas | パス 1–32 本。パスの `d` は 8 KiB と 512 コマンドまで。線幅は 0 より大きく 64 px まで。破線パターンは 0–512 px の長さを 8 個までで合計 2 px 以上、パスに沿った破線は 4096 本まで |
| progress | `value` は 0 から 1、`per_second` は −10 から 10 |
| 長さ、パディング、`gap`、`rounded`、`border` | 2000 px まで |
| `pulse`, `spin` | 200 から 20000 ms |
| プラグインのウィジェット全体 | ツリーと画像で 4 MiB |
| 読まれるセット | 1 秒に約 10。最新のものが勝ちます |
| マニフェストのウィジェット | 16 |

どれかの規則(上限、Astra が知らないキー、マニフェストにない形式、`1.2` の
`progress` など)を破ったウィジェットは丸ごと拒否され、何も表示しません。
プラグインのほかのウィジェットには影響しません。理由はツリーのどこかを添えて、
プラグインのログに 1 回だけ書かれます:

<!-- doctest: illustrative reason="a line of a running Astra's plugin log; nothing here can produce it" -->
```text
[astra] the widget 'water' was refused: bar.s > div[1] > text: a text longer than 200 characters
```

`astra-plugin dev` はログを増えるたびに表示します。Astra の プラグイン → ログ
でも見られます。

## 各 SDK のウィジェット

3 つとも同じ水のカウンターです。`bar.s` に水滴と今日の数を表示し、クリックで
フライアウトが開き、ホイールで数が変わり、フライアウトのボタンでコップ 1 杯を
足します。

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

運ばれるのは JSON です。上のバーのツリーは、3 杯のときこうなります(SDK に
よってキーの順序や数の書き方は異なることがあります):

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

## テスト

`astra-plugin test` は両方のフックを調べます。`NativeWidgetSubscribe` は最初の
セットをすぐに送る必要があり、その中のツリーはすべて `{"v":1,"trees":{…}}` の
形の JSON でなければなりません。`NativeWidgetAction` には、どのマニフェストも
宣言していないウィジェットへのクリックが送られます。応答するか、`NOT_FOUND`、
`INVALID_ARGUMENT`、`FAILED_PRECONDITION` で拒否すれば合格、止まったり別の
形で失敗したりすれば不合格です。このプローブは語彙を検査しません。それは
Astra がするので、`astra-plugin dev` が表示するログを読んでください。

SDK のハーネスは、`on_start` の後でプラグインが最後に公開したセットを読み
ます:

| SDK | セット | アクション |
|---|---|---|
| Rust | `h.plugin().native_widgets().unwrap().latest()`。`PluginNativeWidgets` で、`.widgets[i].id` と `.widgets[i].tree_json`(文字列)を持ちます。または SDK の `Widget` の `widget.tree_json()` | `h.plugin().native_widget_action(h.ctx(), action).await` |
| Python | `h.native_widgets()`。`PluginNativeWidgets` で、`.widgets[i].id` と `.widgets[i].tree_json`(文字列)を持ちます(SDK の `Widget` には代わりに `tree_json()` メソッドがあります) | `h.native_widget_action("water", "turn", 2)` |
| TypeScript | `h.nativeWidgets()`。`{ widgets: [{ id, treeJson, … }] }` で、`treeJson` は文字列 | `await h.unary("NativeWidgetAction", { widgetId: "water", action: "add" })` |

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

## 間違えやすい点

- **値を範囲内に保つ。** `1.2` の `progress`、201 文字の `text`、`2` の
  `opacity` は、その要素だけでなくウィジェット全体を拒否させます。
- **毎回セット全体を送る。** 2 つのうち 1 つだけを公開すると、もう 1 つが
  消えます。
- **アニメーションのために送り直さない。** `per_second` を持つ `progress` や
  `clock` はひとりでに動きます。毎秒新しいツリーを送っても手間が増えるだけ
  です。
- **アイコン名は一覧から選ぶ。** `play` と `pause` はアイコンではありません。
  `media-play` と `media-pause` がアイコンです。
- **オンにするのは本人だと覚えておく。** 一度も現れないウィジェットは、たいてい
  壊れているのではなく、設定 → Astra タスクバー でオフになっているだけです。
