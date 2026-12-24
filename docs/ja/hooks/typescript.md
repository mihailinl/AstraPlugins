> **これは翻訳です。** 正式な情報源は [docs/en](../../en/hooks/typescript.md) です。内容に食い違いがある場合は英語版が優先されます。英語版のページは `tools/parity/gen.py` が生成しています。この翻訳は生成物ではなく手作業で保守されているスナップショットなので、英語版が再生成されたら手作業で訳し直してください。

# TypeScript SDK — フック表

プロトコル **1**。TypeScript SDK が結びつけられるすべてのフックと、
実際に結びつけているかどうか。
[`spec/hooks.yaml`](../../../spec/hooks.yaml) から生成されています;
言語横断のビューは [`parity.md`](../parity.md) です。

## PluginCapabilityService — デーモン → プラグイン

これらはあなたが実装し、デーモンが呼び出します。

| RPC | Capability | Req | Stream | Status | 何をするか |
|---|---|---|---|---|---|
| `ListTools` | `tools` | required | unary | stable | このプラグインがモデルに提供するツールのスキーマ。起動時に一度読まれます。 |
| `CallTool` | `tools` | required | unary | stable | モデルに代わって 1 回のツール呼び出しを実行し、その結果を返します。 |
| `TtsSynthesize` | `tts` | required | unary | stable | 発話 1 件を合成し、バッファ全体を返します。 |
| `TtsSynthesizeStream` | `tts` | optional | server | stable | 発話 1 件を、初回音声のレイテンシのためにチャンクストリームとして合成します。 |
| `TtsListVoices` | `tts` | required | unary | stable | このプロバイダが Voice 設定のピッカーに公開する音声。 |
| `TtsGetConfigFields` | `tts` | optional | unary | stable | Voice ページで DynamicField によって描画される、追加の TTS 設定フィールド。 |
| `TtsActivate` | `tts` | optional | unary | stable | ライセンス済みボイスのコンテンツキーを、1 回限りのマシン固定シーリングのために渡します。 |
| `SttProcess` | `stt` | required | bidi | stable | 音声チャンクが入り、書き起こしイベントが出ます。単発とストリーミング両方の STT を担います。 |
| `SttGetLanguages` | `stt` | required | unary | stable | この認識器が受け付ける言語コード。 |
| `SttGetConfigFields` | `stt` | optional | unary | stable | Voice ページで DynamicField によって描画される、追加の STT 設定フィールド。 |
| `SttLoad` | `stt` | optional | unary | stable | デーモンが解決したパスと GPU 切り替えとともに、認識器モデルをロードします。 |
| `SttUnload` | `stt` | optional | unary | stable | 認識器モデルを解放し、アイドル時アンロードが実際に VRAM を解放するようにします。 |
| `SttGetLoadState` | `stt` | optional | unary | stable | デーモンがアイドル時アンロードを駆動できるよう、Loaded / NotLoaded / NotNeeded を報告します。 |
| `AiComplete` | `ai_provider` | required | server | stable | モデルの補完をストリームします。プラグインが AI プロバイダになれる唯一の方法です。 |
| `AiGetModels` | `ai_provider` | optional | unary | stable | このプロバイダが動かせるモデルと、それぞれをどう動かしてほしいか(ヒント)を、Astra のモデル選択のために一覧します。 |
| `WebSearch` | `web_search` | required | unary | stable | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | required | unary | stable | アシスタントの generate_image ツールのために画像を 1 枚描きます。ユーザーが選んだ画像プロバイダとして、またはプラグインがチャットの AI プロバイダである間は最初に呼ばれます。 |
| `ImageGetModels` | `image_provider` | optional | unary | stable | このプロバイダが提供する画像モデルを選択画面のために一覧し、そのうちどれが編集用の画像を受け取るかを示します。 |
| `MusicSubscribe` | `music_provider` | required | server | stable | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | required | unary | stable | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | optional | unary | stable | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | optional | unary | stable | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | optional | unary | stable | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | required | server | stable | プラグインが Astra のタスクバーとアイランドに描くウィジェットのツリー(データとしての GPUI の部品)を、セット全体のストリームとして、変更のたびに 1 つずつ送ります。 |
| `NativeWidgetAction` | `native_widgets` | optional | unary | stable | プラグインのウィジェットのどれかへのクリック(値なし)またはホイールの回転(値: ノッチ数、上が +)。ツリーが付けた on_click / on_wheel の名前が付きます。 |
| `ExecuteAction` | `actions` | required | unary | stable | このプラグインが提供したコマンドステップアクションを 1 回実行します。 |
| `GetPluginActionTypes` | `actions` | required | unary | stable | このプラグインがコマンドエディタに追加するアクション種別。起動時に読まれます。 |
| `GetPluginTriggerTypes` | `triggers` | required | unary | stable | このプラグインがコマンドエディタに追加するトリガー種別。起動時に読まれます。 |
| `OnActiveTriggers` | `triggers` | optional | unary | stable | このプラグインのトリガー種別のうち、あるコマンドが現在listenしているものはどれか。 |
| `GetUiContributions` | `ui_contributions` | required | unary | stable | このプラグインが Astra ウィンドウ内に描画するページ、スロット、オーバーレイ、エフェクト。 |
| `CallFromUi` | `ui_contributions` | optional | unary | stable | このプラグイン自身の iframe からそのバックエンドへのメソッド呼び出し。 |
| `OnConfigChanged` | `core` | optional | unary | stable | ユーザーが新しい設定を保存しました。設定全体を JSON として渡します。 |
| `OnLanguageChanged` | `core` | optional | unary | stable | Astra UI の言語が変わりました。ユーザーに見えるものを再描画してください。 |
| `Shutdown` | `core` | required | unary | stable | きれいに停止します。猶予期間の後、プロセスグループは kill されます。 |
| `HealthCheck` | `core` | required | unary | stable | 15 秒ごとの生存確認です。 |

