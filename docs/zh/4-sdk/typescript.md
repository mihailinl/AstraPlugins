> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/4-sdk/typescript.md)。如与英文版有出入，以英文版为准。

# TypeScript SDK

npm 上的 `astra-plugin-sdk`。`npm install astra-plugin-sdk`（或 `bun add`）
即可安装；`astra-plugin new --lang typescript` 固定的是下面的版本范围。请使用
0.5.0 或更新版本：0.4.0 不发送会话令牌，守护进程会拒绝它发起的每一次
host 调用。

这个包名没有 scope —— 一个更早的带 scope 的名字残留在一些旧项目里，但
从未真正注册过，所以对它执行 `npm i` 会直接失败。

<!-- doctest: illustrative reason="a package.json fragment; the scaffold containing it is what the ts-plugin blocks below type-check against" -->
```json
{
  "dependencies": {
    "astra-plugin-sdk": "^0.7.0",
    "@grpc/grpc-js": "^1.10.0",
    "@grpc/proto-loader": "^0.7.0"
  }
}
```

TypeScript 插件打包为 **`noarch`**：每个平台共用一个包。它的 `[entry]`
是 `command = "node"`、`args = ["dist/index.js"]`、
`runtimes = ["node"]`，`astra-plugin build` 会把 `src/index.ts` 打包
成单一的自包含 CommonJS 文件 —— 一个 `.astraplugin` 不携带
`node_modules`。

## 插件的形态

插件是一个**值**，从模块中导出，只有当这个文件本身就是进程入口点时它
才会启动。这正是让测试能够在进程内驱动它、而不需要守护进程也不需要
套接字的原因。

<!-- doctest: ts-plugin -->
```typescript
import { plugin, s, tool, BadArguments } from "astra-plugin-sdk";

export const app = plugin({
  tools: {
    start_timer: tool({
      description:
        "Start a countdown. Use it when the user asks to be reminded in N minutes.",
      // Declared once: this is the JSON Schema the model is shown AND the type
      // of `run`'s first argument. The SDK validates the model's arguments
      // against it before your code runs, so `minutes` really is a number.
      input: s.object({
        minutes: s.number({ description: "How many minutes to wait" }),
        label: s.string({ description: "What the timer is for" }).optional(),
      }),
      run: async ({ minutes, label }, ctx) => {
        // Errors take an options object, not a bare string: the extra fields
        // are what the UI deep-links and retries on.
        if (minutes <= 0) throw new BadArguments({ message: "give me at least a minute" });
        // `ctx.info` / `ctx.fireTrigger` and not `ctx.host.*`: `ctx.host` is
        // `Host | null`, and these wrappers turn "no host" into a rejected
        // promise instead of a synchronous throw your `await` cannot catch.
        await ctx.info(`timer for ${minutes}m`);
        await ctx.fireTrigger("timer_started", { minutes, label });
        return `timer set for ${minutes} minutes`;
      },
    }),
  },

  triggers: {
    timer_started: { label: "Timer started" },
  },

  onConfigChanged: async (config, ctx) => {
    await ctx.info(`config has ${Object.keys(config).length} key(s)`);
  },
});

if (require.main === module) app.run();
```

## `plugin({...})`

一个对象，你的插件所做的每一件事对应一个键：

| 键 | |
|---|---|
| `tools` | `Record<name, tool({...})>` |
| `actions` | `Record<type, action({...})>` —— 命令编辑器中的步骤 |
| `triggers` | `Record<type, { label, iconSvg?, fields? }>` |
| `tts` · `stt` · `ai` | 提供者的定义 |
| `ui` | 贡献内容，以及你的 iframe 可以回调进来的方法 |
| `events` | 你想要哪些守护进程事件，以及对应的处理函数 |
| `client` | `{ onReady(daemon, ctx) }` —— 仅用于 `client` 类型的插件，而且**它传给你的那个 `daemon` 目前还不能用**：见下文 |
| `configSchema` | 用于你的设置的 `s.object({...})` |
| `onStart` · `onShutdown` · `onConfigChanged` · `onLanguageChanged` · `onActiveTriggers` · `healthCheck` | 生命周期 |

