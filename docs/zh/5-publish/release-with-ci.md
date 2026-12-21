> **本文档为翻译版本。** 权威来源是 [docs/en](../../en/5-publish/release-with-ci.md)。如与英文版有出入，以英文版为准。

# 用 CI 发布

**打标签就是整个发布流程。** 一条命令就能把它设置好，此后你再也不需要
手动构建包。

本页的一切都从 `astra-plugin` 这个二进制文件开始。如果你还没有它，
请先[安装 CLI](../install-cli.md) —— 下载一个预编译的归档文件，或者
如果你愿意，也可以从源码构建。如果你想要的是完整流程
一页讲完，而不是这一个分层，请参见
[发布插件](../publishing.md)。

`astra-plugin init-ci` writes **a short workflow that is yours**, in
`.github/workflows/release.yml`. On a version tag it checks the tag against
`plugin.toml`, installs one exact, released `astra-plugin` from crates.io,
builds with `--reproducible` (one build per `[platform].os` for a Rust plugin),
and publishes a GitHub release holding the bundles, `SHA256SUMS.txt` and a build
attestation. The attestation step is on by default and is a badge, never a
condition. Edit the file freely: `init-ci` never rewrites it, and it never
overwrites a workflow it did not write. **Nothing requires it, either. Any other
CI, or a release by hand, works just as well**, because what the registry reads
is the assets of a tagged GitHub release, not the workflow that made them
(contract 7.0.0. The registry's half is a separate change: until it lands, the
registry still refuses a release whose attestation does not come from a
workflow it allows, with `E_ATTESTATION_MISSING` or `E_WORKFLOW_NOT_ALLOWED`.)
The rest of this page is about the other shape,
`astra-plugin init-ci --reusable`: nine lines that call Astra's reusable
workflow, pinned to a commit.

## 为什么不能就 `astra-plugin build` 然后自己上传呢？

因为没有任何东西能为你在自己笔记本上构建出的文件背书。注册表读取的是
GitHub 的**构建证明** —— 一个从工作流的 OIDC 身份铸造出来的
Sigstore 无密钥(keyless)签名 —— 它声明*正是这些字节，来自那个工作流，
在那个 commit，在那个仓库*。手动构建的包没有这样的东西，无论它写得多
好都会被拒绝 —— 明确地以 `E_ATTESTATION_MISSING` 的名义。

出于同样的原因，**把你的源码推送到 GitHub 不是发布**，把你在本地构建
出的 `.astraplugin` 发给别人也不是。注册表从不读取你的源码树；它读的
是一次带标签发布上的资产，并以摘要值来固定它们。

你不需要，也不会被要求提供签名密钥。参见
[安全模型](../1-orientation/security.md)。

## 1 · 写出工作流

<!-- doctest: cli -->
```bash
astra-plugin init-ci --reusable
```

<!-- doctest: output from="astra-plugin init-ci --reusable" unrun="writes .github/workflows/release.yml into the working directory; re-run it in your own plugin" -->
```
  Created:   .github/workflows/release.yml
    calls  mihailinl/AstraPlugins/.github/workflows/plugin-release.yml
    pinned b43526241b57e9ee0fda27933662f7cba2285209 (plugin-release/v1)
    with   plugin-dir: .
           tag-prefix: v

  Next: commit this file, then release with
    astra-plugin version <semver>
```

**这在今天是可用的，而且其中每一半都是可以核实的。**
`.github/workflows/plugin-release.yml` 在 `mihailinl/AstraPlugins`
的默认分支上 —— `git ls-tree -r master --name-only
.github/workflows` 能列出它 —— 而且发布用的标签也存在：
`git ls-remote https://github.com/mihailinl/AstraPlugins.git
refs/tags/plugin-release/v1 'refs/tags/plugin-release/v1^{}'` 会解析它，
远端若回了 peel 过的 `^{}` 那一行，就以那一行为准。因为这个标签存在，
`init-ci` 固定的是标签所指名的那个 commit，而不是一个会移动的分支头，它也
不再打印本页早期版本引用过的"Not verified"提示。本段不写出它自己的 SHA：
写在这里的字面值，会是一份没人去比对的远端副本。

那个 SHA 是注册表经根签名的 `trust.json` 在构建证明中所允许的那几个之一
—— `astra-registry` 中的
`node tools/sign-trust.mjs --verify registry/v1/trust.json` 会在
*允许的可复用工作流 SHA* 下把它打印出来。由任何其他工作流产出的构建，
在摄入(ingest)时都会被以 `E_WORKFLOW_NOT_ALLOWED` 拒绝，所以这个固定
值不是一个可有可无的修饰；它正是让你的证明对注册表有实际意义的关键。

每当有更新的 `plugin-release/vN` 发布时，随时重新运行 `init-ci`；它
会保留你的输入，只移动固定值。

这就是作者这一侧 CI 的全部内容。之所以这么短，是因为它把工作委托了
出去：

