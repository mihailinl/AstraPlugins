# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""Level 1 of the §5.6 test harness: the plugin, in this process, over the servicer.

WHAT IT TESTS THAT CALLING THE METHOD DIRECTLY DOES NOT

    plugin.word_count(text="hi")        # tests a Python function
    harness.call_tool("word_count", text="hi")   # tests a PLUGIN

Everything between the two is where plugins actually break: whether the tool is
registered under the name the daemon will use, whether its JSON Schema parses,
whether the arguments survive `json.dumps` → `json.loads`, whether the return
value can be serialised, whether the failure the handler raises becomes the code
the daemon acts on, whether the dataclass the hook returned converts to its
protobuf message. The harness calls the real `_CapabilityServicer`, so all of it
is on the path.

SYNCHRONOUS ON PURPOSE
Every method here is blocking, backed by a loop the harness owns on a background
thread. A plugin author's test is then a plain `def test_x():` — no
`pytest-asyncio`, no `@pytest.mark.asyncio`, no event-loop fixture arguments, no
"coroutine was never awaited" warning to decode. `h.run(coro)` is there for the
cases that genuinely need the loop.
"""

from __future__ import annotations

import asyncio
import json
import os
import tempfile
import threading
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Iterable

import grpc

from astra_plugin_sdk import limits
from astra_plugin_sdk.plugin import Plugin, _CapabilityServicer
from astra_plugin_sdk.proto import plugin_pb2
from astra_plugin_sdk.testing.recording_host import RecordingHost
from astra_plugin_sdk.capability_types import ImageModelList
from astra_plugin_sdk.types import (
    AiImage,
    AudioChunk,
    ImageResponse,
    SttOptions,
    WebSearchResponse,
)

__all__ = ["Harness", "Result", "SttEvent", "HarnessError", "FakeContext"]

#: How long a blocking harness call waits for the plugin before giving up.
#: A test that hangs tells you nothing; a test that fails after five seconds
#: names the hook that hung.
DEFAULT_TIMEOUT = 5.0


def _invocation_kwargs(conversation_id: str | None | _Unset) -> dict[str, Any]:
    """The `invocation=` kwarg for a request, or nothing at all.

    Three distinct inputs, because the wire has three shapes and a test has to
    be able to send each one:

    * `_UNSET` (the default) — no `invocation` sub-message. What a daemon that
      predates the field sends, and what a call made outside any conversation
      sends today.
    * `None` — an `invocation` naming no conversation. A real message, and it
      must reach the handler as `None` exactly like the absent case.
    * a string — the conversation whose turn made the call.
    """
    if isinstance(conversation_id, _Unset):
        return {}
    return {"invocation": plugin_pb2.PluginInvocation(conversation_id=conversation_id or "")}


def _image_proto(image: AiImage | Any) -> Any:
    """One picture for a request: an :class:`AiImage`, or a `PluginImage` as is."""
    return image.to_proto() if isinstance(image, AiImage) else image


class _Unset:
    """Distinguishes "no invocation message" from "an invocation naming nothing"."""


_UNSET = _Unset()


class HarnessError(AssertionError):
    """The plugin failed in a way the harness was asked to treat as fatal."""


@dataclass(frozen=True)
class Result:
    """One `CallTool` / `ExecuteAction` / `CallFromUi` answer, both halves."""

    success: bool
    result: str
    error: str
    #: The structured code (`"NOT_CONFIGURED"`…), or None when the response
    #: carried no structured error — which is what an older daemon sees.
    code: str | None = None
    config_field: str = ""
    retry_after_ms: int = 0
    hint: str = ""
    doc_url: str = ""

    @property
    def json(self) -> Any:
        """`result` parsed as JSON.

        Raises `HarnessError` on a failed call rather than a `JSONDecodeError`
        on an empty string, because "the call failed and here is why" is the
        thing you want to read when a test goes red.
        """
        if not self.success:
            raise HarnessError(f"call failed: {self.error or '(no message)'}")
        if not self.result:
            return None
        try:
            return json.loads(self.result)
        except json.JSONDecodeError:
            return self.result

    def unwrap(self) -> str:
        if not self.success:
            raise HarnessError(f"call failed: {self.error or '(no message)'}")
        return self.result


@dataclass(frozen=True)
class SttEvent:
    text: str
    is_final: bool
    confidence: float
    language: str


class FakeContext:
    """The bits of `grpc.aio.ServicerContext` the SDK's servicer touches.

    Deliberately not a mock that accepts anything: the servicer is only allowed
    to use `set_code` / `set_details` / `invocation_metadata`, and if it starts
    using something else the harness should fail loudly rather than silently
    record nothing.
    """

    def __init__(self, metadata: Iterable[tuple[str, str]] = ()):
        self.code: grpc.StatusCode | None = None
        self.details: str = ""
        self._metadata = tuple(metadata)

    def set_code(self, code) -> None:
        self.code = code

    def set_details(self, details) -> None:
        self.details = details

    def invocation_metadata(self):
        return self._metadata

    @property
    def failed(self) -> bool:
        return self.code not in (None, grpc.StatusCode.OK)


def _result(response, context: FakeContext, result_field: str = "result") -> Result:
    detail = None
    for field in response.DESCRIPTOR.fields:
        if field.message_type is not None and field.name.endswith("error_detail"):
            if response.HasField(field.name):
                detail = getattr(response, field.name)
            break
    code = None
    if detail is not None:
        # The enum variant name minus its generated prefix — the same spelling
        # `ErrorCode` uses, so a test compares against `"NOT_CONFIGURED"`.
        enum_type = detail.DESCRIPTOR.fields_by_name["code"].enum_type
        name = enum_type.values_by_number[detail.code].name
        for known in ("PLUGIN_ERROR_CODE_", "PLUGIN_ERROR_"):
            if name.startswith(known):
                name = name[len(known):]
                break
        code = name
    error = response.error or (context.details if context.failed else "")
    # `PluginUiCallResponse` has no `success` field — a UI call reports failure
    # by filling in `error`, so success is the absence of one. Reading a missing
    # `success` as True is how a NOT_FOUND used to come back as a successful
    # call with an error message nobody looked at.
    success = (
        response.success
        if "success" in {f.name for f in response.DESCRIPTOR.fields}
        else not error and not context.failed
    )
    return Result(
        success=success,
        result=getattr(response, result_field, "") or "",
        error=error,
        code=code,
        config_field=detail.config_field if detail is not None else "",
        retry_after_ms=detail.retry_after_ms if detail is not None else 0,
        hint=detail.hint if detail is not None else "",
        doc_url=detail.doc_url if detail is not None else "",
    )


class Harness:
    """Drive a plugin through its own gRPC servicer, without a daemon.

        h = Harness(TextUtils()).with_config({"max_text_length": 20}).start()
        assert h.tool_names() == ["case_convert", "regex_match", "word_count"]
        assert h.call_tool("word_count", text="one two").json["words"] == 2

    `start()` is separate from `__init__` so that `with_config` /
    `with_language` / `with_capabilities` run BEFORE `on_config_changed` — a
    plugin that starts a background task from its config hook must see the
    config the test set, not a default it then has to be corrected out of.
    """

    def __init__(self, plugin: Plugin, *, timeout: float = DEFAULT_TIMEOUT):
        self.plugin = plugin
        self.host = RecordingHost()
        self.timeout = timeout
        self._config: dict = {}
        self._language = "en"
        self._started = False
        self._servicer = _CapabilityServicer(plugin)
        self._scratch: tempfile.TemporaryDirectory | None = None

        self._loop = asyncio.new_event_loop()
        self._thread = threading.Thread(
            target=self._loop.run_forever, name="astra-harness", daemon=True
        )
        self._thread.start()

    # ── setup ──

    def with_config(self, config: dict) -> "Harness":
        self._config = dict(config)
        return self

    def with_language(self, language: str) -> "Harness":
        self._language = language
        return self

    def with_data_dir(self, folder: str | os.PathLike[str]) -> "Harness":
        """Start with this folder as `plugin.data_dir()`: one with files from an
        earlier version in it, say. Without it the plugin gets an empty one
        among the temporary files, deleted by `stop()`."""
        self.plugin._astra_data_dir = Path(folder)
        return self

    def with_host(self, host: RecordingHost) -> "Harness":
        self.host = host
        return self

    def start(self) -> "Harness":
        """Run the startup hooks: host → config → language.

        This docstring used to say "same order as `Plugin._run_async` and as
        the Rust runner … this is the line that prevents it". It is the Rust
        and TypeScript order. `Plugin._run_async` runs **language before
        config**, and has since it was written — so the sentence named a
        hazard, claimed to be the guard against it, and was itself the drift.
        Nothing compared the two, and nothing does now.

        Neither ordering is a protocol requirement, so this is not a bug you
        can be bitten by unless a hook of yours reads state the other one sets:
        a plugin whose `on_config_changed` reads `self.language` sees the real
        language here and in production, and one whose `on_language_changed`
        reads `self.config` sees it here and not in production. If you need
        both, read them in `on_start`, which runs after both everywhere.
        """
        if self._started:
            return self
        self.plugin.host = self.host
        if self.plugin._astra_data_dir is None:
            self._scratch = tempfile.TemporaryDirectory(prefix="astra-plugin-test-")
            self.plugin._astra_data_dir = Path(self._scratch.name)
        self.host.config_json = json.dumps(self._config)
        self.run(self._start_async())
        self._started = True
        return self

    async def _start_async(self) -> None:
        if self._config:
            await self.set_config_async(self._config)
        await self.plugin.on_language_changed(self._language)
        self.plugin.language = self._language
        # As the runner does: on_start comes after language and config.
        await self.plugin.on_start()

    def stop(self) -> None:
        """Send `Shutdown` and shut the harness loop down. Idempotent.

        Through the servicer, not by calling `on_shutdown` directly: the daemon
        sends an RPC, and a plugin whose cleanup raises must still shut down —
        the daemon is on a grace timer and kills the process group when it
        expires. A harness that let the exception out would make that path
        untestable.
        """
        if self._loop.is_closed():
            return
        try:
            if self._started:
                self.run(self._servicer.Shutdown(plugin_pb2.Empty(), FakeContext()))
        finally:
            self._loop.call_soon_threadsafe(self._loop.stop)
            self._thread.join(timeout=self.timeout)
            self._loop.close()
            if self._scratch is not None:
                self._scratch.cleanup()
                self._scratch = self.plugin._astra_data_dir = None

    def __enter__(self) -> "Harness":
        return self.start()

    def __exit__(self, *exc) -> None:
        self.stop()

    # ── the loop ──

    def run(self, coro, *, timeout: float | None = None):
        """Run a coroutine on the harness's loop and wait for it."""
        future = asyncio.run_coroutine_threadsafe(coro, self._loop)
        return future.result(timeout if timeout is not None else self.timeout)

    def _drain(self, agen, *, timeout: float | None = None) -> list:
        async def collect():
            return [item async for item in agen]

        return self.run(collect(), timeout=timeout)

    # ── declarations ──

    def tools(self) -> list[plugin_pb2.PluginToolDef]:
        ctx = FakeContext()
        response = self.run(self._servicer.ListTools(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "list_tools")
        return list(response.tools)

    def tool_names(self) -> list[str]:
        return sorted(t.name for t in self.tools())

    def schema(self, tool_name: str) -> dict:
        """A tool's parameter JSON Schema, parsed.

        Fails when the tool is missing or its schema does not parse — the two
        ways a `@tool` silently does not work. The daemon hands this schema
        straight to the model, so a schema that does not parse means the tool is
        never called and nothing anywhere says why.
        """
        for tool in self.tools():
            if tool.name == tool_name:
                try:
                    schema = json.loads(tool.parameters_json or "{}")
                except json.JSONDecodeError as e:
                    raise HarnessError(
                        f"tool {tool_name!r} has a parameters_json that is not JSON: {e}"
                    ) from None
                if not isinstance(schema, dict) or schema.get("type") != "object":
                    raise HarnessError(
                        f"tool {tool_name!r} has a schema whose root is not an object; "
                        f"the model cannot produce arguments for it"
                    )
                return schema
        raise HarnessError(
            f"no tool named {tool_name!r}; this plugin declares {self.tool_names()}"
        )

    def assert_schema_accepts(self, tool_name: str, *names: str) -> None:
        """Assert a tool's schema declares each named parameter."""
        properties = self.schema(tool_name).get("properties", {})
        missing = [n for n in names if n not in properties]
        if missing:
            raise HarnessError(
                f"tool {tool_name!r} has no parameter(s) {', '.join(missing)}; "
                f"it declares {sorted(properties)}"
            )

    def actions(self) -> list[plugin_pb2.ActionTypeDefinitionMsg]:
        ctx = FakeContext()
        response = self.run(self._servicer.GetPluginActionTypes(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "get_action_types")
        return list(response.types)

    def triggers(self) -> list[plugin_pb2.TriggerTypeDefinitionMsg]:
        ctx = FakeContext()
        response = self.run(self._servicer.GetPluginTriggerTypes(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "get_trigger_types")
        return list(response.types)

    def ui_contributions(self) -> list[plugin_pb2.PluginUiContribution]:
        ctx = FakeContext()
        response = self.run(self._servicer.GetUiContributions(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "get_ui_contributions")
        return list(response.contributions)

    def voices(self) -> list[plugin_pb2.PluginVoiceInfo]:
        ctx = FakeContext()
        response = self.run(self._servicer.TtsListVoices(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "tts_list_voices")
        return list(response.voices)

    def stt_languages(self) -> list[str]:
        ctx = FakeContext()
        response = self.run(self._servicer.SttGetLanguages(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "stt_get_languages")
        return list(response.languages)

    def tts_config_fields(self) -> list[plugin_pb2.FieldDefinitionMsg]:
        ctx = FakeContext()
        response = self.run(self._servicer.TtsGetConfigFields(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "tts_config_fields")
        return list(response.config_fields)

    def stt_config_fields(self) -> list[plugin_pb2.FieldDefinitionMsg]:
        ctx = FakeContext()
        response = self.run(self._servicer.SttGetConfigFields(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "stt_config_fields")
        return list(response.config_fields)

    def _raise_if_failed(self, ctx: FakeContext, hook: str) -> None:
        if ctx.failed:
            raise HarnessError(f"{hook} failed: {ctx.code.name}: {ctx.details}")

    # ── calls ──

    def call_tool(
        self,
        name: str,
        /,
        _conversation_id: str | None | _Unset = _UNSET,
        _attachments: Iterable[AiImage] | None = None,
        **arguments: Any,
    ) -> Result:
        """Call a tool the way the daemon does: by name, with JSON arguments.

        The tool name is POSITIONAL-ONLY, and the `/` is load-bearing: without
        it, `h.call_tool("hello", name="Ada")` — a tool whose own parameter is
        called `name`, which is about as common as parameters get — raises
        `TypeError: got multiple values for argument 'name'` and there is no
        spelling of the call that works. Same for `action_type` and `method`
        below.

        `_attachments` sends pictures on `PluginCallToolRequest.attachments`,
        so `current_attachments()` answers inside the handler. The harness sends
        them whatever the tool declared — deciding who receives them is the
        daemon's part — and a real call carries them with a conversation, so
        pass `_conversation_id` too. Underscored, like `_conversation_id`, so a
        tool parameter called `attachments` stays callable.
        """
        ctx = FakeContext()
        response = self.run(
            self._servicer.CallTool(
                plugin_pb2.PluginCallToolRequest(
                    tool_name=name,
                    arguments_json=json.dumps(arguments),
                    attachments=[_image_proto(i) for i in _attachments or ()],
                    **_invocation_kwargs(_conversation_id),
                ),
                ctx,
            )
        )
        return _result(response, ctx)

    def call_tool_raw(self, name: str, arguments_json: str) -> Result:
        """Call a tool with a literal argument string — including invalid JSON.

        The model produces this string, and it is not always valid. A plugin
        that returns `BAD_ARGUMENTS` for `"{oops"` is behaving; one that raises
        past the servicer is not.
        """
        ctx = FakeContext()
        response = self.run(
            self._servicer.CallTool(
                plugin_pb2.PluginCallToolRequest(tool_name=name, arguments_json=arguments_json),
                ctx,
            )
        )
        return _result(response, ctx)

    def execute_action(
        self,
        action_type: str,
        /,
        _conversation_id: str | None | _Unset = _UNSET,
        **params: Any,
    ) -> Result:
        ctx = FakeContext()
        response = self.run(
            self._servicer.ExecuteAction(
                plugin_pb2.PluginExecuteActionRequest(
                    action_type=action_type,
                    params_json=json.dumps(params),
                    **_invocation_kwargs(_conversation_id),
                ),
                ctx,
            )
        )
        return _result(response, ctx)

    def widget_ui_call(self, method: str, widget, /, **params: Any) -> Result:
        """Drive CallFromUi with a desktop instance context through the real servicer."""
        ctx = FakeContext()
        response = self.run(self._servicer.CallFromUi(
            plugin_pb2.PluginUiCallRequest(method=method, params_json=json.dumps(params),
                widget_context=widget.to_proto()), ctx))
        return _result(response, ctx, result_field="result_json")

    def ui_call(self, method: str, /, **params: Any) -> Result:
        """Call the plugin the way its own UI iframe does (`CallFromUi`)."""
        ctx = FakeContext()
        response = self.run(
            self._servicer.CallFromUi(
                plugin_pb2.PluginUiCallRequest(method=method, params_json=json.dumps(params)),
                ctx,
            )
        )
        return _result(response, ctx, result_field="result_json")

    def web_search(
        self,
        query: str,
        /,
        *,
        count: int = 5,
        freshness: str = "",
        country: str = "",
        language: str = "",
    ) -> WebSearchResponse:
        """Search the way the daemon does (`WebSearch`), through the real servicer.

        The answer is what crossed the wire — cut to `count` — read back into a
        `WebSearchResponse`. A refusal the plugin meant is a normal answer here
        (`response.refused`); a raise, or a hook that is not implemented, is a
        `HarnessError`.
        """
        ctx = FakeContext()
        response = self.run(
            self._servicer.WebSearch(
                plugin_pb2.PluginWebSearchRequest(
                    query=query,
                    count=count,
                    freshness=freshness,
                    country=country,
                    language=language,
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "web_search")
        return WebSearchResponse.from_proto(response)

    # ── image_provider ──

    def image_generate(
        self,
        prompt: str,
        /,
        *,
        aspect_ratio: str = "",
        model: str = "",
        input_images: Iterable[AiImage] | None = None,
    ) -> ImageResponse:
        """Ask for a picture the way the daemon does (`ImageGenerate`), through
        the real servicer.

        The answer is what crossed the wire — one picture — read back into an
        `ImageResponse`. A refusal the plugin meant is a normal answer here
        (`response.refused`); a raise, or a hook that is not implemented, is a
        `HarnessError`. `input_images` are sent whatever the plugin's model
        list says: choosing who receives them is the daemon's part.
        """
        ctx = FakeContext()
        response = self.run(
            self._servicer.ImageGenerate(
                plugin_pb2.PluginImageGenerateRequest(
                    prompt=prompt,
                    aspect_ratio=aspect_ratio,
                    model=model,
                    input_images=[_image_proto(i) for i in input_images or ()],
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "image_generate")
        return ImageResponse.from_proto(response)

    def image_models(self) -> ImageModelList:
        """`ImageGetModels` through the real servicer. A plugin that does not
        implement it — the hook is optional — is a `HarnessError` naming
        ``UNIMPLEMENTED``."""
        ctx = FakeContext()
        response = self.run(self._servicer.ImageGetModels(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "image_get_models")
        return ImageModelList.from_proto(response)

    # ── music_provider ──

    def music_snapshot(self):
        """The first snapshot the daemon would read on `MusicSubscribe` —
        what the plugin last published — as a `PluginMusicSnapshot`."""

        async def first():
            ctx = FakeContext()
            stream = self._servicer.MusicSubscribe(plugin_pb2.Empty(), ctx)
            try:
                async for snapshot in stream:
                    return snapshot
            finally:
                await stream.aclose()
            self._raise_if_failed(ctx, "music_subscribe")
            return None

        return self.run(first())

    def music_control(self, session_key: str, action: str, value: str = ""):
        """`MusicControl` through the real servicer. A refusal the plugin meant
        is a normal answer (`error_code` set); a raise is a `HarnessError`."""
        ctx = FakeContext()
        response = self.run(
            self._servicer.MusicControl(
                plugin_pb2.PluginMusicControlRequest(session_key=session_key, action=action, value=value),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "music_control")
        return response

    def music_queue(self, session_key: str, limit: int = 20):
        ctx = FakeContext()
        response = self.run(
            self._servicer.MusicGetQueue(
                plugin_pb2.PluginMusicQueueRequest(session_key=session_key, limit=limit), ctx
            )
        )
        self._raise_if_failed(ctx, "music_get_queue")
        return response

    def music_search(self, query: str, *, kind: str = "", limit: int = 10, service_id: str = "", language: str = "en"):
        ctx = FakeContext()
        response = self.run(
            self._servicer.MusicSearch(
                plugin_pb2.PluginMusicSearchRequest(
                    query=query, kind=kind, limit=limit, service_id=service_id, language=language
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "music_search")
        return response

    def music_play(self, *, item_ref: str = "", query: str = "", kind: str = "", mode: str = "now",
                   session_key: str = "", service_id: str = ""):
        ctx = FakeContext()
        response = self.run(
            self._servicer.MusicPlay(
                plugin_pb2.PluginMusicPlayRequest(
                    item_ref=item_ref, query=query, kind=kind, mode=mode,
                    session_key=session_key, service_id=service_id,
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "music_play")
        return response

    # ── native_widgets ──

    def native_widgets(self):
        """The first set Astra would read on `NativeWidgetSubscribe` — what the
        plugin last published — as a `PluginNativeWidgets`. A plugin that draws
        no widgets is a `HarnessError` naming ``UNIMPLEMENTED``."""

        async def first():
            ctx = FakeContext()
            stream = self._servicer.NativeWidgetSubscribe(plugin_pb2.Empty(), ctx)
            try:
                async for widgets in stream:
                    return widgets
            finally:
                await stream.aclose()
            self._raise_if_failed(ctx, "native_widget_subscribe")
            return None

        return self.run(first())

    def native_widget_action(self, widget_id: str, action: str, value: float | None = None) -> None:
        """A click (no `value`) or a wheel turn on a widget, through the real
        servicer. A raise, or a plugin that takes no actions, is a `HarnessError`."""
        ctx = FakeContext()
        request = plugin_pb2.PluginNativeWidgetAction(widget_id=widget_id, action=action)
        if value is not None:
            request.value = value
        self.run(self._servicer.NativeWidgetAction(request, ctx))
        self._raise_if_failed(ctx, "native_widget_action")

    def health(self) -> tuple[bool, str]:
        ctx = FakeContext()
        response = self.run(self._servicer.HealthCheck(plugin_pb2.Empty(), ctx))
        return response.healthy, response.status

    # ── lifecycle ──

    def set_config(self, config: dict) -> None:
        self.run(self.set_config_async(config))

    async def set_config_async(self, config: dict) -> None:
        ctx = FakeContext()
        self._config = dict(config)
        self.host.config_json = json.dumps(config)
        await self._servicer.OnConfigChanged(
            plugin_pb2.PluginConfigChangedMsg(config_json=json.dumps(config)), ctx
        )
        if ctx.failed:
            raise HarnessError(f"on_config_changed failed: {ctx.code.name}: {ctx.details}")

    def set_language(self, language: str) -> None:
        ctx = FakeContext()
        self.run(
            self._servicer.OnLanguageChanged(
                plugin_pb2.LanguageChangedMsg(language=language), ctx
            )
        )
        if ctx.failed:
            raise HarnessError(f"on_language_changed failed: {ctx.code.name}: {ctx.details}")

    def set_active_triggers(self, trigger_types: Iterable[str]) -> None:
        """Tell the plugin which of its triggers have a listening command.

        The plugin is meant to skip firing a trigger nobody listens to, and a
        plugin that never sees this call fires everything — which is only
        visible in a test that can make the call.
        """
        ctx = FakeContext()
        self.run(
            self._servicer.OnActiveTriggers(
                plugin_pb2.PluginActiveTriggersMsg(trigger_types=list(trigger_types)), ctx
            )
        )
        if ctx.failed:
            raise HarnessError(f"on_active_triggers failed: {ctx.code.name}: {ctx.details}")

    # ── voice ──

    def stt(
        self,
        audio: bytes | Iterable[AudioChunk | bytes],
        *,
        sample_rate: int = 16000,
        options: SttOptions | None = None,
        timeout: float | None = None,
    ) -> list[SttEvent]:
        """Transcribe, over the real `SttProcess` bidi stream.

        `audio` may be one buffer — the shape the daemon sends today — or a
        sequence of chunks, which is what a streaming plugin has to survive.
        The final chunk is flagged `is_last` for you.

        Deterministic: the chunks are fed as fast as the plugin takes them, with
        no timing, so a streaming recognizer's partial results come out in a
        fixed order.
        """
        chunks = _as_chunks(audio, sample_rate, options)

        async def collect():
            events = []
            async for event in self._servicer.SttProcess(_aiter(chunks), FakeContext()):
                events.append(
                    SttEvent(event.text, event.is_final, event.confidence, event.language)
                )
            return events

        return self.run(collect(), timeout=timeout)

    def tts(self, text: str, *, voice_id: str = "", speed: float = 1.0, pitch: float = 1.0):
        ctx = FakeContext()
        response = self.run(
            self._servicer.TtsSynthesize(
                plugin_pb2.PluginTtsSynthesizeRequest(
                    text=text, voice_id=voice_id, speed=speed, pitch=pitch
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "tts_synthesize")
        return response

    def tts_stream(
        self, text: str, *, voice_id: str = "", speed: float = 1.0, pitch: float = 1.0
    ) -> list[plugin_pb2.PluginAudioChunk]:
        ctx = FakeContext()
        chunks = self._drain(
            self._servicer.TtsSynthesizeStream(
                plugin_pb2.PluginTtsSynthesizeRequest(
                    text=text, voice_id=voice_id, speed=speed, pitch=pitch
                ),
                ctx,
            )
        )
        self._raise_if_failed(ctx, "tts_synthesize_stream")
        return chunks

    def ai_models(self) -> plugin_pb2.PluginAiModelsResponse:
        """`AiGetModels`, through the real servicer: the list as the daemon reads it.

        A model's ``hints`` and the list's ``provider_hints`` are unset when the
        plugin stated none — check them with ``HasField``, as the daemon does.
        """
        ctx = FakeContext()
        response = self.run(self._servicer.AiGetModels(plugin_pb2.Empty(), ctx))
        self._raise_if_failed(ctx, "ai_get_models")
        return response

    def ai_complete(self, request: plugin_pb2.PluginAiCompleteRequest | None = None, **kwargs):
        """Stream a completion. `kwargs` build the request when you pass none."""
        if request is None:
            messages = kwargs.pop("messages", [])
            request = plugin_pb2.PluginAiCompleteRequest(
                messages=[
                    m if not isinstance(m, dict) else plugin_pb2.PluginAiMessage(**m)
                    for m in messages
                ],
                **kwargs,
            )
        return self._drain(self._servicer.AiComplete(request, FakeContext()))


def _as_chunks(
    audio: bytes | Iterable[AudioChunk | bytes],
    sample_rate: int,
    options: SttOptions | None,
) -> list[plugin_pb2.PluginAudioChunk]:
    if isinstance(audio, (bytes, bytearray, memoryview)):
        audio = [bytes(audio)]
    out: list[plugin_pb2.PluginAudioChunk] = []
    for item in audio:
        chunk = item if isinstance(item, AudioChunk) else AudioChunk(data=bytes(item))
        if not chunk.sample_rate:
            chunk.sample_rate = sample_rate
        out.append(chunk.to_proto())
    if not out:
        out = [plugin_pb2.PluginAudioChunk(sample_rate=sample_rate)]
    # Per-utterance options ride on the first chunk only — the same place the
    # daemon puts them.
    if options is not None:
        out[0].options.CopyFrom(
            options
            if isinstance(options, plugin_pb2.SttTranscribeOptions)
            else plugin_pb2.SttTranscribeOptions(
                language=options.language, initial_prompt=options.initial_prompt
            )
        )
    out[-1].is_last = True
    return out


async def _aiter(items):
    for item in items:
        yield item


#: Re-exported so a test asserting on back-pressure does not have to import
#: `limits` separately to say what number it is asserting about.
STT_AUDIO_CHANNEL_CAPACITY = limits.STT_AUDIO_CHANNEL_CAPACITY
