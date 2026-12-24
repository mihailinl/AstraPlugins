> **これは翻訳です。** 正式な情報源は [docs/en](../../en/5-publish/release-with-ci.md) です。内容に食い違いがある場合は英語版が優先されます。

# CI でリリースする

このページの内容は次のページに移りました: [プラグインを公開する](../publishing.md)。

このページは、`astra-plugin init-ci --reusable` が呼び出す共有ワークフローのリファレンスです。

## CI が行うこと

このセクションは、`.github/workflows/plugin-release.yml` が、
`plugin-release/v1` が指すコミットの `master` において、このリポジトリ
内でどう書かれているかを説明します — それがあなたの `release.yml` が
呼び出すコミットです。

3 つのジョブがあり、この分割こそがセキュリティ特性です。

| ジョブ | あなたのコードを実行するか | 書き込みトークンを持つか | 何をするか |
|---|---|---|---|
| **plan** | **しない** | 持つ | Python の `tomllib` で `plugin.toml` を*データ*として読み、タグ == バージョンをチェックし、ビルドマトリクスを決め、ドラフトリリースを作成する |
| **build**(マトリクス) | する | **持たない** | `astra-plugin check --strict`、`astra-plugin build`、検証、展開、glibc の下限と TypeScript バンドルの自己完結性をアサートする |
| **publish** | しない | 持つ | すべてのダイジェストを自分で再計算し、`SHA256SUMS.txt` を書き、証明し、アップロードし、リリースのドラフトを解除する |
| **notify** | しない | **持たない** — `id-token: write` のみ | Release が公開されたら Astra レジストリに一度だけ知らせる（再試行なし）。実行を失敗させることはない |

`plan` はリポジトリの外にある何も実行しません — サブモジュールなし、
`.git/config` に永続化される資格情報なし。`build` はあなたの
`build.rs` とあなたのライフサイクルスクリプトを実行しますが、盗まれる
トークンを持ちません。`publish` はアーティファクトをダウンロードし、
自分でハッシュを取り、自分がハッシュしたものを証明します。

マトリクスはあなたのプラグインの言語から決まります: Rust には
`linux-x64` + `windows-x64` + `macos-arm64`、TypeScript と Python には単一の `noarch`
の脚です。

Rust では、`plugin.toml` の `[platform] os` がこれを絞り込みます。`os = ["windows"]` なら `windows-x64` だけ、`os = ["linux", "macos"]` なら `linux-x64` と `macos-arm64` をビルドし、`os` が無いか空なら 3 つすべてをビルドします。値は `linux`、`windows`、`macos` のいずれかで、それ以外はビルドが始まる前に `plan` でリリースを止めます。TypeScript と Python のプラグインは、すべてのシステムに提供される単一の `noarch` バンドルになります。ただし `os` に含まれないシステムがある場合は、書かれたシステムごとに 1 つずつバンドルが作られ、それ以外のシステムには提供されません。

### レジストリへの通知: `notify`

Release が公開されると、`notify` は Minice のプラグインサービスへリクエストを
1 回送ります。中身は、オーディエンス
`https://api.minice.ai/plugins/v1/author` 向けに発行された GitHub の
OIDC トークンと、固定のボディ
`{"schema":"astra.plugins.author-wake/1"}` だけです。タグ・
リポジトリ・コミットは、トークン自身の署名済みクレームとしてのみサービスに
届きます。これでレジストリは、次に見に来るときではなく、すぐにあなたのタグに
取りかかります。

- **リリースを失敗させることはありません。** 拒否・障害・タイムアウトのどれでも
  ジョブは緑で終わり、ログに出るのは HTTP ステータスと、応答のスキーマか拒否
  トークンだけです。
- 持つのは `id-token: write` だけで、チェックアウトもダウンロードもせず、
  あなたのコードを一切実行しません。`release.yml` は証明のためにすでに
  `id-token: write` を付与しているので、変更は不要です。
- フォーク、プライベートまたは内部リポジトリ、タグの push 以外で始まった実行
  からは何も送りません。
- `with:` の下に `wake-registry: false` を書くと通知は止まります。それでも
  レジストリは後で自分でタグを見つけます。

### Release に何が付くか

| アセット | |
|---|---|
| `<id>-<version>-linux-x64.astraplugin` | プラットフォームキーごとに 1 つ |
| `<id>-<version>-windows-x64.astraplugin` | |
| `<id>-<version>-macos-arm64.astraplugin` | `macos-15` でビルド。ビルドは arm64 Mach-O と有効なコード署名を検査します |
| `<id>-<version>.sigstore.jsonl` | 証明バンドル。GitHub へのネットワークがないユーザーでも確認できるように |
| `SHA256SUMS.txt` | レジストリが記録するのと同じダイジェスト |

Release は、すべてのアセットが添付されて初めて表示されるようになります。

### 再現性

`astra-plugin build --reproducible` は決定論的なパッキングをアサート
します: ソートされたエントリ、固定された mtime、固定された圧縮レベル。
同じ入力からの 2 回のビルドは同じ sha256 を生成します。CI はすべての
リリースで再現性のカナリアを実行しており、これがサードパーティによる
再ビルドを意味あるものにしています。

## うまくいかないとき

| 症状 | 原因 |
|---|---|
| ワークフローがまったく開始しない | `on: push: tags:` と `tag-prefix:` が食い違っている。prefix より狭い glob は決して発火しない |
| 「tag does not match the manifest version」 | タグを打つ前に `astra-plugin version <v>` を実行してコミットしてください |
| Linux ビルドがヘッダーの欠落で失敗する | 呼び出し側ワークフローで `linux-packages: "libasound2-dev pkg-config"` を設定してください |
| バンドルが未証明である | リポジトリがプライベートです |
| 初回起動時の `MODULE_NOT_FOUND` | バンドラが追跡できなかった TypeScript の依存関係です。CI はこれに対してアサートします; バンドラの externals を確認してください |
| ユーザーのマシンでの glibc エラー | アーカイブ内の何かが `GLIBC_2.39` より新しいシンボルを必要としています。CI はこれもアサートします |
| どのジョブも始まる前の `invalid value workflow reference` | ピンが `plugin-release.yml` を持たないコミットを名指ししています。`astra-plugin init-ci` を再実行して `plugin-release/v1` に再ピンしてください |

さらに: [トラブルシューティング](../6-operate/troubleshooting.md)。
