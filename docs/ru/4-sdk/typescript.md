# TypeScript SDK

> Перевод. Источник истины — [docs/en](../../en/4-sdk/typescript.md); при расхождении верна английская версия.

`astra-plugin-sdk`, из npm: `npm install astra-plugin-sdk` (или `bun add`)
его устанавливает, а `astra-plugin new --lang typescript` закрепляет диапазон,
приведённый ниже. Берите 0.5.0 или новее: 0.4.0 не отправляет токен сессии, и
демон отклоняет каждый вызов хоста, который она делает.

У имени пакета нет области видимости (scope) — более раннее имя со scope
встречается в старых проектах и никогда не было зарегистрировано, так что
`npm i` этого имени сразу проваливается.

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

TypeScript-плагин упаковывается как **`noarch`**: один бандл на все
платформы. Его `[entry]` — это `command = "node"`, `args =
["dist/index.js"]`, `runtimes = ["node"]`, а `astra-plugin build` собирает
`src/index.ts` в единый самодостаточный файл CommonJS — `.astraplugin` не
поставляет `node_modules`.

## Форма плагина

Плагин — это **значение**, экспортируемое из модуля, и он запускается,
только когда этот файл является точкой входа процесса. Именно это позволяет
тесту запустить его в том же процессе — без демона и без сокета.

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

Один объект, один ключ на каждую вещь, которую делает ваш плагин:

| Ключ | |
|---|---|
| `tools` | `Record<name, tool({...})>` |
| `actions` | `Record<type, action({...})>` — шаги в редакторе команд |
| `triggers` | `Record<type, { label, iconSvg?, fields? }>` |
| `tts` · `stt` · `ai` | Определения провайдеров |
| `ui` | Вклады, и методы, которые может вызвать обратно ваш iframe |
| `events` | Какие события демона вам нужны, и обработчики |
| `client` | `{ onReady(daemon, ctx) }` — только для плагинов `client`, и **переданный `daemon` пока не работает**: см. ниже |
| `configSchema` | `s.object({...})` для ваших настроек |
| `onStart` · `onShutdown` · `onConfigChanged` · `onLanguageChanged` · `onActiveTriggers` · `healthCheck` | Жизненный цикл |

**Глиф, который носит шаг.** `iconSvg` у действия или триггера — это то, что
пользователь видит на холсте, в палитре и в заголовке настроек шага. Передавайте
целую SVG-разметку, а не строку пути: задайте `viewBox` и не указывайте
`width`/`height` (размер выбирает Astra, а эти три поверхности не одного
размера) и рисуйте через `currentColor`, чтобы глиф следовал за тем, чем каждая
поверхность подкрашивает свои иконки. Разметка проходит очистку перед отрисовкой
— скрипты, обработчики событий и внешние ссылки вырезаются, а не отвергаются, —
поэтому оставайтесь в пределах простого штрихового рисунка. Не задавайте её, и
шаг всё равно нарисуется: он откатится к собственной иконке плагина, а затем к
общей отметке плагина.

`plugin()` возвращает `{ run(), instance, definition }`: `run()` — это
последняя строка вашей точки входа, `instance` — то, чем управляет тестовый
harness, а `definition` существует для инструментов, которым нужно читать
ваши схемы.

## Схемы

`s` строит JSON Schema и тип TypeScript одновременно:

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

## Вызовы наружу, в Astra

Используйте методы на `ctx`. Каждый из них `async`, так что плагин, ещё не
зарегистрированный, получает **отклонённый promise**, а не синхронный throw
из функции, которая возвращает промис, — а это как раз то, что не
перехватывает `try { await ctx.fireTrigger(...) } catch {}`.

| `ctx.…` | Разрешение |
|---|---|
| `log(level, msg)` · `info(msg)` · `warn(msg)` · `error(msg)` | нет |
| `fireTrigger(type, payload?)` | `fire_trigger` |
| `setVariable(name, value, scope?)` | `set_variable` |
| `pushToUi(event, payload?)` | `push_to_ui` |
| `sendChatMessage(text, opts?)` | `send_chat_message` |
| `setThemeContribution(theme)` | `set_theme_contribution` |

Обёртки принимают **объект полезной нагрузки** и сериализуют его за вас;
`ctx.host` — это сырой клиент под ними, типа `Host | null`, чьи
`fireTrigger` / `pushToUi` принимают JSON **строку**. `ctx.host` — это ещё и
место, где живут `getConfig()`, `getDaemonInfo()`, `subscribeEvents()` и
`getPluginId()`.

`ctx.host?.getDaemonInfo()` возвращает `{ version, state, grpcPort, language,
coreState }`. **`state` — это процесс демона, и это всегда `"running"`; состояние
голосового ядра — это `coreState`**: `"listening"`, пока микрофон включён и ждёт, а
не `"ready"`. Оно пусто, если у плагина нет `state_changed` в `types` разрешения
`subscribe_events`, и пусто, пока Astra заблокирована, так что `""` значит «не
сообщили», а не «остановлено». В типе оно необязательное, потому что Astra старше
этого поля его не присылает. `coreState` есть с Astra 0.2.9; на 0.2.8 поля нет, и оно читается как `""`.

