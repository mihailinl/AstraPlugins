> Переклад. Джерело істини — [docs/en](../../en/reference/cli.md); за розбіжності відповідає англійська версія. Англійська сторінка згенерована `tools/docgen/cli.py`; ця перекладна копія не генерується автоматично і може відстати при зміні джерела.

# Довідник CLI

`astra-plugin 0.5.0`. Кожен прапорець нижче прочитаний з бінарника, тож ця
сторінка не може описувати опцію, якої не існує. Джерело —
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs).

Astra Plugin Development CLI

## Всюди

| Опція | Опис |
|---|---|
| `--json` | Print one JSON document instead of human output. Progress lines are suppressed so the output is safe to pipe |
| `-h, --help` | Print help |
| `-V, --version` | Print version |

## Команди

| Команда | Псевдоніми | Що робить |
|---|---|---|
| [`new`](#astra-plugin-new) | `create` | Create a new plugin project from a template |
| [`dev`](#astra-plugin-dev) | — | Start a plugin in dev mode (sideload into the running Astra + hot-reload) |
| [`build`](#astra-plugin-build) | — | Build a plugin into a distributable .astraplugin bundle |
| [`sign`](#astra-plugin-sign) | — | Append the retiring in-ZIP SIGNATURE/PUBKEY pair to a built bundle |
| [`verify`](#astra-plugin-verify) | — | Verify a built .astraplugin bundle and print its digests |
| [`test`](#astra-plugin-test) | — | Run the conformance suite against a real plugin process |
| [`doctor`](#astra-plugin-doctor) | — | Answer, in one command, every question asked when a plugin will not start: toolchains, the daemon, the manifest, the entry point, permissions, the platform block, the release workflow |
| [`logs`](#astra-plugin-logs) | — | Read a plugin's output from the daemon that spawned it |
| [`check`](#astra-plugin-check) | `validate` | Check a plugin manifest, config schema and release workflow |
| [`init-ci`](#astra-plugin-init-ci) | — | Write .github/workflows/release.yml: a short workflow you own that builds and releases on a tag. --reusable writes a pinned caller of the Astra reusable workflow instead |
| [`version`](#astra-plugin-version) | — | Set the version in plugin.toml and every other manifest at once |
| [`publish`](#astra-plugin-publish) | — | Випустити цю версію й подати її: перевірка, тег, очікування, подання |
| [`keygen`](#astra-plugin-keygen) | — | Generate the OPTIONAL Ed25519 keypair `astra-plugin sign` uses |

### Команди `astra-plugin login` не існує

**`login`** тут **немає**. Потрапляння плагіна до каталогу йде через
браузер, у якому автор уже увійшов до облікового запису, — реєстр читає
засвідчені бандли з релізу GitHub і верифікує кожен з нуля, тож заявка
несе репозиторій і тег, і нічого більше. Це означає: нічого
інтегрувати з keyring'ом, немає файлу
облікових даних, який можна злити, і немає токена в історії оболонки.
`login` тут був би сховищем облікових даних, побудованим заради того, про
що ніхто не просить.

**Змінено 2026-09-24, CLI 0.4.0 (контракт ROLL-47, рядок C3).** Раніше
цей абзац додавав «не треба створювати другий акаунт», і з цього релізу це
неправда. Репозиторій тепер прив'язується до акаунта Minice з
`publish:plugin` (з контракту 4.0.0, 2026-10-10): автор випускає токен
прив'язки в панелі, увійшовши в цей акаунт, а
`init-ci --binding <token>` записує його у файл власника. Решта в силі, і
тримає це C26: у цього CLI і далі немає `login`, він не зберігає облікових
даних і не звертається до жодного сервісу — токен це публічний текст у файлі,
а панель це сторінка, яку `publish` відкриває в браузері самого автора.

**Доповнено 2026-12-01, ключ агента (контракт 6.46.0, ID-78).** З цієї версії останнє речення правдиве з одним винятком, і лише коли користувач просить про це прапорцем `--agent-key`, а ключ лежить в `ASTRA_AGENT_KEY` або надходить на stdin. Тоді, і лише тоді, CLI звертається до двох сервісів: до minice-id, щоб обміняти ключ на токен доступу не довше п'яти хвилин, і до сервісу плагінів, щоб зробити одне з двох, що вміє ключ, — випустити прив'язку (`init-ci --agent-key`) або надіслати реліз (`publish --agent-key`). Він і далі нічого не зберігає: ні файлу ключа, ні кешу токенів, ні логіну. Обидва виклики й поводження з ключем — у `src/agent_key.rs`, і C26 тепер тримає HTTP-клієнт у цьому одному файлі. Без ключа все сказане вище й далі правдиве.

## astra-plugin new

Також пишеться як `astra-plugin create`.

Create a new plugin project from a template

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `<NAME>` | Plugin name (lowercase, hyphens allowed) |

**Опції**

| Опція | Опис |
|---|---|
| `-l, --lang <LANG>` | Programming language (default `rust`) |
| `-t, --template <TEMPLATE>` | What kind of plugin this is. Picks the capabilities and the example code; `--capabilities` overrides the capability set it implies (default `tool`; one of `tool`, `tts`, `stt`, `stt-streaming`, `ai-provider`, `ui`, `desktop-widget`, `native-widget`, `action-trigger`, `client`, `blank`) |
| `--ui <UI>` | Frontend незалежно від мови backend (типово `vanilla`; `vanilla`, `react`) |
| `-c, --capabilities <CAPABILITIES>` | Capabilities (comma-separated: tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access). Overrides whatever --template implies |
| `-o, --output <OUTPUT>` | Output directory (default: ./<name>) |

## astra-plugin dev

Start a plugin in dev mode (sideload into the running Astra + hot-reload)

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address. Defaults to the port the running daemon wrote to <config>/daemon.port, else 127.0.0.1:32000 |
| `--standalone` | Spawn the plugin process directly instead of asking the daemon to. The plugin cannot register with Astra this way — see the note it prints |

## astra-plugin build

Build a plugin into a distributable .astraplugin bundle

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `-o, --output <OUTPUT>` | Output file path. Defaults to <id>-<version>-<target>.astraplugin, which is the name a published bundle must have — the target segment is the registry's platform key |
| `--target <TARGET>` | Platform this bundle is for: linux-x64, windows-x64, macos-arm64, or noarch. Defaults to the host for native plugins and noarch for TypeScript/Python |
| `--reproducible` | Assert deterministic packing: sorted entries, mtime 1980-01-01, fixed compression level. Two builds from the same inputs produce the same sha256 |
| `--all-targets` | Build every bundle this plugin needs to be installable everywhere Astra runs. One file for TypeScript and Python (noarch); one per platform for Rust, each from its own `cargo build --target` |

**Приховано: `--no-sign`.** Приймається, і відсутнє в `--help`
(`#[arg(hide = true)]`). Застарілий no-op: `build` ніколи не підписує.
Збережено, тому що закріплений workflow релізу його передає, а видалення
прапорця зламало б кожен уже опублікований workflow автора. Видаляється
разом з парою формату, що йде на спокій.

## astra-plugin sign

Append the retiring in-ZIP SIGNATURE/PUBKEY pair to a built bundle.

An optional second factor, not a trust signal: Astra checks the in-ZIP pair against a pinned Astra publisher key, so a bundle signed with your own key is untrusted exactly as an unsigned one is. What makes Astra install a plugin is the registry record countersigning sha256(whole file). Both this command and the format entries it writes are removed in a future release.

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `<FILE>` | The .astraplugin to sign, in place |

**Опції**

| Опція | Опис |
|---|---|
| `--key <KEY>` | Read the Ed25519 seed from this path instead of ~/.astra/plugin-keys/private.key. A path, never the key itself |

## astra-plugin verify

Verify a built .astraplugin bundle and print its digests

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `<FILE>` | Path to the .astraplugin file |

## astra-plugin test

Run the conformance suite against a real plugin process.

Starts the plugin the way the daemon starts it, against a mock daemon serving PluginHostService, and calls every inbound hook that the manifest's capabilities imply. A hook `spec/hooks.yaml` marks `required` may not answer UNIMPLEMENTED; an `optional` one may, because UNIMPLEMENTED is the protocol's way of saying "this hook is absent".

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--no-build` | Use whatever is already built instead of building first |
| `--report <REPORT>` | Write the machine-readable conformance report here |

## astra-plugin doctor

Answer, in one command, every question asked when a plugin will not start: toolchains, the daemon, the manifest, the entry point, permissions, the platform block, the release workflow

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory). Project checks are skipped when it holds no plugin.toml (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address to probe |

## astra-plugin logs

Read a plugin's output from the daemon that spawned it

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PLUGIN_ID]` | Plugin id. Default: the plugin.id of the manifest in --path |

**Опції**

| Опція | Опис |
|---|---|
| `--path <PATH>` | Where to look for a plugin.toml when no id is given (default `.`) |
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address |
| `-n, --lines <LINES>` | How many lines of tail to ask for (default `200`) |
| `-f, --follow` | Keep polling until Ctrl+C |

## astra-plugin check

Також пишеться як `astra-plugin validate`.

Check a plugin manifest, config schema and release workflow

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--strict` | Treat warnings as errors |
| `--fix` | Apply the fixes that can be applied mechanically, then re-check. Only rewrites what it can prove; everything else is still reported |
| `--resolve-pin` | Ask GitHub whether the release workflow pin is current. Off by default: `astra-plugin dev` runs `check --strict` on every start, and the release workflow tells the check what it is running from through ASTRA_PLUGIN_WORKFLOW_SHA, so neither needs the network |
| `--tag <TAG>` | Read the binding line from this tag's commit instead of the working tree, as the registry will: `<tag>^{commit}` of the repository root, whatever `plugin-dir` says. Local git only |

## astra-plugin init-ci

Write .github/workflows/release.yml: a short workflow you own that builds and releases on a tag. --reusable writes a pinned caller of the Astra reusable workflow instead

```
Usage: astra-plugin init-ci [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--ref <WORKFLOW_REF>` | Implies --reusable: a 40-hex commit to pin (used verbatim, no network), or a ref name to resolve. Default: the released workflow tag, else the default branch head |
| `--linux-packages <LINUX_PACKAGES>` | Set the extra apt packages the Linux build needs, e.g. "libasound2-dev pkg-config". With --reusable, omitted, an existing file's value is kept |
| `--offline` | Implies --reusable: never touch the network, keep the pin already in the file |
| `--reusable` | Write the caller of the Astra reusable workflow, pinned to a commit of it, instead of a workflow you own. Re-run it to upgrade the pin; it keeps your inputs. A file that already calls the reusable workflow stays that way on a re-run without this flag |
| `--binding <TOKEN>` | Write `astra-binding: <TOKEN>` as the first line of the repository root's `.well-known/astra-plugin-owner`, removing every earlier binding line in any case, and do nothing else. TOKEN is the one the panel minted. No network |
| `--agent-key` | Mint the binding token with an agent key, for the `origin` repository, and write its line as `--binding` would. Takes no value: the key comes from ASTRA_AGENT_KEY, else one line of stdin. Calls minice-id and the plugins service (ASTRA_ID_URL, ASTRA_PLUGINS_URL override them) |

## astra-plugin version

Set the version in plugin.toml and every other manifest at once

```
Usage: astra-plugin version [OPTIONS] <VERSION> [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `<VERSION>` | The new version, strict semver and without a leading 'v' |
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--allow-downgrade` | Allow a version that sorts below the current one. Astra refuses to install a downgrade, so such a release is uninstallable |

## astra-plugin publish

Випустити цю версію й подати її: перевірка, тег, очікування, подання.

Виконує локальні перевірки, ставить тег на HEAD і надсилає лише цей тег, якщо його немає в origin (спершу запитує), чекає на GitHub Release від вашого workflow і тоді відкриває сторінку подання в панелі. Нічого не комітить, не надсилає гілок і ніколи не переносить тег; щоб продовжити, запустіть команду знову. Бандли не завантажуються: реєстр читає їх із вашого GitHub Release і перевіряє кожен. Подаєте ви в панелі, увійшовши в обліковий запис Minice, до якого прив'язано репозиторій, — або, з ключем агента, CLI подає за вас і тримає ключ лише на час запуску.

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**Аргументи**

| Аргумент | Опис |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опції**

| Опція | Опис |
|---|---|
| `--dry-run` | Run every check the registry runs that can be run locally, name the ones only the registry can run, and stop |
| `--notify` | No longer needed, and removed in the next minor release: the registry detects a new tag by itself. Prints that, then opens the same submission page |
| `--repo <REPO>` | Source repository as `owner/name`. Default: the `origin` remote |
| `--tag <TAG>` | Release tag. Default: the plugin's tag prefix plus its version |
| `--print-url` | Лише надрукувати URL сторінки подання: без перевірок, тегу, надсилання, очікування та браузера |
| `--yes` | Ставити тег і надсилати без запитання. Потрібно там, де немає термінала |
| `--no-wait` | Не чекати на GitHub Release, одразу перейти до подання |
| `--timeout <MINUTES>` | Скільки хвилин чекати на GitHub Release (типово `30`) |
| `--agent-key` | Submit the release with an agent key instead of opening the panel. Takes no value: the key comes from ASTRA_AGENT_KEY, else one line of stdin; the variable alone never submits. Calls minice-id and the plugins service (ASTRA_ID_URL, ASTRA_PLUGINS_URL override them). --dry-run still wins: no network |

## astra-plugin keygen

Generate the OPTIONAL Ed25519 keypair `astra-plugin sign` uses.

You do not need one to publish: `build` does not read it, and Astra's trust comes from the registry record over sha256(whole file), not from any key you hold.

```
Usage: astra-plugin keygen [OPTIONS]
```

**Опції**

| Опція | Опис |
|---|---|
| `--force` | Overwrite existing keypair |
