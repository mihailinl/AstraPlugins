> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/4-sdk/python.md) es la referencia autorizada.

# El SDK de Python

`astra-plugin-sdk` en PyPI. Hereda de `Plugin`, decora métodos,
ejecútalo.

<!-- doctest: illustrative reason="a requirements.txt fragment; the scaffold that contains it is what the python-plugin blocks below are executed against" -->
```
astra-plugin-sdk>=0.6,<0.7
grpcio>=1.60.0
grpcio-tools>=1.60.0
protobuf>=4.25.0
```

Un plugin de Python se empaqueta como **`noarch`**: un paquete para cada
plataforma. Su `[entry]` es `command = "python"`,
`args = ["-m", "src.plugin"]`, `runtimes = ["python"]`.

## La forma de un plugin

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

## Decoradores

| | |
|---|---|
| `@tool("description")` | Una función que el modelo puede llamar. Los parámetros se convierten en el schema |
| `@action("label", icon_svg="…")` | Un paso en el editor de comandos, y el glifo que lleva ahí |
| `@trigger("label", icon_svg="…")` | Un tipo de trigger, y su glifo |
| `@ui_call` | Un método que el propio iframe de UI del plugin puede llamar |
| `@ui_page` · `@ui_slot` · `@ui_effect` · `@ui_overlay` · `@ui_inject` | Decoradores de **clase**. Registran una contribución de UI servida desde el directorio `ui/` del paquete o desde una URL que sirve el plugin |
| `Field(...)` | Refina el schema de un parámetro — descripción, rango, enum |

**El glifo que lleva un paso.** `icon_svg` en `@action` o `@trigger` es lo que
se ve en el lienzo, en la paleta y en la cabecera de configuración del paso.
Pasa marcado SVG completo, no una cadena de ruta: dale un `viewBox` y ningún
`width`/`height` (Astra le da el tamaño, y esas tres superficies no son del
mismo tamaño) y pinta con `currentColor`, para que siga el tono que cada
superficie da a sus iconos. El marcado se sanea antes de dibujarse — los
scripts, los manejadores de eventos y las referencias externas se eliminan en
lugar de rechazarse —, así que mantenlo como un dibujo de línea simple. Omítelo
y el paso se dibuja igualmente: recurre al icono del propio complemento y
después a una marca genérica de complemento.

Todo lo demás es un override sobre `Plugin`: `tts_synthesize`,
`tts_list_voices`, `tts_config_fields`, `stt_transcribe`,
`stt_transcribe_stream`, `stt_get_languages`,
`stt_load` / `stt_unload` / `stt_load_state`, `ai_complete`,
`get_action_types`, `execute_action`, `get_trigger_types`,
`get_ui_contributions`, `handle_ui_call`, `on_config_changed`,
`on_language_changed`, `on_active_triggers`, `on_shutdown`, `health_check`.

## Llamar a Astra

Métodos de conveniencia en `Plugin` — `self.log_info`, `self.log_warn`,
`self.log_error`, `self.fire_trigger(type, payload_dict)`,
`self.push_to_ui(event, payload_dict)` — y todo lo demás en `self.host`:

