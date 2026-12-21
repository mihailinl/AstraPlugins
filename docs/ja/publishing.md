> **これは翻訳です。** 正式な情報源は [docs/en](../en/publishing.md) です。内容に食い違いがある場合は英語版が優先されます。

# プラグインを公開する

**1 ページで、空のディレクトリからユーザーがインストールできるプラグインまで。**
すべてのコマンドが順番どおりにここにあり、それぞれの出力も添えてあります。公開に
ついて 1 ページだけ読むならこのページを読んでください。より深いページは関係する
箇所でリンクしていますが、どれもこのページを終えるのに必須ではありません。

---

## 他は読まなくてもここだけは読んでください

Astra にプラグインを公開するとは、**1 つの具体的なこと**を意味します。自分の
GitHub リポジトリでリリースにタグを打つと、GitHub の CI がバンドルをビルドして
証明し、あなたはパネルで 1 回だけ、それきり提出します。

以下は公開**ではありません**。それぞれ実際に試みられたことがあります。

| 公開ではないもの | うまくいかない理由 |
|---|---|
| ソースを GitHub に push する | レジストリはあなたのソースツリーを一切読みません。リリースに添付された `.astraplugin` ファイルを読みますが、それが存在しません |
| `.zip` を誰かに送る、あるいは自分のラップトップでビルドしたバンドルを送る | そのバイト列にはビルド証明が付いておらず、プラグインの出来がどれだけよくてもレジストリは拒否します |
| メンテナーに「代わりにビルドしてほしい」と頼む | あなたのリポジトリ自身の CI 以外、誰もあなたのプラグインをビルドしません。他にビルドする者はいません |
| パネルの提出ページ以外のどこかで、レジストリにプラグインを説明する | レジストリが動くのは、あなたのアカウントにバインドされたリポジトリについて、サインインしてパネルで行われた提出だけです。他の入口はありません。[提出する](#8--1-回だけ提出する) を参照 |

**なぜそうでなければならないか、2 文で。** レジストリは、ユーザーがダウンロード
することになる正確なファイルの SHA-256 でプラグインを固定し、GitHub のビルド
証明 — ワークフロー自身の OIDC アイデンティティから発行される Sigstore 署名 —
を読み取り、それがどのワークフローの、どのコミットの、どのリポジトリから出た
正確なバイト列であるかを確認します。自分のラップトップでビルドして誰かに渡した
ファイルには、そのどちらもありません。したがって、ユーザーのマシン上で Astra が
チェックできるものも、レジストリが固定できるものも何もありません。

これはどれも、あなたのコードが安全であるという主張ではありません。このページ末尾の
[何が信頼を確立するか](#何が信頼を確立するか) を参照してください。

---

## 始める前に

<!-- doctest: cli -->
```bash
astra-plugin --version
```

何も表示されない場合は、ここで止まって先に **[CLI をインストールする](install-cli.md)**
を行ってください。今ではビルド済みバイナリがあります — Linux か Windows 用の
アーカイブをダウンロードし、`SHA256SUMS.txt` と照合すれば、ツールチェーンは一切
不要です。ソースからのビルドも引き続き動作し、macOS と ARM Linux ではそちらが唯一の道です。
`cargo install astra-plugin-cli` はそもそも道ではありません — そのページに理由が
書かれています。

> **ビルドの健全さをバージョン番号から読み取らないでください。** コミット
> `5b8ab22` より前にビルドされた CLI は、最初のタグを push した瞬間に GitHub が
> 拒否するリリースワークフローを書き出します。この修正は `0.2.1` への番号更新
> よりも*前*に `master` へ入ったため、修正を含みながら `0.2.0` と表示する
> ビルドがありえますし、修正を欠く `0.2.1` は存在しません。今日 `master` から
> インストールすれば、番号が何であれ修正は入っています。実際に決着をつけるのは
> `init-ci` が表示する SHA であり、このページでは
> [ステップ 3](#3--リリースワークフローを設定する) でそれを実行します。

また **公開の** GitHub リポジトリが必要です。証明(attestation)は公開の透明性ログ
(transparency log)に発行されます。プライベートリポジトリでは GitHub Enterprise
が必要で、リリースワークフローは、証明のないバンドルを黙って生成するのではなく、
その旨をはっきり伝えてきます。

---

## 1 · 雛形を作る

<!-- doctest: cli -->
```bash
astra-plugin new dice-roller
cd dice-roller
```

<!-- doctest: output from="astra-plugin new dice-roller" unrun="creates a directory tree; re-run it in an empty directory of your own" -->
```
Created plugin project 'dice-roller' at dice-roller/
Language: rust
Template: tool
Capabilities: tools

Next steps:
  cd dice-roller
  cargo build --release
  astra-plugin test .
  astra-plugin dev .
```

`--lang python` と `--lang typescript` は他の 2 つの SDK で雛形を作ります。
`--template` は何をベースに始めるかを選びます(`tool`、`tts`、`stt`、
`stt-streaming`、`ai-provider`、`ui`、`action-trigger`、`client`、`blank`)。
プラグイン本体を書くことは [はじめに](2-tutorial/getting-started.md) と
[SDK のページ](4-sdk/rust.md) の話です。

**先に進む前に `plugin.toml` の 2 つのフィールドを埋めてください。** 雛形は
`author` を空のまま、`description` を汎用的な文言のままにしており、どちらも
あなたのストアカードに表示されます。

<!-- doctest: illustrative reason="a fragment of the scaffolded plugin.toml showing the two fields to edit; a complete manifest is checked by the toml-manifest block in reference/manifest.md" -->
```toml
[plugin]
id = "dice-roller"
name = "Dice Roller"
version = "0.1.0"
description = "An Astra plugin"     # ← what a person reads on the card
author = ""                         # ← fill this in
license = "MIT"                     # ← must be on the registry's SPDX allowlist
```

雛形が書き出す `icon.svg` はプレースホルダーです。差し替え方は
[リストに掲載してもらう §リスト掲載がどう見えるか](5-publish/get-listed.md#あなたのリスト掲載がどう見えるか)
にあります。

## 2 · 動くことを証明する

<!-- doctest: cli -->
```bash
astra-plugin test .
```

これは適合性(conformance)スイートで、あなたのテストファイル内の型に対してでは
なく、**実際のプロセス**として実行されたあなたのプラグインをモックデーモンと
対話させて実行します。判定部分だけ抜粋すると次のとおりです。

<!-- doctest: output from="astra-plugin test ." unrun="starts a real plugin process and runs the conformance suite against it; needs a built plugin" -->
```
  Registered: port 37173, protocol 1, sdk astra-plugin-sdk-rust 0.6.0
  [ok  ] ListTools                required  1 tool(s)
  [ok  ] CallTool                 required  `hello` answered
  [ok  ] OnConfigChanged          optional  accepted
  [ok  ] OnLanguageChanged        optional  accepted
  [ok  ] HealthCheck              required  healthy = true, status = ok
  [ok  ] Shutdown                 required  acknowledged in 42.1ms
  [ok  ] the plugin says something before the daemon gives up: first line on stdout after 837.6µs (the daemon waits 20s, spec/limits.yaml plugin_start_timeout_secs)
  [ok  ] tool schemas parse with an object root: 1 tool schema(s) checked
  [ok  ] config schema parses with an object root: no [config] section — nothing to check
  [ok  ] a call without the daemon's token is refused: HealthCheck without `x-plugin-token` answered UNAUTHENTICATED
  [ok  ] Shutdown is honoured within the grace period: the process exited 42.1ms after Shutdown (grace is 5s, spec/limits.yaml plugin_stop_grace_secs)
  [ok  ] the plugin talked to the daemon: 1 host call(s) reached the daemon: log
  [ok  ] every host call carried the session token: no host call was refused for want of `x-session-token`

  OK: 6 hook(s) exercised, 7 check(s) passed.
```

代わりに実際に動いている Astra の中で動かすには `astra-plugin dev .` を使います
— それが[サイドロード](5-publish/sideload.md)であり、開発中のループであって、
他の誰かにプラグインを渡す方法**ではありません**。

## 3 · リリースワークフローを設定する

YAML を自分で書く必要はありません。1 つのコマンドがやってくれます。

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

このコミット SHA は飾りではありません。これはリリース済みの再利用可能ワークフロー
`plugin-release/v1` が指す先そのものであり、レジストリの root 署名済み
`trust.json` が許可する SHA の 1 つです — 他のワークフローで生成されたビルドは
`E_WORKFLOW_NOT_ALLOWED` で拒否されます。ピンを進めたいときはいつでも `init-ci`
を再実行してください。設定した入力値は保持されます。

**先に進む前に、表示された SHA を確認してください。** それは今日
`plugin-release/v1` が指すコミットでなければならず、それが何かを答えられるのは
リモートだけです: `git ls-remote
https://github.com/mihailinl/AstraPlugins.git refs/tags/plugin-release/v1
'refs/tags/plugin-release/v1^{}'` — 両方の refspec を渡し、リモートが peel 済みの
`^{}` 行を返したときはそちらが勝ちます。これは `init-ci` 自身が尋ねるのと同じ組
です。ピンが食い違っていたら、[CLI をインストールする](install-cli.md)
の `cargo install` の行を再実行し、それから `astra-plugin init-ci` をもう一度
実行してください — ピンを書き換え、入力値は保持されます。既存のファイルはその場で
修復されないため、既存の `release.yml` は再実行するまで古い SHA を保持し続けます。
残りは歴史であり、日付が付いています: `plugin-release/v1` は 2026-08-11 から
2026-08-19 まで注釈付きタグで、コミット `5b8ab22` より古い CLI は GitHub が
コミットを求める場所にそのタグオブジェクト
`dc1a044876926e9cf1170f034e2eab533ec07641` を固定していました。それが、ジョブが
始まる前に `invalid value workflow reference` で実在する著者の最初のリリースを
壊したバグです。今日このタグは軽量タグなので、その SHA を報告するビルドはもう
ありません。

生成されるファイルの中身と、その 3 つの権限それぞれがなぜ必要かについての詳細は
[CI でリリースする](5-publish/release-with-ci.md) にあります。

<!-- doctest: cli -->
```bash
astra-plugin check --strict
```

<!-- doctest: output from="astra-plugin check --strict" unrun="needs a plugin project in the working directory; re-run it in your own plugin" -->
```
Checking plugin at ....
  NOTE: Missing plugin.author
  NOTE: Pin freshness not checked (pass --resolve-pin, or set ASTRA_PLUGIN_WORKFLOW_SHA)
  REGISTRY WARN: B_UNBOUND predicted once this listing needs a binding: there is no .well-known/astra-plugin-owner at the repository root (working tree). From the registry's cutover every first listing needs one, and every listing after the binding deadline; a release without it is refused B_UNBOUND. Mint a token in the panel and run `astra-plugin init-ci --binding <token>` — https://github.com/mihailinl/AstraPlugins/blob/master/docs/en/5-publish/get-listed.md#bind-your-repository
  NOT CHECKED: B_BINDING_UNUSABLE, B_OWNER_CHANGED, B_REPOSITORY_RECYCLED, E_WORKFLOW_NOT_ALLOWED — only the registry can answer these, from the plugins service, GitHub and trust.json
  sections: [plugin], [entry], [capabilities]
  OK: plugin 'dice-roller' v0.1.0 is valid (0 warning(s), 2 note(s), capabilities: tools)
```

`--fix` は機械的に直せるものをすべて修正します。`--resolve-pin` は、あなたの
ワークフローピンが今も最新かどうかを GitHub に問い合わせます。`dev` にも CI にも
チェックを走らせるのにネットワークが不要であるように、デフォルトでは無効です。

## 4 · push する、公開で — 所有権ファイルとともに

<!-- doctest: cli -->
```bash
git init && git add -A && git commit -m "dice-roller 0.1.0"
git remote add origin https://github.com/you/dice-roller
git push -u origin main
astra-plugin init-ci --binding <token>
git add .well-known && git commit -m "Bind this repository to my Minice account" && git push
astra-plugin check --strict
```

最初の 3 行には特別なことは何もありません — 普通のリポジトリです。ただし、
それが何*ではない*かに注意してください: これを push することはプラグインの
公開ではなく、ここで止まってしまったことこそ、このページのきっかけになった
2 件の実際の提出がつまずいたところです。公開されたプラグインにするのは、
次のステップのタグです。

**バインディング行が所有権の証明であり、省略はできません。** push と
`init-ci` の間に、公開を行う Minice アカウントで
https://astra.minice.ai/plugins にサインインし、`you/dice-roller` 用の
バインディングトークンを発行してください — パネルは GitHub でリポジトリを
調べるので、先に push しておく必要があります。`init-ci --binding` は
トークンを、リポジトリのルートにある `.well-known/astra-plugin-owner` の
1 行目として書き込みます。デフォルトブランチにコミットされたそれが、この
リポジトリを代表するのがどのアカウントかをレジストリが知る手段であり、
ビルド証明には言えない唯一のことです。これを省くと、最初の提出は
`B_UNBOUND` で拒否されます。

次のステップでタグを打ったら、`astra-plugin check --tag v0.1.0` がレジストリと
同じようにタグのコミットから行を読み戻します。トークンは公開されていて、どの
リリースも認証しないので、自分で発行していないバインディング行は決して
マージしないでください。それが何を記録し、どれだけ有効で、名前の変更が何を
もたらすかは
[掲載してもらう — リポジトリをバインドする](5-publish/get-listed.md#リポジトリをバインドする)
にあります。

## 5 · タグを打つ — これがリリースです

<!-- doctest: cli -->
```bash
astra-plugin version 0.1.0
git commit -am "release 0.1.0"
git tag v0.1.0
git push && git push --tags
```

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

`astra-plugin version` は `plugin.toml` **と**プロジェクト内の他のすべての
マニフェスト — `Cargo.toml`、`package.json`、`pyproject.toml` — を 1 回の
編集で書き換えるため、それらが食い違うことはありません。現在のバージョンより
順序が下がるバージョンは、`--allow-downgrade` を渡さない限り拒否されます。
Astra はダウングレードのインストールを拒否するため、そのようなリリースは
インストール不可能になってしまうからです。

**タグがリリースプロセスのすべてです。** タグを push すると `release.yml` が
起動し、それがピン留めされた再利用可能ワークフローを呼び出し、それが 3 つの
ジョブを実行します — マニフェストをデータとして読むだけであなたのコードを一切
実行しない `plan` ジョブ、あなたのコードを実行するが書き込みトークンを一切
持たない `build` マトリクス、そしてすべてのダイジェストを自分で再計算し、
自らハッシュした内容を証明する `publish` ジョブです。この分割こそがセキュリティ
特性であり、[CI でリリースする §3](5-publish/release-with-ci.md#3--ci-が行うこと)
に説明があります。

完了すると、あなたの GitHub Release には次のものが付きます。

<!-- doctest: illustrative reason="the asset names a release ends up with; they are produced by GitHub Actions in the author's own repository, so there is no local command that emits this listing" -->
```
dice-roller-0.1.0-linux-x64.astraplugin
dice-roller-0.1.0-windows-x64.astraplugin
dice-roller-0.1.0.sigstore.jsonl
SHA256SUMS.txt
```

Release は、すべてのアセットが添付されて初めて表示されるようになります。Rust
プラグインはプラットフォームごとに 1 ファイル、TypeScript と Python は単一の
`noarch` ファイルになります。

**ワークフローがまったく走らなかった場合**、よくある原因は `on: push: tags:`
と `tag-prefix:` が食い違っていることです — prefix より狭い glob は決して
発火しません。それ以外の失敗パターンは
[CI でリリースする §うまくいかないとき](5-publish/release-with-ci.md#うまくいかないとき)
にあります。

## 6 · リリースを自分で確認する

Astra やレジストリを信用せずとも、誰でもできます。

<!-- doctest: cli -->
```bash
gh release download v0.1.0 --repo you/dice-roller --pattern "*.astraplugin"
gh attestation verify dice-roller-0.1.0-linux-x64.astraplugin --repo you/dice-roller --signer-workflow mihailinl/AstraPlugins/.github/workflows/plugin-release.yml
astra-plugin verify dice-roller-0.1.0-linux-x64.astraplugin
```

`--signer-workflow` は省略できません。あなたの `release.yml` は Astra の
共有リリースワークフローを呼び出すだけで、署名するのはそのワークフロー
です。このフラグがないと `gh` はあなたのリポジトリを署名者とみなし、
正しいファイルでも `Error: verifying with issuer "sigstore.dev"` で失敗します。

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

`astra-plugin verify` は、バンドルが不正なときは **1**、CLI が判定できなかった
とき(例えばファイルが見つからないとき)は **2** で終了します。アーカイブ形式と
検証ツールが拒否すべき内容は [`spec/bundle-v2.md`](spec/bundle-v2.md) にあります。

## 7 · 掲載申請の事前確認をする

<!-- doctest: cli -->
```bash
astra-plugin publish --dry-run
```

これはローカルで実行できるレジストリのチェックをすべて実行し、そのうえで —
重要な半分ですが — レジストリでしかできないチェックを名指しし、まだ証明されて
いないものが何かをあなたに教えます。

<!-- doctest: output from="astra-plugin publish . --dry-run --repo you/dice-roller --tag v0.1.0" unrun="needs a plugin project and a real GitHub release; the flags themselves are checked by the cli block above" -->
```
── only the registry can check these ────────────────────────
  · the build attestation, and that it was produced by the pinned Astra release workflow (a hand-built bundle is refused however good it is)
  · that the attestation's workflow commit is one the registry's trust.json allows (E_WORKFLOW_NOT_ALLOWED)
  · that the release assets are served from your repository's own release namespace
  · the binding verdict: that the token on the binding line at the tagged commit is bound to a Minice account (B_BINDING_UNUSABLE)
  · eligibility: that the account behind the token may publish (B_ACCOUNT_INELIGIBLE)
  · the ids against the identity record: that the repository and its owner are the ones this listing is recorded under (B_OWNER_CHANGED, B_REPOSITORY_RECYCLED)
  · that the id and display name do not collide with a listed plugin
  · that the licence is on the registry's SPDX allowlist
  · that the version is strictly newer than the listed one
  · the declared-vs-called host RPC scan

  All of them are described in the registry's docs/BOT-CHECKS.md, with the exact code
  each failure produces. Through the panel, a release that passes them publishes at
  once, marked as not reviewed by Astra moderators; only a change of hands on a listing
  that already exists waits for a moderator. The rules are docs/POLICY.md.
```

このリストの中で、あなた自身の作業が決めるものはバインディングの判定であり、
それは [ステップ 4](#4--push-する公開で--所有権ファイルとともに)で行いました。
残りは、ワークフローがビルドしたリリースにタグを打ったことから導かれます。

## 8 · 1 回だけ提出する

**これを実行する前に**、レジストリとまったく同じやり方で、タグから
バインディング行を読み戻してください。このページで、他のすべてを正しく
やっていても失敗しうる唯一のチェックです:

<!-- doctest: cli -->
```bash
astra-plugin check --tag v0.1.0
astra-plugin publish
```

`publish` はパネルの**提出ページ**を、リポジトリとタグを記入済みの状態で
ブラウザに開きます。何もアップロードせず、資格情報も一切保持しません —
`astra-plugin login` はなく、シェル履歴に残るトークンもなく、連携すべき
キーリングもありません。あなたが、リポジトリのバインドされた Minice
アカウントでサインインして提出するまで、ページは何も提出しません。
`--print-url` はブラウザを開く代わりにリンクを表示します:

<!-- doctest: output from="astra-plugin publish . --print-url --repo you/dice-roller --tag v0.1.0" unrun="needs a plugin project in a bound git repository; the flags themselves are checked by the cli block above" -->
```
dice-roller 0.1.0 — submission for you/dice-roller@v0.1.0, in the panel

  Bound: `astra-binding: k3Vq9ZtW2xLr8NfBcY5pHd` is line 1 of the owner file at HEAD. Submit in the
  panel signed in to the Minice account that minted that token. The page fills itself
  in from this link and submits nothing until you do. The registry reads the tag's
  commit, not HEAD — `astra-plugin check --tag v0.1.0` reads it the same way.

https://astra.minice.ai/plugins/_/submit?repo=you/dice-roller&tag=v0.1.0
```

提出が運ぶのは **2 つの事実** です: ソースリポジトリ(`you/dice-roller`)と
リリースタグ(`v0.1.0`)。それ以外はすべて証明済みのバンドルから読み取られ
ます。バンドル内のすべては証明によってカバーされており、フォームに入力された
どんなものよりも厳密に価値があるからです。

## 9 · そのあと何が起きるか

各コードを含む詳細: [掲載してもらう §提出後に何が起きるか](5-publish/get-listed.md#3--提出後に何が起きるか)。
短く言えば: パネルが提出の状態を表示し、同じ節目が通知としても届きます —
Minice アカウントの検証済みメールアドレスとパネルに、そして Telegram には
それを連携している場合にのみ届きます。

| 結果 | 意味 | 誰が関わるか |
|---|---|---|
| **公開** | コミットされ、その後、署名済みカタログに入る | 誰も関わらない |
| **保留** | レジストリが自動で下す資格のない判断 | モデレーター、パネルで |
| **拒否** | チェックが失敗した | あなた: 直してから、コードの指示どおりパネルで Recheck するか、タグを打ち直す |

**最初の掲載は保留されません。** 自動チェックをすべて通過したリリースはすぐ
に公開され、Astra のモデレーターがレビューしていないという印が付きます。印に
対応した Astra のリリース以降、モデレーターがそのバージョンをレビューするま
で、ユーザーには警告が表示されます。それより古い Astra のリリースは何も表示
しません。モデレーターを待つのは、すでに存在する掲載の持ち主が替わる場合だけ
で、モデレーターがパネルで承認または却下し、待っている間あなたは何もしません。
ルールはレジストリの `docs/POLICY.md` が公開しています。

## 10 · それ以降のすべてのリリース

何もありません。タグを打てば、あとは CI がやります。レジストリは掲載済みの
プラグインの新しいタグを自分で検出し、パネルがその状態を表示します。

<!-- doctest: cli -->
```bash
astra-plugin version 0.2.0
git commit -am "release 0.2.0"
git tag v0.2.0 && git push --tags
```

提出するものも、ping するものもありません。現れないリリースは、パネルの
あなたのプラグインのページに、その状態と理由とともに載っています。

## 何が信頼を確立するか

`astra-plugin build` がここにリンクしているため、そのリンクが動かなくなるまでは
この見出し(アンカー)に答えを置いておきます。

**あなたが持つどんな鍵でもありません。** `astra-plugin keygen` と
`astra-plugin sign` は任意の第 2 要素を生成します — GitHub アカウントの乗っ取り
に対して有用です。なぜならその鍵は、盗まれた GitHub セッションが存在し得ない
場所にあるからです。しかし Astra はそれをあなたの鍵に対して検証するわけでは
ありません。デーモンは ZIP 内の `SIGNATURE`/`PUBKEY` ペアを *固定された Astra
発行者鍵* に対して検証するため、自分の鍵で署名したバンドルは、未署名のものと
まったく同じように信用されません。このコマンドと、それが書き込むフォーマットの
項目は、いずれも廃止されつつあります。

**Astra が実際に判断材料にしているのは**、ファイル全体の SHA-256 を副署名する
レジストリレコードと、そのバイト列がどのワークフローの、どのコミットの、どの
リポジトリから生成されたかを示す GitHub のビルド証明です — これはデーモンでは
なく、取り込み(ingest)時にレジストリの bot によってチェックされます。

**今日、このチェーンがどこまで固定されているか。** ルートキーは両側に存在
します。`astra-registry/registry/v1/root.json` は `"status": "provisioned"`
と 2 つの Ed25519 キーを持っており、デーモンの `PRODUCTION_ROOT_KEYS` にも
同じ 2 つがコンパイルされて含まれています。`registry/v1/trust.json` は今では
`astra-root-2026a` によって署名されており、インデックス署名キー
`astra-index-2026a` に委譲しています — これはレジストリ自身の
`node tools/sign-trust.mjs --verify registry/v1/trust.json` で検証済みであり、
これは同時に、bot が証明として受け入れる再利用可能ワークフローの SHA も
出力します — 2026-08-19 にタグが動いて以来、2 つあります:
`plugin-release/v1` が今指しているコミットと、その前に指していたコミット
です。2026-09-20 以降、クライアントに配信されるカタログはその鍵で署名されて
います。レジストリの `main` にコミットされたコピー、`registry/v1/index.json`
と `revocations.json` は意図的に `"signatures": []` を持っており、これを読む
クライアントはありません。Pages が配信する撤回リストも署名されているので、
失効は強制されています。ここでは、まだ実装されていない保証を約束
しているものは何もありません。[セキュリティモデル](1-orientation/security.md)
と [`spec/registry-index.md` §0.1](spec/registry-index.md) を参照してください。

**どれも、コードが安全であるとは言っていません。** プラグインはあなたのフル
ユーザー権限を持つネイティブプロセスであり、サンドボックスはありません。
リスト掲載は安全性のレビューではありません。モデレーターがレビュー済みの印を
付けたバージョンも同じです。その印が言うのは、モデレーターがそのバージョンを
読んだということだけです。レジストリ自身のポリシーもそう明言しています。

---

## プラグインがマシンに届く他の 2 つの方法

どちらも開発者向けで、どちらも代償があり、**どちらも公開ではありません**。

- [ローカルの `.astraplugin` ファイルをインストールする](5-publish/local-install.md)
  — 帯域外で受け取ったバンドル。マニフェストが何を要求していても、4 つの
  パーミッションは無条件で拒否されます。
- [ソースディレクトリをサイドロード](5-publish/sideload.md) — 開発ループ用です。開発者モードが必要で、未署名コードをユーザーの全権限で実行し、許可済みソースの保存された有効状態を復元します。

## 関連ページ

- [CLI をインストールする](install-cli.md) — このページのすべてのコマンドの出どころ
- [CI でリリースする](5-publish/release-with-ci.md) — ワークフローの全容
- [リストに掲載してもらう](5-publish/get-listed.md) — 提出とその後
- [バージョニング](versioning.md) — 番号の意味と非推奨期間の長さ
- [`spec/bundle-v2.md`](spec/bundle-v2.md) · [`spec/registry-index.md`](spec/registry-index.md)
