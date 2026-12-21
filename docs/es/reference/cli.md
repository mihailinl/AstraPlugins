> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/reference/cli.md) es la referencia autorizada. La página en inglés está GENERADA por `tools/docgen/cli.py` — esta traducción es una instantánea mantenida a mano, no otra copia generada.

# Referencia de la CLI

`astra-plugin 0.5.0`. Cada flag de abajo se leyó del binario, así que
esta página no puede describir una opción que no exista. La fuente es
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs).

Astra Plugin Development CLI

## En todas partes

| Opción | Descripción |
|---|---|
| `--json` | Imprime un único documento JSON en lugar de salida legible para humanos. Las líneas de progreso se suprimen para que la salida se pueda canalizar (pipe) con seguridad |
| `-h, --help` | Imprime la ayuda |
| `-V, --version` | Imprime la versión |

## Comandos

| Comando | Alias | Qué hace |
|---|---|---|
| [`new`](#astra-plugin-new) | `create` | Crea un nuevo proyecto de plugin a partir de una plantilla |
| [`dev`](#astra-plugin-dev) | — | Inicia un plugin en modo dev (sideload en el Astra en ejecución + hot-reload) |
| [`build`](#astra-plugin-build) | — | Compila un plugin en un paquete .astraplugin distribuible |
| [`sign`](#astra-plugin-sign) | — | Añade el par SIGNATURE/PUBKEY dentro del ZIP, en retirada, a un paquete compilado |
| [`verify`](#astra-plugin-verify) | — | Verifica un paquete .astraplugin compilado e imprime sus digests |
| [`test`](#astra-plugin-test) | — | Ejecuta la suite de conformidad contra un proceso de plugin real |
| [`doctor`](#astra-plugin-doctor) | — | Responde, en un solo comando, cada pregunta que se hace cuando un plugin no arranca: toolchains, el daemon, el manifiesto, el punto de entrada, permisos, el bloque de plataforma, el workflow de release |
| [`logs`](#astra-plugin-logs) | — | Lee la salida de un plugin desde el daemon que lo lanzó |
| [`check`](#astra-plugin-check) | `validate` | Comprueba un manifiesto de plugin, el schema de config y el workflow de release |
| [`init-ci`](#astra-plugin-init-ci) | — | Escribe .github/workflows/release.yml, fijado a un commit del workflow reutilizable de Astra. Vuelve a ejecutarlo para actualizar el fijado; conserva tus entradas |
| [`version`](#astra-plugin-version) | — | Establece la versión en plugin.toml y en cualquier otro manifiesto a la vez |
| [`publish`](#astra-plugin-publish) | — | Publicar y enviar esta versión: comprobar, etiquetar, esperar, enviar |
| [`keygen`](#astra-plugin-keygen) | — | Genera el par de claves Ed25519 OPCIONAL que usa `astra-plugin sign` |

### No existe `astra-plugin login`

No hay **`login`**. Conseguir que se liste un plugin pasa por un
navegador en el que el autor ya tiene sesión iniciada — el registro lee
paquetes certificados de un Release de GitHub y verifica cada uno desde
cero, así que un envío lleva solo un repositorio y una etiqueta y nada
más. Eso significa ningún llavero con
el que integrarse, ningún archivo de credenciales que pueda filtrarse, y
ningún token en un historial de shell. Un `login` aquí sería un
almacén de credenciales construido para guardar algo que nada pide.

**Modificado el 2026-09-24, CLI 0.4.0 (contrato ROLL-47, fila C3).** Este
párrafo añadía antes «ninguna segunda cuenta que crear», y desde esta
versión eso es falso. Un repositorio se vincula ahora a una cuenta de Minice
que tiene `publish:plugin` (desde el contrato 4.0.0, 2026-10-10): el autor
genera un token de vinculación en el panel,
con la sesión iniciada en esa cuenta, e `init-ci --binding <token>` lo escribe
en el archivo de propietario. El resto sigue en pie, y C26 es lo que lo
sostiene: esta CLI sigue sin `login`, no guarda ninguna credencial y no llama a
ningún servicio; el token es texto público en un archivo, y el panel es una
página que `publish` abre en el propio navegador del autor.

**Enmendado el 2026-12-01, la clave de agente (contrato 6.46.0, ID-78).** Desde esta versión la última frase se cumple con una excepción, y solo cuando el usuario lo pide con `--agent-key`, con la clave en `ASTRA_AGENT_KEY` o por stdin. Entonces, y solo entonces, llama a dos servicios: a minice-id, para intercambiar la clave por un token de acceso de cinco minutos como mucho, y al servicio de plugins, para hacer una de las dos cosas que puede hacer una clave — emitir una vinculación (`init-ci --agent-key`) o enviar un release (`publish --agent-key`). Sigue sin guardar nada: ni archivo de clave, ni caché de tokens, ni login. Las dos llamadas y el manejo de la clave están en `src/agent_key.rs`, y C26 ahora limita el cliente HTTP a ese único archivo. Sin clave, todo lo anterior sigue siendo exactamente cierto.

## astra-plugin new

También se escribe `astra-plugin create`.

Crea un nuevo proyecto de plugin a partir de una plantilla

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `<NAME>` | Nombre del plugin (minúsculas, se permiten guiones) |

**Opciones**

| Opción | Descripción |
|---|---|
| `-l, --lang <LANG>` | Lenguaje de programación (por defecto `rust`) |
| `-t, --template <TEMPLATE>` | Qué tipo de plugin es. Elige las capabilities y el código de ejemplo; `--capabilities` sobrescribe el conjunto de capabilities que implica (por defecto `tool`; uno de `tool`, `tts`, `stt`, `stt-streaming`, `ai-provider`, `ui`, `desktop-widget`, `native-widget`, `action-trigger`, `client`, `blank`) |
| `--ui <UI>` | Frontend independiente del lenguaje del backend (predeterminado `vanilla`; `vanilla`, `react`) |
| `-c, --capabilities <CAPABILITIES>` | Capabilities (separadas por comas: tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access). Sobrescribe lo que implique --template |
| `-o, --output <OUTPUT>` | Directorio de salida (por defecto: ./<name>) |

## astra-plugin dev

Inicia un plugin en modo dev (sideload en el Astra en ejecución + hot-reload)

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Dirección gRPC del daemon. Por defecto, el puerto que el daemon en ejecución escribió en <config>/daemon.port, si no 127.0.0.1:32000 |
| `--standalone` | Lanza el proceso del plugin directamente en lugar de pedírselo al daemon. El plugin no puede registrarse con Astra de esta forma — ver la nota que imprime |

## astra-plugin build

Compila un plugin en un paquete .astraplugin distribuible

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `-o, --output <OUTPUT>` | Ruta del archivo de salida. Por defecto <id>-<version>-<target>.astraplugin, el nombre que debe tener un paquete publicado — el segmento target es la clave de plataforma del registro |
| `--target <TARGET>` | Plataforma para la que es este paquete: linux-x64, windows-x64, macos-arm64, o noarch. Por defecto, el host para plugins nativos y noarch para TypeScript/Python |
| `--reproducible` | Garantiza un empaquetado determinista: entradas ordenadas, mtime 1980-01-01, nivel de compresión fijo. Dos compilaciones de las mismas entradas producen el mismo sha256 |
| `--all-targets` | Compila cada paquete que este plugin necesita para poder instalarse en cualquier lugar donde Astra se ejecute. Un archivo para TypeScript y Python (noarch); uno por plataforma para Rust, cada uno desde su propio `cargo build --target` |

**Oculta: `--no-sign`.** Se acepta, y está ausente de `--help`
(`#[arg(hide = true)]`). No-op obsoleto: `build` nunca firma. Se
conserva porque el workflow de release fijado la pasa, y eliminar el
flag rompería cada workflow de autor ya publicado. Se elimina junto con
el par heredado del formato.

## astra-plugin sign

Añade el par SIGNATURE/PUBKEY dentro del ZIP, en retirada, a un paquete
compilado.

Un segundo factor opcional, no una señal de confianza: Astra comprueba
el par dentro del ZIP contra una clave de publicador de Astra fijada,
así que un paquete firmado con tu propia clave es tan poco fiable como
uno sin firmar. Lo que hace que Astra instale un plugin es el registro
del registry que contrafirma sha256(archivo completo), no ninguna
clave que tengas tú. Tanto este comando como las entradas de formato
que escribe se eliminan en un release futuro.

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `<FILE>` | El .astraplugin a firmar, en su sitio |

**Opciones**

| Opción | Descripción |
|---|---|
| `--key <KEY>` | Lee la semilla Ed25519 desde esta ruta en lugar de ~/.astra/plugin-keys/private.key. Una ruta, nunca la clave misma |

## astra-plugin verify

Verifica un paquete .astraplugin compilado e imprime sus digests

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `<FILE>` | Ruta al archivo .astraplugin |

## astra-plugin test

Ejecuta la suite de conformidad contra un proceso de plugin real.

Arranca el plugin tal como lo arranca el daemon, contra un daemon
simulado que sirve PluginHostService, y llama a cada hook entrante que
impliquen las capabilities del manifiesto. Un hook que
`spec/hooks.yaml` marca como `required` no puede responder
UNIMPLEMENTED; uno `optional` sí puede, porque UNIMPLEMENTED es la
forma que tiene el protocolo de decir "este hook no existe".

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--no-build` | Usa lo que ya esté compilado en lugar de compilar primero |
| `--report <REPORT>` | Escribe aquí el reporte de conformidad legible por máquina |

## astra-plugin doctor

Responde, en un solo comando, cada pregunta que se hace cuando un
plugin no arranca: toolchains, el daemon, el manifiesto, el punto de
entrada, permisos, el bloque de plataforma, el workflow de release

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual). Las comprobaciones de proyecto se omiten cuando no contiene plugin.toml (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Dirección gRPC del daemon a sondear |

## astra-plugin logs

Lee la salida de un plugin desde el daemon que lo lanzó

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PLUGIN_ID]` | Id del plugin. Por defecto: el plugin.id del manifiesto en --path |

**Opciones**

| Opción | Descripción |
|---|---|
| `--path <PATH>` | Dónde buscar un plugin.toml cuando no se da ningún id (por defecto `.`) |
| `--daemon-addr <DAEMON_ADDR>` | Dirección gRPC del daemon |
| `-n, --lines <LINES>` | Cuántas líneas de cola pedir (por defecto `200`) |
| `-f, --follow` | Seguir sondeando hasta Ctrl+C |

## astra-plugin check

También se escribe `astra-plugin validate`.

Comprueba un manifiesto de plugin, el schema de config y el workflow de
release

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--strict` | Trata los avisos como errores |
| `--fix` | Aplica las correcciones que se pueden aplicar mecánicamente, luego vuelve a comprobar. Solo reescribe lo que puede demostrar; todo lo demás se sigue reportando |
| `--resolve-pin` | Le pregunta a GitHub si el fijado del workflow de release está actualizado. Desactivado por defecto: `astra-plugin dev` ejecuta `check --strict` en cada arranque, y el workflow de release le dice a la comprobación desde qué se está ejecutando mediante ASTRA_PLUGIN_WORKFLOW_SHA, así que ninguno de los dos necesita la red |
| `--tag <TAG>` | Lee la línea de vinculación del commit de esta etiqueta en lugar del árbol de trabajo, como hará el registro: `<tag>^{commit}` de la raíz del repositorio, diga lo que diga `plugin-dir`. Solo git local |

## astra-plugin init-ci

Escribe .github/workflows/release.yml, fijado a un commit del workflow
reutilizable de Astra. Vuelve a ejecutarlo para actualizar el fijado;
conserva tus entradas

```
Usage: astra-plugin init-ci [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--ref <WORKFLOW_REF>` | Un commit de 40 caracteres hex a fijar (usado tal cual, sin red), o un nombre de ref a resolver. Por defecto: la etiqueta de workflow publicada, si no la cabeza de la rama por defecto |
| `--linux-packages <LINUX_PACKAGES>` | Establece la entrada linux-packages, p. ej. "libasound2-dev pkg-config". Si se omite, se conserva el valor de un archivo existente |
| `--offline` | Nunca toca la red: conserva el fijado ya presente en el archivo |
| `--reusable` | Write the caller of the Astra reusable workflow, pinned to a commit of it, instead of a workflow you own. Re-run it to upgrade the pin; it keeps your inputs. A file that already calls the reusable workflow stays that way on a re-run without this flag |
| `--binding <TOKEN>` | Escribe `astra-binding: <TOKEN>` como primera línea del `.well-known/astra-plugin-owner` de la raíz del repositorio, elimina toda línea de vinculación anterior en cualquier combinación de mayúsculas y no hace nada más. TOKEN es el que generó el panel. Sin red |
| `--agent-key` | Emite el token de vinculación con una clave de agente, para el repositorio `origin`, y escribe su línea como lo haría `--binding`. No admite valor: la clave sale de ASTRA_AGENT_KEY o, si no, de una línea de la entrada estándar. Llama a minice-id y al servicio de plugins (ASTRA_ID_URL y ASTRA_PLUGINS_URL los sustituyen) |

## astra-plugin version

Establece la versión en plugin.toml y en cualquier otro manifiesto a la
vez

```
Usage: astra-plugin version [OPTIONS] <VERSION> [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `<VERSION>` | La nueva versión, semver estricto y sin 'v' inicial |
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--allow-downgrade` | Permite una versión que ordene por debajo de la actual. Astra se niega a instalar un downgrade, así que ese release sería no instalable |

## astra-plugin publish

Publicar y enviar esta versión: comprobar, etiquetar, esperar, enviar.

Ejecuta las comprobaciones locales, etiqueta HEAD y sube solo esa etiqueta si origin no la tiene (antes pregunta), espera la Release de GitHub de tu flujo de trabajo y entonces abre la página de envío del panel. No hace commits, no sube ninguna rama y nunca mueve una etiqueta; vuelve a ejecutarlo para continuar. No sube ningún paquete: el registro los lee de tu Release de GitHub y verifica cada uno. Envías en el panel, con la sesión iniciada en la cuenta de Minice a la que está vinculado el repositorio; o bien, con una clave de agente, la CLI envía por ti y conserva la clave solo durante esa ejecución.

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**Argumentos**

| Argumento | Descripción |
|---|---|
| `[PATH]` | Ruta al directorio del plugin (por defecto: directorio actual) (por defecto `.`) |

**Opciones**

| Opción | Descripción |
|---|---|
| `--dry-run` | Ejecuta cada comprobación del registro que puede correr en local, nombra las que solo el registro puede ejecutar, y se detiene |
| `--notify` | Ya no hace falta, y se elimina en la próxima versión menor: el registro detecta una etiqueta nueva por sí mismo. Lo dice y luego abre la misma página de envío |
| `--repo <REPO>` | Repositorio fuente como `owner/name`. Por defecto: el remoto `origin` |
| `--tag <TAG>` | Etiqueta de release. Por defecto: el prefijo de etiqueta del plugin más su versión |
| `--print-url` | Solo imprime la URL de la página de envío: sin comprobaciones, sin etiqueta, sin push, sin espera, sin navegador |
| `--yes` | Etiqueta y sube sin preguntar. Necesario donde no hay terminal |
| `--no-wait` | No esperar la Release de GitHub; ir directamente al envío |
| `--timeout <MINUTES>` | Minutos que se espera la Release de GitHub (por defecto `30`) |
| `--agent-key` | Envía el release con una clave de agente en vez de abrir el panel. No admite valor: la clave sale de ASTRA_AGENT_KEY o, si no, de una línea de la entrada estándar; la variable sola nunca envía nada. Llama a minice-id y al servicio de plugins (ASTRA_ID_URL y ASTRA_PLUGINS_URL los sustituyen). --dry-run sigue ganando: sin red |

## astra-plugin keygen

Genera el par de claves Ed25519 OPCIONAL que usa `astra-plugin sign`.

No necesitas uno para publicar: `build` no lo lee, y la confianza de
Astra viene del registro del registry sobre sha256(archivo completo),
no de ninguna clave que tengas tú.

```
Usage: astra-plugin keygen [OPTIONS]
```

**Opciones**

| Opción | Descripción |
|---|---|
| `--force` | Sobrescribe el par de claves existente |
</content>
