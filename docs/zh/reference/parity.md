> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/reference/parity.md)。如与英文版有出入，以英文版为准。英文页面由 `tools/parity/gen.py` 生成；这份译文不是生成产物，而是手工维护的快照，英文版重新生成后需要手工重新翻译。

# 钩子对照表(Hook parity)

协议 **1** · **51** 个钩子 · 权威来源 [`spec/hooks.yaml`](../../../spec/hooks.yaml)。

*钩子(hook)* 指的是插件面向的两个服务之一上的一个 RPC。`PluginCapabilityService`
是**守护进程 → 插件**方向的：你的插件提供服务，守护进程发起调用。
`PluginHostService` 是**插件 → 守护进程**方向的：守护进程提供服务，你的插件
发起调用。`PluginService` 不在这里，它由守护进程提供给 Astra 的 UI，插件从不
会接触到它。

| 列 | 含义 |
|---|---|
| **Capability** | 这个钩子所属的 `plugin.toml` 中 `[capabilities]` 的键；所有插件都有的钩子标为 `core` |
| **Permission** | 仅适用于 `PluginHostService`。守护进程用来限制该调用的 `[permissions]` 键(§5.6)，如果任何插件都可以随时调用，则为 `none`。**这与 Capability 是不同的问题：** capability 说的是这个调用属于哪个功能，permission 说的是用户同意了什么，守护进程根据*已授予*的权限集合来响应。已通过规则 R6 对照守护进程的 `HOST_RPC_PERMISSIONS` 校验 |
| **Req** | `required` —— 没有这个钩子该 capability 就无法工作。`optional` —— 缺失时守护进程会继续运行 |
| **Routing** | `live` —— 守护进程确实会调用它，且调用点已被指名。`unrouted` —— 在 proto 中声明了，但没有人调用。`deprecated` —— 正在被淘汰 |
| **守护进程侧调用点** | 守护进程从哪个文件调用这个 hook；没有人调用时为 **none**。行号在这里是刻意不印的。行号在 `spec/hooks.yaml` 里，规则 R5 会拿它跟真实的调用点比对，`--fix-provenance` 会重新指向它；印在页面上的行号没有任何东西检查，守护进程每提交一次它就烂一点，而烂掉的指针读起来跟正确的一模一样 —— 其中一个早就漂到了另一个 rpc 的调用点上，却没人发现。请在这里指名的文件里搜索该 rpc 的 snake_case 名字 |
| `stable` | SDK 把这个 rpc 绑定到了一个真正做事的处理函数上 —— 由 `tools/parity/check.py` 的规则 R1 校验，该规则会解析出实际的分发目标（TypeScript 的 `.bind(this)`、Python 的 servicer 方法、Rust 的 `async fn`），并读取*那个*函数体。这个绑定在驱动真实插件进程时是否真的能到达任何东西，是 R7 要回答的问题，不是 R1 |
| `planned` | 已提交，尚未发布。日期是宽限截止日；一旦过期，规则 R4 会让构建失败 |
| `n/a` | 未实现，也未提交。一个函数体只会返回 `UNIMPLEMENTED` 的已注册处理函数也算作 `n/a`，因为在传输层面上这*就等同于*一个不存在的钩子 —— R1 正是为了确认这一点才去读取处理函数体的 |

## 检测结果(Findings)

以下内容源自下方各行的数据推导，而非手写。每一条都是插件作者的代码今天
会以某种方式失败的原因。

1. **`TtsSynthesizeStream` 是 unrouted 的。** proto 中声明了它，但守护
   进程侧不存在任何调用点 —— 尽管如此，Rust、Python、TypeScript 都各自
   绑定了它。要么把它接上线，要么把它淘汰；目前它是一个守护进程没有兑现
   的承诺。
2. **`TtsActivate` 是 unrouted 的。** proto 中声明了它，但守护
   进程侧不存在任何调用点 —— 尽管如此，Rust、Python、TypeScript 都各自
   绑定了它。要么把它接上线，要么把它淘汰；目前它是一个守护进程没有兑现
   的承诺。

## PluginCapabilityService —— 守护进程 → 插件

