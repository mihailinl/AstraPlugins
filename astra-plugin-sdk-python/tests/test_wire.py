"""Level 2: the plugin's real `run()` path, over loopback gRPC, against a mock daemon.

Everything here is a thing level 1 structurally cannot see.
"""

import asyncio
import json
import time

import grpc
import pytest

from astra_plugin_sdk import Plugin, commands_from_astra_file, tool, ui_call, ui_page
from astra_plugin_sdk.proto import plugin_pb2, plugin_pb2_grpc
from astra_plugin_sdk.testing import MockDaemon, WireError, WireHarness
from astra_plugin_sdk.testing.fixtures import backpressure_burst
from astra_plugin_sdk.testing.wire import PLUGIN_TOKEN_HEADER, SESSION_TOKEN_HEADER


@ui_page("panel", "Panel", "http://127.0.0.1:9/panel.html")
class _Wired(Plugin):
    @tool("Count words")
    async def word_count(self, text: str):
        return {"words": len(text.split())}

    @tool("Read the config the daemon sent")
    async def read_config(self):
        return {"config": self.config}

    @tool("Talk to the daemon")
    async def announce(self):
        await self.log_info("hello from the plugin")
        await self.fire_trigger("rang", {"n": 1})
        return "ok"

    @ui_call
    async def ping(self):
        return {"pong": True}


class _Streamer(Plugin):
    def __init__(self):
        super().__init__()
        self.chunks = 0
        self.bytes = 0

    async def stt_transcribe_stream(self, audio, options=None):
        async for chunk in audio:
            self.chunks += 1
            self.bytes += len(chunk.data)
        yield {"text": f"{self.chunks} chunks", "is_final": True}


def test_a_plugin_registers_and_answers_over_a_real_socket():
    with WireHarness(_Wired(), config={"k": "v"}) as w:
        assert w.daemon.registrations, "the plugin never registered"
        registration = w.daemon.registrations[0]
        assert registration.plugin_id == "test-plugin"
        assert registration.port == w.plugin.port
        # §1.3: without these on the wire the daemon cannot tell an old plugin
        # from a new one, and its protocol floor means nothing.
        assert registration.protocol_version >= 1
        assert registration.sdk_name == "astra-plugin-sdk-python"
        assert registration.sdk_version
        # Only the author opts in to max_tokens 0 ("my provider's default"); a
        # plugin that did not keeps being sent 4096, whatever SDK it is built on.
        assert not registration.max_tokens_zero_is_default

        reply = w.call_tool("word_count", text="one two three")
        assert reply.success
        assert json.loads(reply.result)["words"] == 3


class _Provider(Plugin):
    async def ai_complete(self, request):
        # 0 = the provider's default: the field is left out upstream.
        yield f"limit={request.max_tokens or None}"

    def ai_max_tokens_zero_is_default(self):
        return True


def test_the_authors_max_tokens_opt_in_reaches_the_registration():
    # The daemon sends max_tokens 0 only to a plugin whose registration says it
    # reads 0 as its provider's default, so the author's True must be on the wire.
    with WireHarness(_Provider()) as w:
        assert w.daemon.registrations[0].max_tokens_zero_is_default


class _AsyncNo(Plugin):
    async def ai_max_tokens_zero_is_default(self):
        return False


class _AsyncYes(Plugin):
    async def ai_max_tokens_zero_is_default(self):
        return True


class _Truthy(Plugin):
    def ai_max_tokens_zero_is_default(self):
        return "yes"


@pytest.mark.parametrize(
    ("plugin", "opted_in"),
    [(_AsyncNo, False), (_AsyncYes, True), (_Truthy, False)],
    ids=["async-false", "async-true", "truthy-not-true"],
)
def test_only_the_authors_plain_true_opts_in_to_max_tokens_0(plugin, opted_in):
    # An `async def` answer is a coroutine, and a coroutine is truthy: read
    # as-is, `async def …: return False` would opt in, and the daemon would send
    # 0 to a plugin that forwards it upstream. The answer is awaited, and
    # anything but True itself stays out.
    with WireHarness(plugin()) as w:
        assert w.daemon.registrations[0].max_tokens_zero_is_default is opted_in


