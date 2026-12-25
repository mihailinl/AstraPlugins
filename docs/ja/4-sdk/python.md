> **これは翻訳です。** 正式な情報源は [docs/en](../../en/4-sdk/python.md) です。内容に食い違いがある場合は英語版が優先されます。

# Python SDK

PyPI 上の `astra-plugin-sdk`。`Plugin` をサブクラス化し、メソッドを
デコレートし、実行します。

<!-- doctest: illustrative reason="a requirements.txt fragment; the scaffold that contains it is what the python-plugin blocks below are executed against" -->
```
astra-plugin-sdk>=0.6,<0.7
grpcio>=1.60.0
grpcio-tools>=1.60.0
protobuf>=4.25.0
```

Python プラグインは **`noarch`** としてパッケージ化されます: すべての
プラットフォームに対して 1 つのバンドルです。その `[entry]` は
`command = "python"`、`args = ["-m", "src.plugin"]`、
`runtimes = ["python"]` です。

## プラグインの形

<!-- doctest: python-plugin -->
```python
"""Timer — an Astra plugin."""

from astra_plugin_sdk import BadArguments, Plugin, TriggerTypeDef, tool


class Timer(Plugin):
    """Start countdowns from chat."""

    @tool("Start a countdown. Use it when the user asks to be reminded in N minutes.")
    async def start_timer(self, minutes: int, label: str = "") -> str:
        # The signature IS the schema. `minutes` is required because it has no
        # default; `label` is optional because it has one; the type hints become
        # the JSON types the model is shown.
        if minutes <= 0:
            raise BadArguments("give me at least a minute")
        await self.log_info(f"timer for {minutes}m")
        await self.fire_trigger("timer_started", {"minutes": minutes, "label": label})
        return f"timer set for {minutes} minutes"

    async def get_trigger_types(self) -> list[TriggerTypeDef]:
        return [TriggerTypeDef(type="timer_started", label="Timer started")]


if __name__ == "__main__":
    Timer().run()


# ── tests ─────────────────────────────────────────────────────────────────────
# Plain `def test_*` functions: the harness is synchronous on purpose, so a
# plugin's test suite needs no pytest-asyncio, no event-loop fixture and no
# "coroutine was never awaited" to decode.

def test_it_starts_a_timer():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=5)
        assert result.unwrap() == "timer set for 5 minutes"

        fired = h.host.fired_triggers("timer_started")
        assert len(fired) == 1
        assert fired[0].payload["minutes"] == 5


def test_zero_minutes_is_a_bad_argument():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        result = h.call_tool("start_timer", minutes=0)
        assert not result.success
        assert result.code == "BAD_ARGUMENTS", result.code


def test_the_tool_is_registered_under_the_name_the_daemon_uses():
    from astra_plugin_sdk.testing import Harness

    with Harness(Timer()).start() as h:
        assert h.tool_names() == ["start_timer"]
        h.assert_schema_accepts("start_timer", "minutes", "label")
```

## デコレータ

| | |
|---|---|
| `@tool("description")` | モデルが呼び出せる関数です。パラメータがスキーマになります |
| `@action("label", icon_svg="…")` | コマンドエディタ内のステップと、そこでまとうグリフです |
| `@trigger("label", icon_svg="…")` | トリガー種別と、そのグリフです |
| `@ui_call` | プラグイン自身の UI iframe が呼び出せるメソッドです |
| `@ui_page` · `@ui_slot` · `@ui_effect` · `@ui_overlay` · `@ui_inject` | **クラス**デコレータです。バンドルの `ui/` ディレクトリ、あるいはプラグインが提供する URL から配信される UI コントリビューションを登録します |
| `Field(...)` | 1 つのパラメータのスキーマ — 説明、範囲、enum — を絞り込みます |

