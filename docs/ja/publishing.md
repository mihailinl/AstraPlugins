> **これは翻訳です。** 正式な情報源は [docs/en](../en/publishing.md) です。内容に食い違いがある場合は英語版が優先されます。

# プラグインを公開する

**空のディレクトリから、ユーザーがインストールできるプラグインまでの全行程。**
人間にも、その AI エージェントにも向けて書いています。コマンドを順番どおりに
実行してください。

リリースとは、公開 GitHub リポジトリのタグと、その GitHub Release に添付された
ビルド済みの `.astraplugin` ファイルです。レジストリが読むのはこのファイルだけです。
ソースをプッシュしても、誰かにバンドルを送っても、何も公開されません。Minice
アカウントも必要です。

## 1 · CLI をインストールする

Linux x64 または macOS arm64:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```bash
curl -fsSL https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.sh | sh
```

Windows x64（PowerShell）:

<!-- doctest: illustrative reason="downloads and installs the released CLI; tools/test_install.py runs the script against a fixture release" -->
```powershell
irm https://raw.githubusercontent.com/mihailinl/AstraPlugins/master/install.ps1 | iex
```

その他のプラットフォームとソースからのビルドは [CLI をインストールする](install-cli.md)
を参照してください。

0.6.0 以降、`publish` はタグを自分で作ります。
`astra-plugin publish --help` に `--yes` がなければ、お使いのリリースは古い版です。
タグを自分でプッシュし（`git tag v0.1.0 && git push origin v0.1.0`）、GitHub Release
を待ってから `publish` を実行してください。

## 2 · プラグインとリリースワークフローを作る

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
astra-plugin test .
astra-plugin init-ci
```

先に進む前に、`plugin.toml` の `author`、`description`（英語）、`license` を設定して
ください。3 つともストアカードに表示されます。ライセンスはレジストリの
オープンソース許可リストに含まれている必要があります。

**プラグインが何かを販売する場合**(たとえばサブスクリプション)は、`description` か
README の冒頭にそのことを書き、Steam 版の Astra では案内を表示しないでください:
[プラグインが見分ける方法](3-reference/environment.md#プラグインが動いている場所)。

`init-ci` は `.github/workflows/release.yml` を書き出します。自由に編集できる
あなたのワークフローで、バージョンタグに対してバンドルをビルドし、GitHub Release
を作成します。**ほかの CI でも、手作業のリリースでも同じように使えます。** 各アセット
名が `astra-plugin build` の出力どおり `<id>-<version>-<target>.astraplugin` で
あれば問題ありません。`init-ci --reusable` は、代わりに Astra の共有ワークフローを
呼び出す短いファイルを書きます。

ビルドの来歴証明（attestation）は任意です。ワークフローは証明を付け、リストには
バッジとして表示されます。証明のないリリースも同じように公開されます。

複数のプラグインがあるリポジトリでは、各プラグインのディレクトリで `init-ci` を
実行します。それぞれに固有のタグ接頭辞 `<id>-v` が付きます。

## リポジトリをバインドする

リストは Minice アカウントに属し、どのアカウントかはリポジトリ内の 1 行が示します。
リポジトリを GitHub に公開でプッシュしてください。次に、公開に使うアカウントで
https://astra.minice.ai/plugins にサインインし、そのリポジトリ用のバインディング
トークンを発行して、次を実行します。

<!-- doctest: cli -->
```bash
astra-plugin init-ci --binding <token>
git add .well-known .github && git commit -m "Bind and add the release workflow" && git push
```

トークンはリポジトリのルートの `.well-known/astra-plugin-owner` の 1 行目に書かれ、
タグを付けるコミットに含まれている必要があります。トークンは公開情報で、
リリースを認証するものではありません。そのため、**自分で発行していないバインディング
行は絶対にマージしないでください。** 発行したトークンは、
進行中の提出がそれを指しているか、規則が適用される時点でその行がリポジトリの
デフォルトブランチにある場合を除き、発行から 30 日で失効します。行がデフォルト
ブランチになければ、発行し直してください。

リポジトリの名前変更や移管をすると、インストール済みのコピーは取り残されます。
再インストールするまで更新を受け取れません。

## 3 · 公開する

<!-- doctest: cli -->
```bash
astra-plugin publish
```

コマンドは 1 つで、次の順に進みます。

1. ローカルで実行できるすべての確認を行います（`--dry-run` はここまでです）。
2. このバージョンのタグが `origin` になければ、確認を求めてから `HEAD` にタグを
   付け、そのタグだけをプッシュします。作業ツリーはクリーンで、`HEAD` は
   `origin` にプッシュ済みである必要があります。
3. GitHub Release とバンドルを待ちます（`--timeout <分>`、または `--no-wait`）。
4. パネルの提出ページを開きます。例:
   https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0

そのページで、リポジトリがバインドされたアカウントでサインインし、**提出**を押すのは
あなたです。

コミットもブランチのプッシュもせず、タグを移動することもありません。再実行すれば
続きから進みます。端末がない場合は、`--yes` を渡さない限り何も変更しません。
`--print-url` はリンクを表示するだけです。`astra-plugin check --tag v0.1.0` は、
レジストリと同じようにタグからバインディング行を読みます。

**2 回目以降のリリース:**

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0" && git push
astra-plugin publish
```