def test_the_daemons_config_reaches_the_plugin_through_registration():
    with WireHarness(_Wired(), config={"k": "v"}) as w:
        assert json.loads(w.call_tool("read_config").result)["config"] == {"k": "v"}


def test_every_handler_is_reachable_by_its_wire_path():
    """Level 1 calls the servicer by attribute; gRPC finds it by path.

    A servicer method that is registered but misspelled is invisible on the wire
    and perfect in a level-1 test — which is exactly the Phase 0 finding that
    three TypeScript handlers were silently dropped.
    """
    with WireHarness(_Wired()) as w:
        assert [t.name for t in w.list_tools()] == ["announce", "read_config", "word_count"]
        assert [c.id for c in w.ui_contributions()] == ["panel"]
        assert w.health().healthy
        assert json.loads(w.ui_call("ping").result_json) == {"pong": True}


def test_a_host_call_carries_the_session_token():
    """Every host RPC after `Register` must present `x-session-token`.

    The daemon exempts exactly one path. An SDK that forgets the header gets
    `unauthenticated` on `log`, `fire_trigger`, `set_variable` — the Phase 0
    finding that made the whole protocol unusable in all three languages.
    """
    with WireHarness(_Wired()) as w:
        assert w.call_tool("announce").success
        assert w.daemon.unauthenticated_calls == []
        assert "hello from the plugin" in [l.message for l in w.daemon.logs("info")]
        assert w.daemon.fired_triggers("rang")[0].payload == {"n": 1}

    # The SDK logs its own registration through the bridge, so *every* plugin
    # makes at least one authenticated host call on every start — which is what
    # lets `astra-plugin test` assert "this plugin talked to the daemon" over
    # plugins that never log anything of their own.
    assert any("Registered with Astra" in l.message for l in w.daemon.logs("info"))


def test_the_mock_daemons_own_session_gate_refuses_an_untokened_caller():
    """The gate that makes the test above mean anything, tested on its own.

    `test_a_host_call_carries_the_session_token` detects a missing token
    *solely* by this daemon rejecting the call: it asserts a trigger arrived and
    that `unauthenticated_calls` is empty. Relax `MockDaemon._authenticate` —
    while debugging a level-2 test that "keeps 401-ing me", or in a refactor
    that drops the early return — and that test keeps its name, keeps passing,
    and stops testing anything. The SDK's only defence against the Phase 0
    regression would be gone with no signal anywhere.

    So the gate is driven from outside, over the wire, the way a plugin drives
    it. Rust and TypeScript have the same test.
    """
    with WireHarness(_Wired()) as w:
        channel = grpc.insecure_channel(w.daemon.address)
        stub = plugin_pb2_grpc.PluginHostServiceStub(channel)
        line = plugin_pb2.PluginLogRequest(
            plugin_id="impostor", level="info", message="let me in"
        )

        with pytest.raises(grpc.RpcError) as excinfo:
            stub.PluginLog(line)  # no metadata at all
        assert excinfo.value.code() == grpc.StatusCode.UNAUTHENTICATED

        with pytest.raises(grpc.RpcError) as excinfo:
            stub.PluginLog(line, metadata=[(SESSION_TOKEN_HEADER, "guessed")])
        assert excinfo.value.code() == grpc.StatusCode.UNAUTHENTICATED

        # The token it actually issued gets through. Without this the gate could
        # be "refuse everything", which would fail the real tests for a reason
        # that has nothing to do with the header.
        stub.PluginLog(line, metadata=[(SESSION_TOKEN_HEADER, w.daemon.session_token)])
        assert "let me in" in [l.message for l in w.daemon.logs("info")]

        # Both refusals are on the record; the accepted call is not.
        assert w.daemon.unauthenticated_calls == ["PluginLog", "PluginLog"]
        channel.close()


