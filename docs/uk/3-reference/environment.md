# Що Astra повідомляє процесу плагіна

> Переклад. Джерело істини — [docs/en](../../en/3-reference/environment.md); за розбіжності відповідає англійська версія.

Astra запускає плагін із чистим оточенням: передає короткий список змінних
користувача й додає кілька своїх. Змінної, якої немає в жодному зі списків, у
плагіна не буде, хоч би що задав користувач.

## Де працює плагін

Починаючи з Astra 0.2.9 плагін може дізнатися, яка Astra його запустила.

| Змінна | Значення |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` або `steam`: звідки ця Astra |
| `ASTRA_EDITION` | `intl` (minice.ai) або `ru` (knice.tech) |

**Приберіть пропозицію купити там, де `ASTRA_DISTRIBUTION` дорівнює `steam`,** і
посилання на сторінку, де це продається. Решту плагіна можна не змінювати.

Немає змінної — отже, Astra старіша. Незнайоме значення — місце, до якого ви не
готувалися: плагін усе одно має запуститися.

<!-- doctest: python-plugin -->
```python
import os

# Пропонуємо підписку лише там, де її можна продавати.
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

## Що ще задає Astra

| Змінна | Значення |
|---|---|
| `ASTRA_PLUGIN_DIR` | папка, у яку встановлено плагін; вона ж робоча папка процесу |
| `ASTRA_PLUGIN_CAPABILITIES` | можливості з `plugin.toml`, як їх прочитала Astra |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | завжди `require`: відхиляйте виклик без токена плагіна. SDK роблять це за вас |

Плагін на Python отримує також `PYTHONUNBUFFERED=1` і `PYTHONIOENCODING=utf-8`.

## Що передається від користувача

**Усюди:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux і macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

Усе інше відкидається. Тому `ASTRA_PLUGIN_LOG_LEVEL`, яку читає Rust SDK, корисна,
лише коли ви запускаєте плагін самі; плагін, запущений з Astra, слухає `RUST_LOG`.
Налаштуванням і секретам місце в [налаштуваннях плагіна](config-fields.md), а не в
оточенні.
