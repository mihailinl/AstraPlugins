> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../en/publishing.md) es la referencia autorizada.

# Publicar un plugin

**El camino completo, desde un directorio vacío hasta un plugin que los usuarios
pueden instalar.** Está escrito para una persona o para su agente de IA: ejecuta
los comandos en orden.

Un release es una etiqueta en tu repositorio público de GitHub con los archivos
`.astraplugin` ya compilados adjuntos a su Release de GitHub. El registro lee
esos archivos y nada más: subir el código fuente, o mandarle un paquete a
alguien, no publica nada. También necesitas una cuenta de Minice.

## 1 · Instala la CLI

Linux x64 o macOS arm64:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```bash
curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
```

Windows x64, en PowerShell:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```powershell
irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
```

Otras plataformas y compilación desde el código: [Instalar la
CLI](install-cli.md).

Desde la 0.6.0, `publish` crea la etiqueta él mismo. Si
`astra-plugin publish --help` no muestra `--yes`, tu versión es anterior: sube
tú la etiqueta (`git tag v0.1.0 && git push origin v0.1.0`), espera la Release
de GitHub y después ejecuta `publish`.

## 2 · Crea el plugin y su flujo de release

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
astra-plugin test .
astra-plugin init-ci
```

Antes de seguir, rellena `author`, `description` (en inglés) y `license` en
`plugin.toml`. Los tres aparecen en tu ficha de la tienda, y la licencia tiene
que estar en la lista de licencias de código abierto del registro.

**Si tu plugin vende algo,** por ejemplo una suscripción, dilo en
`description` o al principio del README, y no muestres la oferta en la versión
de Astra de Steam: [cómo lo sabe un plugin](3-reference/environment.md#dónde-se-ejecuta-el-plugin).

`init-ci` escribe `.github/workflows/release.yml`, un flujo que es tuyo y puedes
editar: con una etiqueta de versión compila los paquetes y crea la Release de
GitHub. **Cualquier otra CI, o un release a mano, sirve igual**, siempre que
cada archivo se llame `<id>-<version>-<target>.astraplugin`, que es como los
nombra `astra-plugin build`. `init-ci --reusable` escribe en su lugar una
llamada corta al flujo compartido de Astra.

La atestación de compilación es opcional. El flujo añade una y la ficha la
muestra como una insignia; un release sin ella se publica igual.

En un repositorio con varios plugins, ejecuta `init-ci` en el directorio de cada
uno. Cada plugin recibe su propio prefijo de etiqueta, `<id>-v`.

## Vincula tu repositorio

Una ficha pertenece a una cuenta de Minice, y una línea de tu repositorio dice a
cuál. Sube el repositorio a GitHub, público. Después inicia sesión en
https://astra.minice.ai/plugins con la cuenta que va a publicar, genera un token
de vinculación para el repositorio y ejecuta:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --binding <token>
git add .well-known .github && git commit -m "Bind and add the release workflow" && git push
```

El token se escribe como primera línea de `.well-known/astra-plugin-owner` en la
raíz del repositorio y tiene que estar en el commit que etiquetes. Es público y
no autentica ningún release, así que **nunca aceptes en un merge una línea de
vinculación que no hayas generado tú**. Un token generado caduca
30 días después de generarse, salvo que un envío en curso lo nombre o que su
línea esté en la rama por defecto del repositorio cuando se aplica la regla;
quien no tenga la línea en la rama por defecto genera otro.

Renombrar o transferir el repositorio deja atrás las copias instaladas: dejan de
recibir actualizaciones hasta que se reinstalan.

## 3 · Publica

<!-- doctest: cli -->
```bash
astra-plugin publish
```

Un solo comando, en este orden:

1. ejecuta todas las comprobaciones que pueden correr en local (`--dry-run`
   ejecuta solo estas);
2. si `origin` no tiene la etiqueta de esta versión, pregunta, etiqueta `HEAD` y
   sube solo esa etiqueta. El árbol tiene que estar limpio y `HEAD` subido a `origin`;
3. espera la Release de GitHub y sus paquetes (`--timeout <minutos>`, o
   `--no-wait`);
4. abre la página de envío del panel, por ejemplo
   https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0.

**Enviar** lo pulsas tú ahí, con la sesión iniciada en la cuenta a la que está
vinculado el repositorio.

Nunca hace commits, nunca sube una rama y nunca mueve una etiqueta. Vuelve a
ejecutarlo para continuar. Sin terminal no cambia nada salvo que pases `--yes`.
`--print-url` solo imprime el enlace. `astra-plugin check --tag v0.1.0` lee la
línea de vinculación desde la etiqueta, como hará el registro.

