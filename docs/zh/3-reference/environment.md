> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/3-reference/environment.md)。如与英文版有出入，以英文版为准。

# Astra 告诉插件进程的信息

Astra 用干净的环境启动插件：只传递用户环境变量中的一小部分，再加上几个自己的变量。
不在这两份列表里的变量，无论用户怎么设置，插件都看不到。

## 插件在哪里运行

从 Astra 0.2.9 起，插件可以知道是哪个 Astra 启动了它。

| 变量 | 取值 |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` 或 `steam`：这个 Astra 的来源 |
| `ASTRA_EDITION` | `intl`（minice.ai）或 `ru`（knice.tech） |

**当 `ASTRA_DISTRIBUTION` 为 `steam` 时，请去掉购买提示，**以及指向销售页面的链接。
插件的其余部分可以保持不变。

没有这个变量，说明 Astra 版本较旧。遇到不认识的值，说明这是你还没有准备过的地方：
插件仍然应该能够启动。

<!-- doctest: python-plugin -->
```python
import os

# 只在允许销售的地方提供订阅。
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

<!-- doctest: ts-plugin -->
```ts
// 只在允许销售的地方提供订阅。
export const maySell = (process.env.ASTRA_DISTRIBUTION ?? "website") !== "steam";
```

## Astra 还会设置什么

| 变量 | 含义 |
|---|---|
| `ASTRA_PLUGIN_DIR` | 插件的安装文件夹，同时也是它的工作目录 |
| `ASTRA_PLUGIN_CAPABILITIES` | Astra 从 `plugin.toml` 读到的能力列表 |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | 始终为 `require`：拒绝没有携带插件令牌的调用。SDK 会替你完成 |

Python 插件还会得到 `PYTHONUNBUFFERED=1` 和 `PYTHONIOENCODING=utf-8`。

## 更新后仍需保留的数据，请放在插件文件夹之外

**更新会替换插件的文件夹**，删除插件时该文件夹也会被删除。Astra 只保留插件的设置：保存在那里的登录信息、历史记录或数据库会在下次更新后丢失。用相对路径写入的文件也是如此，因为插件就在该文件夹中运行。

请把这类数据放在用户数据目录下你自己的文件夹中：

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

`XDG_DATA_HOME` 不会传递给插件，因此在 Linux 上请从 `HOME` 拼出路径。

## 从用户环境传递的变量

**所有系统：** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows：** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux 和 macOS：** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

其他变量都会被丢弃。因此，Rust SDK 读取的 `ASTRA_PLUGIN_LOG_LEVEL` 只有在你自己启动
插件时才有用；由 Astra 启动的插件使用 `RUST_LOG`。设置和密钥应放在
[插件设置](config-fields.md)中，而不是环境变量里。
