> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/4-sdk/python.md)。如与英文版有出入，以英文版为准。

# Python SDK

PyPI 上的 `astra-plugin-sdk`。继承 `Plugin`，用装饰器标注方法，
运行它。

<!-- doctest: illustrative reason="a requirements.txt fragment; the scaffold that contains it is what the python-plugin blocks below are executed against" -->
```
astra-plugin-sdk>=0.6,<0.7
grpcio>=1.60.0
grpcio-tools>=1.60.0
protobuf>=4.25.0
```

Python 插件打包为 **`noarch`**：每个平台共用一个包。它的 `[entry]` 是
`command = "python"`、`args = ["-m", "src.plugin"]`、
`runtimes = ["python"]`。

## 插件的形态

<!-- doctest: python-plugin -->
```python
"""Timer — an Astra plugin."""

from astra_plugin_sdk import BadArguments, Plugin, TriggerTypeDef, tool


class Timer(Plugin):
    """Start countdowns from chat."""

    @tool("Start a countdown. Use it when the user asks to be reminded in N minutes.")
    async def start_timer(self, minutes: int, label: str = "") -> str:
        # The signature IS the schema. `minutes` is required because it has no
        # default; `label` is optional because it has one; the type hints become
        # the JSON types the model is shown.
        if minutes <= 0:
            raise BadArguments("give me at least a minute")
        await self.log_info(f"timer for {minutes}m")
        await self.fire_trigger("timer_started", {"minutes": minutes, "label": label})
        return f"timer set for {minutes} minutes"

    async def get_trigger_types(self) -> list[TriggerTypeDef]:
        return [TriggerTypeDef(type="timer_started", label="Timer started")]


if __name__ == "__main__":
    Timer().run()


# ── tests ─────────────────────────────────────────────────────────────────────
# Plain `def test_*` functions: the harness is synchronous on purpose, so a
# plugin's test suite needs no pytest-asyncio, no event-loop fixture and no
# "coroutine was never awaited" to decode.

def test_it_starts_a_timer():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=5)
        assert result.unwrap() == "timer set for 5 minutes"

        fired = h.host.fired_triggers("timer_started")
        assert len(fired) == 1
        assert fired[0].payload["minutes"] == 5


def test_zero_minutes_is_a_bad_argument():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=0)
        assert not result.success
        assert result.code == "BAD_ARGUMENTS", result.code


def test_the_tool_is_registered_under_the_name_the_daemon_uses():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        assert h.tool_names() == ["start_timer"]
        h.assert_schema_accepts("start_timer", "minutes", "label")
```

## 装饰器

| | |
|---|---|
| `@tool("description")` | 一个模型可以调用的函数。参数会变成 schema |
| `@action("label", icon_svg="…")` | 命令编辑器中的一个步骤，以及它在那里佩戴的图形 |
| `@trigger("label", icon_svg="…")` | 一种触发器类型，以及它的图形 |
| `@ui_call` | 插件自己的 UI iframe 可以调用的一个方法 |
| `@ui_page` · `@ui_slot` · `@ui_effect` · `@ui_overlay` · `@ui_inject` | **类**装饰器。注册一个 UI 贡献，服务来自包内的 `ui/` 目录，或者插件自己提供的一个 URL |
| `Field(...)` | 细化某一个参数的 schema —— 描述、范围、枚举值 |

**步骤所佩戴的图形。** `@action` 或 `@trigger` 上的 `icon_svg`
是用户在画布上、面板中以及该步骤的配置标题处所看到的内容。请传入完整的 SVG 标记，
而不是路径字符串：给它一个 `viewBox`，不要写 `width`/`height`（尺寸由 Astra 决定，
而这三处并非同样大小），并使用 `currentColor` 绘制，使其跟随每处为图标着色的方式。
标记在渲染前会被净化——脚本、事件处理器和外部引用会被移除而非拒绝——因此请保持为
简单的线条图形。省略它，步骤依然会绘制：它会回退到插件自身的图标，然后回退到通用的
插件标记。

其他一切都是对 `Plugin` 的重写：`tts_synthesize`、`tts_list_voices`、
`tts_config_fields`、`stt_transcribe`、`stt_transcribe_stream`、
`stt_get_languages`、`stt_load` / `stt_unload` / `stt_load_state`、
`ai_complete`、`get_action_types`、`execute_action`、
`get_trigger_types`、`get_ui_contributions`、`handle_ui_call`、
`on_config_changed`、`on_language_changed`、`on_active_triggers`、
`on_shutdown`、`health_check`。

## 调用 Astra

`Plugin` 上的便捷方法 —— `self.log_info`、`self.log_warn`、
`self.log_error`、`self.fire_trigger(type, payload_dict)`、
`self.push_to_ui(event, payload_dict)` —— 以及其余所有内容都在
`self.host` 上：