**步骤所佩戴的图形。** action 或 trigger 上的 `iconSvg`
是用户在画布上、面板中以及该步骤的配置标题处所看到的内容。请传入完整的 SVG 标记，
而不是路径字符串：给它一个 `viewBox`，不要写 `width`/`height`（尺寸由 Astra 决定，
而这三处并非同样大小），并使用 `currentColor` 绘制，使其跟随每处为图标着色的方式。
标记在渲染前会被净化——脚本、事件处理器和外部引用会被移除而非拒绝——因此请保持为
简单的线条图形。省略它，步骤依然会绘制：它会回退到插件自身的图标，然后回退到通用的
插件标记。

`plugin()` 返回 `{ run(), instance, definition }`：`run()` 是你入口
文件的最后一行，`instance` 是测试工具驱动的对象，`definition` 是留给
想要读取你的 schema 的工具用的。

## Schema

`s` 会同时构建出 JSON Schema 和对应的 TypeScript 类型：

<!-- doctest: ts-plugin -->
```typescript
import { plugin, s, tool } from "astra-plugin-sdk";

const Query = s.object({
  text: s.string({ description: "What to search for" }),
  limit: s.number({ description: "How many results", minimum: 1, maximum: 50 }).optional(),
  fuzzy: s.boolean({ description: "Allow near matches" }).optional(),
  tags: s.array(s.string(), { description: "Restrict to these tags" }).optional(),
  mode: s.enum(["fast", "thorough"], { description: "How hard to look" }).optional(),
});

export const app = plugin({
  tools: {
    search: tool({
      description: "Search the user's notes.",
      input: Query,
      // `args` is typed from `Query`: `args.text` is a string, `args.limit` is
      // `number | undefined`, and a typo in either is a compile error.
      run: (args) => `searching for ${args.text} (limit ${args.limit ?? 10})`,
    }),
  },
});

if (require.main === module) app.run();
```

## 调用 Astra

使用 `ctx` 上的方法。每一个都是 `async` 的，所以一个尚未注册的插件得到
的是一个**被拒绝的 Promise**，而不是一个从返回 Promise 的函数中同步
抛出的异常 —— 而后者正是 `try { await ctx.fireTrigger(...) } catch {}`
无法捕获的那种形态。

| `ctx.…` | 权限 |
|---|---|
| `log(level, msg)` · `info(msg)` · `warn(msg)` · `error(msg)` | 无 |
| `fireTrigger(type, payload?)` | `fire_trigger` |
| `setVariable(name, value, scope?)` | `set_variable` |
| `pushToUi(event, payload?)` | `push_to_ui` |
| `sendChatMessage(text, opts?)` | `send_chat_message` |
| `setThemeContribution(theme)` | `set_theme_contribution` |

这些包装函数接受一个**负载对象(payload object)**，并替你把它字符串化；
`ctx.host` 是底层的原始客户端，类型是 `Host | null`，它的
`fireTrigger` / `pushToUi` 接受的是一个 JSON **字符串**。
`getConfig()`、`getDaemonInfo()`、`subscribeEvents()` 和
`getPluginId()` 也都在 `ctx.host` 上。

`ctx.host?.getDaemonInfo()` 解析为 `{ version, state, grpcPort, language, coreState }`。
**`state` 是守护进程本身，永远是 `"running"`；语音核心的状态是 `coreState`**——麦克风开启并
等待时是 `"listening"`，而不是 `"ready"`。除非插件在 `subscribe_events` 的 `types` 里被授予了
`state_changed`，否则它是空的；Astra 被锁定期间它也是空的，所以 `""` 的意思是“没有告诉你”，
而不是“已停止”。它在类型里是可选的，因为早于该字段的 Astra 不会发送它。`coreState` 自 Astra 0.2.9 起才有；在 0.2.8 上该字段不存在，读出来是 `""`。

