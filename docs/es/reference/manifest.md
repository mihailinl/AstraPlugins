> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/reference/manifest.md) es la referencia autorizada. La página en inglés está GENERADA por `tools/docgen/manifest.py` — esta traducción es una instantánea mantenida a mano, no otra copia generada.

# Referencia de `plugin.toml`

Cada sección, cada clave, y todo lo que rechaza alguna. Derivada de
[`astra-plugin-manifest`](../../../astra-plugin-cli/vendor/astra-plugin-manifest/src/manifest.rs)
— el crate con el que el daemon analiza tu manifiesto, vendorizado en
este repositorio y mantenido idéntico byte a byte a la copia de Astra
por `tools/check-manifest-crate.sh`. No hay una segunda definición de
un manifiesto que pueda discrepar de esta página.

Manifiesto de plugin completo, analizado a partir de `plugin.toml`.

Deliberadamente **no** `deny_unknown_fields`: se añaden secciones a lo
largo de los releases — `[permissions]` fue la última — y un daemon más
antiguo debe poder saltarse una sección que no conoce en lugar de
rechazar el plugin. `[capabilities]` es la excepción, y
[`Capabilities`] explica por qué.

## Secciones

| Sección | Obligatoria | Qué declara |
|---|---|---|
| [`[plugin]`](#plugin) | **sí** | Identidad y metadatos del plugin. |
| [`[entry]`](#entry) | **sí** | Cómo arrancar el proceso del plugin. |
| [`[capabilities]`](#capabilities) | no | Qué **implementa** el plugin, daemon→plugin. |
| [`[permissions]`](#permissions) | no | Qué pide **llamar** el plugin, plugin→daemon — y es una *petición*. |
| [`[config]`](#config) | no | JSON Schema para la configuración del plugin (genera automáticamente la UI de ajustes). |
| [`[dependencies]`](#dependencies) | no | Una tabla de strings, sin schema propio. |
| [`[platform]`](#platform) | no | Requisitos de plataforma — `[platform]` en `plugin.toml`. |
| [`[build]`](#build) | no | Metadatos de compilación añadidos por `astra-plugin build`. |
| [`[ui]`](#ui) | no | Definiciones de contribución de UI declaradas en plugin.toml. |
| [`[[native_widgets]]`](#native_widgets) | no | Los widgets que dibuja en la barra de Astra y en la isla (`[[native_widgets]]`), listados en Ajustes antes de que el plugin se ejecute; junto con `capabilities.native_widgets`. |
| [`[tools]`](#tools) | no | **Lo que el plugin declara sobre sus propias herramientas** (`[tools]`), leído mediante [`PluginManifest::tool_danger`]. |

Una sección que este Astra no conoce se **conserva, no se rechaza** —
las secciones se añaden a lo largo de los releases y un daemon más
antiguo tiene que poder saltarse una. `[capabilities]` es la única
excepción, y la razón está abajo.
Una clave de nivel superior desconocida también se conserva, salvo las
dos [reservadas](#claves-de-nivel-superior-reservadas).

## Claves de nivel superior reservadas

Dos claves van encima de toda tabla, y ambas están **reservadas**. Hoy
un plugin las omite, o dice lo que ya es; cualquier otro valor se
rechaza.

| Clave | Aceptado hoy | Cualquier otra cosa se rechaza con |
|---|---|---|
| `kind` | ausente, o `"plugin"` | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `requires` | ausente, `[]`, `{}` o una cadena en blanco como `""` | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |

Un `kind` que no es una cadena también se rechaza: `kind` must be a
string such as "plugin", not &lt;type&gt;.

**`kind`.** **Reservada, fail-closed: qué TIPO de elemento del
Taller es este.** Ausente o `"plugin"`.

El Taller llevará otros tipos (integraciones de juegos,
bibliotecas, personajes, paquetes de animación — `MARKETPLACE_PLAN.md`),
cada uno con su propio instalador. El resto de este struct es
deliberadamente tolerante con las claves desconocidas, así que sin esto
un build anterior a los tipos leería el `kind = "game-integration"` de
una integración de juego como ruido y la instalaría como plugin.
[`check_reserved_keys`] la rechaza en su lugar, con una frase sobre la
que una persona puede actuar.

**`requires`.** **Reservada, fail-closed: otros elementos que este
necesita** (`[{ id, range }]`). Ausente o vacía.

En este build no existe ningún resolvedor, así que un elemento que lo
necesita no puede instalarse correctamente: instalarlo sin sus
dependencias es una instalación rota que PARECE correcta.

**Los futuros tipos de elemento se anunciarán.** Hasta que una versión
de Astra y de `astra-plugin` acepte uno, una herramienta que encuentre
cualquier otro valor lo rechaza en lugar de leerlo como ruido. En todo
lo demás este manifiesto conserva las claves que no conoce, así que un
lector sin esta regla instalaría una futura integración de juego como
plugin, y un elemento sin los elementos que necesita. El daemon lo
rechaza al instalar. `astra-plugin check`, `build`, `publish`, `dev` y
`test` lo rechazan con la misma frase, dicha como "this version of the
CLI", y `doctor` lo informa. `astra-plugin new` nunca escribe ninguna de
las dos claves.

**`check_reserved_keys`.** Las dos claves de nivel superior reservadas,
juzgadas igual dondequiera que se lea un manifiesto: desde el documento
en bruto en [`PluginManifest::from_str`] (para que el rechazo gane
incluso cuando el resto de un manifiesto futuro no se analizaría como el
de un plugin), y desde el struct ya analizado en
[`PluginManifest::validate`] (para que también quede sujeto quien
deserializa directamente).

`kind` ausente o `"plugin"` pasa; cualquier otro tipo se rechaza.
`requires` ausente, una lista vacía, una tabla vacía o una cadena vacía
pasa; cualquier otra cosa se rechaza.

## `[plugin]`

Identidad y metadatos del plugin.

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `id` [†](#lo-que-se-rechaza) | string | **sí** | — | — |
| `name` [†](#lo-que-se-rechaza) | string | **sí** | — | — |
| `version` [†](#lo-que-se-rechaza) | string | **sí** | — | — |
| `description` | string | no | `""` | — |
| `author` | string | no | `""` | — |
| `license` | string | no | `""` | — |
| `homepage` | string | no | `""` | — |
| `min_astra_version` [†](#lo-que-se-rechaza) | string | no | `""` | El Astra más antiguo con el que funciona este plugin, como versión semver (`"0.9.0"`). |
| `target` [†](#lo-que-se-rechaza) | array de strings | no | vacío | The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). |
| `call_timeout_secs` | integer | no | ausente | Cuánto espera el daemon a `CallTool` / `ExecuteAction` antes de rendirse, en segundos. |

† tiene una regla que rechaza el manifiesto de plano — consulta
[lo que se rechaza](#lo-que-se-rechaza) para la condición y el mensaje.

**`plugin.min_astra_version`.** El Astra más antiguo con el que
funciona este plugin, como versión semver (`"0.9.0"`). Vacío = sin
requisito.

Su *sintaxis* se valida en todas partes por
[`PluginManifest::validate`]. Su *valor* se compara contra el Astra en
ejecución solo en una compilación que conoce uno — consulta
[`crate::host_astra_version`]. Existió durante todo un release como un
campo que se analizaba y nunca se leía, así que un plugin que
necesitaba una función del daemon que el host no tenía instalada se
instalaba limpiamente y luego fallaba en la única llamada que la
necesitaba, lo cual el usuario lee como "este plugin está roto".

**`plugin.target`.** The games this plugin is for: at most [`MAX_TARGETS`] game keys, spelled as Astra spells a game's key (`target = ["3527290"]`; [`crate::game_key`]). The daemon's Link server reads it: a plugin learns WHICH game sent a Link event only when `target` names that game, and only for that game. A game the user added by hand (`local-…`) has a key that differs from machine to machine, so a plugin never names one. Empty = no game.

Validated by [`PluginManifest::validate`] everywhere, CLI included.

**`plugin.call_timeout_secs`.** Cuánto espera el daemon a `CallTool` /
`ExecuteAction` antes de rendirse, en segundos. `None` → el
`PLUGIN_CALL_TIMEOUT` propio del daemon.

Un plugin que da la cara por un agente de larga ejecución debe declarar
esto: el valor por defecto del daemon es deliberadamente menor que
"para siempre", y a un plugin cuyo propio presupuesto de trabajo lo
supere se le descartaría el resultado mientras su subproceso sigue
corriendo (`coding-agents` distribuye un valor por defecto de 180 s).
Por plugin, del mismo modo que `McpServerConfig::timeout_secs` es por
servidor.

## `[entry]`

Cómo arrancar el proceso del plugin.

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `command` [†](#lo-que-se-rechaza) | string | **sí** | — | — |
| `args` | array de strings | no | vacío | — |
| `cwd` | string | no | `.` | — |
| `runtimes` | array de strings | no | vacío | — |

† tiene una regla que rechaza el manifiesto de plano — consulta
[lo que se rechaza](#lo-que-se-rechaza) para la condición y el mensaje.

## `[capabilities]`

Qué **implementa** el plugin, daemon→plugin.

**Una clave desconocida aquí hace fallar todo el manifiesto.**
`Capabilities` es `#[serde(deny_unknown_fields)]`, la única entre las
secciones: son enteramente booleanos de opt-in, así que una errata se
leería, si no, exactamente como `false`, y el plugin se instalaría sin
haber declarado nada. No es hipotético — tres ejemplos incluidos en el
repositorio declaraban `ui_panels`, un nombre que ningún daemon tuvo
jamás, y el único síntoma era que `astra-plugin check` imprimía "No
capabilities enabled".

Cada clave es un booleano y por defecto es `false`. La columna de la
derecha es la unión con
[`spec/hooks.yaml`](../../../spec/hooks.yaml): los hooks que tu plugin
debe servir para que la capability funcione en absoluto. Los hooks
`optional` se omiten aquí; [`parity.md`](./parity.md) los tiene todos.

| Clave | Hooks a cuya implementación obliga |
|---|---|
| `tools` | `ListTools`, `CallTool` |
| `tts` | `TtsSynthesize`, `TtsListVoices` |
| `stt` | `SttProcess`, `SttGetLanguages` |
| `wakeword` | ninguno |
| `ai_provider` | `AiComplete` |
| `web_search` | `WebSearch` |
| `image_provider` | `ImageGenerate` |
| `music_provider` | `MusicSubscribe`, `MusicControl` |
| `native_widgets` | `NativeWidgetSubscribe` |
| `client` | `SendChatMessage` |
| `actions` | `ExecuteAction`, `GetPluginActionTypes` |
| `triggers` | `GetPluginTriggerTypes`, `FireTrigger` |
| `ui_contributions` | `GetUiContributions` |
| `event_handlers` | `SubscribeEvents` |
| `dom_access` | ninguno |

**Nombres que nunca fueron reales:**

- `ui_panels` → `ui_contributions`

## `[permissions]`

Qué pide **llamar** el plugin, plugin→daemon — y es una *petición*.

Ausente significa ningún RPC del host más allá del conjunto de arranque
siempre permitido (§5.6). El conjunto que un plugin realmente tiene lo
resuelve el daemon a partir de su procedencia y nunca se lee de aquí
para un plugin que tiene un registro de confianza: un manifiesto vive
en el propio directorio del plugin, que el plugin puede escribir.

Cada clave es un id de permiso y cada valor es una tabla.

Un id que este Astra no conoce se conserva e inerte: compatibilidad
hacia adelante, y `permissions_hash` se calcula sobre estos bytes por
tres implementaciones, así que un lector que descartara una clave no
reconocida discreparía con las otras dos sobre qué se firmó.

| Id | Bloquea | Casilla propia de consentimiento | Rechazado en importación local | Qué otorga |
|---|---|---|---|---|
| `fire_trigger` | `FireTrigger` | no | no | Ejecuta las automatizaciones guardadas del usuario. |
| `subscribe_events` | `SubscribeEvents` | no | no | Recibe eventos del daemon. |
| `set_variable` | `SetVariable` | no | no | Escribe en el contexto de variables del daemon (con espacio de nombres del plugin que llama). |
| `send_chat_message` | `SendChatMessage` | **sí** | **sí** | Impulsa un turno de IA. |
| `push_to_ui` | `PushToUi` | **sí** | no | Envía un evento a la ventana de Astra. |
| `set_theme_contribution` | `SetThemeContribution` | **sí** | **sí** | Cambia el estilo de toda la app. |
| `dom_access` | — | **sí** | **sí** | Ejecuta el propio código del plugin dentro de la ventana de Astra, con acceso a las conversaciones del usuario y a la interfaz de cualquier otro plugin. |
| `client` | — | **sí** | **sí** | Actúa como frontend cliente (su propia superficie de chat, su propia sesión). |
| `read_ai_settings` | `GetAiSettings` | no | no | Lee el proveedor, el modelo y el endpoint del chat del usuario (nunca una clave). |
| `speak` | `Speak`, `StopSpeaking` | **sí** | no | Dice en voz alta las propias palabras del plugin con la voz de Astra. |
| `read_user_identity` | `GetUserIdentity` | no | no | Seudónimos de esta instalación y de la cuenta con sesión iniciada, creados solo para este plugin (nunca el id propio de la cuenta, un nombre ni un número de serie del hardware). |
| `receive_attachments` | — | **sí** | no | Las imágenes que la persona adjuntó al mensaje que responde un turno, entregadas a las herramientas de este plugin que declaran `wants_attachments` (`PluginCallToolRequest.attachments`). |
| `request_settings_change` | `RequestSettingsChange` | no | no | PEDIR a la persona que cambie algunos ajustes de Astra (solo los que el propio asistente puede cambiar). |
| `propose_commands` | `ProposeCommand` | **sí** | no | OFRECER a la persona un comando para conservar (un comando portable, leído como un comando del Workshop). |

*Bloquea* es el RPC del host que el daemon rechaza sin el permiso, de
[`spec/hooks.yaml`](../../../spec/hooks.yaml); la regla de paridad R6
comprueba esa columna contra el propio `HOST_RPC_PERMISSIONS` del
daemon, la tabla que lee `require_permission`. Una celda vacía es un
permiso que no bloquea ningún RPC: `dom_access` decide cómo se renderiza
una contribución de UI, `client` es un techo de capability, y
`receive_attachments` decide lo que el daemon envía a una herramienta
(`PluginCallToolRequest.attachments`).

*Rechazado en importación local* es el techo sobre un archivo
`.astraplugin` que el usuario importó a mano en lugar de instalarlo
desde la tienda: esos ids se descartan de plano, no solo se advierten.
Un directorio fuente cargado con el modo desarrollador activado
deliberadamente no está capado — es el bucle de creación para plugins
de UI.

### El valor de una clave de permiso

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `reason` | string | no | `""` | Las propias palabras del autor, renderizadas *subordinadas* a la etiqueta propia de la app (§4.3: entrecomillado, texto plano, ≤140 caracteres, siempre precedido de "The author says:"). |
| `types` | array de strings | no | vacío | `subscribe_events.types` — los tipos de evento solicitados. |
| `scopes` | array de strings | no | vacío | `set_variable.scopes` — `"plugin"` / `"session"` / `"persistent"`. |

**`<permission>.reason`.** Las propias palabras del autor, renderizadas
*subordinadas* a la etiqueta propia de la app (§4.3: entrecomillado,
texto plano, ≤140 caracteres, siempre precedido de "The author says:").
Nunca es la etiqueta misma — las correcciones de redacción se
distribuyen con Astra y no deben poder redactarse desde un listado.

**`<permission>.types`.** `subscribe_events.types` — los tipos de
evento solicitados.

**Una lista blanca, y una vacía no permite nada.** Consulta
[`Permissions::event_types`].

**`<permission>.scopes`.** `set_variable.scopes` — `"plugin"` /
`"session"` / `"persistent"`. Reservado; el daemon da espacio de
nombres hoy a cada escritura de plugin por id de plugin, así que esto
todavía no acota nada y se analiza para que un manifiesto que lo
declare hashee igual en todas partes.

**`fire_trigger`.** `PluginHostService.FireTrigger` — ejecuta las
automatizaciones guardadas del usuario.

**`subscribe_events`.** `PluginHostService.SubscribeEvents` — recibe
eventos del daemon.

Lleva un argumento: [`PermissionRequest::types`] es la **lista blanca**
de tipos de evento, y la aplica el daemon en lugar del filtro que envía
el plugin. Sin eso, cada suscriptor recibía todos los eventos —
incluido `speech_recognized`, que lleva las transcripciones del
usuario.

**`set_variable`.** `PluginHostService.SetVariable` — escribe en el
contexto de variables del daemon (con espacio de nombres del plugin que
llama).

**`send_chat_message`.** `PluginHostService.SendChatMessage` — impulsa
un turno de IA. **Alto riesgo.**

**`push_to_ui`.** `PluginHostService.PushToUi` — envía un evento a la
ventana de Astra. **Alto riesgo.**

**`set_theme_contribution`.** `PluginHostService.SetThemeContribution`
— cambia el estilo de toda la app. **Alto riesgo.**

**`dom_access`.** Ejecuta el propio código del plugin dentro de la
ventana de Astra, con acceso a las conversaciones del usuario y a la
interfaz de cualquier otro plugin. **Alto riesgo, y el único al que el
§4.3 da una segunda pantalla.**

**`client`.** Actúa como frontend cliente (su propia superficie de
chat, su propia sesión). **Alto riesgo.**

**`read_ai_settings`.** `PluginHostService.GetAiSettings` — lee el proveedor, el modelo y el endpoint del chat del usuario (nunca una clave). No es de alto riesgo y no se rechaza en el Tier 2: permite que un plugin que llama al modelo del usuario sepa dónde está SIN leer los archivos de Astra; ponerle un precio alto empujaría a un plugin honesto de vuelta a `settings.json`.

**`speak`.** `PluginHostService.Speak` / `StopSpeaking` — dice en voz alta las propias palabras del plugin con la voz de Astra. **Alto riesgo:** se oyen como si fueran de Astra. No se rechaza en el Tier 2: un aviso es algo corriente que un plugin puede querer, y la casilla es la decisión.

**`read_user_identity`.** `PluginHostService.GetUserIdentity` — seudónimos de esta instalación y de la cuenta con sesión iniciada, creados solo para este plugin (nunca el id propio de la cuenta, un nombre ni un número de serie del hardware). No es de alto riesgo y no se rechaza en el Tier 2: es la alternativa honesta a un número de serie de la máquina, y ponerle un precio alto empujaría de vuelta a uno a un plugin que limita el uso por persona.

**`receive_attachments`.** Las imágenes que la persona adjuntó al mensaje que responde un turno, entregadas a las herramientas de este plugin que declaran `wants_attachments` (`PluginCallToolRequest.attachments`). No es un RPC del host: el daemon las envía, y solo en una llamada que causó una conversación. **Alto riesgo:** las fotos de una persona llegan a código de terceros. No se rechaza en el nivel 2: la casilla es la decisión, como con `speak`.

**`request_settings_change`.** `PluginHostService.RequestSettingsChange` — PEDIR a la persona que cambie algunos ajustes de Astra (solo los que el propio asistente puede cambiar). Cada solicitud es una tarjeta que ella responde, con cada ajuste, lo que vale y lo que valdría, y el motivo del plugin; nada cambia sin su Permitir. No es de alto riesgo y no se rechaza en el nivel 2: la tarjeta es el consentimiento, cada vez, y un plugin que reescribía `settings.json` en su lugar no le preguntaba a nadie.

**`propose_commands`.** `PluginHostService.ProposeCommand` — OFRECER a la persona un comando para conservar (un comando portable, leído como un comando del Workshop). Cada oferta es una tarjeta, y el comando solo se conserva desde su hoja, que muestra cada disparador y cada paso. **Alto riesgo:** un comando conservado se ejecuta más tarde, con sus disparadores, con la autoridad de Astra — merece su propia casilla al instalar. No se rechaza en el nivel 2: la hoja es la decisión, cada vez.

## `[config]`

JSON Schema para la configuración del plugin (genera automáticamente la
UI de ajustes).

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `schema` | string | **sí** | — | JSON Schema como string. |

## `[dependencies]`

Una tabla libre de `name = "requisito de versión"`. Ambas mitades son
strings y el crate las lee como tales — `HashMap<String, String>`, sin
schema, sin resolución, y nada instala nada a partir de ella.
`astra-plugin check` lista lo declarado y avisa cuando un requisito
está vacío; eso es todo su efecto.

## `[platform]`

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `os` | array de strings | no | vacío | — |
| `arch` | array de strings | no | vacío | — |

**`KNOWN_OS_VALUES`** — `linux`, `windows`, `macos`

Los valores de `os` que puede nombrar `[platform] os = [...]`, en el
vocabulario que habla [`current_platform`].

Más amplio que el conjunto para el que Astra distribuye un daemon:
declarar `os = ["macos"]` es una afirmación sobre el plugin, no una
afirmación de que exista un host, y un validador que lo rechazara
estaría rechazando un manifiesto correcto.

**`KNOWN_ARCH_VALUES`** — `x86_64`, `aarch64`

Los valores de `arch` que puede nombrar `[platform] arch = [...]`.

**`RESERVED_PLATFORM_KEYS`** — `linux-x64`, `windows-x64`, `macos-arm64`, `linux-arm64`, `windows-arm64`, `macos-x64`, `noarch`

Cada clave de artefacto que reserva el schema del registro, en el orden
en que un generador debería emitirlas.

Solo [`platform_key_for`] decide cuáles de estas acepta un *daemon en
ejecución*, y acepta dos. El resto están reservadas para que el
formato del índice nunca tenga que cambiar si Astra más adelante
distribuye esos hosts, y para que un validador del registro pueda
rechazar una errata (`mac-arm64`, `linux-amd64`) en lugar de escribir
una clave que ningún daemon buscará jamás.

**Reservado no es soportado.** Astra distribuye un daemon para Linux y Windows en x86_64 y, desde 0.2.8, para macOS en Apple Silicon (`macos-arm64`). No compila ningún daemon para Mac Intel ni para Linux/Windows arm64, así que un paquete publicado bajo `macos-x64`, `linux-arm64` o `windows-arm64` no tiene host donde ejecutarse. Un generador que emita uno está publicando un archivo que nadie puede instalar.

`noarch` es el caso de lenguaje interpretado (TypeScript, Python). Está
reservado aquí para validadores, pero el daemon **no** lo busca: según
la spec del bundle, el índice escribe la misma URL y el mismo digest
bajo cada clave de plataforma *soportada*, así que un paquete `noarch`
se encuentra bajo `linux-x64` / `windows-x64` / `macos-arm64` como cualquier otro.

Nada en la ruta de ejecución del daemon lee esta lista — sus
consumidores son el generador de índice en el repositorio del
registro, el `check` de la CLI, y la prueba de abajo que mantiene
honestas a ambas mitades. Vive junto a la función que decide cuáles de
estas claves son reales, porque ese es el único lugar donde ambos
hechos se pueden leer juntos.

## `[build]`

Metadatos de compilación añadidos por `astra-plugin build`.

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `bundled` | boolean | no | `false` | — |
| `language` | string | no | `""` | — |
| `python_version` | string | no | `""` | — |
| `requirements_lock` | string | no | `""` | — |

## `[ui]`

Definiciones de contribución de UI declaradas en plugin.toml.

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `contributions` | array de tablas | no | vacío | — |

### `[[ui.contributions]]`

Una definición estática de contribución de UI desde el manifiesto.

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `id` | string | **sí** | — | — |
| `slot` | string | no | `""` | — |
| `css_target` | string | no | `""` | — |
| `position` | string | no | `""` | — |
| `url` | string | no | `""` | — |
| `label` | string | no | `""` | — |
| `icon_svg` | string | no | `""` | — |
| `width` | integer | no | `0` | — |
| `height` | integer | no | `0` | — |
| `transparent` | boolean | no | `false` | — |
| `pointer_events` | boolean | no | `true` | — |
| `z_index` | integer | no | `0` | — |
| `props` | tabla de strings | no | vacío | — |

## `[[native_widgets]]`

Los widgets que dibuja en la barra de Astra y en la isla (`[[native_widgets]]`), listados en Ajustes antes de que el plugin se ejecute; junto con `capabilities.native_widgets`.

Un widget que dibuja un plugin (`[[native_widgets]]`).

| Clave | Tipo | Obligatoria | Por defecto | Qué es |
|---|---|---|---|---|
| `id` | string | **sí** | — | Letras minúsculas, dígitos y guiones; único en el plugin. |
| `name` | string | **sí** | — | Cómo lo llaman los Ajustes. |
| `formats` | array de strings | **sí** | — | De [`NATIVE_WIDGET_FORMATS`]; al menos uno que no sea `flyout`. |

## `[tools]`

**Lo que el plugin declara sobre sus propias herramientas** (`[tools]`), leído mediante [`PluginManifest::tool_danger`]. Se guarda como TOML sin procesar a propósito: un valor que esta compilación no entiende se ignora entrada por entrada y nunca hace ilegible el manifiesto entero — una errata en `[tools.danger]` debe costar esa declaración, no el plugin.

Hoy contiene una tabla, `[tools.danger]`: nombre de herramienta → `"low"`. Es una DECLARACIÓN y solo la mitad de la regla: el daemon respeta un `low` declarado únicamente para una versión del catálogo que revisaron los moderadores (el manifiesto va dentro del paquete revisado, así que un plugin en ejecución no puede subir su declaración después). En cualquier otro caso cada herramienta de un plugin es `High`.

### `[tools.danger]`

Una tabla nombre de herramienta → `"low"`, el único nivel que un plugin puede declarar. El nombre es la herramienta tal como el plugin la registra, sin el prefijo `plugin__<id>__`.

```toml
[tools.danger]
read_board = "low"
```

Indulgente a propósito: cualquier otro valor se ignora solo para esa entrada, con una línea en el registro, y el manifiesto se carga igualmente. Cualquier otra clave bajo `[tools]` pertenece a una Astra más nueva y se omite. Astra respeta un nivel declarado solo para una versión del catálogo que revisaron los moderadores; si no, cada herramienta del plugin pide confirmación como antes.

## Lo que se rechaza

Cada rechazo que puede producir `PluginManifest::validate`, con la
condición que lo dispara. Las condiciones son las propias expresiones
de Rust: `plugin.id` se convierte en un componente de ruta —
`<plugins_dir>/<id>/`, creado y luego eliminado con `remove_dir_all` —
así que parafrasear la regla del conjunto de caracteres no es algo que
esta página esté dispuesta a hacer.
Las tres primeras son las claves reservadas, cuya regla es un `match` y
se enuncia con palabras; se comprueban antes que cualquier otra fila.

| El manifiesto se rechaza cuando | El mensaje |
|---|---|
| `kind` es una cadena distinta de `"plugin"` ([reservada](#claves-de-nivel-superior-reservadas)) | this item is a &lt;kind&gt;; this version of Astra installs plugins only. Update Astra to install it. |
| `kind` no es una cadena ([reservada](#claves-de-nivel-superior-reservadas)) | `kind` must be a string such as "plugin", not &lt;type&gt; |
| `requires` no está vacía ([reservada](#claves-de-nivel-superior-reservadas)) | this item requires other items, and this version of Astra cannot install dependencies. Update Astra to install it. |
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

`min_astra_version` es la única regla con dos mitades. Su **sintaxis**
se comprueba en todas partes, incluido en `astra-plugin check`: un
valor que no es una versión semver es una restricción declarada que no
restringe nada. Su **valor** se compara solo en una compilación que es
en sí misma un Astra — una herramienta que se niega a mirar un plugin
porque apunta a un daemon más nuevo que la propia herramienta sería un
sinsentido.
</content>