| `self.host.…` | 权限 |
|---|---|
| `log(level, message)` · `get_config()` · `get_daemon_info()` | 无 |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope="session")` | `set_variable` |
| `subscribe_events(types, exclude_source_id="")` | `subscribe_events` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(text, …)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`get_daemon_info()` 返回守护进程的 `PluginDaemonInfoResponse`：`version`、`state`、
`grpc_port`、`language` 和 `core_state`。**`state` 是守护进程本身，永远是 `"running"`；语音核心的
状态是 `core_state`**——麦克风开启并等待时是 `"listening"`，而不是 `"ready"`。除非插件在
`subscribe_events` 的 `types` 里被授予了 `state_changed`，否则它是空的；Astra 被锁定期间它也是
空的，所以 `""` 的意思是“没有告诉你”，而不是“已停止”。`core_state` 自 Astra 0.2.9 起才有；在 0.2.8 上该字段不存在，读出来是 `""`。

**事件流以快照开头，而不是以沉默开头。** **自 Astra 0.2.9 起；在 0.2.8 上事件流一开始是静默的——请等待事件。** 把你的类型列在 `subscribed_events()` 里，SDK 就会替你
订阅并重连。每一次订阅——第一次，以及每一次重连——都以 `lock_state_changed`（`locked`、
`passcode_set`）开头，随后是一个 `previous` **等于** `current` 的 `state_changed`：语音核心此刻的
状态。两者通过与实时事件相同的过滤器，所以各自都需要在 `types` 里写上名字，而且 Astra 被锁定
期间只会收到锁定事件。因此 `on_state_changed(event)` 在启动时会以一个*不是状态转换*的状态被
调用一次——把它当作转换之前，先检查 `event["previous"] != event["current"]`——而没有类型化
钩子的 `lock_state_changed` 会到达 `on_event`。其余内容见
[权限](../3-reference/permissions.md#参数)。

> **`DaemonClient` 今天对任何插件都不起作用。** 守护进程把每一个插件
> 都注册为 `ClientType::PluginClient`，它的认证拦截器会拒绝这个身份
> 访问 `/astra.PluginHostService/` 之外的任何路径，返回
> `permission_denied("plugin session tokens are scoped to
> PluginHostService")` —— `client = true` 对此没有任何改变。所以
> `submit_user_message`、`subscribe_chat_events`、`speak` 和
> `get_settings` 全都会在运行时失败。守护进程那一侧的部分还没有被
> 构建出来，而不是坏掉了。
>
> **`host.send_chat_message` 是唯一一条能真正驱动 AI 对话轮次的可用
> 路径。**

留给守护进程侧落地后使用：在 `DaemonClient` 上是
**`submit_user_message`**，不是 `send_message`。完整的客户端会被交给
`on_daemon_client_ready(client)`，但只针对声明了 `client = true` 且
`is_client()` 返回 `True` 的插件。

## 更新后仍会保留的文件

更新会替换插件的文件夹，而这个文件夹也是插件的工作目录。写在那里的登录信息、历史记录或数据库会随下一个版本消失。请把这类文件放在 `self.data_dir()` 中：该文件夹已经创建好，只属于这个插件，更新不会改动它。

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tests/test_data_dir.py." -->
```python
(self.data_dir() / "history.json").write_text(json.dumps(history))
```

Astra 通过 `ASTRA_PLUGIN_DATA_DIR` 给出这个文件夹。较旧的 Astra 不会给出；这时使用用户本地数据中的 `astra-plugin-data/<插件 id>`，等 Astra 给出文件夹后，保存在那里的内容会移过去。移除插件时可能会删除这个文件夹，所以用户要求生成的文档应保存在用户指定的位置。在测试中，`testing.Harness` 从一个空文件夹开始。

## 触发器点燃后，产出去了哪里

在处理来自 Astra 的调用时点燃的触发器，会被归属到那次调用。因此它引发的一切——
一次命令运行、一句朗读、一条聊天消息——都会落在用户此刻正看着的那段对话里。
**为此你不需要写任何代码。** SDK 会替你把一份不透明的租约，从进来的调用一直带到
出去的 `FireTrigger`：

<!-- doctest: illustrative reason="a method fragment, not a plugin: it needs the enclosing `class(Plugin)` the python-plugin block at the top of this page already executes. The behaviour it claims is executed by tests/test_causality.py, which drives a real plugin over a real socket." -->
```python
@tool("Roll dice")
async def roll_dice(self, count: int = 1):
    results = self.roll(count)
    await self.fire_trigger("on_roll_value", {"value": results[0]})  # attributed
    return f"rolled {results}"
```

从别处点燃的触发器是**根事件**：守护进程会把它归入本插件自己的自动化线程，而不是
去猜是哪段对话。这包括在 `on_start` 里启动的后台任务、定时器、来自 C 扩展的回调，
以及你自己开的线程上的任何东西。这是正确答案，不是降级的答案——落错对话比不落更
糟。

其机制是 `contextvars.ContextVar`，所以它会跟着 `await`、`asyncio.create_task`
和 `asyncio.gather` 走。**`loop.run_in_executor` 不会复制上下文**，因此交给线程池
的工作会丢失归属：

<!-- doctest: illustrative reason="three lines out of the middle of a coroutine; there is no `loop` or `work` here to bind. The workaround is executed by test_a_context_copied_across_the_executor_carries_the_cause, so this cannot become a rumour." -->
```python
loop = asyncio.get_running_loop()
ctx = contextvars.copy_context()
await loop.run_in_executor(None, lambda: ctx.run(work))   # keeps it
```

能在协程里点燃就在协程里点燃；不能的地方，就把上下文复制过去。

这些你自己的测试都能检验：根事件的 `FiredTrigger.caused_by` 是 `None`，而
`WireHarness.lease("...")` 会按守护进程的方式发出调用。

## 错误

抛出(raise)它们；SDK 会把它们映射为和另外两个 SDK 相同的传输层错误码。

`BadArguments` · `NotFound` · `NotConfigured` · `Unauthorized` ·
`RateLimited` · `Unavailable` · `Timeout` · `InternalError`，全都是
`PluginError` 的子类，`ErrorCode` 是对应的枚举。参见
[`reference/errors.md`](../reference/errors.md)。

## 能力相关的类型是数据类(dataclass)

`ToolDef`、`VoiceInfo`、`AiModelInfo`、`FieldDef`、`DropdownOption`、
`FieldCondition`、`ActionTypeDef`、`TriggerTypeDef`、
`UiContribution`。

在期望一个数据类的地方返回一个原始的 `dict` 依然能用，会发出一个
`DeprecationWarning`：0.5.0 中弃用，0.7.0 起可移除。在 CI 中用
`python -W error::DeprecationWarning` 来卡住这类情况。

## 测试

| | |
|---|---|
| `testing.Harness` | 在本进程内，通过真实的能力服务端(servicer)驱动插件 |
| `testing.WireHarness` | 把插件作为一个独立进程，通过 gRPC 驱动 |
| `testing.RecordingHost` | 你的插件告诉 Astra 的内容：`fired_triggers()`、`logs()`、`variables()`、`ui_pushes()`、`chat_messages()`，外加 `fail_next` / `fail_always` |
| pytest 夹具(fixture) | 如果你用 pytest，有 `astra_harness` 和 `astra_wire` |

`h.call_tool("name", **args)` 把工具名当作**位置参数**接收 —— 签名中的
那个 `/` 是有实际作用的，因为如果一个工具自己的参数恰好也叫 `name`，
否则它就会变得无法调用。

这个测试工具调用的是真正的服务端(servicer),所以它能覆盖到直接调用方法
本身覆盖不到的东西：这个工具是否以守护进程将会使用的名字注册、它的
schema 能否解析、参数能否在 `json.dumps` → `json.loads` 之间存活、
返回值能否被序列化，以及一个被抛出的错误最终会变成守护进程据以行动的
哪个错误码。

## 这个 SDK 目前还做不到的事

- **`DaemonClient` 不能正常工作。** 守护进程把每个插件的会话令牌都
  限定在了 `PluginHostService` 范围内，所以守护进程侧的每一个服务都
  会返回 `permission_denied` —— 包括 `client = true` 的插件在内。
  请使用 `host.send_chat_message`。
- **没有属于你自己的 `stdout`。** SDK 会把 stdout 重新配置为行缓冲
  模式，因为守护进程的监督进程要读取它来确认插件还活着；块缓冲会导致
  监督进程在启动超时时把这个进程回收掉。请使用日志桥接
  (`install_logging_bridge`),而不是 `print`。
- **启动比另外两个 SDK 慢**——需要启动解释器再加上导入 `grpcio`。
  守护进程给到首行输出的预算是 20 秒，相当宽松，但如果一个插件在模块
  作用域就导入了一个庞大的 ML 技术栈，还是有可能超时。请把导入延迟到
  真正需要它的那个钩子内部。
- **`tts_synthesize_stream` 已经绑定，但是 unrouted 的** —— 没有守护
  进程侧的调用点。
- **Python SDK 在 PyPI 上**，本页开头脚手架的固定值在全新项目中会从那里解析。
  PyPI 提供的是哪个版本，见 README 的
  [Publication state](../../../README.md#publication-state)，CI 会对照
  `https://pypi.org/pypi/astra-plugin-sdk/json` 检查它。绝不要把固定值放宽到
  0.5.0 以下：这是第一个会在除 `Register` 之外的每个 host RPC 上附带守护
  进程所要求的 `x-session-token` 的版本，比它更旧的版本会对每一行日志和
  每一次 host 调用都返回 `unauthenticated`。

## 另请参阅

[Python 钩子表](../hooks/python.md) ·
[对照表](../reference/parity.md) · [错误](../reference/errors.md) ·
[版本管理](../versioning.md)
