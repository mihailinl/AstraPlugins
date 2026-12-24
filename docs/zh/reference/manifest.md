> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/reference/manifest.md)。如与英文版有出入，以英文版为准。英文页面由 `tools/docgen/manifest.py` 生成；这份译文不是生成产物，而是手工维护的快照，英文版重新生成后需要手工重新翻译。

# `plugin.toml` 参考手册

每一个段，每一个键，以及每一种会被拒绝的情况。生成自
[`astra-plugin-manifest`](../../../astra-plugin-cli/vendor/astra-plugin-manifest/src/manifest.rs)
—— 守护进程用来解析你清单文件的那个 crate，作为 vendor 依赖存在于
本仓库中，并由 `tools/check-manifest-crate.sh` 保持和 Astra 那份拷贝
逐字节一致。不存在第二份清单定义能和本页产生分歧。

从 `plugin.toml` 解析出的完整插件清单。

刻意**不是** `deny_unknown_fields`：各个段是随着不同发布版本陆续加入
的 —— `[permissions]` 是最后加入的一个 —— 一个更旧的守护进程必须能够
跳过它不认识的段，而不是拒绝整个插件。`[capabilities]` 是例外，
[`Capabilities`] 解释了原因。

## 各个段

| 段 | 是否必需 | 声明什么 |
|---|---|---|
| [`[plugin]`](#plugin) | **是** | 插件的身份和元数据。 |
| [`[entry]`](#entry) | **是** | 如何启动插件进程。 |
| [`[capabilities]`](#capabilities) | 否 | 插件**实现**了什么，守护进程→插件方向。 |
| [`[permissions]`](#permissions) | 否 | 插件申请**调用**什么，插件→守护进程方向 —— 这是一份*申请*。 |
| [`[config]`](#config) | 否 | 插件配置的 JSON Schema（自动生成设置界面）。 |
| [`[dependencies]`](#dependencies) | 否 | 一张字符串表，没有自己的 schema。 |
| [`[platform]`](#platform) | 否 | 平台要求 —— `plugin.toml` 中的 `[platform]`。 |
| [`[build]`](#build) | 否 | `astra-plugin build` 添加的构建元数据。 |
| [`[ui]`](#ui) | 否 | 在 plugin.toml 中声明的 UI 贡献定义。 |
| [`[[native_widgets]]`](#native_widgets) | 否 | 它在 Astra 栏和灵动岛上绘制的小组件（`[[native_widgets]]`），在插件运行之前就列在设置中；需配合 `capabilities.native_widgets`。 |
| [`[tools]`](#tools) | 否 | **插件对自身工具的声明**（`[tools]`），通过 [`PluginManifest::tool_danger`] 读取。 |

一个这个 Astra 不认识的段会被**保留，而不是拒绝**——各个段是随发布
版本陆续加入的，一个更旧的守护进程必须能够跳过其中之一。
`[capabilities]` 是唯一的例外，原因见下文。
未知的顶层键同样会被保留，只有两个[保留](#保留的顶层键)键除外。

## 保留的顶层键

有两个键位于所有表之上，二者都是**保留的**。如今的插件不写它们，或者只写它本来就是的东西；任何其他值都会被拒绝。

| 键 | 如今接受的值 | 其他任何值被拒绝时的消息 |
|---|---|---|
| `kind` | 不写，或 `"plugin"` | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `requires` | 不写、`[]`、`{}`，或像 `""` 这样的空白字符串 | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |

不是字符串的 `kind` 同样会被拒绝：`kind` must be a string such as "plugin", not &lt;type&gt;.

**`kind`.** **保留、失败即关闭：这是哪一种工坊条目。** 不写或 `"plugin"`。

工坊将承载其他种类（游戏集成、库、角色、动画包 —— `MARKETPLACE_PLAN.md`），每种都有自己的安装器。这个结构体的其余部分对未知键是刻意宽容的，所以没有这一条，一个早于“种类”概念的构建会把游戏集成的 `kind = "game-integration"` 当作噪声读过，并把它当作插件安装。[`check_reserved_keys`] 转而拒绝它，并给出一句人能据以行动的话。

**`requires`.** **保留、失败即关闭：这个条目需要的其他条目**（`[{ id, range }]`）。不写或为空。

这个构建中没有解析器，所以需要解析器的条目无法被正确安装：在缺少其依赖的情况下安装它，是一次“看起来”成功的损坏安装。

**未来的条目种类会另行公告。** 在 Astra 和 `astra-plugin` 的某个版本接受它之前，遇到任何其他值的工具都会拒绝它，而不是把它当作噪声读过。这个清单文件在其他地方都会保留它不认识的键，所以没有这条规则的读取方会把未来的游戏集成当作插件安装，并安装一个缺少其所需条目的条目。守护进程在安装时拒绝。`astra-plugin check`、`build`、`publish`、`dev` 和 `test` 用同一句话拒绝，说成 "this version of the CLI"，`doctor` 会报告它。`astra-plugin new` 从不写这两个键中的任何一个。

**`check_reserved_keys`.** 这两个保留的顶层键，在任何读取清单文件的地方都以同样方式判定：在 [`PluginManifest::from_str`] 中从原始文档判定（这样即便未来清单的其余部分无法按插件清单解析，拒绝也会优先），在 [`PluginManifest::validate`] 中从已解析的结构体判定（这样直接反序列化的调用方也受约束）。

不写 `kind` 或写 `"plugin"` 会通过；任何其他种类都会被拒绝。不写 `requires`、空列表、空表或空字符串会通过；其他任何值都会被拒绝。

## `[plugin]`

插件的身份和元数据。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `id` [†](#什么会被拒绝) | string | **是** | — | — |
| `name` [†](#什么会被拒绝) | string | **是** | — | — |
| `version` [†](#什么会被拒绝) | string | **是** | — | — |
| `description` | string | 否 | `""` | — |
| `author` | string | 否 | `""` | — |
| `license` | string | 否 | `""` | — |
| `homepage` | string | 否 | `""` | — |
| `min_astra_version` [†](#什么会被拒绝) | string | 否 | `""` | 这个插件能运行在的最旧的 Astra 版本，以 semver 版本号表示（`"0.9.0"`）。 |
| `target` [†](#什么会被拒绝) | array of strings | 否 | 空 | The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). |
| `call_timeout_secs` | integer | 否 | 无 | 守护进程在放弃 `CallTool` / `ExecuteAction` 之前会等待多少秒。 |

† 带有一条会直接拒绝清单文件的规则 —— 具体条件和消息见
[什么会被拒绝](#什么会被拒绝)。

**`plugin.min_astra_version`。** 这个插件能运行在的最旧的 Astra 版本，
以 semver 版本号表示（`"0.9.0"`）。空值 = 没有要求。

它的*语法*在所有地方都由 [`PluginManifest::validate`] 校验。它的*值*
只有在一个知道自身版本的构建中才会和正在运行的 Astra 比较 —— 参见
[`crate::host_astra_version`]。它曾经整整一个发布周期都只是一个被解析
却从未被读取的字段，所以一个需要宿主没有安装的守护进程功能的插件，
表面上会干净地完成安装，只在需要该功能的那一次调用时才失败，而用户会
把这解读为"这个插件坏了"。

**`plugin.target`.** The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). The daemon's Link server reads it: a plugin learns WHICH game sent a Link event only when `target` names that game, and only for that game. A game the user added by hand (`local-…`) has a key that differs from machine to machine, so a plugin never names one. Empty = no game.

Validated by [`PluginManifest::validate`] everywhere, CLI included.

**`plugin.call_timeout_secs`。** 守护进程在放弃 `CallTool` /
`ExecuteAction` 之前会等待多少秒。`None` → 使用守护进程的
`PLUGIN_CALL_TIMEOUT`。

一个作为长时间运行智能体前端的插件，必须声明这个值：守护进程的默认值
被刻意设得比"永远"要低，一个自身工作预算超过它的插件，其结果会在子
进程仍在运行时被丢弃（`coding-agents` 的默认值是 180 秒）。这是按插件
设置的，就像 `McpServerConfig::timeout_secs` 是按服务器设置的一样。

## `[entry]`

如何启动插件进程。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `command` [†](#什么会被拒绝) | string | **是** | — | — |
| `args` | array of strings | 否 | 空 | — |
| `cwd` | string | 否 | `.` | — |
| `runtimes` | array of strings | 否 | 空 | — |

† 带有一条会直接拒绝清单文件的规则 —— 具体条件和消息见
[什么会被拒绝](#什么会被拒绝)。

## `[capabilities]`

插件**实现**了什么，守护进程→插件方向。

**这里出现未知的键会让整个清单文件失败。** `Capabilities` 是所有段
中唯一带有 `#[serde(deny_unknown_fields)]` 的：它完全由可选开启的
布尔值构成，所以一个拼写错误否则看起来会和 `false` 一模一样，插件
会以什么都没声明的状态被安装。这不是假设 —— 曾有三个已发布的示例
声明了 `ui_panels`，一个任何守护进程都从未拥有过的名字，唯一的症状
就是 `astra-plugin check` 打印出"No capabilities enabled"。

每个键都是布尔值，默认为 `false`。右边一列是与
[`spec/hooks.yaml`](../../../spec/hooks.yaml) 的连接：为了让这个能力
起码能工作，你的插件必须提供的钩子。`optional` 的钩子在这里被省略了；
[`parity.md`](./parity.md) 有全部内容。

| 键 | 它要求你实现的钩子 |
|---|---|
| `tools` | `ListTools`、`CallTool` |
| `tts` | `TtsSynthesize`、`TtsListVoices` |
| `stt` | `SttProcess`、`SttGetLanguages` |
| `wakeword` | 无 |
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
| `dom_access` | 无 |

**从未真实存在过的名字：**

- `ui_panels` → `ui_contributions`

## `[permissions]`

插件申请**调用**什么，插件→守护进程方向 —— 这是一份*申请*。

不存在意味着除了始终被允许的引导集合（§5.6）之外，没有任何 host RPC。
一个插件实际持有的权限集合，是由守护进程根据其来源解析出来的，对于
一个拥有信任记录的插件，永远不会从这里读取：清单文件位于插件自己的
目录中，插件是可以写入它的。

每个键都是一个权限 id，每个值都是一张表。

一个这个 Astra 不认识的 id 会被保留但不起作用：这是为了向前兼容，而且
`permissions_hash` 是由三种实现针对这些字节计算出来的，所以一个丢弃了
无法识别的键的读取者，会在"到底签的是什么"这个问题上和另外两个产生
分歧。

| Id | 限制的调用 | 独立的同意勾选框 | 在本地导入时被拒绝 | 授予什么 |
|---|---|---|---|---|
| `fire_trigger` | `FireTrigger` | 否 | 否 | 运行用户已保存的自动化流程。 |
| `subscribe_events` | `SubscribeEvents` | 否 | 否 | 接收守护进程事件。 |
| `set_variable` | `SetVariable` | 否 | 否 | 写入守护进程的变量上下文（限定在调用插件的命名空间内）。 |
| `send_chat_message` | `SendChatMessage` | **是** | **是** | 驱动一次 AI 对话轮次。 |
| `push_to_ui` | `PushToUi` | **是** | 否 | 向 Astra 窗口推送一个事件。 |
| `set_theme_contribution` | `SetThemeContribution` | **是** | **是** | 重新设置整个应用的样式。 |
| `dom_access` | — | **是** | **是** | 在 Astra 窗口内运行插件自己的代码，能访问用户的对话以及每一个其他插件的界面。 |
| `client` | — | **是** | **是** | 作为一个客户端前端存在（有自己的聊天界面、自己的会话）。 |
| `read_ai_settings` | `GetAiSettings` | 否 | 否 | 读取用户聊天所用的提供方、模型和端点（绝不包含密钥）。 |
| `speak` | `Speak`, `StopSpeaking` | **是** | 否 | 用 Astra 的声音把插件自己的话说出来。 |
| `read_user_identity` | `GetUserIdentity` | 否 | 否 | 这次安装和已登录账号的假名 id，专为本插件生成（绝不是账号本身的 id、姓名或硬件序列号）。 |
| `receive_attachments` | — | **是** | 否 | 本人附在某一轮所回答的消息上的图片，交给本插件中声明了 `wants_attachments` 的工具（`PluginCallToolRequest.attachments`）。 |
| `request_settings_change` | `RequestSettingsChange` | 否 | 否 | “请”本人更改 Astra 的部分设置（只限助手自己可以更改的那些）。 |
| `propose_commands` | `ProposeCommand` | **是** | 否 | 向本人“提供”一条命令供其保留（一条可移植的命令，按 Workshop 命令的方式读取）。 |

*Gates（限制的调用）*是指没有这项权限时守护进程会拒绝的那个 host
RPC，来自 [`spec/hooks.yaml`](../../../spec/hooks.yaml)；一致性规则
R6 会把这一列和守护进程自己的 `HOST_RPC_PERMISSIONS`（也就是
`require_permission` 所读取的表）进行核对。空单元格代表一个不限制任何
RPC 的权限：`dom_access` 决定一个 UI 贡献如何被渲染，`client` 是一道能力
上限，`receive_attachments` 决定守护进程会向工具发送什么
（`PluginCallToolRequest.attachments`）。

*Refused to a local import（在本地导入时被拒绝）*是对用户手动导入
（而不是从商店安装）的 `.astraplugin` 文件所施加的上限：这些 id 会被
直接丢弃，而不会有任何警告。在开发者模式下加载的源码目录被刻意不设
上限 —— 那是 UI 插件的创作循环。

### 权限键的值

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `reason` | string | 否 | `""` | 作者自己的话，以*从属于*应用自有标签的方式渲染出来（§4.3：带引号、纯文本、不超过 140 字符、始终带有"The author says:"前缀）。 |
| `types` | array of strings | 否 | 空 | `subscribe_events.types` —— 申请的事件类型。 |
| `scopes` | array of strings | 否 | 空 | `set_variable.scopes` —— `"plugin"` / `"session"` / `"persistent"`。 |

**`<permission>.reason`。** 作者自己的话，以*从属于*应用自有标签的
方式渲染出来（§4.3：带引号、纯文本、不超过 140 字符、始终带有"The
author says:"前缀）。它永远不是标签本身 —— 措辞的修正随 Astra 一起
发布，绝不能被一个上架条目自行编造。

**`<permission>.types`。** `subscribe_events.types` —— 申请的事件
类型。

**这是一个白名单，空白名单意味着什么都不允许。** 参见
[`Permissions::event_types`]。

**`<permission>.scopes`。** `set_variable.scopes` —— `"plugin"` /
`"session"` / `"persistent"`。保留字段；守护进程今天已经按插件 id
对每个插件的写入做了命名空间隔离，所以这个字段目前还没有任何收窄
作用，之所以被解析，是为了让声明它的清单文件在任何地方都得到相同的
哈希值。

**`fire_trigger`。** `PluginHostService.FireTrigger` —— 运行用户已
保存的自动化流程。

**`subscribe_events`。** `PluginHostService.SubscribeEvents` —— 接收
守护进程事件。

携带一个参数：[`PermissionRequest::types`] 是事件类型的**白名单**，
它由守护进程强制执行，而不是靠插件发送的过滤器。没有它，每个订阅者会
收到每一个事件 —— 包括携带用户转写内容的 `speech_recognized`。

**`set_variable`。** `PluginHostService.SetVariable` —— 写入守护进程
的变量上下文（限定在调用插件的命名空间内）。

**`send_chat_message`。** `PluginHostService.SendChatMessage` ——
驱动一次 AI 对话轮次。**高风险。**

**`push_to_ui`。** `PluginHostService.PushToUi` —— 向 Astra 窗口
推送一个事件。**高风险。**

**`set_theme_contribution`。**
`PluginHostService.SetThemeContribution` —— 重新设置整个应用的样式。
**高风险。**

**`dom_access`。** 在 Astra 窗口内运行插件自己的代码，能访问用户的
对话以及每一个其他插件的界面。**高风险，也是 §4.3 中唯一会附加第二
个界面的权限。**

**`client`。** 作为一个客户端前端存在（有自己的聊天界面、自己的
会话）。**高风险。**

**`read_ai_settings`。** `PluginHostService.GetAiSettings`——读取用户聊天所用的提供方、模型和端点（绝不包含密钥）。不属于高风险，在 Tier 2 也不会被拒绝：它让调用用户模型的插件无需读取 Astra 的文件就能知道模型在哪里，把它定为高风险只会把诚实的插件推回 `settings.json`。

**`speak`。** `PluginHostService.Speak` / `StopSpeaking`——用 Astra 的声音把插件自己的话说出来。**高风险：**这些话会被当作 Astra 的话听到。在 Tier 2 也不会被拒绝：播报是插件很常见的需求，勾选框就是那个决定。

**`read_user_identity`。** `PluginHostService.GetUserIdentity`——这次安装和已登录账号的假名 id，专为本插件生成（绝不是账号本身的 id、姓名或硬件序列号）。不属于高风险，在 Tier 2 也不会被拒绝：它是机器序列号的诚实替代方案，把它定为高风险只会把按人限制使用的插件推回序列号。

**`receive_attachments`。** 本人附在某一轮所回答的消息上的图片，交给本插件中声明了 `wants_attachments` 的工具（`PluginCallToolRequest.attachments`）。它不是 host RPC：图片由守护进程发送，而且只在由对话引起的调用中发送。**高风险：** 本人的照片会到达第三方代码。在第 2 层级不会被拒绝：和 `speak` 一样，勾选框就是决定。

**`request_settings_change`。** `PluginHostService.RequestSettingsChange`——“请”本人更改 Astra 的部分设置（只限助手自己可以更改的那些）。每个请求都是一张由本人作答的卡片，列出每项设置现在的值、将要变成的值，以及插件给出的理由；未经本人允许，什么都不会改变。不属于高风险，在第 2 层级也不会被拒绝：每一次的卡片本身就是同意，而改为直接改写 `settings.json` 的插件从未询问过任何人。

**`propose_commands`。** `PluginHostService.ProposeCommand`——向本人“提供”一条命令供其保留（一条可移植的命令，按 Workshop 命令的方式读取）。每次提供都是一张卡片，命令只能从它的表单中保留，表单会列出每个触发器和每个步骤。**高风险：**被保留的命令以后会按自己的触发器、以 Astra 的权限运行——值得在安装时有自己的复选框。在第 2 层级不会被拒绝：每一次的表单本身就是决定。

## `[config]`

插件配置的 JSON Schema（自动生成设置界面）。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `schema` | string | **是** | — | 以字符串形式表示的 JSON Schema。 |

## `[dependencies]`

一张 `name = "版本要求"` 形式的自由表格。两边都是字符串，crate 也是
这样读取它们的 —— `HashMap<String, String>`，没有 schema，没有解析
过程，也不会从它安装任何东西。`astra-plugin check` 会列出声明了什么，
并在某项要求为空时发出警告；这就是它的全部作用。

## `[platform]`

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `os` | array of strings | 否 | 空 | — |
| `arch` | array of strings | 否 | 空 | — |

**`KNOWN_OS_VALUES`** —— `linux`、`windows`、`macos`

`[platform] os = [...]` 可以指名的 `os` 取值，使用
[`current_platform`] 所讲的那套词汇。

这个范围比 Astra 实际提供守护进程的平台集合更广：声明 `os =
["macos"]` 是在对插件本身做出一个陈述，而不是在断言存在一个宿主。一个
拒绝它的校验器，实际上会拒绝一份正确的清单文件。

**`KNOWN_ARCH_VALUES`** —— `x86_64`、`aarch64`

`[platform] arch = [...]` 可以指名的 `arch` 取值。

**`RESERVED_PLATFORM_KEYS`** —— `linux-x64`、`windows-x64`、`macos-arm64`、`linux-arm64`、`windows-arm64`、`macos-x64`、`noarch`

注册表 schema 保留的每一个构件键，按生成器应当输出它们的顺序排列。

只有 [`platform_key_for`] 决定这些键中哪些是*正在运行的守护进程*会
接受的，而它接受其中两个。其余的之所以被保留，是为了让 Astra 日后
如果为那些宿主提供了支持时，索引格式不必再改动；也是为了让一个注册表
校验器能够拒绝一个拼写错误（`mac-arm64`、`linux-amd64`），而不是写入
一个永远不会有任何守护进程去查找的键。

**被保留不代表被支持。** Astra 为 x86_64 的 Linux 和 Windows 提供守护进程，并且自 0.2.8 起为 Apple Silicon 的 macOS（`macos-arm64`）提供。它不会为 Intel Mac 或 arm64 的 Linux/Windows 构建守护进程，所以在 `macos-x64`、`linux-arm64` 或 `windows-arm64` 下发布的包，没有任何宿主可以运行它。一个产出这类键的生成器，实际上是在发布一个没有人能安装的文件。

`noarch` 是解释型语言（TypeScript、Python）的情形。它在这里为校验器
而保留，但守护进程**不会**去查找它：按照包规格，索引会把同一个 URL
和摘要写在每一个*受支持*的平台键下面，所以一个 `noarch` 包和其他任何
包一样，能在 `linux-x64` / `windows-x64` / `macos-arm64` 下被找到。

守护进程运行时路径中没有任何地方会读取这份列表 —— 使用它的是注册表
仓库中的索引生成器、CLI 的 `check`，以及下面那个用来保证两边内容
一致的测试。它之所以紧邻着那个决定这些键中哪个是真实存在的函数，是
因为只有在那里才能把这两个事实放在一起读到。

## `[build]`

`astra-plugin build` 添加的构建元数据。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `bundled` | boolean | 否 | `false` | — |
| `language` | string | 否 | `""` | — |
| `python_version` | string | 否 | `""` | — |
| `requirements_lock` | string | 否 | `""` | — |

## `[ui]`

在 plugin.toml 中声明的 UI 贡献定义。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `contributions` | array of tables | 否 | 空 | — |

### `[[ui.contributions]]`

来自清单文件的一个静态 UI 贡献定义。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `id` | string | **是** | — | — |
| `slot` | string | 否 | `""` | — |
| `css_target` | string | 否 | `""` | — |
| `position` | string | 否 | `""` | — |
| `url` | string | 否 | `""` | — |
| `label` | string | 否 | `""` | — |
| `icon_svg` | string | 否 | `""` | — |
| `width` | integer | 否 | `0` | — |
| `height` | integer | 否 | `0` | — |
| `transparent` | boolean | 否 | `false` | — |
| `pointer_events` | boolean | 否 | `true` | — |
| `z_index` | integer | 否 | `0` | — |
| `props` | table of strings | 否 | 空 | — |

## `[[native_widgets]]`

它在 Astra 栏和灵动岛上绘制的小组件（`[[native_widgets]]`），在插件运行之前就列在设置中；需配合 `capabilities.native_widgets`。

插件绘制的一个小组件（`[[native_widgets]]`）。

| 键 | 类型 | 是否必需 | 默认值 | 是什么 |
|---|---|---|---|---|
| `id` | string | **是** | — | 小写字母、数字和连字符；在插件内唯一。 |
| `name` | string | **是** | — | 设置中显示的名称。 |
| `formats` | array of strings | **是** | — | 取自 [`NATIVE_WIDGET_FORMATS`]；至少有一个不是 `flyout`。 |

## `[tools]`

**插件对自身工具的声明**（`[tools]`），通过 [`PluginManifest::tool_danger`] 读取。有意保存为原始 TOML：本构建不理解的值会逐条忽略，绝不会让整个清单无法解析——`[tools.danger]` 中的笔误只应损失那一条声明，而不是整个插件。

目前它只有一张表 `[tools.danger]`：工具名 → `"low"`。这是一项声明，且只是规则的一半：守护进程只在版主审核过的目录版本中才认可声明的 `low`（清单位于审核过的包内，因此运行中的插件事后无法提高自己的声明）。其他所有情况下，插件的每个工具都是 `High`。

### `[tools.danger]`

工具名 → `"low"` 的表，`"low"` 是插件唯一可以声明的级别。名称是插件注册时的工具名，不带 `plugin__<id>__` 前缀。

```toml
[tools.danger]
read_board = "low"
```

有意宽松：任何其他值只会让该条目被忽略，并在日志中记一行，清单照常加载。`[tools]` 下的其他键属于更新版本的 Astra，会被跳过。Astra 只在版主审核过的目录版本中认可声明的级别；否则插件的每个工具仍像以前一样请求确认。

## 什么会被拒绝

`PluginManifest::validate` 能产出的每一种拒绝，连同触发它的条件。这些
条件就是 Rust 表达式本身：`plugin.id` 会成为路径的一部分 ——
`<plugins_dir>/<id>/`，被创建，之后又会被 `remove_dir_all` —— 所以
改写字符集规则不是这一页愿意做的事。
前三行是保留键，它们的规则是一个 `match`，因此用文字表述；它们先于其他任何一行被检查。

| 清单文件在以下条件下被拒绝 | 消息 |
|---|---|
| `kind` 是 `"plugin"` 以外的字符串（[保留](#保留的顶层键)） | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `kind` 不是字符串（[保留](#保留的顶层键)） | `kind` must be a string such as "plugin", not &lt;type&gt; |
| `requires` 不为空（[保留](#保留的顶层键)） | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |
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

`min_astra_version` 是唯一一条分成两半的规则。它的**语法**在所有地方
都会被检查，包括在 `astra-plugin check` 中：一个不是 semver 版本号的
值，是一个什么都约束不了的声明约束。它的**值**只有在一个自身就是
Astra 的构建中才会被比较 —— 因为一个工具因为插件面向一个比自己更新的
守护进程就拒绝去看这个插件，那是没有道理的。
