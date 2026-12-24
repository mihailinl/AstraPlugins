> **これは翻訳です。** 正式な情報源は [docs/en](../../en/7-examples/README.md) です。内容に食い違いがある場合は英語版が優先されます。

# サンプル

[`examples/`](../../../examples/) にある 14 個のプラグイン、すべて
現行の SDK に移植され、すべて CI でビルドされています。あなたがやりたい
ことをしているものを読んでから、そのサンプルからではなく雛形から始めて
ください — サンプルには、あなたが削除しなければならないような雛形部分
は含まれていません。

以下の各項目は、それぞれのプラグイン自身の `plugin.toml` から読み取ら
れています。

## 最初に読むべきもの

| | 言語 | ケーパビリティ | パーミッション | これを読む理由 |
|---|---|---|---|---|
| [`dice-roller`](../../../examples/dice-roller/) | Rust | `tools`、`actions`、`triggers` | `fire_trigger` | リファレンスプラグイン。3 つのケーパビリティ、1 つのパーミッション、そしてそれぞれがどうテストされるかを示すテストスイート |
| [`json-tools`](../../../examples/json-tools/) | TypeScript | `tools`、`actions`、`triggers` | `set_variable` | TypeScript での同じ形、そしてテストがワイヤーレベルまで届くサンプル |
| [`text-utils`](../../../examples/text-utils/) | Python | `tools`、`actions`、`triggers` | `fire_trigger` | Python での同じ形 |

この 3 つは意図的に、同じプラグインを 3 通りに書いたものです。言語を
選ぼうとしているなら、3 つすべてを読んで、どのエコシステムからライブラリ
を引いてきたいかで選んでください — すべてのケーパビリティがすべての
SDK で利用可能です。

## ボイスプロバイダ

| | 言語 | ケーパビリティ | これを読む理由 |
|---|---|---|---|
| [`tone-tts`](../../../examples/tone-tts/) | Rust | `tts` | ビープ音で話すテキスト読み上げプロバイダ。声ではなく配線のテストです |
| [`mock-stt`](../../../examples/mock-stt/) | Rust | `stt` | 受け取った音声を説明する決定論的な書き起こしを返します。認識器を除いた bidi ストリームです |
| [`echo-stt`](../../../examples/echo-stt/) | Rust | `stt` | 何も書き起こさず、あなたのマイクをプラグインプロセス経由で再生します。デーモンが実際に何を送ってくるかを聞くためのものです |

`tone-tts` と `mock-stt` は、適合性テストジョブがすべての CI 実行で
駆動する 5 つのプラグインのうちの 2 つです。まさに、他の何も行使しない
フックを行使するからです。

## UI と `dom_access`

これらは Astra ウィンドウの中でコードを実行します。これらが
[サイドロードにパーミッションの上限がない](../5-publish/sideload.md)
理由です: `dom_access` は他の方法では開発できません。

| | 言語 | ケーパビリティ | これを読む理由 |
|---|---|---|---|
| [`ui-kit-showcase`](../../../examples/ui-kit-showcase/) | TypeScript | `ui_contributions` | Plugin UI Kit：Astra のすべてのコントロールをページと設定セクションで使う例。**UI が必要ならここから始めてください** |
| [`desktop-widget`](../../../examples/desktop-widget/) | Rust | `ui_contributions` | Kit のウィジェット部品で作るホームのカード。独自の設定とポップアップを持つ |
| [`companion`](../../../examples/companion/) | Rust | `ui_contributions`、`dom_access` | ウィンドウの周りを飛び回って何か言う猫。最小の完全な UI コントリビューション |
| [`bad-apple`](../../../examples/bad-apple/) | Rust | `ui_contributions`、`dom_access` | 4 つのレンダリングモードによる *Bad Apple!!* アニメーション。独自のフレームデータを出荷します; `SETUP.md` を参照してください |
| [`doom`](../../../examples/doom/) | Rust | `ui_contributions`、`dom_access` | WebAssembly エンジンを実行する Doom ページ。UI コントリビューションが取り得る最も極端な形です |

`companion` は、適合性テストジョブが `ui_contributions` のために駆動
する 4 番目のプラグインです。

## ネイティブウィジェット

これらは Astra のウィンドウの中ではなく、タスクバーに描きます。GPUI の部品の
ツリーをデータとして送り、Astra が描きます。語彙と上限は
[ネイティブウィジェットのガイド](../native-widget-plugins.md)にあります。

| | 言語 | ケーパビリティ | これを読む理由 |
|---|---|---|---|
| [`focus-timer`](../../../examples/focus-timer/) | Rust | `native_widgets` | バー(`bar.m`)に置く 25 分の集中タイマー。`canvas` に描くリング、クリックで開始と一時停止、一時停止中はホイールで時間を変更 |
| [`water-tracker`](../../../examples/water-tracker/) | Python | `native_widgets` | 今日飲んだ水のコップの数(`bar.l`)。クリックで 1 杯足し、ホイールで数を直します。数はメモリにだけ保持されます |
| [`system-load`](../../../examples/system-load/) | TypeScript | `native_widgets` | CPU、メモリ、ディスク(`bar.l`)と、Astra が自分で開く `flyout`。Node から取る実際の数値で、アクションフックはまったくありません |

