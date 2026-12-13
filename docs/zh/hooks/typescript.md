> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/hooks/typescript.md)。如与英文版有出入，以英文版为准。英文页面由 `tools/parity/gen.py` 生成；这份译文不是生成产物，而是手工维护的快照，英文版重新生成后需要手工重新翻译。

# TypeScript SDK —— 钩子表

协议 **1**。TypeScript SDK 能绑定的每一个钩子，以及它是否真的绑定了。
生成自 [`spec/hooks.yaml`](../../../spec/hooks.yaml)；跨语言的视图见
[`parity.md`](../parity.md)。

## PluginCapabilityService —— 守护进程 → 插件

这些由你实现，守护进程负责调用它们。

| RPC | Capability | Req | Stream | Status | 它做什么 |
|---|---|---|---|---|---|
| `ListTools` | `tools` | required | unary | stable | 这个插件向模型提供的工具 schema，在启动时读取一次。 |
| `CallTool` | `tools` | required | unary | stable | 代表模型执行一次工具调用，并返回其结果。 |
| `TtsSynthesize` | `tts` | required | unary | stable | 合成一段语音并返回整个缓冲区。 |
| `TtsSynthesizeStream` | `tts` | optional | server | stable | 将一段语音以分块流的形式合成，用于降低首个音频片段的延迟。 |
| `TtsListVoices` | `tts` | required | unary | stable | 这个提供者在 Voice 设置选择器中暴露的声音列表。 |
| `TtsGetConfigFields` | `tts` | optional | unary | stable | 在 Voice 页面上由 DynamicField 渲染的额外 TTS 设置字段。 |
| `TtsActivate` | `tts` | optional | unary | stable | 为一次性的、绑定到机器的封装，交付已授权语音的内容密钥。 |
| `SttProcess` | `stt` | required | bidi | stable | 音频块进，转写事件出；同时承载单次和流式两种 STT。 |
| `SttGetLanguages` | `stt` | required | unary | stable | 这个识别器接受的语言代码。 |
| `SttGetConfigFields` | `stt` | optional | unary | stable | 在 Voice 页面上由 DynamicField 渲染的额外 STT 设置字段。 |
| `SttLoad` | `stt` | optional | unary | stable | 加载识别器模型，附带守护进程解析好的路径和 GPU 开关。 |
| `SttUnload` | `stt` | optional | unary | stable | 卸载识别器模型，让空闲卸载真正释放显存(VRAM)。 |
| `SttGetLoadState` | `stt` | optional | unary | stable | 报告 Loaded / NotLoaded / NotNeeded，以便守护进程驱动空闲卸载。 |
| `AiComplete` | `ai_provider` | required | server | stable | 流式返回一次模型补全；这是插件能成为 AI 提供者的唯一方式。 |
| `AiGetModels` | `ai_provider` | optional | unary | stable | 列出这个提供者能运行的模型，以及每个模型希望如何被驱动（它的提示），供 Astra 的模型选择器使用。 |
| `WebSearch` | `web_search` | required | unary | stable | Answer one web search for the assistant's web_search tool, as a provider the user picks. |
| `ImageGenerate` | `image_provider` | required | unary | stable | 为助手的 generate_image 工具绘制一张图片：作为用户选择的图片提供者，或在插件是聊天的 AI 提供者时优先被调用。 |
| `ImageGetModels` | `image_provider` | optional | unary | stable | 列出这个提供者提供的图片模型供选择器使用，以及其中哪些接受要编辑的图片。 |
| `MusicSubscribe` | `music_provider` | required | server | stable | Report what the music services the plugin reaches are playing, as a stream of WHOLE snapshots the media hub merges into the player widget, the island and the AI media tools. |
| `MusicControl` | `music_provider` | required | unary | stable | Carry out one verb on one session: play, pause, next, previous, seek, like, unlike, shuffle, repeat, volume. |
| `MusicGetQueue` | `music_provider` | optional | unary | stable | List a session's queue around the playing item, for the widget's queue panel and the AI's get_music_queue. |
| `MusicSearch` | `music_provider` | optional | unary | stable | Search a service's catalogue; items carry the plugin's own reference, handed back to MusicPlay. |
| `MusicPlay` | `music_provider` | optional | unary | stable | Start, or queue next / at the end, an item or the first match for words — what the AI's play_music and the widget's search rows call. |
| `NativeWidgetSubscribe` | `native_widgets` | required | server | stable | 把插件在 Astra 任务栏和灵动岛上绘制的小组件的树（以数据形式表达的 GPUI 构件）作为完整集合的流发送，每次变化发送一次。 |
| `NativeWidgetAction` | `native_widgets` | optional | unary | stable | 对插件某个小组件的一次点击（无值）或一次滚轮转动（有值：格数，向上为 +），附带其树给出的 on_click / on_wheel 名称。 |
| `ExecuteAction` | `actions` | required | unary | stable | 运行这个插件贡献的一个命令步骤动作。 |
| `GetPluginActionTypes` | `actions` | required | unary | stable | 这个插件添加到命令编辑器中的动作类型，在启动时读取。 |
| `GetPluginTriggerTypes` | `triggers` | required | unary | stable | 这个插件添加到命令编辑器中的触发器类型，在启动时读取。 |
| `OnActiveTriggers` | `triggers` | optional | unary | stable | 某条命令当前正在监听这个插件的哪些触发器类型。 |
| `GetUiContributions` | `ui_contributions` | required | unary | stable | 这个插件在 Astra 窗口中渲染的页面、插槽、覆盖层和特效。 |
| `CallFromUi` | `ui_contributions` | optional | unary | stable | 从这个插件自己的 iframe 发起、调用其后端的一次方法调用。 |
| `OnConfigChanged` | `core` | optional | unary | stable | 用户保存了新的设置；这里是整份配置的 JSON。 |
| `OnLanguageChanged` | `core` | optional | unary | stable | Astra UI 的语言变了；重新渲染任何用户可见的内容。 |
| `Shutdown` | `core` | required | unary | stable | 干净地停止；宽限期过后进程组会被 kill。 |
| `HealthCheck` | `core` | required | unary | stable | 每 15 秒一次的存活探测。 |

