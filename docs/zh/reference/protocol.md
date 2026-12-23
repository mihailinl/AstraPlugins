> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/reference/protocol.md)。如与英文版有出入，以英文版为准。英文页面由 `tools/docgen/protocol.py` 生成；这份译文不是生成产物，而是手工维护的快照，英文版重新生成后需要手工重新翻译。

# 协议参考手册

协议世代 **1**。10 个服务，209 个 RPC。来源：
[`proto/plugin.proto`](../../../proto/plugin.proto)，从 Astra 的
`astra.proto` 生成出的一部分（`surface-sha256: 4696223ba7f048f3…`，
即本页所讲述的面向插件主体的摘要），由
[`proto/PROTO_VERSION`](../../../proto/PROTO_VERSION) 固定为
`sha256:b8fd5be5caf803d6…`。三个 SDK 中每一份 vendor 的拷贝都携带同样
的哈希值；`tools/check-proto.sh` 就是用来确认这一点的。

## 三个面向插件的服务

| 服务 | 方向 | RPC 数 | 由谁提供 |
|---|---|---|---|
| [`PluginCapabilityService`](#plugincapabilityservice) | 守护进程 → 插件 | 35 | 你的插件 |
| [`PluginHostService`](#pluginhostservice) | 插件 → 守护进程 | 16 | 守护进程 |
| [`PluginService`](#pluginservice) | UI → 守护进程 | 26 | 守护进程 |

协议世代就是那份契约。插件会在
`PluginRegisterRequest.protocol_version` 中把它发送出去，守护进程会在
`PluginRegisterResponse.min_supported_protocol` 中回答自己的下限；
`sdk_name` 和 `sdk_version` 只是随行用于分诊(triage)，不限制任何东西。

## PluginCapabilityService

**你的插件提供这个服务。** 守护进程是客户端：它调进来运行一个工具、
合成语音、递交一个事件。这里的每一个 RPC 都是你要实现的一个钩子，
`UNIMPLEMENTED` 在协议中的含义是*这个插件没有那个钩子*——而不是一个
错误。

| RPC | Capability | Request | Response | Stream | Routed | 它做什么 |
|---|---|---|---|---|---|---|
| `ListTools` | `tools` | `Empty` | `PluginToolListResponse` | unary | live | 这个插件向模型提供的工具 schema，在启动时读取一次。 |
| `CallTool` | `tools` | `PluginCallToolRequest` | `PluginCallToolResponse` | unary | live | 代表模型执行一次工具调用，并返回其结果。 |
| `TtsSynthesize` | `tts` | `PluginTtsSynthesizeRequest` | `PluginTtsSynthesizeResponse` | unary | live | 合成一段语音并返回整个缓冲区。 |
| `TtsSynthesizeStream` | `tts` | `PluginTtsSynthesizeRequest` | `PluginAudioChunk` | server | unrouted | 将一段语音以分块流的形式合成，用于降低首个音频片段的延迟。 |
| `TtsListVoices` | `tts` | `Empty` | `PluginTtsVoicesResponse` | unary | live | 这个提供者在 Voice 设置选择器中暴露的声音列表。 |
| `TtsGetConfigFields` | `tts` | `Empty` | `PluginConfigFieldsResponse` | unary | live | 在 Voice 页面上由 DynamicField 渲染的额外 TTS 设置字段。 |
| `TtsActivate` | `tts` | `PluginTtsActivateRequest` | `PluginTtsActivateResponse` | unary | unrouted | 为一次性的、绑定到机器的封装，交付已授权语音的内容密钥。 |
| `SttProcess` | `stt` | `PluginAudioChunk` | `PluginSttEvent` | bidi | live | 音频块进，转写事件出；同时承载单次和流式两种 STT。 |
| `SttGetLanguages` | `stt` | `Empty` | `PluginSttLanguagesResponse` | unary | live | 这个识别器接受的语言代码。 |
| `SttGetConfigFields` | `stt` | `Empty` | `PluginConfigFieldsResponse` | unary | live | 在 Voice 页面上由 DynamicField 渲染的额外 STT 设置字段。 |
| `SttLoad` | `stt` | `SttLoadRequest` | `Empty` | unary | live | 加载识别器模型，附带守护进程解析好的路径和 GPU 开关。 |
| `SttUnload` | `stt` | `Empty` | `Empty` | unary | live | 卸载识别器模型，让空闲卸载真正释放显存(VRAM)。 |
| `SttGetLoadState` | `stt` | `Empty` | `SttLoadStateResponse` | unary | live | 报告 Loaded / NotLoaded / NotNeeded，以便守护进程驱动空闲卸载。 |
| `AiComplete` | `ai_provider` | `PluginAiCompleteRequest` | `PluginAiStreamChunk` | server | live | 流式返回一次模型补全；这是插件能成为 AI 提供者的唯一方式。 |
| `AiGetModels` | `ai_provider` | `Empty` | `PluginAiModelsResponse` | unary | live | 列出这个提供者能运行的模型，以及每个模型希望如何被驱动（它的提示），供 Astra 的模型选择器使用。 |
| `WebSearch` | `web_search` | `PluginWebSearchRequest` | `PluginWebSearchResponse` | unary | live | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | `PluginImageGenerateRequest` | `PluginImageGenerateResponse` | unary | live | 为助手的 generate_image 工具绘制一张图片：作为用户选择的图片提供者，或在插件是聊天的 AI 提供者时优先被调用。 |
| `ImageGetModels` | `image_provider` | `Empty` | `PluginImageModelsResponse` | unary | live | 列出这个提供者提供的图片模型供选择器使用，以及其中哪些接受要编辑的图片。 |
| `MusicSubscribe` | `music_provider` | `Empty` | `PluginMusicSnapshot` | server | live | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | `PluginMusicControlRequest` | `PluginMusicResult` | unary | live | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | `PluginMusicQueueRequest` | `PluginMusicQueueResponse` | unary | live | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | `PluginMusicSearchRequest` | `PluginMusicSearchResponse` | unary | live | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | `PluginMusicPlayRequest` | `PluginMusicPlayResponse` | unary | live | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | `Empty` | `PluginNativeWidgets` | server | live | 把插件在 Astra 任务栏和灵动岛上绘制的小组件的树（以数据形式表达的 GPUI 构件）作为完整集合的流发送，每次变化发送一次。 |
| `NativeWidgetAction` | `native_widgets` | `PluginNativeWidgetAction` | `Empty` | unary | live | 对插件某个小组件的一次点击（无值）或一次滚轮转动（有值：格数，向上为 +），附带其树给出的 on_click / on_wheel 名称。 |
| `ExecuteAction` | `actions` | `PluginExecuteActionRequest` | `PluginExecuteActionResponse` | unary | live | 运行这个插件贡献的一个命令步骤动作。 |
| `GetPluginActionTypes` | `actions` | `Empty` | `PluginActionTypesResponse` | unary | live | 这个插件添加到命令编辑器中的动作类型，在启动时读取。 |
| `GetPluginTriggerTypes` | `triggers` | `Empty` | `PluginTriggerTypesResponse` | unary | live | 这个插件添加到命令编辑器中的触发器类型，在启动时读取。 |
| `GetUiContributions` | `ui_contributions` | `Empty` | `PluginUiContributionsResponse` | unary | live | 这个插件在 Astra 窗口中渲染的页面、插槽、覆盖层和特效。 |
| `CallFromUi` | `ui_contributions` | `PluginUiCallRequest` | `PluginUiCallResponse` | unary | live | 从这个插件自己的 iframe 发起、调用其后端的一次方法调用。 |
| `OnConfigChanged` | `core` | `PluginConfigChangedMsg` | `Empty` | unary | live | 用户保存了新的设置；这里是整份配置的 JSON。 |
| `OnActiveTriggers` | `triggers` | `PluginActiveTriggersMsg` | `Empty` | unary | live | 某条命令当前正在监听这个插件的哪些触发器类型。 |
| `OnLanguageChanged` | `core` | `LanguageChangedMsg` | `Empty` | unary | live | Astra UI 的语言变了；重新渲染任何用户可见的内容。 |
| `Shutdown` | `core` | `Empty` | `Empty` | unary | live | 干净地停止；宽限期过后进程组会被 kill。 |
| `HealthCheck` | `core` | `Empty` | `PluginHealthResponse` | unary | live | 每 15 秒一次的存活探测。 |

## PluginHostService

**守护进程提供这个服务。** 你的插件是客户端。`Register` 是引导阶段：
证明守护进程传给这个进程的 spawn token，换回一个会话令牌，这是守护
进程认证拦截器唯一豁免的路径。此后的每一次调用都携带那个令牌，而受限
制的那些还会额外针对*用户*授予的权限进行检查——这和你声明的能力是
不同的问题。

| RPC | Permission | Request | Response | Stream | Routed | 它做什么 |
|---|---|---|---|---|---|---|
| `Register` | `none` | `PluginRegisterRequest` | `PluginRegisterResponse` | unary | live | 握手：证明 spawn token，换取插件专属的会话令牌。 |
| `SubscribeEvents` | `subscribe_events` | `PluginEventFilter` | `PluginEventMsg` | server | live | 经过过滤的守护进程事件流；这就是 event_handlers 能力的全部内容。 |
| `SendChatMessage` | `send_chat_message` | `PluginChatRequest` | `PluginChatChunk` | server | live | 以这个插件的身份发送一条聊天消息，并把助手的回复流式传回来。 |
| `FireTrigger` | `fire_trigger` | `PluginFireTriggerRequest` | `Empty` | unary | live | 触发这个插件的某一种触发器类型，运行监听它的所有命令。 |
| `GetPluginSelfConfig` | `none` | `PluginSelfIdRequest` | `PluginSelfConfigResponse` | unary | live | 读取这个插件自己持久化的设置。 |
| `PluginLog` | `none` | `PluginLogRequest` | `Empty` | unary | live | 向守护进程的日志缓冲区写入一行，插件的日志面板会读取它。 |
| `GetDaemonInfo` | `none` | `Empty` | `PluginDaemonInfoResponse` | unary | live | 守护进程的版本、状态和 gRPC 端口。 |
| `SetVariable` | `set_variable` | `PluginSetVariableRequest` | `Empty` | unary | live | 发布一个命令和其他插件都可以读取的变量。 |
| `SetThemeContribution` | `set_theme_contribution` | `PluginThemeContribution` | `Empty` | unary | live | 为当前激活的 Astra 主题贡献颜色、壁纸和着色器。 |
| `PushToUi` | `push_to_ui` | `PluginUiPushRequest` | `Empty` | unary | live | 把一个事件推送进这个插件自己的 iframe 里 —— 这是 CallFromUi 的回程路径。 |
| `Speak` | `speak` | `PluginSpeakRequest` | `PluginSpeakResponse` | unary | live | Say the plugin's own words aloud in Astra's voice; answers once they were said, stopped, or refused. |
| `StopSpeaking` | `speak` | `Empty` | `Empty` | unary | live | Stop everything this plugin asked to be said, sounding and queued, and nothing else Astra is saying. |
| `GetUserIdentity` | `read_user_identity` | `Empty` | `PluginUserIdentity` | unary | live | Pseudonyms for this installation and the signed-in account, made for this plugin alone; never the account's own id, a name, an email or a hardware serial. |
| `RequestSettingsChange` | `request_settings_change` | `PluginSettingsChangeRequest` | `PluginSettingsChangeResponse` | unary | live | Ask the person to change some of Astra's settings — only the ones the assistant itself may change — on a card they answer; nothing changes without their Allow. |
| `ProposeCommand` | `propose_commands` | `PluginProposeCommandRequest` | `PluginProposeCommandResponse` | unary | live | Offer the person one portable command to keep, under this plugin's own key; they keep it only from Astra's Workshop sheet, which shows every trigger and step. |
| `GetAiSettings` | `read_ai_settings` | `GetAiSettingsRequest` | `PluginAiSettings` | unary | live | The user's chat provider, model and endpoint (never a key), so a plugin never reads Astra's files for them. |

`none` 意味着任何插件随时都可以调用它——这是引导集合，守护进程对它
完全不做任何权限检查。这不是敷衍了事，而是对守护进程本身的一个断言：
这一列来自 [`spec/hooks.yaml`](../../../spec/hooks.yaml)，一致性规则
R6 会把它的每一行都拿去和守护进程 `plugins/host_service.rs` 中的
`HOST_RPC_PERMISSIONS`（也就是 `require_permission` 所读取的那张表）
核对。一个在那里没有对应行的 host RPC 是不受限制的，R6 把这称为一个
安全性发现，而不是一个规格上的拼写错误。

这道关卡是在调用*开始时*给出答案的。`SubscribeEvents` 只启动一次，
会一直运行到插件退出为止，所以当授权被收窄、同意被撤回，或插件被
吊销时，守护进程会用 `permission_denied` 加一个说明关闭原因的
trailer 来结束这个流。因此，一次被撤销的权限，是可以和一次单纯掉线
的连接区分开来的。

## PluginService

**既不属于插件的哪一侧。** 守护进程把这个服务提供给 Astra 的 UI：
安装、导入、卸载、溯源、同意、日志。插件从来不会调用它，任何 SDK 也
不会绑定它；它之所以出现在这里，是因为这正是用户安装你插件时实际经过
的那个界面。

| RPC | Request | Response | Stream | 它做什么 |
|---|---|---|---|---|
| `ListPlugins` | `Empty` | `PluginListResponse` | unary | 列出所有已安装的插件及其状态 |
| `InstallPlugin` | `InstallPluginRequest` | `PluginStatusMsg` | unary | 从注册表安装一个插件 |
| `InstallPluginStream` | `InstallPluginRequest` | `PluginInstallProgress` | server | 从注册表安装一个插件，并在每个阶段发生时都进行汇报。 |
| `CancelPluginInstall` | `PluginIdRequest` | `CancelPluginInstallResponse` | unary | 取消一次由 InstallPluginStream 发起的安装。 |
| `UninstallPlugin` | `UninstallPluginRequest` | `UninstallPluginResponse` | unary | 移除一个插件，并单独决定它的设置该如何处理。 |
| `ReportPlugin` | `ReportPluginRequest` | `ReportPluginResponse` | unary | 举报一个插件——如果用户要求，先在**这里**将其隔离。 |
| `SetPluginEnabled` | `SetPluginEnabledRequest` | `Empty` | unary | 启用/禁用一个插件 |
| `StartPlugin` | `PluginIdRequest` | `Empty` | unary | 启动一个已停止的插件 |
| `StopPlugin` | `PluginIdRequest` | `Empty` | unary | 停止一个正在运行的插件 |
| `GetPluginConfig` | `PluginIdRequest` | `PluginConfigResponse` | unary | 获取插件的配置 schema 加上当前的值 |
| `UpdatePluginConfig` | `UpdatePluginConfigRequest` | `Empty` | unary | 更新插件配置 |
| `BrowsePluginRegistry` | `PluginBrowseRequest` | `PluginBrowseResponse` | unary | 浏览插件注册表 |
| `CheckPluginUpdates` | `Empty` | `PluginUpdatesResponse` | unary | 检查已安装插件的更新 |
| `UpdatePlugin` | `UpdatePluginRequest` | `UpdatePluginResponse` | unary | 把一个插件更新到最新版本 |
| `SideloadPlugin` | `SideloadPluginRequest` | `PluginStatusMsg` | unary | 从本地路径侧载(sideload)一个插件（开发模式） |
| `ImportPluginFile` | `ImportPluginFileRequest` | `PluginStatusMsg` | unary | 从一个本地的 .astraplugin ZIP 文件导入一个插件 |
| `InspectPluginFile` | `InspectPluginFileRequest` | `PluginFileInspection` | unary | 在**不**安装的情况下读取一个 `.astraplugin` 文件，好让 §4.3 的同意页面在导入路径上也能展示出来。 |
| `ResolvePendingUpdate` | `ResolvePendingUpdateRequest` | `PluginStatusMsg` | unary | §4.5/§4.6。 |
| `GetPluginLogs` | `PluginLogsRequest` | `PluginLogsResponse` | unary | 获取一个插件的日志（最近 N 行） |
| `SubscribePluginLogs` | `PluginLogsRequest` | `PluginLogEvent` | server | 实时推送插件的日志：第一条消息是最近 N 行（与 GetPluginLogs 返回的相同，设置了 `backlog`），之后每一条新捕获的行 — stdout、stderr 和插件自己的 `Log` RPC — 各推送一次。 |
| `GetPluginProvenance` | `PluginProvenanceRequest` | `PluginProvenanceMsg` | unary | Astra 记录下的、关于某个**已安装**插件来源的一切——生产计划 §4.2，溯源面板。 |
| `GetAllUiContributions` | `Empty` | `AllUiContributionsResponse` | unary | 获取所有正在运行的插件的全部 UI 贡献 |
| `GetActiveThemes` | `Empty` | `ActiveThemesResponse` | unary | 获取插件贡献的处于激活状态的主题 |
| `CallPluginFromUi` | `CallPluginFromUiRequest` | `CallPluginFromUiResponse` | unary | 把一次 UI 调用转发给插件的后端 |
| `SubscribeNativeWidgets` | `Empty` | `NativeWidgetsSnapshot` | server | 正在运行的插件在 Astra 栏和灵动岛上绘制的小组件（清单中的 `[[native_widgets]]`）：订阅时以及每次变化后发送完整集合。 |
| `NativeWidgetAction` | `NativeWidgetActionRequest` | `Empty` | unary | 插件小组件上的一次点击或一次滚轮转动，转交给它的插件。 |

## 其余部分

这份插件 proto 中还携带着 Astra 自己面向客户端的那些服务，因为一个
`client` 类型的插件——比如 Telegram 那个例子，把聊天界面放在 Astra
本身不在的地方——会通过 SDK 的 `Daemon` 句柄经由这些服务来驱动守护
进程。它们不是插件钩子，也没有任何能力(capability)隐含它们。

| 服务 | RPC 数 |
|---|---|
| `CoreService` | 11 |
| `ChatService` | 19 |
| `VoiceService` | 48 |
| `CommandService` | 14 |
| `ConfigService` | 32 |
| `MediaService` | 5 |
| `MonitorService` | 3 |

完整的签名在
[`proto/plugin.proto`](../../../proto/plugin.proto) 中；本页不会
重新列出插件只能通过 SDK 的带类型包装器才能触及的那一百多个 RPC。

## 已弃用项

无：此切片中没有任何 RPC 带有 `option deprecated = true`。

一个已弃用的 RPC 依然保持声明状态。移除它会破坏每个 SDK 发出的生成
trait 实现，而一个拨打它的插件应该继续收到 `UNIMPLEMENTED`——这意味
着*不存在*——而不是一个传输层错误。