`focus-timer` は、適合性テストジョブが `native_widgets` のために駆動
する 5 番目のプラグインです。

## クライアント

`client` プラグインは、独自のセッション、独自のサーフェスを持つ独立
したチャットフロントエンドです。これは高リスクなケーパビリティであり、
[ローカルでインポートされたファイル](../5-publish/local-install.md)
には無条件で拒否されます。

> **`web-chat` は今もデーモンより先を行っていますが、`telegram-client` は
> もう違います。** クライアント経路のデーモン側の半分はまだ構築されていま
> せん: すべてのプラグインは `ClientType::PluginClient` として登録され、
> 認証インターセプターは `/astra.PluginHostService/` の外にあるあらゆる
> gRPC パスでこのアイデンティティを拒否します。そのため `web-chat` が対象
> として書かれている `DaemonClient` は、すべての呼び出しで
> `permission_denied` を返します。これは、今日エンドツーエンドで実行できる
> ものとしてではなく、クライアントプラグインの形 — サーフェス、イベント
> フロー、I18n — を読むために読んでください。`telegram-client` は、ホスト
> サービス上にあって実際に動く `Host::send_chat_message` へ書き直されまし
> た。そのために橋が手放したものは、README の最初の節にあります。
> [Rust SDK の `Daemon` セクション](../4-sdk/rust.md#daemon--sdk-には存在するがデーモンには拒否される)
> を参照してください。

| | 言語 | ケーパビリティ | これを読む理由 |
|---|---|---|---|
| [`telegram-client`](../../../examples/telegram-client/) | Rust | `client` | Telegram から送り、Astra の返信がストリームで戻る — 唯一動作するクライアント経路 |
| [`web-chat`](../../../examples/web-chat/) | Rust | `client` | Astra と話すブラウザウィンドウ。マルチクライアント同期が起きるのを見るためのものです |

## プラットフォーム

14 個のうちどれも `[platform]` ブロックを宣言していません。つまり、
デーモンは各プラグインをどこでも互換性があるとみなします — インタプ
リタ型の 4 つには正しいですが、*公開された*ネイティブプラグインは
これを絞り込むべきです。[プラットフォーム](../1-orientation/platforms.md)
を参照してください。

| 言語 | リリースが何をビルドするか |
|---|---|
| Rust(10 個) | `linux-x64`, `windows-x64` **と** `macos-arm64`、それぞれ 1 バンドルずつ |
| TypeScript(`json-tools`、`system-load`) | `noarch` バンドル 1 つ |
| Python(`text-utils`、`water-tracker`) | `noarch` バンドル 1 つ |

`doom` と `bad-apple` はさらにデータ — WebAssembly エンジン、数
メガバイトのフレーム — を出荷しており、その `SETUP.md` に、それが
どこから来て、どう再生成するかが書かれています。

## 何によってテストされているか

| レベル | 何が実行されるか | どのサンプルか |
|---|---|---|
| ユニット | SDK のインプロセスハーネス、各サンプル自身のテスト内で | `dice-roller`、`mock-stt`、`text-utils`、`json-tools`、`water-tracker`、`system-load` |
| ビルド | すべての CI 実行で、すべてのサンプルがビルドされる | 14 個すべて |
| 適合性 | `astra-plugin test` が実プロセスをモックデーモンに対して起動し、そのケーパビリティが含意するすべてのフックを駆動する | `dice-roller`、`mock-stt`、`tone-tts`、`companion`、`focus-timer` |

適合性の集合は、多様性のためではなく、フック表のカバレッジのために
選ばれています — tools/actions/triggers、STT の bidi ストリーム、
TTS、UI コントリビューション、ネイティブウィジェット。**`ai_provider` にはサンプルがなく、
そのためカバーされていません**。これは声に出して言う価値があります:
誰も名指ししないカバレッジの穴は、誰もが埋まっていると思い込む穴に
なります。

Python と TypeScript のサンプルはまだ適合性テストジョブに含まれて
いません。このページが以前挙げていた理由 — それらの SDK が公開されて
いないこと — は、公開された時点で事実ではなくなりました(README の
[Publication state](../../../README.md#publication-state) を参照)。ジョブはそれ以降拡張されていません。
`astra-plugin test` はプロセスを駆動するのであって、それがどの言語で
書かれたかを気にしません。

## 1 つを実行する

<!-- doctest: cli -->
```bash
cd examples/dice-roller
astra-plugin check --strict
astra-plugin test
astra-plugin dev
```

`dev` には実行中の Astra と開発者モードが必要です — 先に
[それが何を代償にするか](../5-publish/sideload.md) を読んでください。