def test_a_call_without_the_daemon_token_is_refused():
    """`ASTRA_PLUGIN_CAPABILITY_AUTH=require`: loopback is not a boundary.

    Any local process can dial an OS-assigned loopback port. Without this check
    another installed plugin could call `OnConfigChanged` and repoint this
    plugin's base URL at a host it controls.
    """
    with WireHarness(_Wired(), capability_auth="require") as w:
        channel = grpc.insecure_channel(f"127.0.0.1:{w.plugin.port}")
        stub = plugin_pb2_grpc.PluginCapabilityServiceStub(channel)
        with pytest.raises(grpc.RpcError) as excinfo:
            stub.ListTools(plugin_pb2.Empty())  # no metadata at all
        assert excinfo.value.code() == grpc.StatusCode.UNAUTHENTICATED

        with pytest.raises(grpc.RpcError) as excinfo:
            stub.ListTools(plugin_pb2.Empty(), metadata=[(PLUGIN_TOKEN_HEADER, "guessed")])
        assert excinfo.value.code() == grpc.StatusCode.UNAUTHENTICATED
        channel.close()


# ── speech and identity, over the wire ──────────────────────────────────────


class _Announcer(Plugin):
    @tool("Say something aloud, then report what Astra answered and who it is")
    async def announce(self, text: str):
        said = await self.host.speak(text)
        who = await self.host.get_user_identity()
        return {
            "outcome": plugin_pb2.PluginSpeechOutcome.Name(said.outcome),
            "code": (
                plugin_pb2.PluginErrorCode.Name(said.error.code)
                if said.HasField("error")
                else ""
            ),
            "retry_after_ms": said.error.retry_after_ms,
            "install_id": who.install_id,
            "signed_in": who.signed_in,
            "authorized": who.authorized,
            "account_id": who.account_id,
        }

    @tool("Stop saying it")
    async def hush(self):
        await self.host.stop_speaking()
        return "hushed"


def test_speech_and_identity_from_a_leased_call_reach_the_daemon_with_the_token():
    """`Speak` and `GetUserIdentity` from inside a leased call: the session token
    goes with them, the identity round-trips field for field, and speaking is
    not a fire: neither call carries the lease."""
    with WireHarness(_Announcer()) as w:
        with w.lease("lease-speak"):
            out = json.loads(w.call_tool("announce", text="The kettle has boiled.").result)
            assert w.call_tool("hush").success
        assert out == {
            "outcome": "PLUGIN_SPEECH_OUTCOME_SPOKEN",
            "code": "",
            "retry_after_ms": 0,
            "install_id": "mock-install-pseudonym",
            "signed_in": True,
            "authorized": True,
            "account_id": "mock-account-pseudonym",
        }
        assert w.daemon.spoken() == ["The kettle has boiled."]
        assert w.daemon.causes("Speak") == [None]
        assert w.daemon.stop_count() == 1
        assert w.daemon.unauthenticated_calls == []
        assert w.daemon.fired_triggers() == []


def test_a_not_spoken_answer_crosses_the_wire_whole():
    """The daemon's `PluginError` arrives with its code and its wait — a
    rate-limited plugin needs the number, not a sentence."""
    daemon = MockDaemon()
    daemon.speak_response = {
        "outcome": plugin_pb2.PLUGIN_SPEECH_OUTCOME_NOT_SPOKEN,
        "error": plugin_pb2.PluginError(
            code=plugin_pb2.PLUGIN_ERROR_RATE_LIMITED,
            message="this plugin has used its speaking time",
            retry_after_ms=1500,
        ),
    }
    with WireHarness(_Announcer(), daemon=daemon) as w:
        out = json.loads(w.call_tool("announce", text="Again.").result)
        assert out["outcome"] == "PLUGIN_SPEECH_OUTCOME_NOT_SPOKEN"
        assert out["code"] == "PLUGIN_ERROR_RATE_LIMITED"
        assert out["retry_after_ms"] == 1500
        assert w.daemon.spoken() == ["Again."]