掲載済みのプラグインは提出不要です。レジストリは 30 分ほどで新しいタグを見つける
ので、ページは閉じてかまいません。

## このあと起きること

すべての自動確認に合格したリリースは、初回の掲載も含めて**すぐに公開され**、
*Astra モデレーター未レビュー*の印が付きます。この印を表示する Astra のリリースから、
モデレーターがそのバージョンをレビューするまでユーザーに警告が出ます。
レビュー済みとはモデレーターが読んだという意味で、それ以上ではありません。

モデレーターを待つのは 3 つです。リストとは別のリポジトリやアカウントからの
リリース、別のトークンを持つバインディング行、`dom_access` を要求するプラグインです。

翻訳やカードの文章の問題、名前に含まれる第三者の商標、非対応プラットフォーム向けの
バンドルは警告にとどまり、リリースは公開されます。

状態はパネルに表示され、通知は Minice アカウントのメールに届きます。

| 状態 | 意味 |
|---|---|
| `received` | 受け付けたが、まだ読まれていない |
| `checking` | ボットがリリースを検証中 |
| `held` | モデレーターの判断が必要 |
| `approved` | モデレーターが承認した。次に公開される |
| `delayed` | 表示された時刻に公開される。新しくここで待つものはない |
| `published` | レジストリにコミット済み |
| `served` | Astra がインストールに使う署名付きカタログに掲載中 |
| `refused` | 確認に失敗した。パネルにコードが表示される |
| `stopped` | 公開前にあなたが停止した |

停止、取り下げ（yank）、異議申し立て、通報もパネルで行えます。yank は取り消せません。

## 拒否されたとき

`publish` 自体からのメッセージ:

| メッセージ | 対処 |
|---|---|
| no workflow in .github/workflows starts on the tag | `astra-plugin init-ci` を実行し、コミットしてプッシュ |
| uncommitted changes, or HEAD is not pushed | コミットして `git push` |
| the tag already exists at another commit | `astra-plugin version <next>`、コミット、プッシュ |
| there is no terminal to ask on | `--yes` を付ける |
| the workflow failed | 一時的な失敗なら GitHub で再実行。そうでなければ修正してバージョンを上げる |
| no release after the timeout | Actions タブを確認してから `publish` を再実行 |

レジストリからは、パネルにコードで表示されます。**Recheck** は同じタグを読み直す
もので、足りないアセットのようにタグの外側を直したときに使います。タグを付けた
コミットやバンドルの中身を直すには、新しいバージョンが必要です。