<!-- doctest: illustrative reason="the file `astra-plugin init-ci` writes; it lives in the author's repository, not in this one, and its pin is resolved at generation time" -->
```yaml
name: Release

on:
  push:
    tags: ["v*"]

# Required, and required HERE: a reusable workflow can only reduce the
# permissions its caller granted, never grant itself more. Leave all three.
permissions:
  contents: write       # create the Release and upload assets
  id-token: write       # mint the OIDC token that makes signing keyless
  attestations: write   # store the build attestation on GitHub

jobs:
  release:
    # Pinned by commit SHA, not by a moving tag: whoever can move
    # `plugin-release/v1` in mihailinl/AstraPlugins would otherwise own the build
    # step of every plugin that trusts it — and that build step runs in YOUR
    # repository with the token above. `astra-plugin init-ci` keeps this current.
    uses: mihailinl/AstraPlugins/.github/workflows/plugin-release.yml@b43526241b57e9ee0fda27933662f7cba2285209  # plugin-release/v1
    with:
      plugin-dir: .
      tag-prefix: "v"
      linux-packages: ""      # e.g. "libasound2-dev pkg-config" for audio plugins
    # No `secrets: inherit`, deliberately. This workflow declares no secrets,
    # so the job that runs your build.rs and your npm lifecycle scripts has
    # nothing to leak.
```

想要推进这个固定值，重新运行 `init-ci` 即可；它会保留你已经设置的
输入值。`--offline` 会保留文件里已有的固定值，`--ref <sha-or-ref>`
则可以固定到某个特定的值。

## 2 · 打标签

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0"
git tag v0.2.0 && git push --tags
```

`astra-plugin version` 会在一次编辑中同时重写 `plugin.toml` **以及**
项目中其他所有清单文件 —— `Cargo.toml`、`package.json`、
`pyproject.toml` —— 所以它们不会互相矛盾。除非你传入
`--allow-downgrade`，否则它会拒绝一个排序低于当前版本的版本号，因为
Astra 拒绝安装降级版本，那样的发布将无法被安装。

标签必须匹配 `tag-prefix` 加上清单文件中的版本号，CI 会在构建任何东西
之前断言这一点。`astra-plugin version` 会打印出应该使用的确切标签：

<!-- doctest: output from="astra-plugin version 0.2.0" unrun="rewrites every manifest in a plugin project; re-run it in your own plugin" -->
```
Setting version to 0.2.0 (plugin.toml was 0.1.0)
  plugin.toml                    [plugin] version           0.1.0 -> 0.2.0
  Cargo.toml                     [package] version          0.1.0 -> 0.2.0
  2 file(s) rewritten

Release it:
  git commit -am "release 0.2.0"
  git tag v0.2.0
  git push && git push --tags

  The tag must be exactly 'v0.2.0': the release workflow asserts it
  against plugin.toml before it builds anything.