def test_denying_speak_refuses_stop_speaking_too():
    """One permission gates both rpcs, as in the daemon's HOST_RPC_PERMISSIONS."""
    daemon = MockDaemon(denied_permissions=["Speak"])
    with WireHarness(_Announcer(), daemon=daemon) as w:
        assert not w.call_tool("announce", text="x").success
        assert not w.call_tool("hush").success
        assert w.daemon.spoken() == []
        assert w.daemon.stop_count() == 0


# ── a settings request, over the wire ───────────────────────────────────────


class _Tuner(Plugin):
    @tool("Ask for a model and a speed, then report what Astra answered")
    async def tune(self, model: str):
        asked = await self.host.request_settings_change(
            [("ai.model", model), ("voice.tts_speed", 1.2)], "tuned for this model"
        )
        return {
            "outcome": plugin_pb2.PluginSettingsChangeOutcome.Name(asked.outcome),
            "code": asked.code,
            "refused_path": asked.refused_path,
            "error_code": (
                plugin_pb2.PluginErrorCode.Name(asked.error.code)
                if asked.HasField("error")
                else ""
            ),
            "retry_after_ms": asked.error.retry_after_ms,
        }


def test_a_settings_request_from_a_leased_call_reaches_the_daemon_with_the_token():
    """The request crosses the wire as written — the changes in order, each
    value as JSON, the reason whole — with the session token, and asking is
    not a fire: the call carries no lease, though it was made inside one."""
    with WireHarness(_Tuner()) as w:
        with w.lease("lease-tune"):
            out = json.loads(w.call_tool("tune", model="gpt-4.1").result)
        assert out == {
            "outcome": "PLUGIN_SETTINGS_CHANGE_OUTCOME_APPLIED",
            "code": "",
            "refused_path": "",
            "error_code": "",
            "retry_after_ms": 0,
        }
        [asked] = w.daemon.settings_change_requests()
        assert [(c.path, c.value_json) for c in asked.changes] == [
            ("ai.model", '"gpt-4.1"'),
            ("voice.tts_speed", "1.2"),
        ]
        assert asked.reason == "tuned for this model"
        assert w.daemon.unauthenticated_calls == []
        assert w.daemon.causes("RequestSettingsChange") == [None]


def test_a_refused_settings_request_crosses_the_wire_whole():
    """The daemon's code word, the setting and its `PluginError` arrive
    intact — a rate-limited plugin needs the number, not a sentence."""
    daemon = MockDaemon()
    daemon.settings_change_response = {
        "outcome": plugin_pb2.PLUGIN_SETTINGS_CHANGE_OUTCOME_REFUSED,
        "refused_path": "ai.model",
        "code": "rate_limited",
        "error": plugin_pb2.PluginError(
            code=plugin_pb2.PLUGIN_ERROR_RATE_LIMITED,
            message="this plugin asked too often",
            retry_after_ms=90000,
        ),
    }
    with WireHarness(_Tuner(), daemon=daemon) as w:
        out = json.loads(w.call_tool("tune", model="gpt-4.1").result)
        assert out == {
            "outcome": "PLUGIN_SETTINGS_CHANGE_OUTCOME_REFUSED",
            "code": "rate_limited",
            "refused_path": "ai.model",
            "error_code": "PLUGIN_ERROR_RATE_LIMITED",
            "retry_after_ms": 90000,
        }
        assert len(w.daemon.settings_change_requests()) == 1


def test_denying_request_settings_change_refuses_the_request_at_the_gate():
    daemon = MockDaemon(denied_permissions=["RequestSettingsChange"])
    with WireHarness(_Tuner(), daemon=daemon) as w:
        assert not w.call_tool("tune", model="m").success
        assert w.daemon.settings_change_requests() == []


# ── a command offer, over the wire ──────────────────────────────────────────


_MORNING_FILE = json.dumps(
    {
        "format": "astra-commands",
        "version": 1,
        "commands": [
            {
                "name": "Good morning",
                "triggers": [{"type": "text", "phrases": ["good morning"]}],
                "actions": [],
                "enabled": True,
                "source_id": "6f1c2a9e",
            }
        ],
    }
)


