> **本文档为翻译版本。** 权威来源是 [docs/en](../en/publishing.md)。如与英文版有出入，以英文版为准。

# 发布插件

**完整路径：从空目录到用户可以安装的插件。** 本页既写给人，也写给他的 AI 代理：
按顺序执行命令即可。

一次发布就是你公开的 GitHub 仓库中的一个标签，其 GitHub Release 上附有构建好的
`.astraplugin` 文件。注册表只读取这些文件：推送源代码，或把包发给别人，都不算
发布。你还需要一个 Minice 账户。

## 1 · 安装 CLI

Linux x64 或 macOS arm64：

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```bash
curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
```

Windows x64，在 PowerShell 中：

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```powershell
irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
```

其他平台以及从源码构建：见[安装 CLI](install-cli.md)。

从 0.6.0 起，`publish` 会自己创建标签。如果 `astra-plugin publish --help` 里没有
`--yes`，说明你的版本较旧：请自己推送标签
（`git tag v0.1.0 && git push origin v0.1.0`），等 GitHub Release 生成后再运行
`publish`。

## 2 · 创建插件和发布工作流

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
astra-plugin test .
astra-plugin init-ci
```

继续之前，请在 `plugin.toml` 中填写 `author`、`description`（用英文）和
`license`。这三项都会出现在商店卡片上，许可证必须在注册表的开源许可证白名单中。

**如果你的插件要出售什么**，例如订阅，请在 `description` 或 README 开头写明，
并且不要在 Steam 版的 Astra 里显示这项优惠：
[插件如何得知](3-reference/environment.md#插件在哪里运行)。

`init-ci` 会写入 `.github/workflows/release.yml`。这个工作流归你所有，可以随意
修改：遇到版本标签时，它构建包并创建 GitHub Release。**使用任何其他 CI，或手动
发布，效果完全一样**，只要每个文件按 `astra-plugin build` 的方式命名为
`<id>-<version>-<target>.astraplugin`。`init-ci --reusable` 则改为写一个调用 Astra
共享工作流的简短文件。

构建证明（attestation）是可选的。该工作流会生成一份，上架页面以徽章显示；没有证明
的发布同样会上架。

如果一个仓库里有多个插件，请在每个插件的目录中运行 `init-ci`。每个插件有自己的
标签前缀 `<id>-v`。

## 绑定你的仓库

上架条目属于某个 Minice 账户，仓库里的一行内容指明是哪一个。把仓库公开推送到
GitHub。然后用负责发布的账户登录 https://astra.minice.ai/plugins，为该仓库签发
绑定令牌，再执行：

<!-- doctest: cli -->
```bash
astra-plugin init-ci --binding <token>
git add .well-known .github && git commit -m "Bind and add the release workflow" && git push
```

令牌会写在仓库根目录 `.well-known/astra-plugin-owner` 的第一行，并且必须包含在你
打标签的提交中。它是公开的，不能为任何发布做认证，因此**绝不要合并一条不是你自己
签发的绑定行**。签发的令牌在签发
30 天后过期，除非有进行中的提交指向它，或在应用该规则时它所在的行位于仓库的默认
分支上；默认分支上没有该行的话，请重新签发。

重命名或转移仓库会让已安装的副本失联：在重新安装之前，它们收不到更新。

## 3 · 发布

<!-- doctest: cli -->
```bash
astra-plugin publish
```

一条命令，按以下顺序执行：

1. 运行所有可以在本地完成的检查（`--dry-run` 只做这一步）；
2. 如果 `origin` 上没有这个版本的标签，先询问，然后在 `HEAD` 上打标签并只推送
   这一个标签。工作区必须干净，`HEAD` 必须已推送到 `origin`；
3. 等待 GitHub Release 及其包（`--timeout <分钟>`，或 `--no-wait`）；
4. 打开面板的提交页面，例如
   https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0。

在该页面上，登录仓库所绑定的账户后，由你点击**提交**。

它从不提交代码、从不推送分支、从不移动标签。再次运行即可从中断处继续。没有终端时，
除非传入 `--yes`，否则它什么都不改。`--print-url` 只打印链接。
`astra-plugin check --tag v0.1.0` 从标签读取绑定行，与注册表的读法一致。

**首次之后的每次发布：**

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0" && git push
astra-plugin publish
```

已上架的插件无需提交：注册表大约半小时内就会发现新标签，页面可以直接关掉。

## 之后会发生什么

通过全部自动检查的发布会**立即上架**，首次上架也一样，并标记为*未经 Astra 版主
审核*。从显示该标记的 Astra 版本起，在版主审核该版本之前，用户会看到警告。“已审核”
仅表示版主读过它，没有更多含义。

有三种情况需要等待版主：发布来自与上架条目不同的仓库或账户、绑定行中的令牌不同、
插件申请 `dom_access`。

翻译或卡片文字中的问题、名称中含第三方商标、针对不支持平台的包，都只是警告，发布
照常上架。

面板显示状态，通知会发到你 Minice 账户的邮箱：