```

## 3 · CI 做了什么

这一节描述的是 `.github/workflows/plugin-release.yml`，按照它在这个
仓库的 `master` 分支上、`plugin-release/v1` 所指向的那个 commit 处的
写法来说明 —— 也就是你的 `release.yml` 所调用的那个 commit。

三个 job，这种拆分正是安全属性所在。

| Job | 运行你的代码 | 持有写入令牌 | 它做什么 |
|---|---|---|---|
| **plan** | **否** | 是 | 用 Python 的 `tomllib` 把 `plugin.toml` 当作*数据*读取，检查标签是否等于版本号，决定构建矩阵，创建草稿 Release |
| **build**（矩阵） | 是 | **否** | `astra-plugin check --strict`、`astra-plugin build`、验证、解包，断言 glibc 下限和 TypeScript 包的自包含性 |
| **publish** | 否 | 是 | 自己重新推导每一个摘要值，写出 `SHA256SUMS.txt`，出具证明，上传，把 Release 从草稿状态转正 |
| **notify**（尚未进入 `plugin-release/v1`） | 否 | **否** — 只有 `id-token: write` | Release 公开后通知 Astra 注册表一次，不重试；从不让运行失败 |

`plan` 从不执行仓库之外的任何东西 —— 没有子模块，没有持久化在
`.git/config` 中的凭证。`build` 会运行你的 `build.rs` 和你的生命周期
脚本，但没有令牌可供窃取。`publish` 会下载各个构件，自己对它们计算
哈希，并为自己哈希过的内容出具证明。

矩阵是根据你插件所用的语言决定的：Rust 是 `linux-x64` +
`windows-x64` + `macos-arm64`，TypeScript 和 Python 是单一的 `noarch` 分支。

对 Rust 来说，`plugin.toml` 里的 `[platform] os` 会收窄这个矩阵：`os = ["windows"]` 只构建 `windows-x64`，`os = ["linux", "macos"]` 构建 `linux-x64` 和 `macos-arm64`，缺省或为空的 `os` 则构建全部三个。取值只能是 `linux`、`windows` 和 `macos`；其他任何值都会在构建开始之前让发布在 `plan` 阶段停下。TypeScript 和 Python 插件会忽略 `os`：它们唯一的 `noarch` 包适用于所有主机。

### 唤醒注册表：`notify`

在 `master` 上，`plugin-release.yml` 有第四个 job，但它**尚未进入
`plugin-release/v1`**。注册表只接受 `trust.json` 列出的工作流提交所构建的产物；
一个提交只能通过根签名仪式被列入，标签在那之后才移到它上面。随后 `init-ci`
照常把它钉住。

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
- **关闭选项随同一次 `plugin-release/v1` 移动一起到来。** 从那时起，在
  `with:` 下写 `wake-registry: false` 即可关闭唤醒，注册表之后仍会自己发现这个
  标签。在你钉住的提交包含 `notify` 之前不要加它：早于这个 job 的工作流提交
  没有声明这个输入，GitHub 会拒绝启动这次运行。`init-ci` 重写文件时会保留这一行，
  但从不替你写入。

### 最终落在 Release 上的内容

| 资产 | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | 每个平台键各一个 |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | 在 `macos-15` 上构建；构建会检查 arm64 Mach-O 和有效的代码签名 |
| `<id>-<version>.sigstore.jsonl` | 证明包，好让一个连不上 GitHub 网络的用户依然能做检查 |
| `SHA256SUMS.txt` | 和注册表所记录的相同的摘要值 |

只有当所有资产都已附加后，这个 Release 才会变为可见。

### 出具证明需要一个公开仓库

构建证明会发布到一个公开的透明日志(transparency log)中；在私有仓库上
需要 GitHub Enterprise。这个工作流会解析你仓库的可见性，当它不是公开
的时候，会在 job 摘要中说明这一点，并产出**没有证明**的包 —— 而注册表
不会上架这样的包。这是一个真实存在的限制，它会大声报错，而不是产出一个
看起来没问题的发布。

### 可复现性(Reproducibility)

`astra-plugin build --reproducible` 会断言打包过程是确定性的：条目
排序固定、mtime 固定、压缩级别固定。用相同的输入构建两次，会产出相同
的 sha256。CI 在每一次发布时都会运行一个可复现性金丝雀测试
(reproducibility canary)，这正是让第三方重新构建这件事变得有意义的
原因。

## 4 · 自己核实

任何人都可以在不信任 Astra 或注册表的情况下核实一次发布：

<!-- doctest: cli -->
```bash
gh attestation verify dice-roller-0.2.0-linux-x64.astraplugin --repo you/dice-roller --signer-workflow mihailinl/AstraPlugins/.github/workflows/plugin-release.yml
astra-plugin verify dice-roller-0.2.0-linux-x64.astraplugin
```

`--signer-workflow` 不可省略。你的 `release.yml` 只是调用 Astra 的共享
发布工作流，签名的是那个工作流；没有这个参数，`gh` 会把你的仓库当作
签名者，即使文件完好也会以 `Error: verifying with issuer "sigstore.dev"` 失败。

`astra-plugin verify` 会读取包本身，并打印出它发现的内容：

<!-- doctest: output from="astra-plugin verify dice-roller-0.1.0-linux-x64.astraplugin" unrun="needs that exact bundle, which is a build artefact and is not committed anywhere" -->
```
dice-roller-0.1.0-linux-x64.astraplugin
  schema:          astra.bundle/2
  plugin:          dice-roller v0.1.0
  target:          linux-x64 (os=linux, arch=x86_64)
  protocol:        1
  capabilities:    tools
  entry:           ./bin/dice_roller
  permissions:     sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a
  artifact sha256: 7f77e3f02a83fdcad96e62b9748c3265b6506e9800e432d0270009bdb4c9fbc3
  manifest digest: a2cc2e1bd38538ca5f087fd0f00efd74328b5b5852c6144ead3849c74e86980d
  size:            2730916 bytes (2666.9 KB)
  legacy in-ZIP signature: absent

  4 listed files:
    0644       1063  a9288520e75b02d6  README.md
    0755    8729640  982348bb71764594  bin/dice_roller
    0644       2509  70e9035f388492b0  icon.svg
    0644       1334  acb85afb406f182c  plugin.toml
  1 unlisted entries: MANIFEST.json

  OK — MANIFEST.json is entry 0 and stored, the file list is exhaustive in both
       directions, and every listed digest, size and mode matches the archive.
```

这里的退出码很重要，每一个发布工作流都会据此分支处理：**1** 表示包本身
有问题，**2** 表示 CLI 无法给出答案（比如文件缺失）。归档格式，以及
校验器必须拒绝的内容，见 [`spec/bundle-v2.md`](../spec/bundle-v2.md)。

## 5 · 然后申请上架

只需一次。→ [申请上架](get-listed.md)。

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
| 注册表以 `E_WORKFLOW_NOT_ALLOWED` 拒绝这次发布 | 构建没有运行那个被固定的 Astra 可复用工作流。重新运行 `init-ci`，重新打标签，让 CI 重新构建 |

更多内容：[故障排查](../6-operate/troubleshooting.md)。
