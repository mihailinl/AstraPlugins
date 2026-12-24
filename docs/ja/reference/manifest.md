> **これは翻訳です。** 正式な情報源は [docs/en](../../en/reference/manifest.md) です。内容に食い違いがある場合は英語版が優先されます。英語版のページは `tools/docgen/manifest.py` が生成しています。この翻訳は生成物ではなく手作業で保守されているスナップショットなので、英語版が再生成されたら手作業で訳し直してください。

# `plugin.toml` リファレンス

すべてのセクション、すべてのキー、そしてそれを拒否するすべてのもの。
[`astra-plugin-manifest`](../../../astra-plugin-cli/vendor/astra-plugin-manifest/src/manifest.rs)
— デーモンがあなたのマニフェストをパースするのに使うクレートで、この
リポジトリに vendor され、`tools/check-manifest-crate.sh` によって
Astra のコピーとバイト同一に保たれています — から生成されています。
このページと食い違うマニフェストの第 2 の定義は存在しません。

`plugin.toml` からパースされる完全なプラグインマニフェスト。

意図的に `deny_unknown_fields` では**ありません**: セクションはリリース
を重ねるごとに追加されており(`[permissions]` が最後に追加されたもの
です)、古いデーモンはプラグインを拒否するのではなく、知らないセクション
をスキップできなければなりません。`[capabilities]` は例外であり、その
理由は [`Capabilities`] のところで説明されています。

## セクション

