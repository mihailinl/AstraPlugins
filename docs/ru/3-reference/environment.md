# Что Astra сообщает процессу плагина

> Перевод. Источник истины — [docs/en](../../en/3-reference/environment.md); при расхождении верна английская версия.

Astra запускает плагин с чистым окружением: передаёт короткий список переменных
пользователя и добавляет несколько своих. Переменной, которой нет ни в одном из
списков, у плагина не будет, что бы ни задал пользователь.

## Где работает плагин

Начиная с Astra 0.2.9 плагин может узнать, какая Astra его запустила.

| Переменная | Значения |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` или `steam`: откуда эта Astra |
| `ASTRA_EDITION` | `intl` (minice.ai) или `ru` (knice.tech) |

**Уберите предложение купить там, где `ASTRA_DISTRIBUTION` равна `steam`,** и ссылку
на страницу, где это продаётся. Остальное в плагине можно не менять.

Нет переменной — значит, Astra старее. Незнакомое значение — место, к которому вы
не готовились: плагин всё равно должен запуститься.

<!-- doctest: python-plugin -->
```python
import os

# Предлагаем подписку только там, где её можно продавать.
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

<!-- doctest: ts-plugin -->
```ts
// Предлагаем подписку только там, где её можно продавать.
export const maySell = (process.env.ASTRA_DISTRIBUTION ?? "website") !== "steam";
```

## Что ещё задаёт Astra

| Переменная | Значение |
|---|---|
| `ASTRA_PLUGIN_DIR` | папка, в которую установлен плагин; она же рабочая папка процесса |
| `ASTRA_PLUGIN_CAPABILITIES` | возможности из `plugin.toml`, как их прочитала Astra |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | всегда `require`: отклоняйте вызов без токена плагина. SDK делают это за вас |

Плагин на Python получает также `PYTHONUNBUFFERED=1` и `PYTHONIOENCODING=utf-8`.

## Что должно пережить обновление, храните вне папки плагина

**Обновление заменяет папку плагина**, а удаление плагина стирает её. Astra
переносит только настройки плагина: сохранённые там вход в аккаунт, история или база
данных после следующего обновления пропадут. То же случится с файлом, записанным по
относительному пути, потому что плагин работает в этой папке.

Храните такие данные в своей папке среди данных пользователя:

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

`XDG_DATA_HOME` не передаётся, поэтому в Linux стройте путь от `HOME`.

## Что передаётся от пользователя

**Везде:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux и macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

Всё остальное отбрасывается. Поэтому `ASTRA_PLUGIN_LOG_LEVEL`, которую читает Rust
SDK, полезна, только когда вы запускаете плагин сами; плагин, запущенный из Astra,
слушает `RUST_LOG`. Настройкам и секретам место в
[настройках плагина](config-fields.md), а не в окружении.