class _Offerer(Plugin):
    @tool("Offer the first command of a .astra file, then report what Astra answered")
    async def offer(self, file: str):
        [command] = commands_from_astra_file(file)
        offered = await self.host.propose_command("morning", command, "reads you the news")
        return {
            "outcome": plugin_pb2.PluginProposeCommandOutcome.Name(offered.outcome),
            "enabled": offered.enabled,
            "code": offered.code,
            "error_code": (
                plugin_pb2.PluginErrorCode.Name(offered.error.code)
                if offered.HasField("error")
                else ""
            ),
            "retry_after_ms": offered.error.retry_after_ms,
        }


def test_a_command_offer_from_a_leased_call_reaches_the_daemon_with_the_token():
    """The offer crosses the wire as the plugin built it — the file's local
    members gone, the rest whole — with the session token, and offering is
    not a fire: the call carries no lease, though it was made inside one."""
    with WireHarness(_Offerer()) as w:
        with w.lease("lease-offer"):
            out = json.loads(w.call_tool("offer", file=_MORNING_FILE).result)
        assert out == {
            "outcome": "PLUGIN_PROPOSE_COMMAND_OUTCOME_SAVED",
            "enabled": True,
            "code": "",
            "error_code": "",
            "retry_after_ms": 0,
        }
        [offered] = w.daemon.command_offers()
        assert offered.key == "morning"
        assert json.loads(offered.command_json) == {
            "name": "Good morning",
            "triggers": [{"type": "text", "phrases": ["good morning"]}],
            "actions": [],
        }
        assert offered.reason == "reads you the news"
        assert w.daemon.unauthenticated_calls == []
        assert w.daemon.causes("ProposeCommand") == [None]


def test_a_refused_command_offer_crosses_the_wire_whole():
    """The daemon's code word and its `PluginError` arrive intact — a
    rate-limited plugin needs the number, not a sentence."""
    daemon = MockDaemon()
    daemon.command_offer_response = {
        "outcome": plugin_pb2.PLUGIN_PROPOSE_COMMAND_OUTCOME_REFUSED,
        "code": "rate_limited",
        "error": plugin_pb2.PluginError(
            code=plugin_pb2.PLUGIN_ERROR_RATE_LIMITED,
            message="too many command offers",
            retry_after_ms=120000,
        ),
    }
    with WireHarness(_Offerer(), daemon=daemon) as w:
        out = json.loads(w.call_tool("offer", file=_MORNING_FILE).result)
        assert out == {
            "outcome": "PLUGIN_PROPOSE_COMMAND_OUTCOME_REFUSED",
            "enabled": False,
            "code": "rate_limited",
            "error_code": "PLUGIN_ERROR_RATE_LIMITED",
            "retry_after_ms": 120000,
        }
        assert len(w.daemon.command_offers()) == 1


def test_denying_propose_commands_refuses_the_offer_at_the_gate():
    daemon = MockDaemon(denied_permissions=["ProposeCommand"])
    with WireHarness(_Offerer(), daemon=daemon) as w:
        assert not w.call_tool("offer", file=_MORNING_FILE).success
        assert w.daemon.command_offers() == []


def test_a_refused_registration_does_not_leave_a_half_started_plugin():
    daemon = MockDaemon(accept_registration=False, registration_error="not installed")
    with pytest.raises(WireError, match="exited with code 1"):
        WireHarness(_Wired(), daemon=daemon, timeout=5.0).start()


def test_a_wrong_spawn_token_is_refused_by_the_daemon():
    """The token proves the daemon spawned this process; a mismatch is fatal."""
    daemon = MockDaemon(auth_token="the-real-one")
    with pytest.raises(WireError, match="exited with code 1"):
        WireHarness(_Wired(), daemon=daemon, spawn_token="guessed", timeout=5.0).start()
    assert daemon.registrations[0].auth_token == "guessed"