| セクション | 必須 | 何を宣言するか |
|---|---|---|
| [`[plugin]`](#plugin) | **はい** | プラグインの識別情報とメタデータ。 |
| [`[entry]`](#entry) | **はい** | プラグインプロセスをどう起動するか。 |
| [`[capabilities]`](#capabilities) | いいえ | プラグインが**実装**するもの、デーモン→プラグイン。 |
| [`[permissions]`](#permissions) | いいえ | プラグインが**呼び出す**ことを要求するもの、プラグイン→デーモン — そしてこれは*要求*です。 |
| [`[config]`](#config) | いいえ | プラグイン設定用の JSON Schema(設定 UI を自動生成)。 |
| [`[dependencies]`](#dependencies) | いいえ | 文字列のテーブルで、それ自身のスキーマを持ちません。 |
| [`[platform]`](#platform) | いいえ | プラットフォーム要件 — `plugin.toml` 内の `[platform]`。 |
| [`[build]`](#build) | いいえ | `astra-plugin build` が追加するビルドメタデータ。 |
| [`[ui]`](#ui) | いいえ | plugin.toml で宣言される UI コントリビューションの定義。 |
| [`[[native_widgets]]`](#native_widgets) | いいえ | Astra のバーとアイランドに描くウィジェット(`[[native_widgets]]`)。プラグインが動く前から設定に一覧されます。`capabilities.native_widgets` と組で使います。 |
| [`[tools]`](#tools) | いいえ | **プラグインが自身のツールについて宣言する内容**（`[tools]`）。[`PluginManifest::tool_danger`] で読み取ります。 |

この Astra が知らないセクションは**保持され、拒否されません** —
セクションはリリースを重ねるごとに追加されており、古いデーモンはそれを
スキップできなければなりません。`[capabilities]` だけが唯一の例外であり、
その理由は下記のとおりです。
未知のトップレベルキーも保持されます。ただし、2 つの[予約済み](#予約済みのトップレベルキー)キーは例外です。

## 予約済みのトップレベルキー

すべてのテーブルより上に置かれるキーが 2 つあり、どちらも**予約済み**です。現在のプラグインはこれらを書かないか、すでにそうであるものを書きます。それ以外の値はすべて拒否されます。

| キー | 現在受け付けられるもの | それ以外を拒否するときのメッセージ |
|---|---|---|
| `kind` | 書かない、または `"plugin"` | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `requires` | 書かない、`[]`、`{}`、または `""` のような空白の文字列 | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |

文字列でない `kind` も拒否されます: `kind` must be a string such as "plugin", not &lt;type&gt;.

**`kind`.** **予約済み、フェイルクローズ: これがどの種類のワークショップ項目か。** 書かないか `"plugin"`。

ワークショップは他の種類（ゲーム連携、ライブラリ、キャラクター、アニメーションパック — `MARKETPLACE_PLAN.md`）も扱うようになり、それぞれが独自のインストーラーを持ちます。この構造体の残りの部分は未知のキーに対して意図的に寛容なので、これがなければ、種類の概念より前のビルドはゲーム連携の `kind = "game-integration"` をノイズとして読み、プラグインとしてインストールしてしまいます。[`check_reserved_keys`] は代わりにそれを拒否し、人が行動できる文を示します。

**`requires`.** **予約済み、フェイルクローズ: この項目が必要とする他の項目** (`[{ id, range }]`)。書かないか空。

このビルドにはリゾルバーが存在しないため、それを必要とする項目は正しくインストールできません: 依存関係なしにインストールすると、成功したように「見える」壊れたインストールになります。

**将来の項目の種類は告知されます。** Astra と `astra-plugin` のリリースがそれを受け付けるまで、他の値に出会ったツールはそれをノイズとして読むのではなく拒否します。このマニフェストはそれ以外の場所では知らないキーを保持するので、このルールのない読み手は将来のゲーム連携をプラグインとしてインストールし、必要な項目のない項目をインストールしてしまいます。デーモンはインストール時に拒否します。`astra-plugin check`、`build`、`publish`、`dev`、`test` は同じ文を "this version of the CLI" として述べて拒否し、`doctor` はそれを報告します。`astra-plugin new` はどちらのキーも書きません。

**`check_reserved_keys`.** 2 つの予約済みトップレベルキーを、マニフェストが読まれるあらゆる場所で同じように判定します: [`PluginManifest::from_str`] では生のドキュメントから（将来のマニフェストの残りがプラグインのものとしてパースできない場合でも拒否が優先されるように）、[`PluginManifest::validate`] ではパース済みの構造体から（直接デシリアライズする呼び出し元も対象になるように）。

`kind` がないか `"plugin"` なら通過し、他の種類は拒否されます。`requires` がない、空のリスト、空のテーブル、空の文字列なら通過し、それ以外は拒否されます。

## `[plugin]`

プラグインの識別情報とメタデータ。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `id` [†](#何が拒否されるか) | string | **はい** | — | — |
| `name` [†](#何が拒否されるか) | string | **はい** | — | — |
| `version` [†](#何が拒否されるか) | string | **はい** | — | — |
| `description` | string | いいえ | `""` | — |
| `author` | string | いいえ | `""` | — |
| `license` | string | いいえ | `""` | — |
| `homepage` | string | いいえ | `""` | — |
| `min_astra_version` [†](#何が拒否されるか) | string | いいえ | `""` | このプラグインが動作する最も古い Astra、semver バージョンとして(`"0.9.0"`)。 |
| `target` [†](#何が拒否されるか) | array of strings | いいえ | 空 | The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). |
| `call_timeout_secs` | integer | いいえ | なし | デーモンが `CallTool` / `ExecuteAction` を諦めるまで何秒待つか。 |

† マニフェストを完全に拒否するルールを持つ — 条件とメッセージについて
は [何が拒否されるか](#何が拒否されるか) を参照してください。

**`plugin.min_astra_version`。** このプラグインが動作する最も古い
Astra、semver バージョンとして(`"0.9.0"`)。空 = 要件なし。

その*構文*はどこでも [`PluginManifest::validate`] によって検証されます。
その*値*は、それを知っているビルドでのみ、実行中の Astra と比較されます
— [`crate::host_astra_version`] を参照してください。これは丸々 1 回の
リリースの間、パースされるだけで一度も読まれないフィールドとして存在
していました。そのため、ホストにインストールされていないデーモン機能
を必要とするプラグインは、一見きれいにインストールされてしまい、その
機能を必要とする呼び出しでだけ失敗し、ユーザーはそれを「このプラグイン
は壊れている」と読み取りました。

**`plugin.target`.** The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). The daemon's Link server reads it: a plugin learns WHICH game sent a Link event only when `target` names that game, and only for that game. A game the user added by hand (`local-…`) has a key that differs from machine to machine, so a plugin never names one. Empty = no game.

Validated by [`PluginManifest::validate`] everywhere, CLI included.

**`plugin.call_timeout_secs`。** デーモンが `CallTool` /
`ExecuteAction` を諦めるまで何秒待つか。`None` → デーモンの
`PLUGIN_CALL_TIMEOUT`。

長時間実行されるエージェントの前面に立つプラグインは、これを宣言しな
ければなりません: デーモンのデフォルトは意図的に「永遠」より低く設定
されており、自身の作業予算がそれを超えるプラグインは、そのサブプロセス
が実行を続けている間に結果を捨てられてしまいます(`coding-agents` は
180 秒のデフォルトを出荷しています)。これはプラグインごとの設定であり、
`McpServerConfig::timeout_secs` がサーバーごとであるのと同じです。

## `[entry]`

プラグインプロセスをどう起動するか。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `command` [†](#何が拒否されるか) | string | **はい** | — | — |
| `args` | array of strings | いいえ | 空 | — |
| `cwd` | string | いいえ | `.` | — |
| `runtimes` | array of strings | いいえ | 空 | — |

† マニフェストを完全に拒否するルールを持つ — 条件とメッセージについて
は [何が拒否されるか](#何が拒否されるか) を参照してください。

## `[capabilities]`

プラグインが**実装**するもの、デーモン→プラグイン。

**ここでの未知のキーはマニフェスト全体を失敗させます。** `Capabilities`
はセクションの中で唯一 `#[serde(deny_unknown_fields)]` です: これは
完全にオプトインの真偽値だけで構成されており、そうでなければタイポは
`false` とまったく同じように読め、プラグインは何も宣言していない状態
でインストールされてしまいます。これは仮定の話ではありません — 出荷
済みの 3 つのサンプルが、どのデーモンも持ったことのない名前
`ui_panels` を宣言してしまい、唯一の症状は `astra-plugin check` が
「No capabilities enabled」と出力することでした。

すべてのキーは真偽値であり、デフォルトは `false` です。右の列は
[`spec/hooks.yaml`](../../../spec/hooks.yaml) との結合です: その
ケーパビリティが少しでも機能するために、あなたのプラグインが提供しな
ければならないフックです。`optional` なフックはここには含まれません;
[`parity.md`](./parity.md) にはそのすべてがあります。

| キー | 実装が義務づけられるフック |
|---|---|
| `tools` | `ListTools`、`CallTool` |
| `tts` | `TtsSynthesize`、`TtsListVoices` |
| `stt` | `SttProcess`、`SttGetLanguages` |
| `wakeword` | なし |
| `ai_provider` | `AiComplete` |
| `web_search` | `WebSearch` |
| `image_provider` | `ImageGenerate` |
| `music_provider` | `MusicSubscribe`, `MusicControl` |
| `native_widgets` | `NativeWidgetSubscribe` |
| `client` | `SendChatMessage` |
| `actions` | `ExecuteAction`、`GetPluginActionTypes` |
| `triggers` | `GetPluginTriggerTypes`、`FireTrigger` |
| `ui_contributions` | `GetUiContributions` |
| `event_handlers` | `SubscribeEvents` |
| `dom_access` | なし |

**実在したことがない名前:**

- `ui_panels` → `ui_contributions`

## `[permissions]`

プラグインが**呼び出す**ことを要求するもの、プラグイン→デーモン —
そしてこれは*要求*です。

存在しないことは、常に許可されるブートストラップ集合(§5.6)を超える
ホスト RPC がないことを意味します。プラグインが実際に持つ集合は、
デーモンがその出所から解決するものであり、信頼レコードを持つプラグイン
に対しては、ここから読まれることは決してありません: マニフェストは
プラグイン自身のディレクトリにあり、プラグインはそれを書き込めます。

各キーはパーミッション id であり、各値はテーブルです。

この Astra が知らない id は保持され、無効化されます: 前方互換性の
ためであり、`permissions_hash` は 3 つの実装によってこれらのバイト列
に対して計算されるため、認識できないキーを落とすリーダーは、何に署名
されたかについて他の 2 つと食い違ってしまいます。

| Id | ゲートする対象 | 独自の同意チェックボックス | ローカルインポートで拒否される | 何を許可するか |
|---|---|---|---|---|
| `fire_trigger` | `FireTrigger` | なし | なし | ユーザーが保存した自動化を実行する。 |
| `subscribe_events` | `SubscribeEvents` | なし | なし | デーモンイベントを受信する。 |
| `set_variable` | `SetVariable` | なし | なし | デーモンの変数コンテキストに書き込む(呼び出したプラグインの名前空間に限定)。 |
| `send_chat_message` | `SendChatMessage` | **あり** | **あり** | AI のターンを駆動する。 |
| `push_to_ui` | `PushToUi` | **あり** | なし | Astra ウィンドウにイベントを push する。 |
| `set_theme_contribution` | `SetThemeContribution` | **あり** | **あり** | アプリ全体のスタイルを変更する。 |
| `dom_access` | — | **あり** | **あり** | ユーザーの会話とすべての他プラグインのインターフェースへのアクセスを伴い、Astra ウィンドウ内でプラグイン自身のコードを実行する。 |
| `client` | — | **あり** | **あり** | クライアントフロントエンド(独自のチャットサーフェス、独自のセッション)として振る舞う。 |
| `read_ai_settings` | `GetAiSettings` | なし | なし | ユーザーのチャットのプロバイダー、モデル、エンドポイントを読む(キーは含まない)。 |
| `speak` | `Speak`, `StopSpeaking` | **あり** | なし | プラグイン自身の言葉を Astra の声で読み上げる。 |
| `read_user_identity` | `GetUserIdentity` | なし | なし | このインストールとサインイン中のアカウントの、このプラグイン専用に作られた仮名 ID(アカウント自身の id、名前、ハードウェアのシリアル番号であることは決してない)。 |
| `receive_attachments` | — | **あり** | なし | ターンが応答するメッセージに人が添付した画像を、`wants_attachments` を宣言したこのプラグインのツールに渡す (`PluginCallToolRequest.attachments`)。 |
| `request_settings_change` | `RequestSettingsChange` | なし | なし | Astra の設定の一部を変えるよう本人に「頼む」(頼めるのはアシスタント自身が変更できる設定だけ)。 |
| `propose_commands` | `ProposeCommand` | **あり** | なし | 残してもらうコマンドを本人に「提案する」(ポータブルなコマンドで、Workshop のコマンドと同じように読まれる)。 |

*Gates* は、[`spec/hooks.yaml`](../../../spec/hooks.yaml) から、その
パーミッションなしではデーモンが拒否するホスト RPC です; パリティ
ルール R6 は、この列を、`require_permission` が参照するテーブルである
デーモン自身の `HOST_RPC_PERMISSIONS` と照合します。空のセルは、どの
RPC もゲートしないパーミッションです: `dom_access` は UI コントリビュー
ションがどう描画されるかを決め、`client` はケーパビリティの上限であり、
`receive_attachments` はデーモンがツールに何を送るか
(`PluginCallToolRequest.attachments`) を決めます。

*Refused to a local import* は、ユーザーがストアからインストールする
のではなく手動でインポートした `.astraplugin` ファイルに対する上限
です: これらの id は、警告されるのではなく無条件に落とされます。開発者
モードでロードされたソースディレクトリは意図的に上限を設けられて
いません — これは UI プラグインの作成用ループです。

### パーミッションキーの値

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `reason` | string | いいえ | `""` | 作者自身の言葉であり、アプリが所有するラベルに*従属する*形で描画されます(§4.3: 引用符付き、プレーンテキスト、140 文字以下、常に「The author says:」というプレフィックス付き)。 |
| `types` | array of strings | いいえ | 空 | `subscribe_events.types` — 要求されるイベント種別。 |
| `scopes` | array of strings | いいえ | 空 | `set_variable.scopes` — `"plugin"` / `"session"` / `"persistent"`。 |

**`<permission>.reason`。** 作者自身の言葉であり、アプリが所有する
ラベルに*従属する*形で描画されます(§4.3: 引用符付き、プレーンテキスト、
140 文字以下、常に「The author says:」というプレフィックス付き)。これは
決してラベル自体ではありません — 文言の修正は Astra とともに出荷され、
リスト掲載によって作成可能であってはいけません。

**`<permission>.types`。** `subscribe_events.types` — 要求される
イベント種別。

**許可リストであり、空のリストは何も許可しません。**
[`Permissions::event_types`] を参照してください。

**`<permission>.scopes`。** `set_variable.scopes` — `"plugin"` /
`"session"` / `"persistent"`。予約されています; デーモンは今日、すべて
のプラグインの書き込みをプラグイン id で名前空間分けしているため、
これはまだ何も絞り込みません。それでもパースされるのは、これを宣言する
マニフェストがどこでも同じようにハッシュされるようにするためです。

**`fire_trigger`。** `PluginHostService.FireTrigger` — ユーザーが保存
した自動化を実行する。

**`subscribe_events`。** `PluginHostService.SubscribeEvents` —
デーモンイベントを受信する。

引数を運びます: [`PermissionRequest::types`] はイベント種別の
**許可リスト**であり、プラグインが送るフィルタによってではなく、
デーモンによって強制されます。それがなければ、`speech_recognized`
— ユーザーの書き起こしを運ぶもの — を含む、すべてのイベントをすべての
購読者が受信していました。

**`set_variable`。** `PluginHostService.SetVariable` — デーモンの変数
コンテキストに書き込む(呼び出したプラグインの名前空間に限定)。

**`send_chat_message`。** `PluginHostService.SendChatMessage` — AI の
ターンを駆動する。**高リスク。**

**`push_to_ui`。** `PluginHostService.PushToUi` — Astra ウィンドウに
イベントを push する。**高リスク。**

**`set_theme_contribution`。** `PluginHostService.SetThemeContribution`
— アプリ全体のスタイルを変更する。**高リスク。**

**`dom_access`。** ユーザーの会話とすべての他プラグインのインター
フェースへのアクセスを伴い、Astra ウィンドウ内でプラグイン自身のコード
を実行する。**高リスクであり、§4.3 が第 2 画面を与える唯一のもの。**

**`client`。** クライアントフロントエンド(独自のチャットサーフェス、
独自のセッション)として振る舞う。**高リスク。**

**`read_ai_settings`。** `PluginHostService.GetAiSettings` — ユーザーのチャットのプロバイダー、モデル、エンドポイントを読む(キーは含まない)。高リスクではなく、Tier 2 でも拒否されない: ユーザーのモデルを呼ぶプラグインが、Astra のファイルを読まずにその場所を知るための手段であり、高く値付けすれば誠実なプラグインを `settings.json` に押し戻してしまう。

**`speak`。** `PluginHostService.Speak` / `StopSpeaking` — プラグイン自身の言葉を Astra の声で読み上げる。**高リスク:** それは Astra の言葉として聞こえる。Tier 2 でも拒否されない: アナウンスはプラグインが望むごく普通のことであり、チェックボックスがその判断である。

**`read_user_identity`。** `PluginHostService.GetUserIdentity` — このインストールとサインイン中のアカウントの、このプラグイン専用に作られた仮名 ID(アカウント自身の id、名前、ハードウェアのシリアル番号であることは決してない)。高リスクではなく、Tier 2 でも拒否されない: マシンのシリアル番号に代わる誠実な手段であり、高く値付けすれば、人ごとに利用を制限するプラグインをシリアル番号へ押し戻してしまう。

**`receive_attachments`。** ターンが応答するメッセージに人が添付した画像を、`wants_attachments` を宣言したこのプラグインのツールに渡します (`PluginCallToolRequest.attachments`)。ホスト RPC ではありません: デーモンが送るもので、会話が引き起こした呼び出しでだけ送られます。**高リスク:** 人の写真がサードパーティのコードに届きます。ティア 2 では拒否されません: `speak` と同じく、チェックボックスが判断です。

**`request_settings_change`。** `PluginHostService.RequestSettingsChange` — Astra の設定の一部を変えるよう本人に「頼む」(頼めるのはアシスタント自身が変更できる設定だけ)。リクエストのたびに本人が応答するカードが出て、各設定の今の値と変更後の値、プラグインの理由を見せます。本人が許可しない限り何も変わりません。高リスクではなく、ティア 2 でも拒否されません: 毎回のカードそのものが同意であり、代わりに `settings.json` を書き換えていたプラグインは誰にも尋ねていなかったからです。

**`propose_commands`。** `PluginHostService.ProposeCommand` — 残してもらうコマンドを本人に「提案する」(ポータブルなコマンドで、Workshop のコマンドと同じように読まれる)。提案のたびにカードが出て、コマンドが残されるのはそのシートからだけです。シートにはすべてのトリガーとすべての手順が表示されます。**高リスク:** 残されたコマンドは後で、そのトリガーによって、Astra の権限で実行されます — インストール時に専用のチェックボックスを設けるに値します。ティア 2 では拒否されません: 毎回のシートそのものが決定だからです。

## `[config]`

プラグイン設定用の JSON Schema(設定 UI を自動生成)。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `schema` | string | **はい** | — | 文字列としての JSON Schema。 |

## `[dependencies]`

`name = "バージョン要件"` の自由なテーブルです。両方の半分とも文字列で
あり、クレートはそれらをそのまま読みます — `HashMap<String, String>`、
スキーマなし、解決なし、そしてこれから何かがインストールされることは
ありません。`astra-plugin check` は宣言されているものを一覧表示し、
要件が空の場合に警告します; それがその効果のすべてです。

## `[platform]`

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `os` | array of strings | いいえ | 空 | — |
| `arch` | array of strings | いいえ | 空 | — |

**`KNOWN_OS_VALUES`** — `linux`、`windows`、`macos`

`[platform] os = [...]` が名指しできる `os` の値、[`current_platform`]
が話す語彙内で。

Astra がデーモンを出荷しているセットよりも広い範囲です: `os =
["macos"]` を宣言することは、ホストが存在するという主張ではなく、
プラグインについての主張です。それを拒否するバリデータは、正しい
マニフェストを拒否してしまうことになります。

**`KNOWN_ARCH_VALUES`** — `x86_64`、`aarch64`

`[platform] arch = [...]` が名指しできる `arch` の値。

**`RESERVED_PLATFORM_KEYS`** — `linux-x64`、`windows-x64`、`macos-arm64`、`linux-arm64`、`windows-arm64`、`macos-x64`、`noarch`

レジストリのスキーマが予約しているすべてのアーティファクトキーで、
ジェネレータがそれらを発行すべき順序どおりです。

これらのうちどれを*実行中のデーモン*が受け入れるかを決めるのは
[`platform_key_for`] だけであり、それは 2 つを受け入れます。残りが
予約されているのは、Astra が後にそれらのホストを出荷したときにインデ
ックス形式を変更せずに済むようにするためであり、レジストリのバリデータ
がタイポ(`mac-arm64`、`linux-amd64`)を、どのデーモンも参照することの
ないキーを書き込むのではなく拒否できるようにするためです。

**予約されていることはサポートされていることを意味しません。** Astra は x86_64 の Linux と Windows、および 0.2.8 以降は Apple Silicon の macOS(`macos-arm64`)向けにデーモンを出荷します。Intel Mac や arm64 の Linux/Windows 向けのデーモンはビルドしないため、`macos-x64`、`linux-arm64`、`windows-arm64` の下で公開されたバンドルには実行するホストがありません。これらを出力するジェネレーターは、誰もインストールできないファイルを公開していることになります。

`noarch` はインタプリタ型言語(TypeScript、Python)のケースです。ここでは
バリデータのために予約されていますが、デーモンはこれを**参照しません**:
バンドル仕様に従い、インデックスはサポートされているすべてのプラット
フォームキーの下に同じ URL とダイジェストを書き込むため、`noarch`
バンドルは他のものと同様に `linux-x64` / `windows-x64` / `macos-arm64` の下で見つかり
ます。

デーモンの実行時経路のどこもこのリストを読みません — これを消費する
のはレジストリリポジトリ内のインデックスジェネレータ、CLI の
`check`、そして両方の半分を正直に保つ下のテストです。これは、これらの
キーのどれが本物かを決める関数の隣にあります。なぜなら、その 2 つの
事実を一緒に読めるのはそこだけだからです。

## `[build]`

`astra-plugin build` が追加するビルドメタデータ。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `bundled` | boolean | いいえ | `false` | — |
| `language` | string | いいえ | `""` | — |
| `python_version` | string | いいえ | `""` | — |
| `requirements_lock` | string | いいえ | `""` | — |

## `[ui]`

plugin.toml で宣言される UI コントリビューションの定義。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `contributions` | array of tables | いいえ | 空 | — |

### `[[ui.contributions]]`

マニフェストからの静的な UI コントリビューション定義。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `id` | string | **はい** | — | — |
| `slot` | string | いいえ | `""` | — |
| `css_target` | string | いいえ | `""` | — |
| `position` | string | いいえ | `""` | — |
| `url` | string | いいえ | `""` | — |
| `label` | string | いいえ | `""` | — |
| `icon_svg` | string | いいえ | `""` | — |
| `width` | integer | いいえ | `0` | — |
| `height` | integer | いいえ | `0` | — |
| `transparent` | boolean | いいえ | `false` | — |
| `pointer_events` | boolean | いいえ | `true` | — |
| `z_index` | integer | いいえ | `0` | — |
| `props` | table of strings | いいえ | 空 | — |

## `[[native_widgets]]`

Astra のバーとアイランドに描くウィジェット(`[[native_widgets]]`)。プラグインが動く前から設定に一覧されます。`capabilities.native_widgets` と組で使います。

プラグインが描く 1 つのウィジェット(`[[native_widgets]]`)。

| キー | 型 | 必須 | デフォルト | 何であるか |
|---|---|---|---|---|
| `id` | string | **はい** | — | 小文字、数字、ハイフン。プラグイン内で一意。 |
| `name` | string | **はい** | — | 設定での呼び名。 |
| `formats` | array of strings | **はい** | — | [`NATIVE_WIDGET_FORMATS`] のうちから。`flyout` 以外を少なくとも 1 つ。 |

## `[tools]`

**プラグインが自身のツールについて宣言する内容**（`[tools]`）。[`PluginManifest::tool_danger`] で読み取ります。意図的に生の TOML として保持します。このビルドが理解できない値はエントリ単位で無視され、マニフェスト全体が解析不能になることはありません。`[tools.danger]` のタイプミスで失うのはその宣言ひとつであり、プラグインではありません。

現在は 1 つのテーブル `[tools.danger]`（ツール名 → `"low"`）を持ちます。これは申告であり、ルールの半分にすぎません。デーモンが宣言された `low` を認めるのは、モデレーターがレビューしたカタログのリリースに限られます（マニフェストはレビュー済みバンドルに含まれるため、実行中のプラグインが後から申告を引き上げることはできません）。それ以外では、プラグインのツールはすべて `High` です。

### `[tools.danger]`

ツール名 → `"low"` のテーブル。`"low"` はプラグインが宣言できる唯一のレベルです。名前はプラグインが登録するツール名で、`plugin__<id>__` 接頭辞は付けません。

```toml
[tools.danger]
read_board = "low"
```

意図的に寛容です。それ以外の値はそのエントリだけが無視され、ログに 1 行出力されますが、マニフェストは読み込まれます。`[tools]` の下のその他のキーは新しい Astra のもので、スキップされます。Astra が宣言されたレベルを認めるのはモデレーターがレビューしたカタログのリリースだけで、それ以外ではプラグインのツールはこれまでどおり確認を求めます。

## 何が拒否されるか

`PluginManifest::validate` が生成し得るすべての拒否、それを引き起こす
条件とともに。条件は Rust の式そのものです: `plugin.id` はパスの一部
になります — `<plugins_dir>/<id>/`、これは作成され、後で
`remove_dir_all` されます — そのため、文字集合ルールを言い換えることは
このページが進んでやることではありません。
最初の 3 つは予約済みキーで、そのルールは `match` であるため言葉で記述しています。これらは他のどの行よりも先に検査されます。

| マニフェストが拒否される条件 | メッセージ |
|---|---|
| `kind` が `"plugin"` 以外の文字列 ([予約済み](#予約済みのトップレベルキー)) | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `kind` が文字列でない ([予約済み](#予約済みのトップレベルキー)) | `kind` must be a string such as "plugin", not &lt;type&gt; |
| `requires` が空でない ([予約済み](#予約済みのトップレベルキー)) | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |
| `target.len() > MAX_TARGETS` | plugin.target names {} games; at most {MAX_TARGETS} are allowed |
| `target[..i].contains(key)` | plugin.target names '{key}' twice |
| `matches!(spelling, Some(GameKeySpelling::Local))` | plugin.target '{key}' is a game added by hand; its key differs from machine to machine, so a plugin cannot name it |
| `spelling.is_none() \|\| key.starts_with('0')` | plugin.target '{key}' is not a game key a plugin may name (expected {SPELLINGS}) |
| `!id_ok` | native_widgets: id '{}' must be 1-32 lowercase letters, digits or hyphens |
| `name.is_empty() \|\| name.chars().count() > 40` | native_widgets '{}': a name of 1-40 characters |
| `let Some(bad) = self.formats.iter().find(\|f\| !NATIVE_WIDGET_FORMATS.contains(&f.as_str()))` | native_widgets '{}': unknown format '{bad}' (one of {}) |
| `!self.formats.iter().any(\|f\| f != "flyout")` | native_widgets '{}': at least one format to show it in (bar.s, bar.m, bar.l, island.s, island.m, island.l) |
| `self.plugin.id.is_empty()` | plugin.id is required |
| `self.plugin.name.is_empty()` | plugin.name is required |
| `self.plugin.version.is_empty()` | plugin.version is required |
| `self.entry.command.is_empty()` | entry.command is required |
| `!self.plugin.id.chars().all(\|c\| c.is_ascii_lowercase() \|\| c.is_ascii_digit() \|\| c == '-')` | plugin.id must be lowercase alphanumeric with hyphens: '{}' |
| `self.plugin.id.ends_with('.') \|\| self.plugin.id.ends_with(' ')` | plugin.id must not end with a dot or space: '{}' |
| `is_reserved_device_name(&self.plugin.id)` | plugin.id '{}' is a reserved Windows device name |
| `self.native_widgets.len() > 16` | at most 16 [[native_widgets]] |
| `!seen.insert(widget.id.as_str())` | native_widgets: the id '{}' is declared twice |
| `not (running >= required)` | Plugin '{}' requires Astra {} or newer, but this is Astra {}. Update Astra, or install a build of the plugin that supports {}. |
| ``semver::Version::parse(required)` returns Err` | plugin.min_astra_version '{}' is not a semver version (expected e.g. "0.9.0") |

`min_astra_version` は、2 つの半分を持つ唯一のルールです。その**構文**
は `astra-plugin check` を含むあらゆる場所でチェックされます: semver
バージョンでない値は、何も制約しない宣言済みの制約です。その**値**は、
それ自身が Astra であるビルドでのみ比較されます — より新しいデーモン
を対象としているという理由でツールがプラグインを見ることを拒否する
のは、ナンセンスだからです。
