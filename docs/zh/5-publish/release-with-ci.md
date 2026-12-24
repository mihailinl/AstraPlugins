> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/5-publish/release-with-ci.md)。如与英文版有出入，以英文版为准。

# 用 CI 发布

本页内容已并入[发布插件](../publishing.md)。

本页是 `astra-plugin init-ci --reusable` 所调用的共享工作流的参考说明。

## CI 做了什么

这一节描述的是 `.github/workflows/plugin-release.yml`，按照它在这个
仓库的 `master` 分支上、`plugin-release/v1` 所指向的那个 commit 处的
写法来说明 —— 也就是你的 `release.yml` 所调用的那个 commit。

三个 job，这种拆分正是安全属性所在。

| Job | 运行你的代码 | 持有写入令牌 | 它做什么 |
|---|---|---|---|
| **plan** | **否** | 是 | 用 Python 的 `tomllib` 把 `plugin.toml` 当作*数据*读取，检查标签是否等于版本号，决定构建矩阵，创建草稿 Release |
| **build**（矩阵） | 是 | **否** | `astra-plugin check --strict`、`astra-plugin build`、验证、解包，断言 glibc 下限和 TypeScript 包的自包含性 |
| **publish** | 否 | 是 | 自己重新推导每一个摘要值，写出 `SHA256SUMS.txt`，出具证明，上传，把 Release 从草稿状态转正 |
| **notify** | 否 | **否** — 只有 `id-token: write` | Release 公开后通知 Astra 注册表一次，不重试；从不让运行失败 |

`plan` 从不执行仓库之外的任何东西 —— 没有子模块，没有持久化在
`.git/config` 中的凭证。`build` 会运行你的 `build.rs` 和你的生命周期
脚本，但没有令牌可供窃取。`publish` 会下载各个构件，自己对它们计算
哈希，并为自己哈希过的内容出具证明。

矩阵是根据你插件所用的语言决定的：Rust 是 `linux-x64` +
`windows-x64` + `macos-arm64`，TypeScript 和 Python 是单一的 `noarch` 分支。

对 Rust 来说，`plugin.toml` 里的 `[platform] os` 会收窄这个矩阵：`os = ["windows"]` 只构建 `windows-x64`，`os = ["linux", "macos"]` 构建 `linux-x64` 和 `macos-arm64`，缺省或为空的 `os` 则构建全部三个。取值只能是 `linux`、`windows` 和 `macos`；其他任何值都会在构建开始之前让发布在 `plan` 阶段停下。TypeScript 和 Python 插件得到唯一的 `noarch` 包，提供给所有系统；如果 `os` 漏掉了某个系统，则为列出的每个系统各生成一个包，其他系统不会看到该插件。

### 唤醒注册表：`notify`

你的 Release 公开后，`notify` 向 Minice 插件服务发送一次请求：一个为受众
`https://api.minice.ai/plugins/v1/author` 签发的 GitHub OIDC 令牌，
以及固定的请求体 `{"schema":"astra.plugins.author-wake/1"}`。
别的都不发——标签、仓库和提交只以令牌自身已签名的声明到达服务。这样注册表会
立刻处理你的标签，而不是等到下一次查看。

- 它**不会让你的发布失败。** 任何拒绝、故障或超时都以绿色结束这个 job；日志里
  只有 HTTP 状态码，以及应答的 schema 或拒绝令牌，别无其他。
- 它只持有 `id-token: write`，不 checkout、不下载任何东西，也不运行你的任何
  代码。你的 `release.yml` 已经为构建证明授予了 `id-token: write`，所以无需改动。
- 来自 fork、私有或内部仓库、或者不是由推送标签触发的运行，它什么都不发。
- 在 `with:` 下写 `wake-registry: false` 可关闭这一通知；注册表之后仍会自己
  发现该标签。

### 最终落在 Release 上的内容

| 资产 | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | 每个平台键各一个 |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | 在 `macos-15` 上构建；构建会检查 arm64 Mach-O 和有效的代码签名 |
| `<id>-<version>.sigstore.jsonl` | 证明包，好让一个连不上 GitHub 网络的用户依然能做检查 |
| `SHA256SUMS.txt` | 和注册表所记录的相同的摘要值 |

只有当所有资产都已附加后，这个 Release 才会变为可见。

### 可复现性(Reproducibility)

`astra-plugin build --reproducible` 会断言打包过程是确定性的：条目
排序固定、mtime 固定、压缩级别固定。用相同的输入构建两次，会产出相同
的 sha256。CI 在每一次发布时都会运行一个可复现性金丝雀测试
(reproducibility canary)，这正是让第三方重新构建这件事变得有意义的
原因。

## 常见问题

| 症状 | 原因 |
|---|---|
| 工作流根本没有启动 | `on: push: tags:` 与 `tag-prefix:` 互相矛盾。一个比前缀更窄的 glob 永远不会触发 |
| "tag does not match the manifest version" | 打标签之前先运行 `astra-plugin version <v>` 并提交 |
| Linux 构建因为缺少头文件而失败 | 在调用方的工作流中设置 `linux-packages: "libasound2-dev pkg-config"` |
| 包没有证明 | 仓库是私有的 |
| 首次启动时出现 `MODULE_NOT_FOUND` | 有一个打包工具没能追踪到的 TypeScript 依赖。CI 会对此进行断言；检查一下打包工具的 externals 配置 |
| 用户机器上出现 glibc 错误 | 归档中有某样东西需要高于 `GLIBC_2.39` 的符号版本。CI 也会对此进行断言 |
| 在任何 job 开始之前就出现 `invalid value workflow reference` | 固定值指名的那个 commit 不携带 `plugin-release.yml`。重新运行 `astra-plugin init-ci` 以重新固定到 `plugin-release/v1` |

更多内容：[故障排查](../6-operate/troubleshooting.md)。