| コード | 対処 |
|---|---|
| `B_UNBOUND` | タグのコミットにバインディング行がない: [バインド](#リポジトリをバインドする)して新しいバージョンにタグを付ける |
| `B_BINDING_MALFORMED` | `init-ci --binding <token>` が行を書き直す。新しいバージョン |
| `B_BINDING_UNUSABLE` | このリポジトリ用に新しいトークンを発行。新しいバージョン |
| `B_BINDING_INVALID` | トークンが不明、失効、期限切れ、または別のリポジトリ用: 新しく発行する |
| `B_ACCOUNT_INELIGIBLE` | アカウントに公開権限がない。直してから Recheck |
| `B_OWNER_CHANGED` | リポジトリの所有者が変わった。モデレーターが判断する |
| `B_REPOSITORY_RECYCLED` | 名前が別のリポジトリを指している。リストをリセットできるのはモデレーターだけ |
| `E_RELEASE_NOT_FOUND` | 下書きのリリースを公開し、リポジトリを公開にして Recheck |
| `E_NO_BUNDLE_ASSETS` | `.astraplugin` ファイルを添付して Recheck |
| `E_ASSET_FILENAME` | `astra-plugin build` と同じ名前を付ける。新しいバージョン |
| `E_VERSION_NOT_NEW` | バージョンを上げる |
| `E_LICENSE_NOT_ALLOWED` | 許可リストのライセンスを使う。新しいバージョン |
| `E_METADATA_MISSING` | `description` と `author` を記入。新しいバージョン |
| `E_ID_RESERVED` / `E_TYPOSQUAT_COLLISION` | 別の id を選ぶ |
| `E_HOST_RPC_UNDECLARED` | 呼び出しに必要なケイパビリティを宣言する。新しいバージョン |
| `E_ATTESTATION_INVALID` | 添付した証明が検証できない: CI で再ビルドし、新しいバージョン |

すべてのコードはレジストリの
[BOT-CHECKS.md](https://github.com/mihailinl/astra-registry/blob/main/docs/BOT-CHECKS.md)
に、規則は
[POLICY.md](https://github.com/mihailinl/astra-registry/blob/main/docs/POLICY.md)
にあります。

## エージェントにアクセスを与える

**エージェントキー**があれば、エージェントはパネルの 2 つの手順（バインディングの発行と
提出）も行えます。リストを所有するアカウントでサインインし、Minice サイトのキー一覧で
キーを作成して、対象リポジトリを選びます。GitHub の所有者全体よりもリポジトリの
一覧のほうが安全です。所有者全体にすると、そこに書き込める全員があなたの名前で
公開できます。キーは `ASTRA_AGENT_KEY` としてエージェントの環境に設定します。

<!-- doctest: cli -->
```bash
astra-plugin init-ci --agent-key
astra-plugin publish --agent-key --yes
```

2 つのコマンドの間で、バインディング行をコミットしてプッシュしてください。キーを使う
のは `--agent-key` だけで、`--dry-run` は使いません。ほかのことは何もできません。
yank も停止も異議申し立ても読み取りもできません。

CLI はキーを環境変数か標準入力の 1 行から読み、1 回の実行の間だけ保持して、どこにも
書き出しません。**キーをコミットしたり、コマンドラインに書いたりしないでください。**
漏れたキーはキー一覧で失効させます。そのキーが提出したものと、発行した未使用の
トークンも取り下げられます。`not_owner` はキーの範囲にそのリポジトリが含まれないこと、
`429` は 1 分待つことを意味します。

## 何が信頼を確立するか

レジストリは各ファイルの SHA-256 に副署し、Astra はそれに一致するものを
インストールします。あなたが持つ鍵は関係しません。公開に `astra-plugin keygen` と
`sign` は不要です。**これらはコードが安全だという意味ではありません。** プラグインは
ユーザーの全権限で動くネイティブプログラムです。
[セキュリティモデル](1-orientation/security.md)を参照してください。

## 関連ページ

- [ソースディレクトリをサイドロードする](5-publish/sideload.md)（開発中の手順）
- [ローカルの `.astraplugin` ファイルをインストールする](5-publish/local-install.md)
- [`spec/bundle-v2.md`](spec/bundle-v2.md)（バンドル形式）
