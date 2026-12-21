> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/reference/cli.md)。如与英文版有出入，以英文版为准。英文页面由 `tools/docgen/cli.py` 生成；这份译文不是生成产物，而是手工维护的快照，英文版重新生成后需要手工重新翻译。

# CLI 参考手册

`astra-plugin 0.5.0`。下面的每一个标志都是从这个二进制文件本身读取
出来的，所以本页不可能描述一个不存在的选项。来源是
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs)。

Astra Plugin Development CLI

## 全局通用

| 选项 | 说明 |
|---|---|
| `--json` | 打印一份 JSON 文档，而不是面向人的输出。进度提示行会被抑制，所以输出可以安全地进行管道传输 |
| `-h, --help` | 打印帮助信息 |
| `-V, --version` | 打印版本信息 |

## 命令

| 命令 | 别名 | 它做什么 |
|---|---|---|
| [`new`](#astra-plugin-new) | `create` | 从模板创建一个新的插件项目 |
| [`dev`](#astra-plugin-dev) | — | 以开发模式启动一个插件（侧载进正在运行的 Astra + 热重载） |
| [`build`](#astra-plugin-build) | — | 把插件构建成一个可分发的 .astraplugin 包 |
| [`sign`](#astra-plugin-sign) | — | 给已构建的包附加上正在被淘汰的 ZIP 内 SIGNATURE/PUBKEY 对 |
| [`verify`](#astra-plugin-verify) | — | 验证一个已构建的 .astraplugin 包，并打印它的摘要值 |
| [`test`](#astra-plugin-test) | — | 针对一个真实的插件进程运行一致性测试套件 |
| [`doctor`](#astra-plugin-doctor) | — | 用一条命令回答插件无法启动时会被问到的每一个问题：工具链、守护进程、清单文件、入口点、权限、平台限制段、发布工作流 |
| [`logs`](#astra-plugin-logs) | — | 从 spawn 出这个插件的守护进程那里读取它的输出 |
| [`check`](#astra-plugin-check) | `validate` | 检查插件清单文件、配置 schema 和发布工作流 |
| [`init-ci`](#astra-plugin-init-ci) | — | 写出一个固定到 Astra 可复用工作流某个 commit 的 .github/workflows/release.yml。重新运行以升级固定值；它会保留你的输入 |
| [`version`](#astra-plugin-version) | — | 一次性设置 plugin.toml 和其他所有清单文件中的版本号 |
| [`publish`](#astra-plugin-publish) | — | 发布此版本并提交：检查、打标签、等待、提交 |
| [`keygen`](#astra-plugin-keygen) | — | 生成 `astra-plugin sign` 所使用的、可选的 Ed25519 密钥对 |

### 没有 `astra-plugin login` 这个命令

**没有 `login` 命令。** 让一个插件上架，走的是作者已经登录的浏览器 ——
注册表从一个 GitHub Release 上读取已获证明的包，并对每一个都从头进行
验证，所以一次提交只携带一个仓库和一个标签，别的什么都不带。这意味着：
没有需要对接的密钥环(keyring)，没有会泄露的
凭证文件，shell 历史里也不会留下 token。在这里做一个 `login`，只会
构建出一个用来存放没有任何东西需要它的凭证存储。

**2026-09-24 修订，CLI 0.4.0（契约 ROLL-47 第 C3 行）。** 这一段以前还说
"不需要创建第二个账号"，从这个版本起这不再成立。仓库现在要绑定到一个持有
`publish:plugin`（自契约 4.0.0，2026-10-10 起）的 Minice 账户：作者在面板
里、以该账户登录后铸造一个绑定令牌，
再由 `init-ci --binding <token>` 把它写进所有者文件。其余说法依然成立，由 C26
保证：这个 CLI 仍然没有 `login`，不保存任何凭证，也不调用任何服务 —— 令牌是
文件里的公开文本，面板是 `publish` 在作者自己的浏览器里打开的一个页面。

**2026-12-01 修订，代理密钥(合约 6.46.0，ID-78)。** 从这个版本起，最后一句有一个例外，而且只在用户用 `--agent-key` 要求、密钥放在 `ASTRA_AGENT_KEY` 或通过 stdin 传入时成立。这时，也只有这时，CLI 会调用两个服务：在 minice-id 用密钥换取最多五分钟有效的访问 token，再在插件服务做密钥能做的两件事之一 —— 签发绑定(`init-ci --agent-key`)或提交发布(`publish --agent-key`)。它仍然不保存任何东西：没有密钥文件，没有 token 缓存，没有登录。两次调用和密钥的处理都在 `src/agent_key.rs`，C26 现在把 HTTP 客户端限制在这一个文件里。没有密钥时，上面说的一切依然完全成立。

## astra-plugin new

也可以写作 `astra-plugin create`。

从模板创建一个新的插件项目

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**参数**

| 参数 | 说明 |
|---|---|
| `<NAME>` | 插件名字（小写，可包含连字符） |

**选项**

| 选项 | 说明 |
|---|---|
| `-l, --lang <LANG>` | 编程语言（默认 `rust`） |
| `-t, --template <TEMPLATE>` | 这是什么类型的插件。决定能力和示例代码；`--capabilities` 会覆盖它隐含的能力集合（默认 `tool`；可选 `tool`、`tts`、`stt`、`stt-streaming`、`ai-provider`、`ui`、`desktop-widget`、`native-widget`、`action-trigger`、`client`、`blank` 之一） |
| `--ui <UI>` | 独立于后端语言的前端（默认 `vanilla`；`vanilla`、`react`） |
| `-c, --capabilities <CAPABILITIES>` | 能力（逗号分隔：tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access）。会覆盖 --template 所隐含的内容 |
| `-o, --output <OUTPUT>` | 输出目录（默认：./<name>） |

## astra-plugin dev

以开发模式启动一个插件（侧载进正在运行的 Astra + 热重载）

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | 守护进程的 gRPC 地址。默认为正在运行的守护进程写入 <config>/daemon.port 的端口，否则为 127.0.0.1:32000 |
| `--standalone` | 直接 spawn 插件进程，而不是请求守护进程去做。用这种方式插件无法向 Astra 注册 —— 参见它打印出的说明 |

## astra-plugin build

把插件构建成一个可分发的 .astraplugin 包

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `-o, --output <OUTPUT>` | 输出文件路径。默认为 <id>-<version>-<target>.astraplugin，这正是一个已发布的包必须使用的名字 —— target 那一段是注册表的平台键 |
| `--target <TARGET>` | 这个包面向的平台：linux-x64、windows-x64、macos-arm64，或 noarch。对原生插件默认为宿主平台，对 TypeScript/Python 默认为 noarch |
| `--reproducible` | 断言打包过程是确定性的：条目排序、mtime 固定为 1980-01-01、压缩级别固定。用相同输入构建两次会产出相同的 sha256 |
| `--all-targets` | 构建出让这个插件在 Astra 运行的每个地方都能安装所需要的每一个包。TypeScript 和 Python 各一个文件（noarch）；Rust 每个平台一个文件，各自来自它自己的 `cargo build --target` |

**隐藏选项：`--no-sign`。** 会被接受，但不出现在 `--help` 中
（`#[arg(hide = true)]`）。一个已弃用的空操作(no-op)：`build` 从不
签名。之所以保留它，是因为那个被固定住的发布工作流会传入它，去掉这个
标志会破坏所有已经发布出去的作者工作流。它会和这个格式的旧组件一起
被移除。

## astra-plugin sign

给已构建的包附加上正在被淘汰的 ZIP 内 SIGNATURE/PUBKEY 对。

这是一个可选的第二重因子，不是信任信号：Astra 校验的是 ZIP 内的这对
密钥，比对的是一个固定的 Astra 发布者密钥，所以用你自己的密钥签过名
的包，其不受信任的程度和一个未签名的包完全一样。让 Astra 决定安装一个
插件的，是对 sha256(整个文件) 进行反签名的那条注册表记录。这个命令，
以及它写入的格式条目，都会在未来的某个版本中被移除。

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**参数**

| 参数 | 说明 |
|---|---|
| `<FILE>` | 要原地签名的那个 .astraplugin 文件 |

**选项**

| 选项 | 说明 |
|---|---|
| `--key <KEY>` | 从这个路径读取 Ed25519 种子，而不是 ~/.astra/plugin-keys/private.key。这里传入的是一个路径，绝不是密钥本身 |

## astra-plugin verify

验证一个已构建的 .astraplugin 包，并打印它的摘要值

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**参数**

| 参数 | 说明 |
|---|---|
| `<FILE>` | .astraplugin 文件的路径 |

## astra-plugin test

针对一个真实的插件进程运行一致性测试套件。

按照守护进程启动插件的方式来启动这个插件，针对一个提供
PluginHostService 的模拟守护进程，调用清单文件的能力所隐含的每一个
入站钩子。`spec/hooks.yaml` 中标记为 `required` 的钩子不能返回
UNIMPLEMENTED；`optional` 的钩子可以，因为 UNIMPLEMENTED 是协议中
用来表达"这个钩子不存在"的方式。

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--no-build` | 使用已经构建好的内容，而不是先构建一遍 |
| `--report <REPORT>` | 把机器可读的一致性报告写到这里 |

## astra-plugin doctor

用一条命令回答插件无法启动时会被问到的每一个问题：工具链、守护进程、清单文件、入口点、权限、平台限制段、发布工作流

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）。当目录中没有 plugin.toml 时，项目检查会被跳过（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | 要探测的守护进程 gRPC 地址 |

## astra-plugin logs

从 spawn 出这个插件的守护进程那里读取它的输出

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PLUGIN_ID]` | 插件 id。默认：--path 所在清单文件中的 plugin.id |

**选项**

| 选项 | 说明 |
|---|---|
| `--path <PATH>` | 当没有给出 id 时，去哪里寻找 plugin.toml（默认 `.`） |
| `--daemon-addr <DAEMON_ADDR>` | 守护进程的 gRPC 地址 |
| `-n, --lines <LINES>` | 请求多少行尾部日志（默认 `200`） |
| `-f, --follow` | 持续轮询，直到 Ctrl+C |

## astra-plugin check

也可以写作 `astra-plugin validate`。

检查插件清单文件、配置 schema 和发布工作流

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--strict` | 把警告当作错误处理 |
| `--fix` | 应用能够机械式修复的内容，然后重新检查。只重写它能证明正确的部分；其余的仍然会被报告出来 |
| `--resolve-pin` | 向 GitHub 询问发布工作流的固定值是否仍是最新的。默认关闭：`astra-plugin dev` 每次启动都会运行 `check --strict`，而发布工作流会通过 ASTRA_PLUGIN_WORKFLOW_SHA 告诉这次检查自己是从什么运行的，所以两者都不需要联网 |
| `--tag <TAG>` | 从这个标签的提交读取绑定行，而不是从工作区读取，与注册表的做法一致：读取仓库根目录的 `<tag>^{commit}`，不管 `plugin-dir` 写的是什么。只用本地 git |

## astra-plugin init-ci

写出一个固定到 Astra 可复用工作流某个 commit 的 .github/workflows/release.yml。重新运行以升级固定值；它会保留你的输入

```
Usage: astra-plugin init-ci [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--ref <WORKFLOW_REF>` | 要固定的一个 40 位十六进制 commit（原样使用，不联网），或者一个需要解析的 ref 名字。默认：已发布的工作流标签，否则为默认分支的 HEAD |
| `--linux-packages <LINUX_PACKAGES>` | 设置 linux-packages 输入，例如 "libasound2-dev pkg-config"。省略时，保留已有文件中的值 |
| `--offline` | 完全不联网：保留文件中已有的固定值 |
| `--reusable` | Write the caller of the Astra reusable workflow, pinned to a commit of it, instead of a workflow you own. Re-run it to upgrade the pin; it keeps your inputs. A file that already calls the reusable workflow stays that way on a re-run without this flag |
| `--binding <TOKEN>` | 把 `astra-binding: <TOKEN>` 写成仓库根目录 `.well-known/astra-plugin-owner` 的第一行，删除之前所有大小写形式的绑定行，除此之外什么都不做。TOKEN 是面板铸造的那个。不联网 |
| `--agent-key` | 用代理密钥为 `origin` 仓库签发绑定 token，并像 `--binding` 那样写入它的那一行。不接受值：密钥来自 ASTRA_AGENT_KEY，否则来自标准输入的一行。会调用 minice-id 和插件服务(ASTRA_ID_URL、ASTRA_PLUGINS_URL 可覆盖) |

## astra-plugin version

一次性设置 plugin.toml 和其他所有清单文件中的版本号

```
Usage: astra-plugin version [OPTIONS] <VERSION> [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `<VERSION>` | 新的版本号，严格的 semver 格式，不带开头的 'v' |
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--allow-downgrade` | 允许一个排序低于当前版本的版本号。Astra 拒绝安装降级版本，所以这样的发布是无法安装的 |

## astra-plugin publish

发布此版本并提交：检查、打标签、等待、提交。

运行本地检查；如果 origin 上还没有该标签，就在 HEAD 上打标签并只推送这一个标签（会先询问），等待你的工作流生成 GitHub Release，然后打开面板的提交页面。它不提交代码、不推送任何分支、从不移动标签；再次运行即可从中断处继续。它不上传任何包：注册表从你的 GitHub Release 读取并逐个验证。你在面板中提交，并使用仓库所绑定的 Minice 账户登录；或者使用代理密钥，由 CLI 代你提交，密钥只在本次运行期间保留。

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**参数**

| 参数 | 说明 |
|---|---|
| `[PATH]` | 插件目录的路径（默认：当前目录）（默认 `.`） |

**选项**

| 选项 | 说明 |
|---|---|
| `--dry-run` | 运行所有能在本地执行的注册表检查，指名那些只有注册表才能运行的检查，然后停止 |
| `--notify` | 不再需要，并将在下一个 minor 版本中移除：注册表会自行发现新的标签。它会说明这一点，然后打开同一个提交页面 |
| `--repo <REPO>` | 以 `owner/name` 形式给出的源码仓库。默认：`origin` 远程仓库 |
| `--tag <TAG>` | 发布标签。默认：插件的标签前缀加上它的版本号 |
| `--print-url` | 只打印提交页面的 URL：不检查、不打标签、不推送、不等待、不打开浏览器 |
| `--yes` | 不询问直接打标签并推送。没有终端时必须使用 |
| `--no-wait` | 不等待 GitHub Release，直接进入提交 |
| `--timeout <MINUTES>` | 等待 GitHub Release 的分钟数（默认 `30`） |
| `--agent-key` | 用代理密钥提交发布，而不是打开面板。不接受值：密钥来自 ASTRA_AGENT_KEY，否则来自标准输入的一行；只设置这个变量永远不会提交。会调用 minice-id 和插件服务(ASTRA_ID_URL、ASTRA_PLUGINS_URL 可覆盖)。--dry-run 仍然优先：不联网 |

## astra-plugin keygen

生成 `astra-plugin sign` 所使用的、可选的 Ed25519 密钥对。

发布并不需要它：`build` 不会读取它，Astra 的信任来自对
sha256(整个文件) 的那条注册表记录，而不是来自你手上持有的任何密钥。

```
Usage: astra-plugin keygen [OPTIONS]
```

**选项**

| 选项 | 说明 |
|---|---|
| `--force` | 覆盖已存在的密钥对 |