**ステップがまとうグリフ。** `@action` や `@trigger` の `icon_svg`
は、キャンバス上、パレット内、そしてステップの設定ヘッダーでユーザーが目にする
ものです。パス文字列ではなく、SVG マークアップ全体を渡してください。`viewBox` を
与え、`width`/`height` は指定しないこと（サイズは Astra が決め、この三つの面は同じ
大きさではありません）。そして `currentColor` で描き、各面がアイコンに与える色に
従わせます。マークアップは描画前にサニタイズされ、スクリプト・イベントハンドラ・
外部参照は拒否されるのではなく取り除かれるので、単純な線画にとどめてください。
省略してもステップは描画されます。プラグイン自身のアイコンに、次いで汎用の
プラグインマークにフォールバックします。

それ以外はすべて `Plugin` に対するオーバーライドです: `tts_synthesize`、
`tts_list_voices`、`tts_config_fields`、`stt_transcribe`、
`stt_transcribe_stream`、`stt_get_languages`、`stt_load` /
`stt_unload` / `stt_load_state`、`ai_complete`、`get_action_types`、
`execute_action`、`get_trigger_types`、`get_ui_contributions`、
`handle_ui_call`、`on_config_changed`、`on_language_changed`、
`on_active_triggers`、`on_shutdown`、`health_check`。

## Astra への呼び出し

`Plugin` 上の便利メソッド — `self.log_info`、`self.log_warn`、
`self.log_error`、`self.fire_trigger(type, payload_dict)`、
`self.push_to_ui(event, payload_dict)` — と、それ以外のすべては
`self.host` 上にあります:

| `self.host.…` | パーミッション |
|---|---|
| `log(level, message)` · `get_config()` · `get_daemon_info()` | なし |
| `fire_trigger(type, payload_json)` | `fire_trigger` |
| `set_variable(name, value, scope="session")` | `set_variable` |
| `subscribe_events(types, exclude_source_id="")` | `subscribe_events` |
| `push_to_ui(event, payload_json)` | `push_to_ui` |
| `send_chat_message(text, …)` | `send_chat_message` |
| `set_theme_contribution(theme)` | `set_theme_contribution` |

`get_daemon_info()` はデーモンの `PluginDaemonInfoResponse` を返します: `version`、`state`、
`grpc_port`、`language`、`core_state`。**`state` はデーモンのプロセスで、常に `"running"` です。
音声コアの状態は `core_state` です** — マイクがオンで待機している間は `"ready"` ではなく
`"listening"` です。プラグインが `subscribe_events` の `types` に `state_changed` を付与されて
いない場合や、Astra がロックされている間は空なので、`""` は「伝えられていない」を意味し、
「stopped」ではありません。`core_state` は Astra 0.2.9 以降にあります; 0.2.8 ではこのフィールドは存在せず、`""` として読めます。