## PluginHostService —— 插件 → 守护进程

这些由守护进程实现，你负责调用它们。

**在这里，光有 Capability 是不够的。** 这些是你发起、调入守护进程的
调用，守护进程会根据*已授予*的权限集合（§5.6）来回应它们。声明能力
说明的是这次调用属于哪个功能；声明权限说明的才是用户同意了什么。一个
只声明了能力的插件，在用户的机器上会得到 `permission_denied`。
`none` 意味着任何插件随时都可以调用它。

| RPC | Capability | Permission | Req | Stream | Status | 它做什么 |
|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | required | unary | stable | 握手：证明 spawn token，换取插件专属的会话令牌。 |
| `GetPluginSelfConfig` | `core` | `none` | optional | unary | stable | 读取这个插件自己持久化的设置。 |
| `PluginLog` | `core` | `none` | optional | unary | stable | 向守护进程的日志缓冲区写入一行，插件的日志面板会读取它。 |
| `GetDaemonInfo` | `core` | `none` | optional | unary | stable | 守护进程的版本、状态和 gRPC 端口。 |
| `SetVariable` | `core` | `set_variable` | optional | unary | stable | 发布一个命令和其他插件都可以读取的变量。 |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | required | server | stable | 经过过滤的守护进程事件流；这就是 event_handlers 能力的全部内容。 |
| `FireTrigger` | `triggers` | `fire_trigger` | required | unary | stable | 触发这个插件的某一种触发器类型，运行监听它的所有命令。 |
| `SendChatMessage` | `client` | `send_chat_message` | required | server | stable | 以这个插件的身份发送一条聊天消息，并把助手的回复流式传回来。 |
| `PushToUi` | `ui_contributions` | `push_to_ui` | optional | unary | stable | 把一个事件推送进这个插件自己的 iframe 里 —— 这是 CallFromUi 的回程路径。 |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | unary | stable | 用户聊天所用的提供方、模型和端点（绝不包含密钥），让插件无需读取 Astra 的文件。 |
| `Speak` | `core` | `speak` | optional | unary | stable | 用 Astra 的声音把插件自己的话说出来；在话说完、被停止或被拒绝时返回。 |
| `StopSpeaking` | `core` | `speak` | optional | unary | stable | 停止这个插件要求说出的一切，包括正在播放的和排队中的，而不停止 Astra 正在说的其他任何内容。 |
| `GetUserIdentity` | `core` | `read_user_identity` | optional | unary | stable | 这次安装和已登录账号的假名 id，专为本插件生成；绝不是账号本身的 id、姓名、电子邮件或硬件序列号。 |
| `RequestSettingsChange` | `core` | `request_settings_change` | optional | unary | stable | 在一张由本人作答的卡片上，请本人更改 Astra 的部分设置——只限助手自己可以更改的那些；未经本人允许，什么都不会改变。 |
| `ProposeCommand` | `core` | `propose_commands` | optional | unary | stable | 以本插件自己的键名，向本人提供一条可移植的命令供其保留；本人只能在 Astra 的 Workshop 表单中保留它，表单会列出每个触发器和每个步骤。 |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | optional | unary | stable | 为当前激活的 Astra 主题贡献颜色、壁纸和着色器。 |

## 缺口

没有。TypeScript SDK 绑定了规格中的每一个钩子。
