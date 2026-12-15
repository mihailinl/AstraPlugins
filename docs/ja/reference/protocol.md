> **これは翻訳です。** 正式な情報源は [docs/en](../../en/reference/protocol.md) です。内容に食い違いがある場合は英語版が優先されます。英語版のページは `tools/docgen/protocol.py` が生成しています。この翻訳は生成物ではなく手作業で保守されているスナップショットなので、英語版が再生成されたら手作業で訳し直してください。

# プロトコルリファレンス

プロトコル世代 **1**。10 個のサービス、209 個の RPC。出典:
[`proto/plugin.proto`](../../../proto/plugin.proto)、Astra の
`astra.proto` から生成された一部(`surface-sha256: 69c09e77ff7384bb…`
— このページが説明しているプラグイン向け本体のダイジェスト)、
[`proto/PROTO_VERSION`](../../../proto/PROTO_VERSION)
によって `sha256:c517a6e3897ccb92…` に固定されています。3 つの SDK
それぞれに vendor されたコピーはすべて同じハッシュを持っています;
`tools/check-proto.sh` がそれを保証します。

## 3 つのプラグインサービス

| サービス | 方向 | RPC 数 | 誰が提供するか |
|---|---|---|---|
| [`PluginCapabilityService`](#plugincapabilityservice) | デーモン → プラグイン | 35 | あなたのプラグイン |
| [`PluginHostService`](#pluginhostservice) | プラグイン → デーモン | 16 | デーモン |
| [`PluginService`](#pluginservice) | UI → デーモン | 26 | デーモン |

プロトコル世代が契約です。プラグインはそれを
`PluginRegisterRequest.protocol_version` で送信し、デーモンは
`PluginRegisterResponse.min_supported_protocol` で自身の下限を答え
ます; `sdk_name` と `sdk_version` はトリアージのために添えられている
だけで、何もゲートしません。

## PluginCapabilityService

**あなたのプラグインがこれを提供します。** デーモンがクライアントです:
ツールを実行させたり、音声を合成させたり、イベントを渡すために呼び
込みます。ここにあるすべての RPC はあなたが実装するフックであり、
`UNIMPLEMENTED` はエラーではなく、プロトコルにおける*このプラグインは
そのフックを持っていない*という言葉です。

| RPC | Capability | Request | Response | Stream | Routed | 何をするか |
|---|---|---|---|---|---|---|
| `ListTools` | `tools` | `Empty` | `PluginToolListResponse` | unary | live | このプラグインがモデルに提供するツールのスキーマ。起動時に一度読まれます。 |
| `CallTool` | `tools` | `PluginCallToolRequest` | `PluginCallToolResponse` | unary | live | モデルに代わって 1 回のツール呼び出しを実行し、その結果を返します。 |
| `TtsSynthesize` | `tts` | `PluginTtsSynthesizeRequest` | `PluginTtsSynthesizeResponse` | unary | live | 発話 1 件を合成し、バッファ全体を返します。 |
| `TtsSynthesizeStream` | `tts` | `PluginTtsSynthesizeRequest` | `PluginAudioChunk` | server | unrouted | 発話 1 件を、初回音声のレイテンシのためにチャンクストリームとして合成します。 |
| `TtsListVoices` | `tts` | `Empty` | `PluginTtsVoicesResponse` | unary | live | このプロバイダが Voice 設定のピッカーに公開する音声。 |
| `TtsGetConfigFields` | `tts` | `Empty` | `PluginConfigFieldsResponse` | unary | live | Voice ページで DynamicField によって描画される、追加の TTS 設定フィールド。 |
| `TtsActivate` | `tts` | `PluginTtsActivateRequest` | `PluginTtsActivateResponse` | unary | unrouted | ライセンス済みボイスのコンテンツキーを、1 回限りのマシン固定シーリングのために渡します。 |
| `SttProcess` | `stt` | `PluginAudioChunk` | `PluginSttEvent` | bidi | live | 音声チャンクが入り、書き起こしイベントが出ます。単発とストリーミング両方の STT を担います。 |
| `SttGetLanguages` | `stt` | `Empty` | `PluginSttLanguagesResponse` | unary | live | この認識器が受け付ける言語コード。 |
| `SttGetConfigFields` | `stt` | `Empty` | `PluginConfigFieldsResponse` | unary | live | Voice ページで DynamicField によって描画される、追加の STT 設定フィールド。 |
| `SttLoad` | `stt` | `SttLoadRequest` | `Empty` | unary | live | デーモンが解決したパスと GPU 切り替えとともに、認識器モデルをロードします。 |
| `SttUnload` | `stt` | `Empty` | `Empty` | unary | live | 認識器モデルを解放し、アイドル時アンロードが実際に VRAM を解放するようにします。 |
| `SttGetLoadState` | `stt` | `Empty` | `SttLoadStateResponse` | unary | live | デーモンがアイドル時アンロードを駆動できるよう、Loaded / NotLoaded / NotNeeded を報告します。 |
| `AiComplete` | `ai_provider` | `PluginAiCompleteRequest` | `PluginAiStreamChunk` | server | live | モデルの補完をストリームします。プラグインが AI プロバイダになれる唯一の方法です。 |
| `AiGetModels` | `ai_provider` | `Empty` | `PluginAiModelsResponse` | unary | live | このプロバイダが動かせるモデルと、それぞれをどう動かしてほしいか(ヒント)を、Astra のモデル選択のために一覧します。 |
| `WebSearch` | `web_search` | `PluginWebSearchRequest` | `PluginWebSearchResponse` | unary | live | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | `PluginImageGenerateRequest` | `PluginImageGenerateResponse` | unary | live | アシスタントの generate_image ツールのために画像を 1 枚描きます。ユーザーが選んだ画像プロバイダとして、またはプラグインがチャットの AI プロバイダである間は最初に呼ばれます。 |
| `ImageGetModels` | `image_provider` | `Empty` | `PluginImageModelsResponse` | unary | live | このプロバイダが提供する画像モデルを選択画面のために一覧し、そのうちどれが編集用の画像を受け取るかを示します。 |
| `MusicSubscribe` | `music_provider` | `Empty` | `PluginMusicSnapshot` | server | live | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | `PluginMusicControlRequest` | `PluginMusicResult` | unary | live | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | `PluginMusicQueueRequest` | `PluginMusicQueueResponse` | unary | live | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | `PluginMusicSearchRequest` | `PluginMusicSearchResponse` | unary | live | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | `PluginMusicPlayRequest` | `PluginMusicPlayResponse` | unary | live | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | `Empty` | `PluginNativeWidgets` | server | live | プラグインが Astra のタスクバーとアイランドに描くウィジェットのツリー(データとしての GPUI の部品)を、セット全体のストリームとして、変更のたびに 1 つずつ送ります。 |
| `NativeWidgetAction` | `native_widgets` | `PluginNativeWidgetAction` | `Empty` | unary | live | プラグインのウィジェットのどれかへのクリック(値なし)またはホイールの回転(値: ノッチ数、上が +)。ツリーが付けた on_click / on_wheel の名前が付きます。 |
| `ExecuteAction` | `actions` | `PluginExecuteActionRequest` | `PluginExecuteActionResponse` | unary | live | このプラグインが提供したコマンドステップアクションを 1 回実行します。 |
| `GetPluginActionTypes` | `actions` | `Empty` | `PluginActionTypesResponse` | unary | live | このプラグインがコマンドエディタに追加するアクション種別。起動時に読まれます。 |
| `GetPluginTriggerTypes` | `triggers` | `Empty` | `PluginTriggerTypesResponse` | unary | live | このプラグインがコマンドエディタに追加するトリガー種別。起動時に読まれます。 |
| `GetUiContributions` | `ui_contributions` | `Empty` | `PluginUiContributionsResponse` | unary | live | このプラグインが Astra ウィンドウ内に描画するページ、スロット、オーバーレイ、エフェクト。 |
| `CallFromUi` | `ui_contributions` | `PluginUiCallRequest` | `PluginUiCallResponse` | unary | live | このプラグイン自身の iframe からそのバックエンドへのメソッド呼び出し。 |
| `OnConfigChanged` | `core` | `PluginConfigChangedMsg` | `Empty` | unary | live | ユーザーが新しい設定を保存しました。設定全体を JSON として渡します。 |
| `OnActiveTriggers` | `triggers` | `PluginActiveTriggersMsg` | `Empty` | unary | live | このプラグインのトリガー種別のうち、あるコマンドが現在listenしているものはどれか。 |
| `OnLanguageChanged` | `core` | `LanguageChangedMsg` | `Empty` | unary | live | Astra UI の言語が変わりました。ユーザーに見えるものを再描画してください。 |
| `Shutdown` | `core` | `Empty` | `Empty` | unary | live | きれいに停止します。猶予期間の後、プロセスグループは kill されます。 |
| `HealthCheck` | `core` | `Empty` | `PluginHealthResponse` | unary | live | 15 秒ごとの生存確認です。 |

## PluginHostService

**デーモンがこれを提供します。** あなたのプラグインがクライアントです。
`Register` はブートストラップです: デーモンがプロセスに渡した spawn
トークンを証明し、セッショントークンを返してもらいます。これはデーモン
の認証インターセプターが唯一免除するパスです。それ以外のすべての呼び
出しはそのトークンを運び、ゲートされているものはさらに、*ユーザー*が
許可したパーミッションに対してもチェックされます — これはあなたが宣言
したケーパビリティとは別の問いです。

| RPC | Permission | Request | Response | Stream | Routed | 何をするか |
|---|---|---|---|---|---|---|
| `Register` | `none` | `PluginRegisterRequest` | `PluginRegisterResponse` | unary | live | ハンドシェイクです。spawn トークンを証明し、プラグインごとのセッショントークンを受け取ります。 |
| `SubscribeEvents` | `subscribe_events` | `PluginEventFilter` | `PluginEventMsg` | server | live | フィルタされたデーモンイベントストリームです。event_handlers ケーパビリティのすべてです。 |
| `SendChatMessage` | `send_chat_message` | `PluginChatRequest` | `PluginChatChunk` | server | live | このプラグインとしてチャットメッセージを送信し、アシスタントの返信をストリームで受け取ります。 |
| `FireTrigger` | `fire_trigger` | `PluginFireTriggerRequest` | `Empty` | unary | live | このプラグインのトリガー種別の 1 つを発火し、listenしているコマンドを実行します。 |
| `GetPluginSelfConfig` | `none` | `PluginSelfIdRequest` | `PluginSelfConfigResponse` | unary | live | このプラグイン自身の永続化された設定を読みます。 |
| `PluginLog` | `none` | `PluginLogRequest` | `Empty` | unary | live | プラグインのログペインが読むデーモンログバッファに 1 行書き込みます。 |
| `GetDaemonInfo` | `none` | `Empty` | `PluginDaemonInfoResponse` | unary | live | デーモンのバージョン、状態、gRPC ポート。 |
| `SetVariable` | `set_variable` | `PluginSetVariableRequest` | `Empty` | unary | live | コマンドや他のプラグインが読める変数を公開します。 |
| `SetThemeContribution` | `set_theme_contribution` | `PluginThemeContribution` | `Empty` | unary | live | アクティブな Astra テーマに色、壁紙、シェーダーを提供します。 |
| `PushToUi` | `push_to_ui` | `PluginUiPushRequest` | `Empty` | unary | live | このプラグイン自身の iframe にイベントを push します — CallFromUi の戻り経路です。 |
| `Speak` | `speak` | `PluginSpeakRequest` | `PluginSpeakResponse` | unary | live | Say the plugin's own words aloud in Astra's voice; answers once they were said, stopped, or refused. |
| `StopSpeaking` | `speak` | `Empty` | `Empty` | unary | live | Stop everything this plugin asked to be said, sounding and queued, and nothing else Astra is saying. |
| `GetUserIdentity` | `read_user_identity` | `Empty` | `PluginUserIdentity` | unary | live | Pseudonyms for this installation and the signed-in account, made for this plugin alone; never the account's own id, a name, an email or a hardware serial. |
| `RequestSettingsChange` | `request_settings_change` | `PluginSettingsChangeRequest` | `PluginSettingsChangeResponse` | unary | live | Ask the person to change some of Astra's settings — only the ones the assistant itself may change — on a card they answer; nothing changes without their Allow. |
| `ProposeCommand` | `propose_commands` | `PluginProposeCommandRequest` | `PluginProposeCommandResponse` | unary | live | Offer the person one portable command to keep, under this plugin's own key; they keep it only from Astra's Workshop sheet, which shows every trigger and step. |
| `GetAiSettings` | `read_ai_settings` | `GetAiSettingsRequest` | `PluginAiSettings` | unary | live | The user's chat provider, model and endpoint (never a key), so a plugin never reads Astra's files for them. |

`none` は、どのプラグインでも常にそれを呼び出せることを意味します —
ブートストラップ集合であり、デーモンはそれに対してパーミッション
チェックをまったく実行しません。これは肩をすくめているのではなく、
デーモンについての主張です: この列は
[`spec/hooks.yaml`](../../../spec/hooks.yaml) から来ており、パリティ
ルール R6 はそのすべての行を、デーモンの `plugins/host_service.rs`
内の `HOST_RPC_PERMISSIONS`(`require_permission` が参照するテーブル)
と照合します。そこに行のないホスト RPC はゲートされておらず、R6 は
それを仕様のタイポではなくセキュリティ上の検出事項と呼びます。

このゲートは呼び出しの*開始時*に答えます。`SubscribeEvents` は 1 回
開始してプラグインが終了するまで動き続けるため、許可が狭められた、
同意が撤回された、あるいはプラグインが失効したとき、デーモンは
`permission_denied` と後始末理由のトレーラーとともにストリームを終了
させます。したがって、撤回されたパーミッションは、切断された接続とは
区別できます。

## PluginService

**プラグインのどちら側でもありません。** デーモンはこれを Astra の
UI に提供します: インストール、インポート、アンインストール、来歴、
同意、ログ。プラグインがこれを呼び出すことは決してなく、どの SDK も
これを結びつけません; これがここにあるのは、これがあなたのプラグイン
のインストールが実際に通過するサーフェスだからです。

| RPC | Request | Response | Stream | 何をするか |
|---|---|---|---|---|
| `ListPlugins` | `Empty` | `PluginListResponse` | unary | インストール済みのすべてのプラグインをステータス付きで一覧します |
| `InstallPlugin` | `InstallPluginRequest` | `PluginStatusMsg` | unary | レジストリからプラグインをインストールします |
| `InstallPluginStream` | `InstallPluginRequest` | `PluginInstallProgress` | server | レジストリからプラグインをインストールし、進行中の各フェーズを都度報告します。 |
| `CancelPluginInstall` | `PluginIdRequest` | `CancelPluginInstallResponse` | unary | InstallPluginStream で開始されたインストールをキャンセルします。 |
| `UninstallPlugin` | `UninstallPluginRequest` | `UninstallPluginResponse` | unary | プラグインを削除し、その設定をどうするかを別途決定します。 |
| `ReportPlugin` | `ReportPluginRequest` | `ReportPluginResponse` | unary | プラグインを報告します — そしてユーザーが求めれば、まずここで隔離します。 |
| `SetPluginEnabled` | `SetPluginEnabledRequest` | `Empty` | unary | プラグインを有効化/無効化します |
| `StartPlugin` | `PluginIdRequest` | `Empty` | unary | 停止しているプラグインを起動します |
| `StopPlugin` | `PluginIdRequest` | `Empty` | unary | 実行中のプラグインを停止します |
| `GetPluginConfig` | `PluginIdRequest` | `PluginConfigResponse` | unary | プラグインの設定スキーマと現在の値を取得します |
| `UpdatePluginConfig` | `UpdatePluginConfigRequest` | `Empty` | unary | プラグインの設定を更新します |
| `BrowsePluginRegistry` | `PluginBrowseRequest` | `PluginBrowseResponse` | unary | プラグインレジストリを閲覧します |
| `CheckPluginUpdates` | `Empty` | `PluginUpdatesResponse` | unary | インストール済みプラグインの更新を確認します |
| `UpdatePlugin` | `UpdatePluginRequest` | `UpdatePluginResponse` | unary | プラグインを最新バージョンに更新します |
| `SideloadPlugin` | `SideloadPluginRequest` | `PluginStatusMsg` | unary | ローカルパスからプラグインをサイドロードします(開発者モード) |
| `ImportPluginFile` | `ImportPluginFileRequest` | `PluginStatusMsg` | unary | ローカルの .astraplugin ZIP ファイルからプラグインをインポートします |
| `InspectPluginFile` | `InspectPluginFileRequest` | `PluginFileInspection` | unary | インストールせずに `.astraplugin` ファイルを読み、§4.3 の同意シートをインポート経路でも表示できるようにします。 |
| `ResolvePendingUpdate` | `ResolvePendingUpdateRequest` | `PluginStatusMsg` | unary | §4.5/§4.6。 |
| `GetPluginLogs` | `PluginLogsRequest` | `PluginLogsResponse` | unary | プラグインからログを取得します(直近 N 行) |
| `SubscribePluginLogs` | `PluginLogsRequest` | `PluginLogEvent` | server | プラグインのログをライブで配信します。最初のメッセージは直近 N 行(GetPluginLogs と同じ行、`backlog` が設定済み)で、その後に取得された各行 — stdout、stderr、プラグイン自身の `Log` RPC — を一度ずつ送ります。 |
| `GetPluginProvenance` | `PluginProvenanceRequest` | `PluginProvenanceMsg` | unary | インストール済みの 1 つのプラグインがどこから来たかについて Astra が記録したすべて — 本番計画 §4.2、来歴パネル。 |
| `GetAllUiContributions` | `Empty` | `AllUiContributionsResponse` | unary | 実行中のすべてのプラグインからすべての UI コントリビューションを取得します |
| `GetActiveThemes` | `Empty` | `ActiveThemesResponse` | unary | プラグインからアクティブなテーマコントリビューションを取得します |
| `CallPluginFromUi` | `CallPluginFromUiRequest` | `CallPluginFromUiResponse` | unary | UI 呼び出しをプラグインのバックエンドに転送します |
| `SubscribeNativeWidgets` | `Empty` | `NativeWidgetsSnapshot` | server | 実行中のプラグインが Astra のバーとアイランドに描くウィジェット(マニフェストの `[[native_widgets]]`)。購読時と、その後の変更のたびにセット全体を送ります。 |
| `NativeWidgetAction` | `NativeWidgetActionRequest` | `Empty` | unary | プラグインのウィジェットへのクリックまたはホイールの回転を、そのプラグインに届けます。 |

## それ以外の部分

プラグイン proto は Astra 自身のクライアント向けサービスも運びます。
なぜなら、`client` プラグイン — Telegram の例のように、Astra がない
場所にチャットサーフェスを置くもの — は SDK の `Daemon` ハンドルを
通してそれらを経由してデーモンを駆動するからです。これらはプラグイン
フックではなく、どのケーパビリティもこれらを含意しません。

| サービス | RPC 数 |
|---|---|
| `CoreService` | 11 |
| `ChatService` | 19 |
| `VoiceService` | 48 |
| `CommandService` | 14 |
| `ConfigService` | 32 |
| `MediaService` | 5 |
| `MonitorService` | 3 |

完全なシグネチャは [`proto/plugin.proto`](../../../proto/plugin.proto)
にあります; このページは、プラグインが SDK の型付きラッパーを通して
のみ到達する 100 個あまりの RPC を再掲していません。

## 非推奨

なし: この部分のどの RPC も `option deprecated = true` を持っていません。

非推奨の RPC も宣言されたままです。これを削除すると、各 SDK が発行
する生成済みトレイト実装が壊れてしまい、それをダイヤルするプラグイン
は、トランスポートエラーではなく `UNIMPLEMENTED` — これは*存在しない*
ことを意味します — を受け取り続けるべきだからです。