| 状态 | 含义 |
|---|---|
| `received` | 已接收，尚未读取 |
| `checking` | 机器人正在验证该发布 |
| `held` | 需要版主决定 |
| `approved` | 版主已批准，接下来上架 |
| `delayed` | 在所示时间上架。新的发布不会在此等待 |
| `published` | 已提交到注册表 |
| `served` | 已进入 Astra 安装所用的签名目录 |
| `refused` | 某项检查失败；面板会给出代码 |
| `stopped` | 你在上架前将其停止 |

停止、撤回版本（yank）、申诉和举报也都在面板中。yank 无法撤销。

## 被拒绝时

来自 `publish` 本身：

| 提示信息 | 解决办法 |
|---|---|
| no workflow in .github/workflows starts on the tag | `astra-plugin init-ci`，提交并推送 |
| uncommitted changes, or HEAD is not pushed | 提交并 `git push` |
| the tag already exists at another commit | `astra-plugin version <next>`，提交并推送 |
| there is no terminal to ask on | 加上 `--yes` |
| the workflow failed | 如果是偶发故障，在 GitHub 上重新运行；否则修复后提升版本号 |
| no release after the timeout | 查看 Actions 页面，然后再次运行 `publish` |

来自注册表的拒绝在面板中以代码显示。**Recheck** 会重新读取同一个标签，适用于标签
之外的修复，例如漏传的文件。打了标签的提交或其包内部的任何修改，都需要新版本。

| 代码 | 解决办法 |
|---|---|
| `B_UNBOUND` | 标签提交中没有绑定行：[绑定](#绑定你的仓库)后为新版本打标签 |
| `B_BINDING_MALFORMED` | `init-ci --binding <token>` 会重写该行；发新版本 |
| `B_BINDING_UNUSABLE` | 为该仓库签发新令牌；发新版本 |
| `B_BINDING_INVALID` | 令牌未知、已吊销、已过期或属于其他仓库：签发新令牌 |
| `B_ACCOUNT_INELIGIBLE` | 该账户无权发布；处理后点 Recheck |
| `B_OWNER_CHANGED` | 仓库换了所有者；由版主决定 |
| `B_REPOSITORY_RECYCLED` | 该名称现在指向另一个仓库；只有版主能重置上架条目 |
| `E_RELEASE_NOT_FOUND` | 发布草稿 Release，将仓库设为公开，然后 Recheck |
| `E_NO_BUNDLE_ASSETS` | 附上 `.astraplugin` 文件，然后 Recheck |
| `E_ASSET_FILENAME` | 按 `astra-plugin build` 的方式命名文件；发新版本 |
| `E_VERSION_NOT_NEW` | 提升版本号 |
| `E_LICENSE_NOT_ALLOWED` | 使用白名单中的许可证；发新版本 |
| `E_METADATA_MISSING` | 填写 `description` 和 `author`；发新版本 |
| `E_ID_RESERVED` / `E_TYPOSQUAT_COLLISION` | 换一个 id |
| `E_HOST_RPC_UNDECLARED` | 声明该调用所需的能力；发新版本 |
| `E_ATTESTATION_INVALID` | 附带的证明无法验证：在 CI 中重新构建，发新版本 |

所有代码见注册表的
[BOT-CHECKS.md](https://github.com/mihailinl/astra-registry/blob/main/docs/BOT-CHECKS.md)，
规则见
[POLICY.md](https://github.com/mihailinl/astra-registry/blob/main/docs/POLICY.md)。

## 给代理授予访问权限

有了**代理密钥**，代理还能完成面板上的两步：签发绑定和提交。请登录拥有上架条目的
账户，在 Minice 网站的密钥列表中创建密钥，并选择它的仓库：指定仓库列表比授权整个
GitHub 所有者更安全，后者会让那里任何有写权限的人都能以你的名义发布。以
`ASTRA_AGENT_KEY` 放进代理的环境变量：

<!-- doctest: cli -->
```bash
astra-plugin init-ci --agent-key
astra-plugin publish --agent-key --yes
```

两条命令之间，请提交并推送绑定行。只有 `--agent-key` 会使用密钥，`--dry-run`
从不使用。除此之外它什么都做不了：不能 yank、停止、申诉或读取。

CLI 从环境变量或标准输入的一行读取密钥，只在一次运行期间保留，不写到任何地方。
**绝不要提交它，也不要把它写在命令行上。** 泄露的密钥请在密钥列表中吊销；这同时会
撤回它提交过的内容和它签发的未使用令牌。`not_owner` 表示密钥范围不包含该仓库，
`429` 表示请等一分钟。

## 信任由什么建立

注册表对每个文件的 SHA-256 做副署，Astra 只安装与之相符的内容。过程中不涉及你
持有的任何密钥：发布不需要 `astra-plugin keygen` 和 `sign`。**这一切都不代表代码
是安全的。** 插件是拥有用户全部权限的原生程序。参见
[安全模型](1-orientation/security.md)。

## 另请参阅

- [侧载源码目录](5-publish/sideload.md)，开发时的循环
- [安装本地 `.astraplugin` 文件](5-publish/local-install.md)
- [`spec/bundle-v2.md`](spec/bundle-v2.md)，包格式