## PluginHostService — プラグイン → デーモン

これらはデーモンが実装し、あなたが呼び出します。

**ここでは Capability だけでは不十分です。** これらはあなたがデーモンに
対して行う呼び出しであり、デーモンは*許可された*パーミッション集合
(§5.6)に基づいてそれに応答します。ケーパビリティを宣言することは、
その呼び出しがどの機能に属するかを述べるものであり、パーミッションを
宣言することは、ユーザーが何に同意するかを述べるものです。ケーパビリティ
だけを宣言したプラグインは、ユーザーのマシン上で `permission_denied`
を受け取ります。`none` は、どのプラグインでも常にそれを呼び出せることを
意味します。

| RPC | Capability | Permission | Req | Stream | Status | 何をするか |
|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | required | unary | stable | ハンドシェイクです。spawn トークンを証明し、プラグインごとのセッショントークンを受け取ります。 |
| `GetPluginSelfConfig` | `core` | `none` | optional | unary | stable | このプラグイン自身の永続化された設定を読みます。 |
| `PluginLog` | `core` | `none` | optional | unary | stable | プラグインのログペインが読むデーモンログバッファに 1 行書き込みます。 |
| `GetDaemonInfo` | `core` | `none` | optional | unary | stable | デーモンのバージョン、状態、gRPC ポート。 |
| `SetVariable` | `core` | `set_variable` | optional | unary | stable | コマンドや他のプラグインが読める変数を公開します。 |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | required | server | stable | フィルタされたデーモンイベントストリームです。event_handlers ケーパビリティのすべてです。 |
| `FireTrigger` | `triggers` | `fire_trigger` | required | unary | stable | このプラグインのトリガー種別の 1 つを発火し、listenしているコマンドを実行します。 |
| `SendChatMessage` | `client` | `send_chat_message` | required | server | stable | このプラグインとしてチャットメッセージを送信し、アシスタントの返信をストリームで受け取ります。 |
| `PushToUi` | `ui_contributions` | `push_to_ui` | optional | unary | stable | このプラグイン自身の iframe にイベントを push します — CallFromUi の戻り経路です。 |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | unary | stable | ユーザーのチャットのプロバイダー、モデル、エンドポイント(キーは含まない)。プラグインが Astra のファイルを読まずに済む。 |
| `Speak` | `core` | `speak` | optional | unary | stable | プラグイン自身の言葉を Astra の声で読み上げます。言い終えた、止められた、または拒否された時点で応答します。 |
| `StopSpeaking` | `core` | `speak` | optional | unary | stable | このプラグインが言わせようとしたもの — 鳴っているものもキューにあるものも — をすべて止め、Astra が話している他のものは何も止めません。 |
| `GetUserIdentity` | `core` | `read_user_identity` | optional | unary | stable | このインストールとサインイン中のアカウントの、このプラグイン専用に作られた仮名 ID。アカウント自身の id、名前、メールアドレス、ハードウェアのシリアル番号であることは決してありません。 |
| `RequestSettingsChange` | `core` | `request_settings_change` | optional | unary | stable | Astra の設定の一部を変えるよう、本人が応答するカードで頼みます — 頼めるのはアシスタント自身が変更できる設定だけ。本人が許可しない限り何も変わりません。 |
| `ProposeCommand` | `core` | `propose_commands` | optional | unary | stable | 持ち運べるコマンドを 1 つ、このプラグイン自身のキーで本人に「提案」します。本人がそれを残せるのは Astra の Workshop のシートからだけで、そこにはすべてのトリガーと手順が表示されます。 |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | optional | unary | stable | アクティブな Astra テーマに色、壁紙、シェーダーを提供します。 |

## ギャップ

なし。TypeScript SDK は仕様内のすべてのフックを結びつけています。