**Cada release después del primero:**

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0" && git push
astra-plugin publish
```

Un plugin ya listado no necesita envío: el registro encuentra la etiqueta nueva
en una media hora, así que puedes cerrar la página.

## Qué pasa después

Un release que supera todas las comprobaciones automáticas **se publica al
momento**, también la primera ficha, y queda marcado como *no revisado por los
moderadores de Astra*. Desde la versión de Astra que muestra la marca, los
usuarios ven un aviso hasta que un moderador revise esa versión. Revisado
significa que un moderador la leyó, nada más.

Tres cosas esperan a un moderador: un release desde otro repositorio o cuenta
distintos de los de la ficha, una línea de vinculación con otro token y un
plugin que pide `dom_access`.

Los problemas en las traducciones o en el texto de la ficha, la marca registrada
de un tercero en el nombre y un paquete para una plataforma no admitida son
advertencias, y el release se publica igual.

El panel muestra el estado, y los avisos llegan al correo de tu cuenta de
Minice:

| Estado | Significa |
|---|---|
| `received` | Aceptado, aún sin leer |
| `checking` | El bot está verificando el release |
| `held` | Tiene que decidir un moderador |
| `approved` | Un moderador lo aprobó; se publica a continuación |
| `delayed` | Se publica a la hora indicada. Nada nuevo espera aquí |
| `published` | Confirmado en el registro |
| `served` | En el catálogo firmado desde el que instala Astra |
| `refused` | Falló una comprobación; el panel indica el código |
| `stopped` | Lo detuviste antes de publicarse |

Detener, retirar (yank), apelar y denunciar también están en el panel. Un yank
no se puede deshacer.

## Cuando se rechaza

Desde el propio `publish`:

| Mensaje | Solución |
|---|---|
| no workflow in .github/workflows starts on the tag | `astra-plugin init-ci`, commit y push |
| uncommitted changes, or HEAD is not pushed | Haz commit y `git push` |
| the tag already exists at another commit | `astra-plugin version <next>`, commit y push |
| there is no terminal to ask on | Añade `--yes` |
| the workflow failed | Si fue un fallo pasajero, relánzalo en GitHub; si no, corrige y sube la versión |
| no release after the timeout | Mira la pestaña Actions y vuelve a ejecutar `publish` |

Desde el registro, mostrado en el panel con un código. **Recheck** vuelve a leer
la misma etiqueta, para un arreglo que está fuera de ella, como un archivo que
faltaba. Un arreglo en algo que está dentro del commit etiquetado o de sus
paquetes necesita una versión nueva.

| Código | Solución |
|---|---|
| `B_UNBOUND` | No hay línea de vinculación en el commit etiquetado: [vincula](#vincula-tu-repositorio) y etiqueta una versión nueva |
| `B_BINDING_MALFORMED` | `init-ci --binding <token>` reescribe la línea; versión nueva |
| `B_BINDING_UNUSABLE` | Genera un token nuevo para este repositorio; versión nueva |
| `B_BINDING_INVALID` | El token es desconocido, está revocado, caducado o es de otro repositorio: genera uno nuevo |
| `B_ACCOUNT_INELIGIBLE` | La cuenta no puede publicar; arréglalo y pulsa Recheck |
| `B_OWNER_CHANGED` | El repositorio cambió de propietario; decide un moderador |
| `B_REPOSITORY_RECYCLED` | El nombre apunta ahora a otro repositorio; solo un moderador puede restablecer la ficha |
| `E_RELEASE_NOT_FOUND` | Publica la release en borrador, haz público el repositorio y pulsa Recheck |
| `E_NO_BUNDLE_ASSETS` | Adjunta los archivos `.astraplugin` y pulsa Recheck |
| `E_ASSET_FILENAME` | Nombra los archivos como lo hace `astra-plugin build`; versión nueva |
| `E_VERSION_NOT_NEW` | Sube la versión |
| `E_LICENSE_NOT_ALLOWED` | Usa una licencia de la lista permitida; versión nueva |
| `E_METADATA_MISSING` | Rellena `description` y `author`; versión nueva |
| `E_ID_RESERVED` / `E_TYPOSQUAT_COLLISION` | Elige otro id |
| `E_HOST_RPC_UNDECLARED` | Declara la capability que necesita la llamada; versión nueva |
| `E_ATTESTATION_INVALID` | Una atestación adjunta no se verifica: recompila en CI, versión nueva |

Todos los códigos están en el
[BOT-CHECKS.md](https://github.com/mihailinl/astra-registry/blob/main/docs/BOT-CHECKS.md)
del registro, y las reglas en su
[POLICY.md](https://github.com/mihailinl/astra-registry/blob/main/docs/POLICY.md).

## Dar acceso a un agente

Con una **clave de agente**, un agente puede hacer también los dos pasos del
panel: generar la vinculación y enviar. Crea la clave en la lista de claves del
sitio de Minice, con la sesión iniciada en la cuenta propietaria de la ficha, y
elige sus repositorios: una lista es más segura que un propietario de GitHub
entero, que permite a cualquiera con escritura allí publicar en tu nombre.
Pónsela al agente en su entorno como `ASTRA_AGENT_KEY`:

<!-- doctest: cli -->
```bash
astra-plugin init-ci --agent-key
astra-plugin publish --agent-key --yes
```

Haz commit y push de la línea de vinculación entre los dos comandos. Solo
`--agent-key` usa la clave; `--dry-run` nunca. No puede hacer nada más: ni yank,
ni detener, ni apelar, ni leer.

La CLI lee la clave de la variable o de una línea de la entrada estándar, la
conserva durante una ejecución y no la escribe en ningún sitio. **Nunca la subas
en un commit ni la pongas en una línea de comandos.** Revoca una clave filtrada
en la lista de claves; eso también retira lo que envió y los tokens sin usar que
generó. `not_owner` significa que el alcance de la clave no incluye el
repositorio, y `429` que esperes un minuto.

## Qué establece la confianza

El registro refrenda el SHA-256 de cada archivo, y Astra instala lo que
coincide. No interviene ninguna clave tuya: `astra-plugin keygen` y `sign` no
hacen falta para publicar. **Nada de esto dice que el código sea seguro.** Un
plugin es un programa nativo con todos los privilegios del usuario. Consulta
[el modelo de seguridad](1-orientation/security.md).

## Ver también

- [Cargar un directorio de código](5-publish/sideload.md), el bucle de desarrollo
- [Instalar un archivo `.astraplugin` local](5-publish/local-install.md)
- [`spec/bundle-v2.md`](spec/bundle-v2.md), el formato del paquete