**事件流以快照开头，而不是以沉默开头。** **自 Astra 0.2.9 起；在 0.2.8 上事件流一开始是静默的——请等待事件。** 把你的类型列在 `events.subscribe` 里，SDK 就会替你
订阅并重连。每一次订阅——第一次，以及每一次重连——都以 `lock_state_changed`（`locked`、
`passcode_set`）开头，随后是一个 `previous` **等于** `current` 的 `state_changed`：语音核心此刻的
状态。两者通过与实时事件相同的过滤器，所以各自都需要在 `types` 里写上名字，而且 Astra 被锁定
期间只会收到锁定事件。因此 `events.on`（以及 `Plugin` 子类上的 `onStateChanged`）在启动时会以
一个*不是状态转换*的状态被调用一次——把它当作转换之前，先检查 `previous !== current`——而没有
类型化钩子的 `lock_state_changed` 会以守护进程自己的 snake_case 键 `{ locked, passcode_set }`
到达 `events.on` / `onEvent`。其余内容见[权限](../3-reference/permissions.md#参数)。

`setVariable`、`pushToUi` 以及 UI 调用路径现在都已经存在并且完成了
绑定；旧文档说的不是这样，是因为它们落地得比较晚。

## 更新后仍会保留的文件

更新会替换插件的文件夹，而这个文件夹也是插件的工作目录。写在那里的登录信息、历史记录或数据库会随下一个版本消失。请把这类文件放在 `ctx.dataDir()` 中：该文件夹已经创建好，只属于这个插件，更新不会改动它。

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tools/data-dir.test.mjs." -->
```ts
fs.writeFileSync(path.join(ctx.dataDir(), "history.json"), JSON.stringify(history));
```

Astra 通过 `ASTRA_PLUGIN_DATA_DIR` 给出这个文件夹。较旧的 Astra 不会给出；这时使用用户本地数据中的 `astra-plugin-data/<插件 id>`，等 Astra 给出文件夹后，保存在那里的内容会移过去。移除插件时可能会删除这个文件夹，所以用户要求生成的文档应保存在用户指定的位置。在测试中，`Harness` 从一个空文件夹开始。

## 触发器点燃后，产出去了哪里

在处理来自 Astra 的调用时点燃的触发器，会被归属到那次调用。因此它引发的一切都会
落在用户此刻正看着的那段对话里。**为此你不需要写任何代码**，而且它在 `await`、
`setTimeout` 和 promise 链上都成立——包括通过 `ctx.fireTrigger`、
`ctx.host.fireTrigger`，以及 `Plugin` 子类上的 `this.fireTrigger`，它们都到达
同一条传输通道。

<!-- doctest: illustrative reason="one property of a tool object, not a module: it needs the enclosing `plugin({ tools: { … } })` the ts-plugin blocks above type-check. The behaviour is executed by tools/causality.test.mjs, against a real gRPC handshake." -->
```ts
run: async ({ count }, ctx) => {
  const results = roll(count);
  await ctx.fireTrigger("on_roll_value", { value: results[0] });  // attributed
  return `rolled ${results}`;
},
```

从别处点燃的触发器是**根事件**：守护进程会把它归入本插件自己的自动化线程，而不是
去猜是哪段对话。这包括在处理器之外启动的定时器、`child_process`、
`worker_threads` 的 worker，以及由原生扩展安排的回调。这是正确答案，不是降级的
答案——落错对话比不落更糟。

`MockDaemon.firedTriggers()` 会报告 `causedBy`——根事件为 `undefined`——所以你
自己的测试能把两者区分开，而 `wire.callTool(name, args, { causedBy })` 会按
守护进程的方式发出调用。

## 错误

`BadArguments`、`NotFound`、`NotConfigured`、`Unauthorized`、
`RateLimited`、`Unavailable`、`TimeoutError`、`InternalError` ——
抛出其中之一，SDK 会把它映射为和另外两个 SDK 相同的传输层错误码。
`HookUnimplemented` 是用来表达"这个钩子不存在"的方式，这也正是
`UNIMPLEMENTED` 在传输层面上的含义。

分类体系和传输层字符串：见 [`reference/errors.md`](../reference/errors.md)。

## 测试

<!-- doctest: illustrative reason="a test file, not a plugin: it imports ../dist/plugin.cjs, which only exists after that project's own pretest step bundles it. This is the file `astra-plugin new --lang typescript` writes, and CI runs it there." -->
```javascript
import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";

const require = createRequire(import.meta.url);

// `pretest` bundles src/index.ts with the SDK left EXTERNAL, so the plugin
// under test and the harness testing it share one copy of the SDK.
const { app } = require("../dist/plugin.cjs");
const { Harness } = require("astra-plugin-sdk/testing");

test("start_timer answers, and its schema matches its handler", async () => {
  const h = await Harness.create(app).start();

  assert.deepEqual(await h.toolNames(), ["start_timer"]);
  await h.assertSchemaAccepts("start_timer", { minutes: 5 });
  await h.assertSchemaRejects("start_timer", { minutes: "five" });

  const result = await h.callTool("start_timer", { minutes: 5 });
  assert.equal(result.success, true);
  assert.equal(result.result, "timer set for 5 minutes");
  assert.equal(h.host.firedTriggers()[0].triggerType, "timer_started");

  // An argument the schema forbids never reaches the handler: it comes back as
  // an in-band BAD_ARGUMENTS the assistant can read and correct.
  const bad = await h.callTool("start_timer", {});
  assert.equal(bad.success, false);
  assert.match(bad.error, /BAD_ARGUMENTS/);
});

test("no config the daemon can deliver crashes this plugin", async () => {
  // The daemon delivers config it did not author: the user's typing, and an
  // older version of this plugin's own schema. None of it may throw.
  const h = await Harness.create(app).start();
  assert.deepEqual(await h.fuzzConfig(), []);
});
```

`Harness` 会在进程内驱动真正的能力服务(capability service)：
`listTools`、`callTool`、`schema`、`assertSchemaAccepts`、
`assertSchemaRejects`、`executeAction`、`callFromUi`、`synthesize`、
`sttStream`、`aiComplete`、`event`、`conversationEvent`、
`configChanged`、`healthCheck`、`fuzzConfig`。`RecordingHost` 会记录
你的插件对 Astra 说了什么。`MockDaemon` 和 `WirePlugin` 是第二层级的
搭档：通过 gRPC 驱动一个真实进程。

## 这个 SDK 目前还做不到的事

- **传给 `client.onReady` 的那个 `daemon` 不能正常工作。** 守护进程把
  每一个插件都注册为 `ClientType::PluginClient`，它的认证拦截器会拒绝
  这个身份访问 `/astra.PluginHostService/` 之外的任何路径，返回
  `permission_denied("plugin session tokens are scoped to
  PluginHostService")`。`client: true` 并不能改变这一点。
  `host.sendChatMessage` 是唯一一条能真正驱动 AI 对话轮次的可用路径。
  守护进程那一侧的部分还没有被构建出来，而不是坏掉了。
- **`UiPanel` 是一个被弃用的别名**，指向 `UiContribution` —— 0.5.0
  中弃用，0.7.0 起可移除。
- **`ttsSynthesizeStream` 已经绑定，但是 unrouted 的** —— 不存在守护
  进程侧的调用点。
- **这里的 proto 不是手动维护的。** 曾经有两段 proto 字符串以内联
  形式存在于这个 SDK 中，被写入一个临时目录后再从那里加载，其中一个
  描述的是一个早已迁移走的服务 —— 于是每一个 TypeScript client 插件
  都会在注册过程中抛出异常。现在只有一份 `.proto`，作为 vendor 依赖
  并接受检查；请不要重新引入一份拷贝。

## 另请参阅

[TypeScript 钩子表](../hooks/typescript.md) ·
[对照表](../reference/parity.md) · [错误](../reference/errors.md) ·
[版本管理](../versioning.md)
