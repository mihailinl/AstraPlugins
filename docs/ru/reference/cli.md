> Перевод. Источник истины — [docs/en](../../en/reference/cli.md); при расхождении верна английская версия. Английская страница сгенерирована `tools/docgen/cli.py`; эта переводная копия не генерируется автоматически и может отстать при изменении источника.

# Справочник CLI

`astra-plugin 0.5.0`. Каждый флаг ниже прочитан из бинарника, так что эта
страница не может описывать опцию, которой не существует. Источник —
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs).

Astra Plugin Development CLI

## Везде

| Опция | Описание |
|---|---|
| `--json` | Print one JSON document instead of human output. Progress lines are suppressed so the output is safe to pipe |
| `-h, --help` | Print help |
| `-V, --version` | Print version |

## Команды

| Команда | Псевдонимы | Что делает |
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
| [`publish`](#astra-plugin-publish) | — | Выпустить эту версию и подать её: проверка, тег, ожидание, подача |
| [`keygen`](#astra-plugin-keygen) | — | Generate the OPTIONAL Ed25519 keypair `astra-plugin sign` uses |

### Команды `astra-plugin login` не существует

**`login`** здесь **нет**. Попадание плагина в каталог идёт через браузер,
в котором автор уже вошёл в аккаунт, — реестр читает удостоверенные бандлы
с релиза GitHub и верифицирует каждый с нуля, так что заявка несёт
репозиторий и тег, и ничего больше. Это значит: нечего
интегрировать с keyring'ом, нет файла учётных данных,
который можно слить, и нет токена в истории оболочки. `login` здесь был бы
хранилищем учётных данных, построенным ради того, о чём никто не просит.

**Изменено 2026-09-24, CLI 0.4.0 (контракт ROLL-47, строка C3).** Раньше
этот абзац добавлял «не нужно создавать второй аккаунт», и с этого релиза это
неправда. Репозиторий теперь привязывается к аккаунту Minice с
`publish:plugin` (с контракта 4.0.0, 2026-10-10): автор выпускает токен
привязки в панели, войдя в этот аккаунт, а
`init-ci --binding <token>` записывает его в файл владельца. Остальное в силе,
и держит это C26: у этого CLI по-прежнему нет `login`, он не хранит учётных
данных и не обращается ни к какому сервису — токен это публичный текст в файле,
а панель это страница, которую `publish` открывает в браузере самого автора.

**Дополнено 2026-12-01, ключ агента (контракт 6.46.0, ID-78).** С этой версии последнее предложение верно с одним исключением, и только когда пользователь просит об этом флагом `--agent-key`, а ключ лежит в `ASTRA_AGENT_KEY` или приходит на stdin. Тогда, и только тогда, CLI обращается к двум сервисам: к minice-id, чтобы обменять ключ на токен доступа не дольше пяти минут, и к сервису плагинов, чтобы сделать одно из двух, что умеет ключ, — выпустить привязку (`init-ci --agent-key`) или отправить релиз (`publish --agent-key`). Он по-прежнему ничего не хранит: ни файла ключа, ни кэша токенов, ни логина. Оба вызова и обращение с ключом — в `src/agent_key.rs`, и C26 теперь держит HTTP-клиент в этом одном файле. Без ключа всё сказанное выше по-прежнему верно.

## astra-plugin new

Также пишется как `astra-plugin create`.

Create a new plugin project from a template

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `<NAME>` | Plugin name (lowercase, hyphens allowed) |

**Опции**

| Опция | Описание |
|---|---|
| `-l, --lang <LANG>` | Programming language (default `rust`) |
| `-t, --template <TEMPLATE>` | What kind of plugin this is. Picks the capabilities and the example code; `--capabilities` overrides the capability set it implies (default `tool`; one of `tool`, `tts`, `stt`, `stt-streaming`, `ai-provider`, `ui`, `desktop-widget`, `native-widget`, `action-trigger`, `client`, `blank`) |
| `--ui <UI>` | Frontend независимо от языка backend (по умолчанию `vanilla`; `vanilla`, `react`) |
| `-c, --capabilities <CAPABILITIES>` | Capabilities (comma-separated: tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access). Overrides whatever --template implies |
| `-o, --output <OUTPUT>` | Output directory (default: ./<name>) |

## astra-plugin dev

Start a plugin in dev mode (sideload into the running Astra + hot-reload)

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address. Defaults to the port the running daemon wrote to <config>/daemon.port, else 127.0.0.1:32000 |
| `--standalone` | Spawn the plugin process directly instead of asking the daemon to. The plugin cannot register with Astra this way — see the note it prints |

## astra-plugin build

Build a plugin into a distributable .astraplugin bundle

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `-o, --output <OUTPUT>` | Output file path. Defaults to <id>-<version>-<target>.astraplugin, which is the name a published bundle must have — the target segment is the registry's platform key |
| `--target <TARGET>` | Platform this bundle is for: linux-x64, windows-x64, macos-arm64, or noarch. Defaults to the host for native plugins and noarch for TypeScript/Python |
| `--reproducible` | Assert deterministic packing: sorted entries, mtime 1980-01-01, fixed compression level. Two builds from the same inputs produce the same sha256 |
| `--all-targets` | Build every bundle this plugin needs to be installable everywhere Astra runs. One file for TypeScript and Python (noarch); one per platform for Rust, each from its own `cargo build --target` |

**Скрыто: `--no-sign`.** Принимается, и отсутствует в `--help`
(`#[arg(hide = true)]`). Устаревший no-op: `build` никогда не подписывает.
Сохранён, потому что закреплённый workflow релиза его передаёт, а
удаление флага сломало бы каждый уже опубликованный workflow автора.
Удаляется вместе с уходящей на покой парой формата.

## astra-plugin sign

Append the retiring in-ZIP SIGNATURE/PUBKEY pair to a built bundle.

An optional second factor, not a trust signal: Astra checks the in-ZIP pair against a pinned Astra publisher key, so a bundle signed with your own key is untrusted exactly as an unsigned one is. What makes Astra install a plugin is the registry record countersigning sha256(whole file). Both this command and the format entries it writes are removed in a future release.

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `<FILE>` | The .astraplugin to sign, in place |

**Опции**

| Опция | Описание |
|---|---|
| `--key <KEY>` | Read the Ed25519 seed from this path instead of ~/.astra/plugin-keys/private.key. A path, never the key itself |

## astra-plugin verify

Verify a built .astraplugin bundle and print its digests

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `<FILE>` | Path to the .astraplugin file |

## astra-plugin test

Run the conformance suite against a real plugin process.

Starts the plugin the way the daemon starts it, against a mock daemon serving PluginHostService, and calls every inbound hook that the manifest's capabilities imply. A hook `spec/hooks.yaml` marks `required` may not answer UNIMPLEMENTED; an `optional` one may, because UNIMPLEMENTED is the protocol's way of saying "this hook is absent".

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `--no-build` | Use whatever is already built instead of building first |
| `--report <REPORT>` | Write the machine-readable conformance report here |

## astra-plugin doctor

Answer, in one command, every question asked when a plugin will not start: toolchains, the daemon, the manifest, the entry point, permissions, the platform block, the release workflow

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory). Project checks are skipped when it holds no plugin.toml (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address to probe |

## astra-plugin logs

Read a plugin's output from the daemon that spawned it

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PLUGIN_ID]` | Plugin id. Default: the plugin.id of the manifest in --path |

**Опции**

| Опция | Описание |
|---|---|
| `--path <PATH>` | Where to look for a plugin.toml when no id is given (default `.`) |
| `--daemon-addr <DAEMON_ADDR>` | Daemon gRPC address |
| `-n, --lines <LINES>` | How many lines of tail to ask for (default `200`) |
| `-f, --follow` | Keep polling until Ctrl+C |

## astra-plugin check

Также пишется как `astra-plugin validate`.

Check a plugin manifest, config schema and release workflow

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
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

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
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

**Аргументы**

| Аргумент | Описание |
|---|---|
| `<VERSION>` | The new version, strict semver and without a leading 'v' |
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `--allow-downgrade` | Allow a version that sorts below the current one. Astra refuses to install a downgrade, so such a release is uninstallable |

## astra-plugin publish

Выпустить эту версию и подать её: проверка, тег, ожидание, подача.

Выполняет локальные проверки, ставит тег на HEAD и отправляет только этот тег, если его нет в origin (сначала спрашивает), ждёт GitHub Release от вашего workflow и затем открывает страницу подачи в панели. Ничего не коммитит, не отправляет веток и никогда не переносит тег; чтобы продолжить, запустите команду снова. Бандлы не загружаются: реестр читает их из вашего GitHub Release и проверяет каждый. Подаёте вы в панели, войдя в учётную запись Minice, к которой привязан репозиторий, — или, с ключом агента, CLI подаёт за вас и держит ключ только на время запуска.

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**Аргументы**

| Аргумент | Описание |
|---|---|
| `[PATH]` | Path to plugin directory (default: current directory) (default `.`) |

**Опции**

| Опция | Описание |
|---|---|
| `--dry-run` | Run every check the registry runs that can be run locally, name the ones only the registry can run, and stop |
| `--notify` | No longer needed, and removed in the next minor release: the registry detects a new tag by itself. Prints that, then opens the same submission page |
| `--repo <REPO>` | Source repository as `owner/name`. Default: the `origin` remote |
| `--tag <TAG>` | Release tag. Default: the plugin's tag prefix plus its version |
| `--print-url` | Только напечатать URL страницы подачи: без проверок, тега, отправки, ожидания и браузера |
| `--yes` | Ставить тег и отправлять без вопроса. Нужно там, где нет терминала |
| `--no-wait` | Не ждать GitHub Release, сразу перейти к подаче |
| `--timeout <MINUTES>` | Сколько минут ждать GitHub Release (по умолчанию `30`) |
| `--agent-key` | Submit the release with an agent key instead of opening the panel. Takes no value: the key comes from ASTRA_AGENT_KEY, else one line of stdin; the variable alone never submits. Calls minice-id and the plugins service (ASTRA_ID_URL, ASTRA_PLUGINS_URL override them). --dry-run still wins: no network |

## astra-plugin keygen

Generate the OPTIONAL Ed25519 keypair `astra-plugin sign` uses.

You do not need one to publish: `build` does not read it, and Astra's trust comes from the registry record over sha256(whole file), not from any key you hold.

```
Usage: astra-plugin keygen [OPTIONS]
```

**Опции**

| Опция | Описание |
|---|---|
| `--force` | Overwrite existing keypair |