| `self.host.…` | Permiso |
|---|---|
| `log(level, message)` · `get_config()` · `get_daemon_info()` | ninguno |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope="session")` | `set_variable` |
| `subscribe_events(types, exclude_source_id="")` | `subscribe_events` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(text, …)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`get_daemon_info()` devuelve la `PluginDaemonInfoResponse` del daemon: `version`,
`state`, `grpc_port`, `language` y `core_state`. **`state` es el proceso del daemon y es
siempre `"running"`; el estado del núcleo de voz es `core_state`** — `"listening"`
mientras el micrófono está encendido y esperando, no `"ready"`. Está vacío salvo que
el plugin tenga concedido `state_changed` en los `types` de `subscribe_events`, y vacío
mientras Astra está bloqueado, así que `""` significa «no se dijo», nunca «detenido». `core_state` existe desde Astra 0.2.9; en 0.2.8 el campo no existe y se lee como `""`.

**Un stream de eventos se abre con una instantánea, no con silencio.** **Desde Astra 0.2.9; en 0.2.8 el stream empieza en silencio — espera eventos.** Lista tus tipos
en `subscribed_events()` y el SDK se suscribe y se reconecta por ti. Toda suscripción —
la primera y cada reconexión — empieza con `lock_state_changed` (`locked`,
`passcode_set`), luego un `state_changed` cuyo `previous` es **igual a** `current`: el
estado del núcleo de voz ahora mismo. Ambos pasan los mismos filtros que un evento en
vivo, así que cada uno necesita su nombre en `types`, y mientras Astra está bloqueado
solo llega el evento de bloqueo. Por eso `on_state_changed(event)` se ejecuta una vez
al arrancar con un estado que *no es una transición* — comprueba
`event["previous"] != event["current"]` antes de tratarlo como tal —, y
`lock_state_changed`, que no tiene hook tipado, llega a `on_event`.
[Permisos](../3-reference/permissions.md#argumentos) tiene el resto.

> **`DaemonClient` no funciona hoy, para ningún plugin.** El daemon
> registra cada plugin como `ClientType::PluginClient`, y su interceptor de
> autenticación rechaza esa identidad en cualquier ruta fuera de
> `/astra.PluginHostService/` con
> `permission_denied("plugin session tokens are scoped to PluginHostService")`
> — `client = true` no cambia nada de esto. Así que `submit_user_message`,
> `subscribe_chat_events`, `speak` y `get_settings` fallan todos en tiempo
> de ejecución. La mitad del lado del daemon no está construida, no está
> rota.
>
> **`host.send_chat_message` es la única forma que funciona de impulsar un
> turno de IA.**

Para cuando llegue el lado del daemon: es **`submit_user_message`**, no
`send_message`, en el `DaemonClient`. El cliente completo se entrega a
`on_daemon_client_ready(client)`, y solo a los plugins que declaran
`client = true` y devuelven `True` desde `is_client()`.

## Archivos que sobreviven a una actualización

Una actualización sustituye la carpeta del plugin, que es también su directorio de
trabajo. Un inicio de sesión, un historial o una base de datos guardados ahí desaparecen
con la siguiente versión. Guarda esos archivos en `self.data_dir()`: la carpeta ya
existe, pertenece solo a este plugin y las actualizaciones no la tocan.

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tests/test_data_dir.py." -->
```python
(self.data_dir() / "history.json").write_text(json.dumps(history))
```

Astra indica la carpeta en `ASTRA_PLUGIN_DATA_DIR`. Una versión anterior de Astra no la
indica; entonces es `astra-plugin-data/<id del plugin>` entre los datos locales del
usuario, y lo guardado ahí se traslada en cuanto Astra indique una. Al quitar el plugin,
la carpeta puede borrarse, así que un documento que pidió la persona va donde ella dijo.
En una prueba, `testing.Harness` empieza con una carpeta vacía.

## Adónde va lo que produce un disparador activado

Un disparador que activas mientras atiendes una llamada de Astra queda
atribuido a esa llamada, así que todo lo que provoque — la ejecución de un
comando, una línea hablada, un mensaje de chat — aterriza en la conversación que
la persona tiene delante. **No escribes nada para esto.** El SDK lleva por ti
una concesión opaca desde la llamada entrante hasta el `FireTrigger` saliente:

<!-- doctest: illustrative reason="a method fragment, not a plugin: it needs the enclosing `class(Plugin)` the python-plugin block at the top of this page already executes. The behaviour it claims is executed by tests/test_causality.py, which drives a real plugin over a real socket." -->
```python
@tool("Roll dice")
async def roll_dice(self, count: int = 1):
    results = self.roll(count)
    await self.fire_trigger("on_roll_value", {"value": results[0]})  # attributed
    return f"rolled {results}"
