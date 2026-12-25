> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/4-sdk/typescript.md) es la referencia autorizada.

# El SDK de TypeScript

`astra-plugin-sdk`, desde npm: `npm install astra-plugin-sdk` (o `bun add`)
lo instala, y `astra-plugin new --lang typescript` fija el rango de abajo.
Toma 0.5.0 o más nuevo: 0.4.0 no envía token de sesión y el daemon rechaza
cada llamada al host que hace.

El nombre del paquete no tiene scope — un nombre con scope anterior aparece
en proyectos antiguos y nunca se registró, así que `npm i` de él falla de
plano.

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

Un plugin de TypeScript se empaqueta como **`noarch`**: un paquete para
cada plataforma. Su `[entry]` es `command = "node"`,
`args = ["dist/index.js"]`, `runtimes = ["node"]`, y `astra-plugin build`
empaqueta `src/index.ts` en un único archivo CommonJS autocontenido — un
`.astraplugin` no lleva `node_modules`.

## La forma de un plugin

El plugin es un **valor**, exportado desde el módulo, y solo arranca
cuando este archivo es el punto de entrada del proceso. Eso es lo que
permite que una prueba lo impulse en proceso, sin daemon y sin socket.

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

Un objeto, una clave por cada cosa que hace tu plugin:

| Clave | |
|---|---|
| `tools` | `Record<name, tool({...})>` |
| `actions` | `Record<type, action({...})>` — pasos en el editor de comandos |
| `triggers` | `Record<type, { label, iconSvg?, fields? }>` |
| `tts` · `stt` · `ai` | Las definiciones de proveedor |
| `ui` | Contribuciones, y los métodos que tu iframe puede llamar de vuelta |
| `events` | Qué eventos del daemon quieres, y los handlers |
| `client` | `{ onReady(daemon, ctx) }` — solo para plugins `client`, y **el `daemon` que se entrega todavía no funciona**: ver abajo |
| `configSchema` | Un `s.object({...})` para tus ajustes |
| `onStart` · `onShutdown` · `onConfigChanged` · `onLanguageChanged` · `onActiveTriggers` · `healthCheck` | Ciclo de vida |

**El glifo que lleva un paso.** `iconSvg` en una acción o un trigger es lo que
se ve en el lienzo, en la paleta y en la cabecera de configuración del paso.
Pasa marcado SVG completo, no una cadena de ruta: dale un `viewBox` y ningún
`width`/`height` (Astra le da el tamaño, y esas tres superficies no son del
mismo tamaño) y pinta con `currentColor`, para que siga el tono que cada
superficie da a sus iconos. El marcado se sanea antes de dibujarse — los
scripts, los manejadores de eventos y las referencias externas se eliminan en
lugar de rechazarse —, así que mantenlo como un dibujo de línea simple. Omítelo
y el paso se dibuja igualmente: recurre al icono del propio complemento y
después a una marca genérica de complemento.

`plugin()` devuelve `{ run(), instance, definition }`: `run()` es la
última línea de tu punto de entrada, `instance` es lo que impulsa el
harness de pruebas, y `definition` está ahí para herramientas que quieran
leer tus schemas.

## Schemas

`s` construye el JSON Schema y el tipo de TypeScript a la vez:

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

## Llamar a Astra

Usa los métodos de `ctx`. Todos son `async`, así que un plugin que aún no
está registrado obtiene una **promesa rechazada** en lugar de un throw
síncrono desde una función que devuelve una — que es precisamente la forma
que `try { await ctx.fireTrigger(...) } catch {}` no captura.

| `ctx.…` | Permiso |
|---|---|
| `log(level, msg)` · `info(msg)` · `warn(msg)` · `error(msg)` | ninguno |
| `fireTrigger(type, payload?)` | `fire_trigger` |
| `setVariable(name, value, scope?)` | `set_variable` |
| `pushToUi(event, payload?)` | `push_to_ui` |
| `sendChatMessage(text, opts?)` | `send_chat_message` |
| `setThemeContribution(theme)` | `set_theme_contribution` |

Los wrappers toman un **objeto de payload** y lo convierten a string por
ti; `ctx.host` es el cliente crudo debajo, tipado `Host | null`, cuyos
`fireTrigger` / `pushToUi` toman un **string** JSON. `ctx.host` es también
donde viven `getConfig()`, `getDaemonInfo()`, `subscribeEvents()` y
`getPluginId()`.

`ctx.host?.getDaemonInfo()` devuelve `{ version, state, grpcPort, language, coreState }`.
**`state` es el proceso del daemon y es siempre `"running"`; el estado del núcleo de voz
es `coreState`** — `"listening"` mientras el micrófono está encendido y esperando, no
`"ready"`. Está vacío salvo que el plugin tenga concedido `state_changed` en los
`types` de `subscribe_events`, y vacío mientras Astra está bloqueado, así que `""`
significa «no se dijo», nunca «detenido». En el tipo es opcional, porque un Astra
anterior al campo no lo envía. `coreState` existe desde Astra 0.2.9; en 0.2.8 el campo no existe y se lee como `""`.