**Поток событий открывается снимком, а не тишиной.** **С Astra 0.2.9; на 0.2.8 поток сначала молчит — ждите событий.** Перечислите свои типы в
`events.subscribe` — SDK подпишется и будет переподключаться за вас. Каждая
подписка — первая и каждое переподключение — начинается с `lock_state_changed`
(`locked`, `passcode_set`), затем идёт `state_changed`, у которого `previous`
**равно** `current`: состояние голосового ядра прямо сейчас. Оба проходят те же
фильтры, что и живое событие, поэтому каждому нужно имя в `types`, а пока Astra
заблокирована, приходит только событие блокировки. Так что `events.on` (и
`onStateChanged` в подклассе `Plugin`) один раз при старте вызывается с состоянием,
которое *не является переходом* — прежде чем считать его переходом, проверьте
`previous !== current`, — а `lock_state_changed`, у которого нет типизированного
хука, приходит в `events.on` / `onEvent` как `{ locked, passcode_set }` — с
snake_case-ключами самого демона.
[Разрешения](../3-reference/permissions.md#аргументы) рассказывают об остальном.

`setVariable`, `pushToUi` и путь UI-вызова — всё это существует и
подключено; более старая документация утверждала обратное, потому что они
появились позже.

## Файлы, которые переживают обновление

Обновление заменяет папку плагина, а она же и его рабочая папка. Вход в аккаунт, история
или база данных, записанные туда, пропадут со следующей версией. Храни такие файлы в
`ctx.dataDir()`: эта папка уже создана, принадлежит только этому плагину, и обновления
её не трогают.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tools/data-dir.test.mjs." -->
```ts
fs.writeFileSync(path.join(ctx.dataDir(), "history.json"), JSON.stringify(history));
```

Astra называет папку в `ASTRA_PLUGIN_DATA_DIR`. Более старая Astra её не называет; тогда
это `astra-plugin-data/<id плагина>` среди локальных данных пользователя, и сохранённое
там переедет, как только Astra назовёт папку. При удалении плагина папку могут удалить,
поэтому документ, о котором попросил человек, сохраняй туда, куда он сказал. В тесте
`Harness` начинает с пустой папки.

## Куда уходит результат сработавшего триггера

Триггер, который вы зажигаете, пока обрабатываете вызов от Astra, приписывается
этому вызову. Поэтому всё, что он вызовет, попадёт именно в тот разговор,
который человек сейчас перед собой видит. **Вам для этого писать нечего**, и это
держится через `await`, `setTimeout` и цепочки промисов — в том числе через
`ctx.fireTrigger`, `ctx.host.fireTrigger` и `this.fireTrigger` у наследника
`Plugin`: все они доходят до одного и того же транспорта.

<!-- doctest: illustrative reason="one property of a tool object, not a module: it needs the enclosing `plugin({ tools: { … } })` the ts-plugin blocks above type-check. The behaviour is executed by tools/causality.test.mjs, against a real gRPC handshake." -->
```ts
run: async ({ count }, ctx) => {
  const results = roll(count);
  await ctx.fireTrigger("on_roll_value", { value: results[0] });  // attributed
  return `rolled ${results}`;
},
```

Триггер, зажжённый откуда-либо ещё, — это **корневое событие**: демон подошьёт
его к собственной ветке автоматизации этого плагина, вместо того чтобы гадать о
разговоре. Сюда попадают таймер, запущенный вне обработчика, `child_process`,
рабочий поток `worker_threads` и обратный вызов, запланированный нативным
дополнением. Это верный ответ, а не ухудшенный: не тот разговор хуже, чем
никакой.

`MockDaemon.firedTriggers()` сообщает `causedBy` — у корневого события это
`undefined`, — так что ваши тесты отличают одно от другого, а
`wire.callTool(name, args, { causedBy })` выдаёт вызов так же, как это сделает
демон.

## Ошибки

`BadArguments`, `NotFound`, `NotConfigured`, `Unauthorized`, `RateLimited`,
`Unavailable`, `TimeoutError`, `InternalError` — бросьте одну, и SDK
отобразит её на тот же код провода, что производят два других SDK.
`HookUnimplemented` — это способ сказать «этого хука нет», а именно это на
проводе и значит `UNIMPLEMENTED`.

Таксономия и строки провода: [`reference/errors.md`](../reference/errors.md).

## Тестирование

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

`Harness` управляет настоящим сервисом возможностей в том же процессе:
`listTools`, `callTool`, `schema`, `assertSchemaAccepts`,
`assertSchemaRejects`, `executeAction`, `callFromUi`, `synthesize`,
`sttStream`, `aiComplete`, `event`, `conversationEvent`, `configChanged`,
`healthCheck`, `fuzzConfig`. `RecordingHost` записывает то, что ваш плагин
сообщил Astra. `MockDaemon` и `WirePlugin` — это пара второго уровня:
настоящий процесс по gRPC.

## Чего этот SDK пока не умеет

- **`daemon`, переданный в `client.onReady`, нефункционален.** Демон
  регистрирует каждый плагин как `ClientType::PluginClient`, и его
  перехватчик авторизации отклоняет эту идентичность на любом пути вне
  `/astra.PluginHostService/` с `permission_denied("plugin session tokens
  are scoped to PluginHostService")`. `client: true` этого не меняет.
  `host.sendChatMessage` — единственный рабочий способ вести ход ИИ.
  Половина на стороне демона не построена, а не сломана.
- **`UiPanel` — устаревший псевдоним** для `UiContribution` — устарел в
  0.5.0, удаляем начиная с 0.7.0.
- **`ttsSynthesizeStream` привязан, но не маршрутизирован** — точки вызова у
  демона нет.
- **Proto здесь не поддерживается вручную.** Две строки proto когда-то жили
  прямо внутри этого SDK, записывались во временный каталог и загружались
  оттуда, и одна из них описывала сервис, из которого уже мигрировали — так
  что каждый TypeScript-плагин `client` бросал исключение при регистрации.
  Теперь есть один `.proto`, завендоренный и сверяемый; не вводите повторную
  копию.

## См. также

[Таблица хуков для TypeScript](../hooks/typescript.md) ·
[паритет](../reference/parity.md) · [ошибки](../reference/errors.md) ·
[версионирование](../versioning.md)
