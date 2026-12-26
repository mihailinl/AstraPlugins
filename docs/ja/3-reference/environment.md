> **これは翻訳です。** 正式な情報源は [docs/en](../../en/3-reference/environment.md) です。内容に食い違いがある場合は英語版が優先されます。

# Astra がプラグインのプロセスに伝えること

Astra はプラグインをきれいな環境で起動します。ユーザーの環境変数のうち短いリストに
あるものだけを渡し、Astra 自身の変数をいくつか加えます。どちらのリストにもない変数は、
ユーザーが何を設定していてもプラグインからは見えません。

## プラグインが動いている場所

Astra 0.2.9 以降、プラグインはどの Astra に起動されたかを知ることができます。

| 変数 | 値 |
|---|---|
| `ASTRA_DISTRIBUTION` | `website` または `steam`: この Astra の入手元 |
| `ASTRA_EDITION` | `intl` (minice.ai) または `ru` (knice.tech) |

**`ASTRA_DISTRIBUTION` が `steam` のときは、購入の案内を出さないでください。** それを
販売するページへのリンクも同じです。プラグインのほかの部分はそのままでかまいません。

変数がなければ、より古い Astra です。知らない値は、まだ準備していない場所を意味します。
その場合もプラグインは起動できるようにしてください。

<!-- doctest: python-plugin -->
```python
import os

# 販売してよい場所でだけサブスクリプションを案内する。
may_sell = os.environ.get("ASTRA_DISTRIBUTION", "website") != "steam"
```

<!-- doctest: ts-plugin -->
```ts
// 販売してよい場所でだけサブスクリプションを案内する。
export const maySell = (process.env.ASTRA_DISTRIBUTION ?? "website") !== "steam";
```

## Astra がほかに設定するもの

| 変数 | 意味 |
|---|---|
| `ASTRA_PLUGIN_DIR` | プラグインがインストールされているフォルダー。作業ディレクトリでもあります |
| `ASTRA_PLUGIN_CAPABILITIES` | Astra が読み取った `plugin.toml` のケイパビリティ |
| `ASTRA_PLUGIN_CAPABILITY_AUTH` | 常に `require`: プラグインのトークンがない呼び出しは拒否します。SDK が代わりに行います |

Python のプラグインには `PYTHONUNBUFFERED=1` と `PYTHONIOENCODING=utf-8` も渡されます。

## 更新後も残すデータはプラグインのフォルダーの外に置く

**更新するとプラグインのフォルダーは置き換えられ**、プラグインを削除するとフォルダーも消えます。Astra が引き継ぐのはプラグインの設定だけです。そこに保存したログイン情報、履歴、データベースは、次の更新で失われます。プラグインはそのフォルダーで動作するため、相対パスで書いたファイルも同じです。

こうしたデータは、ユーザーデータの中の専用フォルダーに保存してください。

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

`XDG_DATA_HOME` は渡されません。Linux では `HOME` からパスを組み立ててください。

## ユーザーから渡されるもの

**すべての OS:** `PATH`, `HOME`, `TEMP`, `TMP`, `TMPDIR`, `RUST_LOG`

**Windows:** `USERPROFILE`, `SystemRoot`, `COMSPEC`, `PATHEXT`, `SYSTEMDRIVE`, `APPDATA`,
`LOCALAPPDATA`, `PROGRAMFILES`, `WINDIR`

**Linux と macOS:** `LD_LIBRARY_PATH`, `LANG`, `LC_ALL`, `LC_CTYPE`, `XDG_RUNTIME_DIR`,
`USER`, `LOGNAME`, `SHELL`, `DISPLAY`, `WAYLAND_DISPLAY`,
`DBUS_SESSION_BUS_ADDRESS`, `SSL_CERT_FILE`, `SSL_CERT_DIR`

それ以外は捨てられます。そのため、Rust SDK が読む `ASTRA_PLUGIN_LOG_LEVEL` が役立つのは、
プラグインを自分で起動するときだけです。Astra が起動したプラグインは `RUST_LOG` に従い
ます。設定や秘密の値は環境ではなく、[プラグインの設定](config-fields.md)に置いてください。