**Un stream de eventos se abre con una instantánea, no con silencio.** **Desde Astra 0.2.9; en 0.2.8 el stream empieza en silencio — espera eventos.** Lista tus tipos
en `events.subscribe` y el SDK se suscribe y se reconecta por ti. Toda suscripción — la
primera y cada reconexión — empieza con `lock_state_changed` (`locked`,
`passcode_set`), luego un `state_changed` cuyo `previous` es **igual a** `current`: el
estado del núcleo de voz ahora mismo. Ambos pasan los mismos filtros que un evento en
vivo, así que cada uno necesita su nombre en `types`, y mientras Astra está bloqueado
solo llega el evento de bloqueo. Por eso `events.on` (y `onStateChanged` en una
subclase de `Plugin`) se ejecuta una vez al arrancar con un estado que *no es una
transición* — comprueba `previous !== current` antes de tratarlo como tal —, y
`lock_state_changed`, que no tiene hook tipado, llega a `events.on` / `onEvent` como
`{ locked, passcode_set }`, con las claves snake_case del propio daemon.
[Permisos](../3-reference/permissions.md#argumentos) tiene el resto.

`setVariable`, `pushToUi` y la ruta de llamada de UI existen y están
vinculadas; documentación anterior decía lo contrario porque llegaron
tarde.

## Archivos que sobreviven a una actualización

Una actualización sustituye la carpeta del plugin, que es también su directorio de
trabajo. Un inicio de sesión, un historial o una base de datos guardados ahí desaparecen
con la siguiente versión. Guarda esos archivos en `ctx.dataDir()`: la carpeta ya existe,
pertenece solo a este plugin y las actualizaciones no la tocan.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tools/data-dir.test.mjs." -->
```ts
fs.writeFileSync(path.join(ctx.dataDir(), "history.json"), JSON.stringify(history));
```

Astra indica la carpeta en `ASTRA_PLUGIN_DATA_DIR`. Una versión anterior de Astra no la
indica; entonces es `astra-plugin-data/<id del plugin>` entre los datos locales del
usuario, y lo guardado ahí se traslada en cuanto Astra indique una. Al quitar el plugin,
la carpeta puede borrarse, así que un documento que pidió la persona va donde ella dijo.
En una prueba, `Harness` empieza con una carpeta vacía.

## Adónde va lo que produce un disparador activado

Un disparador que activas mientras atiendes una llamada de Astra queda
atribuido a esa llamada, así que todo lo que provoque aterriza en la
conversación que la persona tiene delante. **No escribes nada para esto**, y se
mantiene a través de `await`, `setTimeout` y cadenas de promesas — incluso a
través de `ctx.fireTrigger`, `ctx.host.fireTrigger` y `this.fireTrigger` en una
subclase de `Plugin`, que llegan todos al mismo transporte.

<!-- doctest: illustrative reason="one property of a tool object, not a module: it needs the enclosing `plugin({ tools: { … } })` the ts-plugin blocks above type-check. The behaviour is executed by tools/causality.test.mjs, against a real gRPC handshake." -->
```ts
run: async ({ count }, ctx) => {
  const results = roll(count);
  await ctx.fireTrigger("on_roll_value", { value: results[0] });  // attributed
  return `rolled ${results}`;
},
```

Un disparador activado desde cualquier otro sitio es un **evento raíz**: el
daemon lo archiva en el hilo de automatización del propio plugin en lugar de
adivinar una conversación. Eso cubre un temporizador lanzado fuera de un
manejador, un `child_process`, un worker de `worker_threads` y una devolución de
llamada programada por un complemento nativo. Es la respuesta correcta, no una
degradada: la conversación equivocada es peor que ninguna.

`MockDaemon.firedTriggers()` informa de `causedBy` — `undefined` para un evento
raíz — así que tus propias pruebas pueden distinguir uno de otro, y
`wire.callTool(name, args, { causedBy })` emite una llamada tal como la hará el
daemon.

## Errores

`BadArguments`, `NotFound`, `NotConfigured`, `Unauthorized`, `RateLimited`,
`Unavailable`, `TimeoutError`, `InternalError` — lanza uno y el SDK lo
mapea al mismo código de cable que producen los otros dos SDK.
`HookUnimplemented` es la forma de decir "este hook no existe", que es lo
que `UNIMPLEMENTED` significa en el cable.

Taxonomía y strings de cable: [`reference/errors.md`](../reference/errors.md).

## Pruebas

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

`Harness` impulsa el servicio de capabilities real en el proceso:
`listTools`, `callTool`, `schema`, `assertSchemaAccepts`,
`assertSchemaRejects`, `executeAction`, `callFromUi`, `synthesize`,
`sttStream`, `aiComplete`, `event`, `conversationEvent`, `configChanged`,
`healthCheck`, `fuzzConfig`. `RecordingHost` graba lo que tu plugin le dijo
a Astra. `MockDaemon` y `WirePlugin` son el par de nivel 2: un proceso
real sobre gRPC.

## Lo que este SDK todavía no puede hacer

- **El `daemon` que se entrega a `client.onReady` no es funcional.** El
  daemon registra cada plugin como `ClientType::PluginClient`, y su
  interceptor de autenticación rechaza esa identidad en cualquier ruta
  fuera de `/astra.PluginHostService/` con
  `permission_denied("plugin session tokens are scoped to
  PluginHostService")`. `client: true` no lo cambia. `host.sendChatMessage`
  es la única forma que funciona de impulsar un turno de IA. La mitad del
  lado del daemon no está construida, no está rota.
- **`UiPanel` es un alias obsoleto** de `UiContribution` — obsoleto desde
  0.5.0, eliminable a partir de 0.7.0.
- **`ttsSynthesizeStream` está vinculado pero no enrutado** — no existe
  punto de llamada en el daemon.
- **El proto no se mantiene aquí a mano.** Dos strings de proto vivían en
  su día en línea dentro de este SDK, se escribían en un directorio
  temporal y se cargaban desde ahí, y uno de ellos describía un servicio
  que había sido migrado — así que cada plugin cliente de TypeScript
  lanzaba una excepción durante el registro. Ahora hay un único `.proto`,
  vendorizado y verificado; no reintroduzcas una copia.

## Ver también

[Tabla de hooks para TypeScript](../hooks/typescript.md) ·
[paridad](../reference/parity.md) · [errores](../reference/errors.md) ·
[versionado](../versioning.md)
</content>