| RPC | Capability | Req | Routing | Stream | Rust | Python | TypeScript | 守护进程侧调用点 |
|---|---|---|---|---|---|---|---|---|
| `ListTools` | `tools` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `CallTool` | `tools` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `TtsSynthesize` | `tts` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsSynthesizeStream` | `tts` | optional | unrouted | server | stable | stable | stable | **none** |
| `TtsListVoices` | `tts` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsGetConfigFields` | `tts` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `TtsActivate` | `tts` | optional | unrouted | unary | stable | stable | stable | **none** |
| `SttProcess` | `stt` | required | live | bidi | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetLanguages` | `stt` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetConfigFields` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttLoad` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttUnload` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `SttGetLoadState` | `stt` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/voice.rs` |
| `AiComplete` | `ai_provider` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/capability_bridge.rs` |
| `AiGetModels` | `ai_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `WebSearch` | `web_search` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `ImageGenerate` | `image_provider` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `ImageGetModels` | `image_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `MusicSubscribe` | `music_provider` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicControl` | `music_provider` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicGetQueue` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicSearch` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `MusicPlay` | `music_provider` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/music.rs` |
| `NativeWidgetSubscribe` | `native_widgets` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/manager/native_widgets.rs` |
| `NativeWidgetAction` | `native_widgets` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/native_widgets.rs` |
| `ExecuteAction` | `actions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `GetPluginActionTypes` | `actions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `GetPluginTriggerTypes` | `triggers` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `OnActiveTriggers` | `triggers` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/capabilities.rs` |
| `GetUiContributions` | `ui_contributions` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/lifecycle.rs` |
| `CallFromUi` | `ui_contributions` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `OnConfigChanged` | `core` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `OnLanguageChanged` | `core` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/ui_surface.rs` |
| `Shutdown` | `core` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/instance.rs` |
| `HealthCheck` | `core` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/manager/health.rs` |

## PluginHostService —— 插件 → 守护进程

| RPC | Capability | Permission | Req | Routing | Stream | Rust | Python | TypeScript | 守护进程侧调用点 |
|---|---|---|---|---|---|---|---|---|---|
| `Register` | `core` | `none` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetPluginSelfConfig` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `PluginLog` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetDaemonInfo` | `core` | `none` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SetVariable` | `core` | `set_variable` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SubscribeEvents` | `event_handlers` | `subscribe_events` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `FireTrigger` | `triggers` | `fire_trigger` | required | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SendChatMessage` | `client` | `send_chat_message` | required | live | server | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `PushToUi` | `ui_contributions` | `push_to_ui` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetAiSettings` | `core` | `read_ai_settings` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `Speak` | `core` | `speak` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `StopSpeaking` | `core` | `speak` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `GetUserIdentity` | `core` | `read_user_identity` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `RequestSettingsChange` | `core` | `request_settings_change` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `ProposeCommand` | `core` | `propose_commands` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |
| `SetThemeContribution` | `ui_contributions` | `set_theme_contribution` | optional | live | unary | stable | stable | stable | `astra-daemon/src/plugins/host_service.rs` |

## 各语言的能力就绪情况

用这门语言写的插件，今天能不能实现这个 capability？

| Capability | Rust | Python | TypeScript |
|---|---|---|---|
| `tools` | yes | yes | yes |
| `tts` | yes | yes | yes |
| `stt` | yes | yes | yes |
| `ai_provider` | yes | yes | yes |
| `web_search` | yes | yes | yes |
| `image_provider` | yes | yes | yes |
| `music_provider` | yes | yes | yes |
| `native_widgets` | yes | yes | yes |
| `actions` | yes | yes | yes |
| `triggers` | yes | yes | yes |
| `ui_contributions` | yes | yes | yes |
| `core` | yes | yes | yes |
| `event_handlers` | yes | yes | yes |
| `client` | yes | yes | yes |

## 一致性测试覆盖范围

一次一致性测试运行必须行使的 33 个入站钩子 —— 也就是守护进程真正会调用的
每一个 `daemon → plugin` 钩子。`astra-plugin test` 会调用插件所声明的
capabilities 隐含的每一个钩子，并断言 `required` 的那些不会返回
`UNIMPLEMENTED`；`optional` 的钩子则被豁免，因为 `Unimplemented → 钩子
不存在` 是向前兼容的契约，否则一个声明了所有功能的脚手架就会和一个真正
坏掉的插件无法区分。机器可读的副本：
[`spec/generated/conformance.json`](../../../spec/generated/conformance.json)。

| RPC | Capability | Req | Stream | Phase |
|---|---|---|---|---|
| `ListTools` | `tools` | required | unary | probe |
| `CallTool` | `tools` | required | unary | probe |
| `TtsSynthesize` | `tts` | required | unary | probe |
| `TtsListVoices` | `tts` | required | unary | probe |
| `TtsGetConfigFields` | `tts` | optional | unary | probe |
| `SttProcess` | `stt` | required | bidi | probe |
| `SttGetLanguages` | `stt` | required | unary | probe |
| `SttGetConfigFields` | `stt` | optional | unary | probe |
| `SttLoad` | `stt` | optional | unary | probe |
| `SttUnload` | `stt` | optional | unary | probe |
| `SttGetLoadState` | `stt` | optional | unary | probe |
| `AiComplete` | `ai_provider` | required | server | probe |
| `AiGetModels` | `ai_provider` | optional | unary | probe |
| `WebSearch` | `web_search` | required | unary | probe |
| `ImageGenerate` | `image_provider` | required | unary | probe |
| `ImageGetModels` | `image_provider` | optional | unary | probe |
| `MusicSubscribe` | `music_provider` | required | server | probe |
| `MusicControl` | `music_provider` | required | unary | probe |
| `MusicGetQueue` | `music_provider` | optional | unary | probe |
| `MusicSearch` | `music_provider` | optional | unary | probe |
| `MusicPlay` | `music_provider` | optional | unary | probe |
| `NativeWidgetSubscribe` | `native_widgets` | required | server | probe |
| `NativeWidgetAction` | `native_widgets` | optional | unary | probe |
| `ExecuteAction` | `actions` | required | unary | probe |
| `GetPluginActionTypes` | `actions` | required | unary | probe |
| `GetPluginTriggerTypes` | `triggers` | required | unary | probe |
| `OnActiveTriggers` | `triggers` | optional | unary | probe |
| `GetUiContributions` | `ui_contributions` | required | unary | probe |
| `CallFromUi` | `ui_contributions` | optional | unary | probe |
| `OnConfigChanged` | `core` | optional | unary | probe |
| `OnLanguageChanged` | `core` | optional | unary | probe |
| `HealthCheck` | `core` | required | unary | probe |
| `Shutdown` | `core` | required | unary | teardown |

## 说明

- **`TtsSynthesizeStream`** —— 将一段语音以分块流的形式合成，用于降低
  首个音频片段的延迟。检测结果：astra-rs 中不存在任何守护进程侧调用点。
  三个 SDK 现在都提供了它，但没有人调用 —— 这个文件本该捕获的那种偏差
  已经不存在了，但它是 unrouted 的这个事实本身还在。
- **`TtsGetConfigFields`** —— 在 Voice 页面上由 DynamicField 渲染的
  额外 TTS 设置字段。通过守护进程的 `optional_hook` 辅助函数
  （manager/voice.rs:450）路由，所以 UNIMPLEMENTED 意味着不存在，而真正的
  故障依然是故障。
- **`TtsActivate`** —— 为一次性的、绑定到机器的封装，交付已授权语音的
  内容密钥。检测结果：自 Astra 3f17e58c6（2026-12-12）移除已授权语音的激活（vox_activation.rs 及其在 manager/voice.rs 中的调用）以来，守护进程侧不再有任何调用点。该 rpc 仍留在 proto 中，各 SDK 也仍提供它；但没有人调用。
- **`SttProcess`** —— 音频块进，转写事件出；同时承载单次和流式两种
  STT。也在 manager/voice.rs:342 处被实时驱动。两端的通道容量都是
  spec/limits.yaml:stt_audio_channel_capacity。
- **`SttLoad`** —— 加载识别器模型，附带守护进程解析好的路径和 GPU
  开关。manager/voice.rs:488 通过 `optional_hook` 路由它，这就是它为
  optional 的原因。
- **`SttGetLoadState`** —— 报告 Loaded / NotLoaded / NotNeeded，以便
  守护进程驱动空闲卸载。manager/voice.rs:530 把不存在的钩子映射为
  NotNeeded，这是钩子引入之前的行为。
- **`AiComplete`** —— 流式返回一次模型补全；这是插件能成为 AI 提供者的
  唯一方式。Python 和 TypeScript 把它绑定为一个异步生成器；Rust 把它
  绑定为一个由通道驱动的 server stream，会等待第一个数据块到来后再打开
  响应，所以未被重写的钩子依然可以返回 UNIMPLEMENTED。截至 5.4，三个
  SDK 都绑定了它，所以 `ai_provider` 在每种语言里都是可实现的。
- **`AiGetModels`** —— 列出这个提供者能运行的模型，以及每个模型希望如何被驱动（它的提示），供 Astra 的模型选择器使用。 插件启动时与其他定义一起被询问，AI 页面刷新时再次询问；UNIMPLEMENTED 或出错即表示没有列表。所选模型通过 AiComplete 的 `model` 送达，为空表示 `default_model`。模型的 `hints`（否则为列表的 `provider_hints`）只改变 Astra 在该模型上的回合，并且只在以 `plugin-provider-slots` 构建的守护进程中生效；声明 `accepts_images` 的插件必须接受 64 MiB 的消息，每个 SDK 的 capability 服务器都已如此。
- **`NativeWidgetSubscribe`** —— 把插件在 Astra 任务栏和灵动岛上绘制的小组件的树（以数据形式表达的 GPUI 构件）作为完整集合的流发送，每次变化发送一次。 SDK 自己根据插件发布的内容（NativeWidgetPublisher）提供这个流：立即发送最新的集合，之后每次发布再发送。Astra 按清单的 [[native_widgets]] 和词汇表的限制检查每个小组件，整个拒绝违反规则的小组件，并把原因写入插件的日志。
- **`NativeWidgetAction`** —— 对插件某个小组件的一次点击（无值）或一次滚轮转动（有值：格数，向上为 +），附带其树给出的 on_click / on_wheel 名称。 只有小组件当前的树为该手势提供的动作才会到达；`flyout` 永远不会到达（Astra 自己打开 flyout 树）。
- **`OnActiveTriggers`** —— 某条命令当前正在监听这个插件的哪些触发器
  类型。manager/capabilities.rs:438 通过 `optional_hook` 路由它。
- **`OnLanguageChanged`** —— Astra UI 的语言变了；重新渲染任何用户可见
  的内容。manager/ui_surface.rs:352 通过 `optional_hook` 路由它。
- **`Shutdown`** —— 干净地停止；宽限期过后进程组会被 kill。宽限期是
  spec/limits.yaml:plugin_stop_grace_secs。先响应，再退出。
- **`HealthCheck`** —— 每 15 秒一次的存活探测。在最严格的意义上是
  required：这个钩子**没有**通过 `optional_hook` 路由，所以任何错误 ——
  包括 UNIMPLEMENTED —— 都会把插件标记为已死亡（manager/health.rs:337）。
- **`Register`** —— 握手：证明 spawn token，换取插件专属的会话令牌。
  这是唯一豁免于认证拦截器的路径。此后的每一个 host rpc 都必须携带
  返回的令牌，作为 x-session-token。
- **`SendChatMessage`** —— 以这个插件的身份发送一条聊天消息，并把
  助手的回复流式传回来。会话令牌的作用范围限定在 PluginHostService
  内，所以 SDK 过去引导作者使用的 DaemonClient/ChatService 那条路径会
  返回 permission_denied —— 这个 rpc 才是唯一可行的路径。截至 5.4，
  三个 SDK 都已绑定。
- **`PushToUi`** —— 把一个事件推送进这个插件自己的 iframe 里 ——
- **`GetAiSettings`** — 用户聊天所用的提供方、模型和端点（绝不包含密钥），让插件无需读取 Astra 的文件。 早于 2026-11-10 的 Astra 会返回 UNIMPLEMENTED；已保存的端点读作 openai_compatible，Astra 自己的服务读作 astra 且没有 URL。
- **`Speak`** — 用 Astra 的声音把插件自己的话说出来；在话说完、被停止或被拒绝时返回。 speak 属于高风险（有自己独立的同意勾选框）。需要一个有权使用 Astra 的账号，并且本人开启了回复语音。最多 300 个字符，超出即被拒绝，绝不截断（spec/limits.yaml:speak_text_max_chars）；一次最多 450 个字符的播报时长，之后每秒 3 个，超出后 NOT_SPOKEN 携带 RATE_LIMITED 和 retry_after_ms。STOPPED 不是错误。早于 2026-11-12 的 Astra 会返回 UNIMPLEMENTED。
- **`StopSpeaking`** — 停止这个插件要求说出的一切，包括正在播放的和排队中的，而不停止 Astra 正在说的其他任何内容。 由 speak 限制，这是唯一一个由两个 host rpc 共用的权限；无论是否有人登录都允许调用。被它打断的每一个 Speak 都会返回 STOPPED。
- **`GetUserIdentity`** — 这次安装和已登录账号的假名 id，专为本插件生成；绝不是账号本身的 id、姓名、电子邮件或硬件序列号。 除非 authorized，否则 account_id 为空，并且在本人登录的每台设备上都相同；同一个值会作为 account_id 出现在本插件的 auth_changed 事件中。早于 2026-11-12 的 Astra 会返回 UNIMPLEMENTED。
- **`RequestSettingsChange`** — 在一张由本人作答的卡片上，请本人更改 Astra 的部分设置——只限助手自己可以更改的那些；未经本人允许，什么都不会改变。 需要一个有权使用 Astra 的账号，以及用 plugin-requests 构建功能构建的 Astra（否则为带代码 not_compiled 的 REFUSED）。1 到 8 项更改，每个路径一次，要么全部生效要么全不生效；理由最多 140 个字符，超出即被拒绝，绝不截断（spec/limits.yaml:settings_change_max_changes、settings_change_reason_max_chars）。每个插件同一时间只有一张卡片（卡片显示期间的第二个请求为 busy）；先可连续 2 个请求，之后每 120 秒 1 个（rate_limited，附 retry_after_ms）。返回 APPLIED、UNCHANGED（没有询问任何人）、DECLINED（也用于本人以前拒绝过的设置，直到它以别的方式改变或 Astra 重启）、TIMED_OUT，或带代码的 REFUSED；绝不返回当前值。调用会持续到本人作答或卡片过期。早于 2026-11-13 的 Astra 会返回 UNIMPLEMENTED。
- **`ProposeCommand`** — 以本插件自己的键名，向本人提供一条可移植的命令供其保留；本人只能在 Astra 的 Workshop 表单中保留它，表单会列出每个触发器和每个步骤。 propose_commands 属于高风险（有自己的同意复选框）：被保留的命令以后会按自己的触发器、作为本人自己的命令运行——它的步骤，包括 shell 命令这类内置步骤，都不会再次询问就运行。需要一个有权使用 Astra 的账号，以及用 plugin-requests 构建功能构建的 Astra（否则为带代码 not_compiled 的 REFUSED；早于 2026-11-13 的 Astra 会让调用以 UNIMPLEMENTED 失败）。键名为 1-64 个 a-z A-Z 0-9 . _ - 字符，同一个键名再次提供会更新同一条命令；命令最多 1 MiB 的可移植 JSON，由 Workshop 自己的读取器读取（本地字段被去掉），可以使用 Astra 的内置动作和触发器以及本插件自己的——绝不能使用其他插件的（foreign_plugin）；理由最多 140 个字符，超出即被拒绝，绝不截断（spec/limits.yaml:propose_command_max_bytes、propose_command_reason_max_chars）。每个插件同一时间只有一张卡片（卡片显示期间的第二个提供为 busy）；先可连续 2 个提供，之后每 120 秒 1 个（rate_limited，附 retry_after_ms）。返回 SAVED（enabled：保留后命令是否处于启用状态）、UNCHANGED（该键名下保留的内容正来自这次提供——本人编辑过之后也是如此；没有询问任何人）、DECLINED（也用于以前被拒绝过的正是这条命令，直到 Astra 重启）、TIMED_OUT，或带代码的 REFUSED。调用会持续到本人作答或卡片过期。
  这是 CallFromUi 的回程路径。现在三个 SDK 都已绑定。Python 曾经有
  三个发布版本只有 CallFromUi 而没有 PushToUi，导致一个 Python 编写的
  UI 插件能被调用，却无法异步作答。
- **`SetThemeContribution`** —— 为当前激活的 Astra 主题贡献颜色、
  壁纸和着色器。Phase 4 把它归为高风险，在 Tier 1 以下会拒绝，所以一个
  没有获得对应权限的绑定得到的是 permission_denied，而不是主题被
  重绘。截至 5.4，三个 SDK 都已绑定。