```

Un disparador activado desde cualquier otro sitio es un **evento raíz**: el
daemon lo archiva en el hilo de automatización del propio plugin en lugar de
adivinar una conversación. Eso cubre una tarea en segundo plano lanzada en
`on_start`, un temporizador, una devolución de llamada desde una extensión en C
y cualquier cosa en un hilo que hayas creado tú. Es la respuesta correcta, no
una degradada: la conversación equivocada es peor que ninguna.

El mecanismo es un `contextvars.ContextVar`, así que sigue a `await`,
`asyncio.create_task` y `asyncio.gather`. **`loop.run_in_executor` no copia el
contexto**, de modo que el trabajo entregado a un grupo de hilos pierde la
atribución:

<!-- doctest: illustrative reason="three lines out of the middle of a coroutine; there is no `loop` or `work` here to bind. The workaround is executed by test_a_context_copied_across_the_executor_carries_the_cause, so this cannot become a rumour." -->
```python
loop = asyncio.get_running_loop()
ctx = contextvars.copy_context()
await loop.run_in_executor(None, lambda: ctx.run(work))   # keeps it
```

Activa desde la corrutina cuando puedas; copia el contexto cuando no puedas.

Tus propias pruebas pueden comprobar todo esto: `FiredTrigger.caused_by` es
`None` para un evento raíz, y `WireHarness.lease("...")` emite una llamada tal
como la hará el daemon.

## Errores

Lánzalos; el SDK los mapea a los mismos códigos de cable que los otros dos
SDK.

`BadArguments` · `NotFound` · `NotConfigured` · `Unauthorized` ·
`RateLimited` · `Unavailable` · `Timeout` · `InternalError`, todas
subclases de `PluginError`, con `ErrorCode` como el enum. Consulta
[`reference/errors.md`](../reference/errors.md).

## Los tipos de capability son dataclasses

`ToolDef`, `VoiceInfo`, `AiModelInfo`, `FieldDef`, `DropdownOption`,
`FieldCondition`, `ActionTypeDef`, `TriggerTypeDef`, `UiContribution`.

Devolver un `dict` sin procesar donde se espera una dataclass sigue
funcionando y emite un `DeprecationWarning`: obsoleto desde 0.5.0,
eliminable a partir de 0.7.0. Bloquéalo en CI con
`python -W error::DeprecationWarning`.

## Pruebas

| | |
|---|---|
| `testing.Harness` | El plugin en este proceso, a través del servicer de capabilities real |
| `testing.WireHarness` | El plugin como proceso, sobre gRPC |
| `testing.RecordingHost` | Lo que tu plugin le dijo a Astra: `fired_triggers()`, `logs()`, `variables()`, `ui_pushes()`, `chat_messages()`, más `fail_next` / `fail_always` |
| Fixtures de pytest | `astra_harness` y `astra_wire`, si usas pytest |

`h.call_tool("name", **args)` toma el nombre del tool de forma
**posicional** — la `/` en la firma es estructural, porque un tool cuyo
propio parámetro se llame `name` sería, si no, imposible de llamar.

El harness llama al servicer real, así que cubre lo que llamar al método
directamente no cubre: que el tool está registrado bajo el nombre que
usará el daemon, que su schema se analiza correctamente, que los
argumentos sobreviven `json.dumps` → `json.loads`, que el valor de
retorno se serializa, y que un error lanzado se convierte en el código
sobre el que actúa el daemon.

## Lo que este SDK todavía no puede hacer

- **`DaemonClient` no es funcional.** El daemon limita el token de sesión
  de cada plugin a `PluginHostService`, así que cada servicio del lado del
  daemon responde `permission_denied` — incluidos los plugins con
  `client = true`. Usa `host.send_chat_message`.
- **Sin `stdout` propio.** El SDK reconfigura stdout a buffering por línea
  porque el supervisor del daemon lo lee para saber que el plugin está
  vivo; el buffering por bloques hacía que el supervisor recogiera el
  proceso al llegar al tiempo de espera de arranque. Usa el puente de
  logging (`install_logging_bridge`) en lugar de `print`.
- **El arranque es más lento que en los otros dos** — intérprete más
  importación de `grpcio`. El presupuesto del daemon es de 20 s hasta la
  primera línea de salida, lo cual es generoso, pero un plugin que importa
  una pila de ML grande en el ámbito del módulo puede no llegar a tiempo.
  Importa de forma perezosa, en el hook que lo necesite.
- **`tts_synthesize_stream` está vinculado pero no enrutado** — sin punto
  de llamada en el daemon.
- **El SDK de Python está en PyPI**, y el fijado del scaffold al principio de
  esta página se resuelve desde allí en un proyecto nuevo. Qué versión sirve
  PyPI lo dice el [estado de publicación](../../../README.md#publication-state)
  del README, que CI contrasta con
  `https://pypi.org/pypi/astra-plugin-sdk/json`. Nunca relajes el fijado por
  debajo de 0.5.0: es el primer release que adjunta el `x-session-token` que el
  daemon exige en cada RPC del host salvo `Register`, y cualquier versión más
  antigua responde `unauthenticated` en cada línea de log y cada llamada al
  host.

## Ver también

[Tabla de hooks para Python](../hooks/python.md) ·
[paridad](../reference/parity.md) · [errores](../reference/errors.md) ·
[versionado](../versioning.md)
</content>
