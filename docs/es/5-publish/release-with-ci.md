> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/5-publish/release-with-ci.md) es la referencia autorizada.

# Publicar release con CI

Esta página ahora forma parte de [Publicar un plugin](../publishing.md).

Esta página es la referencia del flujo compartido al que llama `astra-plugin init-ci --reusable`.

## Qué hace la CI

Esta sección describe `.github/workflows/plugin-release.yml` tal como
está escrito en este repositorio, en `master`, en el commit al que apunta
`plugin-release/v1` — que es el commit que llama tu `release.yml`.

Tres jobs, y la separación es la propiedad de seguridad.

| Job | Ejecuta tu código | Tiene un token de escritura | Qué hace |
|---|---|---|---|
| **plan** | **no** | sí | Lee `plugin.toml` con `tomllib` de Python como *datos*, comprueba tag == version, decide la matriz de build, crea el Release en borrador |
| **build** (matriz) | sí | **no** | `astra-plugin check --strict`, `astra-plugin build`, verify, desempaqueta, verifica el piso de glibc y que el paquete TypeScript sea autocontenido |
| **publish** | no | sí | Vuelve a derivar cada digest por sí mismo, escribe `SHA256SUMS.txt`, certifica, sube, saca el Release del estado de borrador |
| **notify** | no | **no** — solo `id-token: write` | Cuando el Release es público, envía un aviso al registro de Astra, sin reintentos; nunca hace fallar la ejecución |

`plan` nunca ejecuta nada fuera del repositorio — sin submódulos, sin
credenciales persistidas en `.git/config`. `build` ejecuta tu `build.rs`
y tus scripts de ciclo de vida de npm y no tiene ningún token que robar.
`publish` descarga los artefactos, los hashea él mismo, y certifica lo
que hasheó.

La matriz se decide a partir del lenguaje de tu plugin: `linux-x64` +
`windows-x64` + `macos-arm64` para Rust, una sola rama `noarch` para TypeScript y Python.

En Rust, `[platform] os` en `plugin.toml` lo acota: `os = ["windows"]` compila solo `windows-x64`, `os = ["linux", "macos"]` compila `linux-x64` y `macos-arm64`, y un `os` ausente o vacío compila las tres. Los valores son `linux`, `windows` y `macos`; cualquier otro detiene el release en `plan`, antes de que empiece ninguna compilación. Un plugin de TypeScript o Python recibe su único bundle `noarch`, que se ofrece en todos los sistemas, salvo que `os` deje alguno fuera: entonces recibe un bundle por cada sistema nombrado y no se ofrece en los demás.

### El aviso al registro: `notify`

Cuando tu Release es público, `notify` envía una petición al servicio de
plugins de Minice: un token OIDC de GitHub emitido para la audiencia
`https://api.minice.ai/plugins/v1/author` y el cuerpo fijo
`{"schema":"astra.plugins.author-wake/1"}`. Nada más — el tag, el
repositorio y el commit llegan al servicio solo como claims firmados del propio
token. Así el registro empieza con tu tag ya, en vez de cuando vuelva a mirar.

- **No puede hacer fallar tu release.** Cada rechazo, caída o timeout termina
  el job en verde; el log muestra solo el estado HTTP y el schema de la
  respuesta o el token de rechazo, nada más.
- Tiene `id-token: write` y nada más, no hace checkout, no descarga nada y no
  ejecuta nada de tu código. Tu `release.yml` ya concede `id-token: write` para
  la attestation, así que en él no cambia nada.
- No envía nada desde un fork, desde un repositorio privado o interno, ni en una
  ejecución que no empezó con un push de tag.
- `wake-registry: false` bajo `with:` desactiva el aviso; el registro
  encuentra igualmente la etiqueta por sí mismo, más tarde.

### Qué termina en el Release

| Asset | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | uno por clave de plataforma |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | se compila en `macos-15`; la compilación comprueba Mach-O arm64 y una firma de código válida |
| `<id>-<version>.sigstore.jsonl` | el paquete de attestation, para que un usuario sin acceso a GitHub aún pueda comprobar |
| `SHA256SUMS.txt` | los mismos digests que registra el registro |

El Release solo se hace visible cuando cada asset está adjunto.

### Reproducibilidad

`astra-plugin build --reproducible` garantiza un empaquetado
determinista: entradas ordenadas, un mtime fijo, un nivel de compresión
fijo. Dos compilaciones desde las mismas entradas producen el mismo
sha256. La CI ejecuta un canario de reproducibilidad en cada release, lo
que hace significativa la recompilación por parte de un tercero.

## Cosas que pueden salir mal

| Síntoma | Causa |
|---|---|
| El workflow nunca arranca | `on: push: tags:` y `tag-prefix:` no coinciden. Un glob más estrecho que el prefijo nunca dispara |
| "tag does not match the manifest version" | Ejecuta `astra-plugin version <v>` y haz commit antes de etiquetar |
| El build de Linux falla por una cabecera faltante | Configura `linux-packages: "libasound2-dev pkg-config"` en el workflow que llama |
| El paquete no está certificado | El repositorio es privado |
| `MODULE_NOT_FOUND` en el primer arranque | Una dependencia de TypeScript que el bundler no pudo seguir. La CI verifica esto; revisa los externals del bundler |
| Un error de glibc en la máquina de un usuario | Algo en el archivo necesita un símbolo por encima de `GLIBC_2.39`. La CI también verifica esto |
| `invalid value workflow reference` antes de que arranque ningún job | El fijado nombra un commit que no lleva `plugin-release.yml`. Vuelve a ejecutar `astra-plugin init-ci` para refijar a `plugin-release/v1` |

Más: [solución de problemas](../6-operate/troubleshooting.md).
</content>