def test_backpressure_over_a_real_stream_loses_nothing():
    """600 chunks through a 500-slot queue and a real HTTP/2 window.

    The condition `spec/limits.yaml` exists for. Only reachable at this level:
    level 1 has no flow-control window at all.
    """
    chunks = backpressure_burst()
    plugin = _Streamer()
    with WireHarness(plugin, timeout=60.0) as w:
        events = w.stt([c.to_proto() for c in chunks], timeout=60.0)
    assert plugin.chunks == len(chunks)
    assert plugin.bytes == sum(len(c.data) for c in chunks)
    assert events[-1].text == f"{len(chunks)} chunks"


def test_shutdown_makes_the_process_exit_and_not_merely_the_server_stop():
    """`Shutdown` must end the RUN, not just the gRPC server.

    `_run_async` parks on `_stop_event.wait()`. A `Shutdown` handler that stops
    the server and leaves that event unset leaves an interpreter alive with
    nothing to serve; the daemon's grace timer then expires and SIGKILLs the
    process group, so `on_shutdown` — the plugin's only chance to flush state —
    never runs on a user's machine. `astra-plugin test` reports this as
    "the process was still running 5s after Shutdown".

    Level 2 on purpose: level 1 never starts `_run_async`, so it cannot see it.
    """
    stopped = []

    class _Tidy(Plugin):
        async def on_shutdown(self):
            stopped.append(True)

    with WireHarness(_Tidy(), timeout=15.0) as w:
        w.stub().Shutdown(plugin_pb2.Empty(), metadata=w.metadata, timeout=5.0)

        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline and not w._run_task.done():
            time.sleep(0.05)

        assert w._run_task.done(), (
            "the plugin is still running after Shutdown — the daemon kills the "
            "process group when the grace period expires"
        )

    # And the tidy path ran exactly once: `Shutdown` hands off to `_run_async`
    # rather than doing the cleanup itself, and doing both would run it twice.
    assert stopped == [True]


def test_shutdown_during_startup_still_ends_the_run():
    """`Shutdown` that arrives before startup has finished must still stop us.

    The bug this pins, found as a flaky `conformance (R7)` on the Python `ui`
    scaffold: `Shutdown`'s handler decides between "hand off to the run loop"
    and "there is no run loop, tidy up myself" by asking whether
    `Plugin._stop_event` exists. That event used to be created at the very end
    of `_run_async` — after registration, `on_language_changed` and
    `on_config_changed` — while the capability server had been serving since a
    hundred lines earlier.

    So there was a window, as wide as a registration round trip, in which the
    answer was wrongly "there is no run loop". A `Shutdown` landing in it ran
    `on_shutdown`, stopped the SERVER, answered `Empty` — and never released
    `_run_async`, which then parked for ever on an event nobody would set. The
    process outlived `plugin_stop_grace_secs`, the daemon SIGKILLed the process
    group, and the plugin's tidy path never ran on the user's machine.

    `astra-plugin test` reported it as "the process was still running 5s after
    Shutdown", on the same SHA that had passed the run before. Same shape as
    the `_stop_event` bug the test above pins; a different reason for it.

    The window is held open here on purpose: `on_config_changed` blocks, which
    is where `_run_async` was when the race fired in CI.
    """
    import threading

    class _SlowStart(Plugin):
        def __init__(self):
            super().__init__()
            self.reached_config = threading.Event()
            self.release = threading.Event()
            self.tidied = []

        async def on_config_changed(self, config):
            self.reached_config.set()
            while not self.release.is_set():
                await asyncio.sleep(0.01)

        async def on_shutdown(self):
            self.tidied.append(True)

    plugin = _SlowStart()
    with WireHarness(plugin, timeout=20.0) as w:
        # The harness returns once `host` is set, which happens BEFORE
        # `on_config_changed` — so we are inside the window by construction and
        # not by timing.
        assert plugin.reached_config.wait(10.0), "startup never reached on_config_changed"
        assert plugin._stop_event is not None, (
            "the capability server is serving and `_stop_event` does not exist yet — "
            "`Shutdown` would take the embedded branch and never release `_run_async`"
        )

        w.stub().Shutdown(plugin_pb2.Empty(), metadata=w.metadata, timeout=5.0)
        plugin.release.set()

        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline and not w._run_task.done():
            time.sleep(0.05)

        assert w._run_task.done(), (
            "the plugin is still running after a Shutdown sent during startup — the "
            "daemon kills the process group when the grace period expires"
        )

    assert plugin.tidied == [True]


