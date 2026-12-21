> **これは翻訳です。** 正式な情報源は [docs/en](../../en/reference/cli.md) です。内容に食い違いがある場合は英語版が優先されます。英語版のページは `tools/docgen/cli.py` が生成しています。この翻訳は生成物ではなく手作業で保守されているスナップショットなので、英語版が再生成されたら手作業で訳し直してください。

# CLI リファレンス

`astra-plugin 0.5.0`。以下のすべてのフラグはバイナリから読み取られた
ものであるため、このページが存在しないオプションを説明することは
あり得ません。出典は
[`astra-plugin-cli/src/main.rs`](../../../astra-plugin-cli/src/main.rs)
です。

Astra Plugin Development CLI

## どこでも共通

| オプション | 説明 |
|---|---|
| `--json` | 人間向けの出力の代わりに 1 つの JSON ドキュメントを出力します。進捗行は抑制されるため、パイプに流しても安全です |
| `-h, --help` | ヘルプを表示 |
| `-V, --version` | バージョンを表示 |

## コマンド

| コマンド | エイリアス | 何をするか |
|---|---|---|
| [`new`](#astra-plugin-new) | `create` | テンプレートから新しいプラグインプロジェクトを作成します |
| [`dev`](#astra-plugin-dev) | — | 開発モードでプラグインを起動します(実行中の Astra へのサイドロード + ホットリロード) |
| [`build`](#astra-plugin-build) | — | プラグインを配布可能な .astraplugin バンドルにビルドします |
| [`sign`](#astra-plugin-sign) | — | ビルド済みバンドルに、廃止予定の ZIP 内 SIGNATURE/PUBKEY ペアを追加します |
| [`verify`](#astra-plugin-verify) | — | ビルド済みの .astraplugin バンドルを検証し、そのダイジェストを出力します |
| [`test`](#astra-plugin-test) | — | 実際のプラグインプロセスに対して適合性スイートを実行します |
| [`doctor`](#astra-plugin-doctor) | — | プラグインが起動しないときに尋ねられるすべての質問に、1 つのコマンドで答えます: ツールチェーン、デーモン、マニフェスト、エントリポイント、パーミッション、プラットフォームブロック、リリースワークフロー |
| [`logs`](#astra-plugin-logs) | — | プラグインを spawn したデーモンから、その出力を読みます |
| [`check`](#astra-plugin-check) | `validate` | プラグインのマニフェスト、設定スキーマ、リリースワークフローをチェックします |
| [`init-ci`](#astra-plugin-init-ci) | — | Astra の再利用可能ワークフローのコミットにピン留めされた .github/workflows/release.yml を書き出します。ピンを更新するには再実行してください; 入力値は保持されます |
| [`version`](#astra-plugin-version) | — | plugin.toml と他のすべてのマニフェストのバージョンを一度に設定します |
| [`publish`](#astra-plugin-publish) | — | このバージョンをリリースして提出する: 確認、タグ付け、待機、提出 |
| [`keygen`](#astra-plugin-keygen) | — | `astra-plugin sign` が使う任意の Ed25519 鍵ペアを生成します |

### `astra-plugin login` は存在しません

**`login` は存在しません。** プラグインを掲載してもらうことは、作者が
すでにサインインしているブラウザを経由します — レジストリは GitHub
Release から証明済みのバンドルを読み取り、それぞれをゼロから検証する
ため、提出はリポジトリとタグだけを運び、それ以外は何も運びません。
つまり、連携すべきキーリングも
なく、漏洩し得る資格情報ファイルもなく、シェル履歴に残るトークンも
ありません。ここでの `login` は、誰も求めていないものを保持するために
構築された資格情報ストアになってしまいます。

**2026-09-24 に修正、CLI 0.4.0(契約 ROLL-47 の行 C3)。** この段落は以前、
「作成すべき第 2 のアカウントもなく」とも述べていましたが、このリリースから
それは事実ではありません。リポジトリは `publish:plugin` を持つ Minice
アカウントに(契約 4.0.0、2026-10-10 以降)バインドされるようになりました。
作者はそのアカウントでサインインしたパネルで
バインディングトークンを発行し、`init-ci --binding <token>` がそれをオーナー
ファイルに書き込みます。残りはそのままで、それを保っているのは C26 です。この
CLI には今も `login` がなく、資格情報を保存せず、どのサービスも呼び出しません。
トークンはファイル内の公開テキストであり、パネルは `publish` が作者自身の
ブラウザで開くページです。

**2026-12-01 追記、エージェントキー(契約 6.46.0、ID-78)。** このバージョンから、最後の一文には例外が一つあります。それはユーザーが `--agent-key` で求め、キーを `ASTRA_AGENT_KEY` か stdin で渡したときだけです。そのとき、そしてそのときだけ、CLI は二つのサービスを呼び出します。minice-id でキーを最長 5 分のアクセストークンと交換し、プラグインサービスでキーにできる二つのことのどちらか — バインディングの発行(`init-ci --agent-key`)かリリースの提出(`publish --agent-key`) — を行います。それでも何も保存しません。キーファイルも、トークンのキャッシュも、ログインもありません。両方の呼び出しとキーの扱いは `src/agent_key.rs` にあり、C26 は HTTP クライアントをこの一つのファイルに限っています。キーがなければ、上の記述はすべてそのまま正しいままです。

## astra-plugin new

`astra-plugin create` とも綴られます。

テンプレートから新しいプラグインプロジェクトを作成します

```
Usage: astra-plugin new [OPTIONS] <NAME>
```

**引数**

| 引数 | 説明 |
|---|---|
| `<NAME>` | プラグイン名(小文字、ハイフン可) |

**オプション**

| オプション | 説明 |
|---|---|
| `-l, --lang <LANG>` | プログラミング言語(デフォルト `rust`) |
| `-t, --template <TEMPLATE>` | これがどんな種類のプラグインか。ケーパビリティとサンプルコードを選びます; `--capabilities` はそれが含意するケーパビリティ集合を上書きします(デフォルト `tool`; `tool`、`tts`、`stt`、`stt-streaming`、`ai-provider`、`ui`、`desktop-widget`、`native-widget`、`action-trigger`、`client`、`blank` のいずれか) |
| `--ui <UI>` | バックエンド言語から独立したフロントエンド（既定 `vanilla`; `vanilla`, `react`） |
| `-c, --capabilities <CAPABILITIES>` | ケーパビリティ(カンマ区切り: tools, tts, stt, wakeword, ai_provider, web_search, client, actions, triggers, ui_contributions, event_handlers, dom_access)。--template が含意するものを上書きします |
| `-o, --output <OUTPUT>` | 出力ディレクトリ(デフォルト: ./<name>) |

## astra-plugin dev

開発モードでプラグインを起動します(実行中の Astra へのサイドロード + ホットリロード)

```
Usage: astra-plugin dev [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | デーモンの gRPC アドレス。デフォルトは実行中のデーモンが <config>/daemon.port に書いたポート、それがなければ 127.0.0.1:32000 |
| `--standalone` | デーモンに頼む代わりにプラグインプロセスを直接 spawn します。この方法ではプラグインは Astra に登録できません — 出力される注記を参照してください |

## astra-plugin build

プラグインを配布可能な .astraplugin バンドルにビルドします

```
Usage: astra-plugin build [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `-o, --output <OUTPUT>` | 出力ファイルパス。デフォルトは <id>-<version>-<target>.astraplugin であり、これは公開されるバンドルが持たなければならない名前です — target の部分はレジストリのプラットフォームキーです |
| `--target <TARGET>` | このバンドルの対象プラットフォーム: linux-x64、windows-x64、macos-arm64、または noarch。デフォルトはネイティブプラグインではホスト、TypeScript/Python では noarch |
| `--reproducible` | 決定論的なパッキングをアサートします: ソートされたエントリ、mtime 1980-01-01、固定された圧縮レベル。同じ入力からの 2 回のビルドは同じ sha256 を生成します |
| `--all-targets` | Astra が動くあらゆる場所でこのプラグインがインストール可能になるために必要なすべてのバンドルをビルドします。TypeScript と Python は 1 ファイル(noarch); Rust はプラットフォームごとに 1 ファイルで、それぞれ自身の `cargo build --target` から生成されます |

**隠しオプション: `--no-sign`。** 受け付けられますが、`--help` には
表示されません(`#[arg(hide = true)]`)。非推奨の no-op です: `build`
は決して署名しません。ピン留めされたリリースワークフローがこれを渡す
ため保持されており、このフラグを削除するとすでに公開されているすべて
の作者のワークフローが壊れてしまいます。フォーマットの旧ペアとともに
削除されます。

## astra-plugin sign

ビルド済みバンドルに、廃止予定の ZIP 内 SIGNATURE/PUBKEY ペアを追加します。

任意の第 2 要素であり、信頼のシグナルではありません: Astra は ZIP 内
のペアを固定された Astra 発行者鍵に対してチェックするため、自分の鍵で
署名したバンドルは、未署名のものとまったく同じように信用されません。
Astra にプラグインをインストールさせるのは、sha256(ファイル全体) に
副署名するレジストリレコードです。このコマンドと、それが書き込む
フォーマットの項目は、いずれも将来のリリースで削除されます。

```
Usage: astra-plugin sign [OPTIONS] <FILE>
```

**引数**

| 引数 | 説明 |
|---|---|
| `<FILE>` | 署名する対象の .astraplugin、その場で |

**オプション**

| オプション | 説明 |
|---|---|
| `--key <KEY>` | ~/.astra/plugin-keys/private.key の代わりに、このパスから Ed25519 のシードを読みます。パスであって、鍵そのものではありません |

## astra-plugin verify

ビルド済みの .astraplugin バンドルを検証し、そのダイジェストを出力します

```
Usage: astra-plugin verify [OPTIONS] <FILE>
```

**引数**

| 引数 | 説明 |
|---|---|
| `<FILE>` | .astraplugin ファイルへのパス |

## astra-plugin test

実際のプラグインプロセスに対して適合性スイートを実行します。

デーモンが起動するのと同じ方法でプラグインを起動し、
PluginHostService を提供するモックデーモンに対して、マニフェストの
ケーパビリティが含意するすべての受信側フックを呼び出します。
`spec/hooks.yaml` が `required` とマークするフックは UNIMPLEMENTED を
返してはいけません; `optional` なフックはそれが許されます。なぜなら
UNIMPLEMENTED はプロトコルにおける「このフックは存在しない」という
言い方だからです。

```
Usage: astra-plugin test [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--no-build` | 先にビルドする代わりに、すでにビルドされているものを使います |
| `--report <REPORT>` | 機械可読な適合性レポートをここに書き込みます |

## astra-plugin doctor

プラグインが起動しないときに尋ねられるすべての質問に、1 つのコマンドで答えます: ツールチェーン、デーモン、マニフェスト、エントリポイント、パーミッション、プラットフォームブロック、リリースワークフロー

```
Usage: astra-plugin doctor [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)。plugin.toml がない場合、プロジェクトのチェックはスキップされます(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--daemon-addr <DAEMON_ADDR>` | 探査するデーモンの gRPC アドレス |

## astra-plugin logs

プラグインを spawn したデーモンから、その出力を読みます

```
Usage: astra-plugin logs [OPTIONS] [PLUGIN_ID]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PLUGIN_ID]` | プラグイン id。デフォルト: --path にあるマニフェストの plugin.id |

**オプション**

| オプション | 説明 |
|---|---|
| `--path <PATH>` | id が指定されなかったときに plugin.toml を探す場所(デフォルト `.`) |
| `--daemon-addr <DAEMON_ADDR>` | デーモンの gRPC アドレス |
| `-n, --lines <LINES>` | テールとして要求する行数(デフォルト `200`) |
| `-f, --follow` | Ctrl+C まで問い合わせを続けます |

## astra-plugin check

`astra-plugin validate` とも綴られます。

プラグインのマニフェスト、設定スキーマ、リリースワークフローをチェックします

```
Usage: astra-plugin check [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--strict` | 警告をエラーとして扱います |
| `--fix` | 機械的に適用できる修正を適用し、再チェックします。証明できるものだけを書き換えます; それ以外はすべて引き続き報告されます |
| `--resolve-pin` | リリースワークフローのピンが最新かどうかを GitHub に尋ねます。デフォルトでは無効です: `astra-plugin dev` はすべての起動時に `check --strict` を実行し、リリースワークフローは ASTRA_PLUGIN_WORKFLOW_SHA を通じて何から実行されているかをチェックに伝えるため、どちらもネットワークを必要としません |
| `--tag <TAG>` | 作業ツリーの代わりに、このタグのコミットからバインディング行を読みます。レジストリと同じく、`plugin-dir` が何であれリポジトリのルートの `<tag>^{commit}` を読みます。ローカルの git のみ |

## astra-plugin init-ci

Astra の再利用可能ワークフローのコミットにピン留めされた .github/workflows/release.yml を書き出します。ピンを更新するには再実行してください; 入力値は保持されます

```
Usage: astra-plugin init-ci [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--ref <WORKFLOW_REF>` | ピン留めする 40 桁 16 進数のコミット(そのまま使われ、ネットワークは使いません)、または解決すべき ref 名。デフォルト: リリース済みワークフローのタグ、なければデフォルトブランチの先端 |
| `--linux-packages <LINUX_PACKAGES>` | linux-packages 入力を設定します。例: "libasound2-dev pkg-config"。省略した場合、既存ファイルの値が保持されます |
| `--offline` | ネットワークに一切触れません: ファイルにすでにあるピンを保持します |
| `--reusable` | Write the caller of the Astra reusable workflow, pinned to a commit of it, instead of a workflow you own. Re-run it to upgrade the pin; it keeps your inputs. A file that already calls the reusable workflow stays that way on a re-run without this flag |
| `--binding <TOKEN>` | リポジトリのルートの `.well-known/astra-plugin-owner` の 1 行目に `astra-binding: <TOKEN>` を書き込み、大文字小文字を問わず以前のバインディング行をすべて削除し、それ以外は何もしません。TOKEN はパネルが発行したものです。ネットワークは使いません |
| `--agent-key` | エージェントキーで `origin` リポジトリのバインディングトークンを発行し、`--binding` と同じようにその行を書きます。値は取りません: キーは ASTRA_AGENT_KEY から、なければ標準入力の 1 行から読みます。minice-id とプラグインサービスを呼び出します(ASTRA_ID_URL、ASTRA_PLUGINS_URL で上書き) |

## astra-plugin version

plugin.toml と他のすべてのマニフェストのバージョンを一度に設定します

```
Usage: astra-plugin version [OPTIONS] <VERSION> [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `<VERSION>` | 新しいバージョン、厳密な semver で、先頭の 'v' なし |
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--allow-downgrade` | 現在のものより順序が下がるバージョンを許可します。Astra はダウングレードのインストールを拒否するため、そのようなリリースはインストール不可能です |

## astra-plugin publish

このバージョンをリリースして提出する: 確認、タグ付け、待機、提出。

ローカルの確認を実行し、origin にタグがなければ HEAD にタグを付けてそのタグだけをプッシュし（先に確認を求めます）、あなたのワークフローが作る GitHub Release を待ってから、パネルの提出ページを開きます。コミットもブランチのプッシュもせず、タグを移動することもありません。再実行すれば続きから進みます。バンドルはアップロードしません。レジストリが GitHub Release から読み取り、それぞれを検証します。提出は、リポジトリがバインドされている Minice アカウントでサインインしてパネルで行います。エージェントキーを使う場合は CLI が代わりに提出し、キーはその実行の間だけ保持します。

```
Usage: astra-plugin publish [OPTIONS] [PATH]
```

**引数**

| 引数 | 説明 |
|---|---|
| `[PATH]` | プラグインディレクトリへのパス(デフォルト: カレントディレクトリ)(デフォルト `.`) |

**オプション**

| オプション | 説明 |
|---|---|
| `--dry-run` | ローカルで実行できるレジストリのチェックをすべて実行し、レジストリでしかできないものを名指しし、そこで止まります |
| `--notify` | もう必要なく、次のマイナーリリースで削除されます: レジストリは新しいタグを自分で検出します。そう表示してから、同じ提出ページを開きます |
| `--repo <REPO>` | `owner/name` としてのソースリポジトリ。デフォルト: `origin` リモート |
| `--tag <TAG>` | リリースタグ。デフォルト: プラグインのタグプレフィックスにそのバージョンを加えたもの |
| `--print-url` | 提出ページの URL を表示するだけです。確認、タグ、プッシュ、待機、ブラウザーはありません |
| `--yes` | 確認せずにタグ付けとプッシュを行います。端末がない環境では必須です |
| `--no-wait` | GitHub Release を待たず、すぐに提出へ進みます |
| `--timeout <MINUTES>` | GitHub Release を待つ時間（分、デフォルト `30`） |
| `--agent-key` | パネルを開く代わりに、エージェントキーでリリースを提出します。値は取りません: キーは ASTRA_AGENT_KEY から、なければ標準入力の 1 行から読みます。変数だけでは提出しません。minice-id とプラグインサービスを呼び出します(ASTRA_ID_URL、ASTRA_PLUGINS_URL で上書き)。--dry-run が優先され、ネットワークは使いません |

## astra-plugin keygen

`astra-plugin sign` が使う任意の Ed25519 鍵ペアを生成します。

公開するのにこれは不要です: `build` はこれを読みませんし、Astra の
信頼は sha256(ファイル全体) に対するレジストリレコードから来るもので
あり、あなたが持つどんな鍵からでもありません。

```
Usage: astra-plugin keygen [OPTIONS]
```

**オプション**

| オプション | 説明 |
|---|---|
| `--force` | 既存の鍵ペアを上書きします |
