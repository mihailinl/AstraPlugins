> **Traducción.** Esta es una traducción. Si hay alguna discrepancia, [`docs/en`](../../en/3-reference/environment.md) es la referencia autorizada.

# Lo que Astra le dice al proceso de un plugin

Astra inicia un plugin con un entorno limpio: le pasa una lista corta de variables
del usuario y añade algunas propias. Una variable que no está en ninguna de las dos
listas no existe para el plugin, sea lo que sea que haya definido el usuario.

## Dónde se ejecuta el plugin

Desde Astra 0.2.9 un plugin puede saber qué Astra lo inició.

| Variable | Valores |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` o `steam`: de dónde viene esta Astra |
| `ASTRA_EDITION` | `intl` (minice.ai) o `ru` (knice.tech) |

**Quita la oferta de compra donde `ASTRA_DISTRIBUTION` sea `steam`,** y también el
enlace a la página que la vende. El resto del plugin puede quedar igual.

Si falta la variable, es una Astra más antigua. Un valor que no conoces es un lugar
para el que no te has preparado: el plugin debería iniciarse de todos modos.

<!-- doctest: python-plugin -->
```python
import os

# Ofrecer la suscripción solo donde se puede vender.
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

<!-- doctest: ts-plugin -->
```ts
// Ofrecer la suscripción solo donde se puede vender.
export const maySell = (process.env.ASTRA_DISTRIBUTION ?? "website") !== "steam";
```

## Qué más define Astra

| Variable | Significado |
|---|---|
| `ASTRA_PLUGIN_DIR` | la carpeta donde está instalado el plugin, que es también su directorio de trabajo |
| `ASTRA_PLUGIN_CAPABILITIES` | las capacidades de `plugin.toml`, tal como las leyó Astra |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | siempre `require`: rechaza una llamada que llegue sin el token del plugin. Los SDK lo hacen por ti |

Un plugin de Python recibe además `PYTHONUNBUFFERED=1` y `PYTHONIOENCODING=utf-8`.

## Guarda fuera de la carpeta del plugin lo que deba conservarse

**Una actualización sustituye la carpeta del plugin**, y al quitar el plugin se
borra. Astra solo conserva los ajustes del plugin: un inicio de sesión, un historial
o una base de datos guardados ahí desaparecen con la siguiente actualización. Lo
mismo pasa con un archivo escrito con una ruta relativa, porque el plugin se ejecuta
en esa carpeta.

Guarda esos datos en una carpeta propia entre los datos del usuario:

<!-- doctest: python-plugin -->
```python
import os
import sys
from pathlib import Path


def data_dir(plugin_id: str) -> Path:
    if sys.platform == "win32":
        base = Path(os.environ["APPDATA"])
    elif sys.platform == "darwin":
        base = Path.home() / "Library" / "Application Support"
    else:
        base = Path.home() / ".local" / "share"
    folder = base / plugin_id
    folder.mkdir(parents=True, exist_ok=True)
    return folder
```

`XDG_DATA_HOME` no se transmite, así que en Linux construye la ruta a partir de
`HOME`.

## Qué se pasa del usuario

**En todas partes:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux y macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

Todo lo demás se descarta. Por eso `ASTRA_PLUGIN_LOG_LEVEL`, que lee el SDK de Rust,
solo sirve cuando inicias el plugin tú mismo; un plugin iniciado por Astra atiende a
`RUST_LOG`. Los ajustes y los secretos van en los
[ajustes del plugin](config-fields.md), no en el entorno.