**イベントストリームは、沈黙ではなくスナップショットで始まります。** **Astra 0.2.9 以降; 0.2.8 ではストリームは無音で始まります — イベントを待ってください。** 型を `subscribed_events()` に
並べれば、SDK があなたの代わりに購読し、再接続します。どのサブスクリプションも — 最初のものも
再接続のたびのものも — `lock_state_changed`(`locked`、`passcode_set`)で始まり、続いて `previous` が
`current` と**等しい** `state_changed`、つまり今の音声コアの状態が届きます。どちらもライブの
イベントと同じフィルターを通るので、それぞれ `types` に名前が必要で、Astra がロックされている間は
ロックのイベントだけが届きます。そのため `on_state_changed(event)` は起動時に一度、*遷移ではない*
状態で呼ばれます — 遷移として扱う前に `event["previous"] != event["current"]` を確認して
ください — そして型付きフックを持たない `lock_state_changed` は `on_event` に届きます。
残りは[パーミッション](../3-reference/permissions.md#引数)にあります。

> **`DaemonClient` は今日、どのプラグインに対しても機能しません。**
> デーモンはすべてのプラグインを `ClientType::PluginClient` として登録
> し、その認証インターセプターは `/astra.PluginHostService/` の外にある
> あらゆるパスでこのアイデンティティを
> `permission_denied("plugin session tokens are scoped to
> PluginHostService")` で拒否します — `client = true` はこれに何の
> 変化ももたらしません。そのため `submit_user_message`、
> `subscribe_chat_events`、`speak`、`get_settings` はすべて実行時に
> 失敗します。デーモン側の半分がまだ構築されていないのであって、壊れて
> いるのではありません。
>
> **`host.send_chat_message` だけが AI のターンを駆動する動作する方法
> です。**

デーモン側が実装されたときのために: `DaemonClient` 上にあるのは
`send_message` ではなく **`submit_user_message`** です。完全な
クライアントは `on_daemon_client_ready(client)` に渡されますが、これは
`client = true` を宣言し、`is_client()` から `True` を返すプラグインに
対してのみです。

## 更新後も残るファイル

更新するとプラグインのフォルダーは置き換えられます。このフォルダーは作業ディレクトリでもあるため、そこに保存したサインイン情報、履歴、データベースは次のバージョンで失われます。こうしたファイルは `self.data_dir()` に保存してください。このフォルダーは作成済みで、このプラグイン専用であり、更新しても変更されません。

<!-- doctest: illustrative reason="a fragment from inside a handler: `history` is the plugin's own. The behaviour is executed by tests/test_data_dir.py." -->
```python
(self.data_dir() / "history.json").write_text(json.dumps(history))
```

Astra はこのフォルダーを `ASTRA_PLUGIN_DATA_DIR` で渡します。古い Astra は渡しません。その場合はユーザーのローカルデータ内の `astra-plugin-data/<プラグイン ID>` になり、Astra がフォルダーを渡すようになった時点で、保存済みの内容がそこへ移ります。プラグインを削除するとこのフォルダーも削除されることがあるため、ユーザーに頼まれた文書は、ユーザーが指定した場所に保存してください。テストでは `testing.Harness` が空のフォルダーで始まります。

## 発火したトリガーの出力はどこへ行くか

Astra からの呼び出しを処理している最中に発火したトリガーは、その呼び出しに帰属
します。したがって、それが引き起こすもの — コマンドの実行、読み上げ、チャット
メッセージ — は、利用者がいま実際に見ている会話に着地します。**そのために書く
コードはありません。** SDK が、受信した呼び出しから送信する `FireTrigger` まで、
不透明なリースを代わりに運びます。

<!-- doctest: illustrative reason="a method fragment, not a plugin: it needs the enclosing `class(Plugin)` the python-plugin block at the top of this page already executes. The behaviour it claims is executed by tests/test_causality.py, which drives a real plugin over a real socket." -->
```python
@tool("Roll dice")
async def roll_dice(self, count: int = 1):
    results = self.roll(count)
    await self.fire_trigger("on_roll_value", {"value": results[0]})  # attributed
    return f"rolled {results}"
```

それ以外の場所から発火したトリガーは**ルートイベント**です。デーモンは会話を推測
せず、このプラグイン自身の自動化スレッドに記録します。これは `on_start` で開始し
たバックグラウンドタスク、タイマー、C 拡張からのコールバック、そして自分で作った
スレッド上のあらゆるものが該当します。これは劣化した答えではなく正しい答えです —
間違った会話に出るくらいなら、どこにも出ないほうがましだからです。

仕組みは `contextvars.ContextVar` なので、`await`、`asyncio.create_task`、
`asyncio.gather` を追いかけます。**`loop.run_in_executor` はコンテキストを
コピーしません**。そのためスレッドプールに渡した処理は帰属を失います。

<!-- doctest: illustrative reason="three lines out of the middle of a coroutine; there is no `loop` or `work` here to bind. The workaround is executed by test_a_context_copied_across_the_executor_carries_the_cause, so this cannot become a rumour." -->
```python
loop = asyncio.get_running_loop()
ctx = contextvars.copy_context()
await loop.run_in_executor(None, lambda: ctx.run(work))   # keeps it
```

できるところではコルーチンから発火し、できないところではコンテキストを写して
渡してください。

これらはすべて自分のテストで確認できます。ルートイベントでは
`FiredTrigger.caused_by` が `None` になり、`WireHarness.lease("...")` は
デーモンと同じやり方で呼び出しを発行します。

## エラー

送出(raise)してください。SDK はそれらを他の 2 つの SDK と同じ wire
コードにマッピングします。

`BadArguments` · `NotFound` · `NotConfigured` · `Unauthorized` ·
`RateLimited` · `Unavailable` · `Timeout` · `InternalError`、すべて
`PluginError` のサブクラスで、`ErrorCode` が列挙型です。
[`reference/errors.md`](../reference/errors.md) を参照してください。

## ケーパビリティの型はデータクラスです

`ToolDef`、`VoiceInfo`、`AiModelInfo`、`FieldDef`、`DropdownOption`、
`FieldCondition`、`ActionTypeDef`、`TriggerTypeDef`、`UiContribution`。

データクラスが期待される場所で生の `dict` を返すことは今も動作し、
`DeprecationWarning` を発します: 0.5.0 で非推奨、0.7.0 から削除可能です。
CI では `python -W error::DeprecationWarning` でこれをゲートしてください。

## テスト

| | |
|---|---|
| `testing.Harness` | このプロセス内で、実際のケーパビリティサービサーを通してプラグインを動かします |
| `testing.WireHarness` | gRPC 経由で、プロセスとしてのプラグインを動かします |
| `testing.RecordingHost` | あなたのプラグインが Astra に伝えたこと: `fired_triggers()`、`logs()`、`variables()`、`ui_pushes()`、`chat_messages()`、加えて `fail_next` / `fail_always` |
| pytest フィクスチャ | pytest を使うなら `astra_harness` と `astra_wire` |

`h.call_tool("name", **args)` はツール名を**位置引数**として取ります —
シグネチャ内の `/` には意味があります。なぜなら、自身のパラメータが
`name` という名前のツールは、そうでなければ呼び出し不可能になって
しまうからです。

このハーネスは実際のサービサーを呼び出すため、メソッドを直接呼び出す
だけではカバーできないことをカバーします: そのツールがデーモンが使う名前
で登録されていること、そのスキーマがパースできること、引数が
`json.dumps` → `json.loads` を生き延びること、戻り値がシリアライズ
できること、そして送出されたエラーがデーモンが処理するコードになること、
です。

## この SDK がまだできないこと

- **`DaemonClient` は機能しません。** デーモンはすべてのプラグインの
  セッショントークンを `PluginHostService` にスコープしているため、
  デーモン側のすべてのサービスが — `client = true` のプラグインを
  含めて — `permission_denied` を返します。`host.send_chat_message`
  を使ってください。
- **独自の `stdout` は持てません。** SDK は stdout を行バッファリング
  に再設定します。なぜならデーモンのスーパーバイザーがそれを読んで
  プラグインが生きていることを確認しているからです; ブロックバッファ
  リングは、開始タイムアウトでスーパーバイザーにプロセスを回収させて
  しまいました。`print` ではなくロギングブリッジ
  (`install_logging_bridge`)を使ってください。
- **他の 2 つより起動が遅い** — インタプリタに加えて `grpcio` の
  インポートがあります。デーモンの予算は最初の出力行まで 20 秒と寛容
  ですが、モジュールスコープで大きな ML スタックをインポートする
  プラグインはこれを逃す可能性があります。必要なフックで遅延インポート
  してください。
- **`tts_synthesize_stream` は結びつけられていますが unrouted です**
  — デーモン側の呼び出し箇所はありません。
- **Python SDK は PyPI にあります**。このページ冒頭にある雛形のピンは、
  新規プロジェクトでそこから解決されます。PyPI が配信しているバージョンは
  README の [Publication state](../../../README.md#publication-state) に
  あり、CI が `https://pypi.org/pypi/astra-plugin-sdk/json` と照合して
  います。ピンを 0.5.0 より下に緩めないでください: これは、`Register`
  以外のすべてのホスト RPC でデーモンが要求する `x-session-token` を
  付加する最初のリリースであり、それより古いものはすべてのログ行と
  すべてのホスト呼び出しに `unauthenticated` を返します。

## 関連ページ

[Python のフック表](../hooks/python.md) ·
[パリティ](../reference/parity.md) · [エラー](../reference/errors.md) ·
[バージョニング](../versioning.md)