def test_the_last_log_lines_reach_the_daemon_before_the_process_stops():
    """A clean stop must not eat the lines a plugin logged on its way out.

    Every SDK routes its own `logging` through `PluginLog`, and the bridge
    queues on any thread and drains on the loop. The tidy path used to detach
    and close the handler straight after `on_shutdown`, which cancels the drain
    task — so anything still queued was thrown away, including the SDK's own
    "Registered with Astra …". `astra-plugin test` reports that as "this plugin
    made no host calls at all", which is true and explains nothing.

    Masked until now by a slower bug: a `Shutdown` racing startup used to hang
    for the whole grace period, which gave the drain all the time in the world.
    """
    import logging

    class _Chatty(Plugin):
        async def on_shutdown(self):
            logging.getLogger("plugin.tidy").info("last words")

    plugin = _Chatty()
    with WireHarness(plugin, timeout=20.0) as w:
        w.stub().Shutdown(plugin_pb2.Empty(), metadata=w.metadata, timeout=5.0)
        deadline = time.monotonic() + 10.0
        while time.monotonic() < deadline and not w._run_task.done():
            time.sleep(0.05)
        assert w._run_task.done(), "the plugin did not stop"
        logged = [line.message for line in w.daemon.logs()]

    assert any("last words" in m for m in logged), (
        "a line logged inside on_shutdown never reached the daemon; the drain task "
        f"was cancelled before it went out. Daemon saw: {logged}"
    )


class _Vision(Plugin):
    """An AI provider whose model says it reads images."""

    def __init__(self):
        super().__init__()
        self.picture_bytes = -1

    async def ai_get_models(self):
        from astra_plugin_sdk import AiModelHints, AiModelInfo, AiModelList

        return AiModelList(
            models=[
                AiModelInfo("vision", "Vision", hints=AiModelHints(accepts_images=True)),
                AiModelInfo("text", "Text"),
            ],
            default_model="text",
            provider_hints=AiModelHints(tool_loading="all"),
        )

    async def ai_complete(self, request):
        self.picture_bytes = sum(len(i.data) for m in request.messages for i in m.images)
        yield f"{request.model} {self.picture_bytes}"


def test_hints_cross_the_wire_and_a_20_mib_picture_request_reaches_the_hook():
    """gRPC receives 4 MiB by default. An `AiComplete` to a model whose hints say
    `accepts_images` carries up to 20 MiB of pictures, so a capability server
    left at the default refuses the request its own hint asked for —
    RESOURCE_EXHAUSTED, before any hook runs."""
    from astra_plugin_sdk import limits

    plugin = _Vision()
    with WireHarness(plugin) as w:
        listed = w.stub().AiGetModels(plugin_pb2.Empty(), metadata=w.metadata, timeout=5.0)
        assert listed.default_model == "text"
        assert listed.models[0].HasField("hints") and listed.models[0].hints.accepts_images
        assert not listed.models[1].HasField("hints"), "absent = the provider's hints"
        assert listed.provider_hints.tool_loading == "all"

        size = limits.PLUGIN_IMAGE_REQUEST_MAX_BYTES
        assert limits.PLUGIN_MAX_MESSAGE_BYTES > size + 1024 * 1024
        request = plugin_pb2.PluginAiCompleteRequest(
            model="vision",
            messages=[
                plugin_pb2.PluginAiMessage(
                    role="user",
                    content="what is this?",
                    images=[plugin_pb2.PluginImage(mime_type="image/png", data=bytes(size))],
                )
            ],
        )
        chunks = list(w.stub().AiComplete(request, metadata=w.metadata, timeout=30.0))
        assert plugin.picture_bytes == size
        assert chunks[0].text_delta == f"vision {size}"
