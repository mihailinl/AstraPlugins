# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""The `native_widgets` capability: the tree builder, and the stream and the
actions through the real servicer.

The builder is held to `testdata/native-widget/kitchen-sink.json` — what the
Rust SDK writes for the same widget, and what the TypeScript SDK's test reads
too — so the first test answers "do the three SDKs write one tree", numbers'
kinds included: Astra reads `font_weight`, `line_clamp`, `pulse` and `spin` as
integers and refuses `600.0`.

Run: `python -m pytest tests -v` from `astra-plugin-sdk-python/`.
"""

from __future__ import annotations

import asyncio
import json
import pathlib
from typing import Any

import pytest

from astra_plugin_sdk import (
    NativeWidgetPublisher,
    Plugin,
    Widget,
    WidgetAction,
    auto,
    canvas,
    clock,
    div,
    icon,
    img,
    linear_gradient,
    progress,
    relative,
    text,
)
from astra_plugin_sdk.testing import Harness, HarnessError

#: `testdata/` sits at the repository root, two levels up from this file. It is
#: shared with the Rust and TypeScript SDKs and not shipped in the wheel.
GOLDEN = pathlib.Path(__file__).resolve().parents[2] / "testdata" / "native-widget" / "kitchen-sink.json"


def kitchen_sink() -> Widget:
    """`kitchen_sink()` of the Rust SDK's `native_widget.rs`, call for call."""
    bar = (
        div()
        .flex()
        .items_center()
        .justify_between()
        .gap(8)
        .px(12)
        .py(4)
        .size_full()
        .rounded(10)
        .bg(linear_gradient(120, "#ff7a59", "#f2416b"))
        .border(1)
        .border_color("#ffffff33")
        .shadow_md()
        .overflow_hidden()
        .opacity(0.95)
        .hover(lambda s: s.opacity(0.9))
        .active(lambda s: s.opacity(0.8))
        .on_click("toggle")
        .on_wheel("volume")
        .key("root")
        .child(icon("play").size(16).text_color("#ffffff").spin(1200))
        .child(
            div()
            .flex_col()
            .flex_1()
            .min_w(0)
            .child(text("Focus").text_size(13).font_weight(600).line_height(16).truncate().text_color("info"))
            .child(text("25 minutes left").text_size(11).italic().line_clamp(2).text_color("ink_muted").pulse(900))
            .child(
                progress(0.3)
                .per_second(-0.001)
                .fill("success")
                .bg("#ffffff40")
                .h(3)
                .w(relative(0.5))
                .rounded_full()
            )
        )
        .child(img("art").object_cover().size(28).rounded(6).key("cover"))
        .child(
            canvas()
            .size(28)
            .fill("M0 0 L28 0 L28 28 Z", "info")
            .stroke("M14 2 A12 12 0 1 1 13.9 2", 3, "#ffffff")
            .dashed("M0 27 L28 27", 1, "ink_muted", [2, 2])
        )
        .child(clock("%H:%M").font_mono().text_right())
    )
    flyout = (
        div()
        .flex_col()
        .gap(12)
        .p(16)
        .h(160)
        .relative()
        .child(text("Focus timer").text_size(16).font_weight(600).text_center())
        .child(div().absolute().top(8).right(8).child(icon("x")))
    )
    return Widget("timer").bar_m(bar).flyout(flyout).image("art", b"\x89PNG")


def typed(value: Any) -> Any:
    """`value` with every number tagged by its kind, so `600` and `600.0` differ."""
    if isinstance(value, dict):
        return {k: typed(v) for k, v in value.items()}
    if isinstance(value, list):
        return [typed(v) for v in value]
    if isinstance(value, bool) or value is None or isinstance(value, str):
        return value
    return (type(value).__name__, value)


# ── the tree ──


def test_every_sdk_writes_the_kitchen_sink_the_same():
    golden = json.loads(GOLDEN.read_text(encoding="utf-8"))
    built = json.loads(kitchen_sink().tree_json())
    assert typed(built) == typed(golden), GOLDEN
    assert built["trees"]["bar.m"]["hover"]["opacity"] == 0.9
    assert built["trees"]["bar.m"]["children"][1]["children"][2]["style"]["w"] == "50%"


def test_an_empty_look_is_left_out():
    tree = json.loads(Widget("w").bar_s(div()).tree_json())
    assert tree == {"v": 1, "trees": {"bar.s": {"type": "div"}}}
    hovered = json.loads(Widget("w").bar_s(div().hover(lambda s: s)).tree_json())
    assert hovered["trees"]["bar.s"] == {"type": "div"}


def test_lengths_are_written_as_astra_reads_them():
    def w(length):
        return json.loads(Widget("w").bar_s(div().w(length)).tree_json())["trees"]["bar.s"]["style"]["w"]

    assert w(relative(0.5)) == "50%"
    assert w(relative(0.3)) == "30%"
    assert w(relative(1 / 3)) == "33.3333%"
    assert w(relative(1.0)) == "full"
    assert w(auto()) == "auto"
    assert w(24) == 24.0
    with pytest.raises(TypeError):
        div().w("50%")


def test_a_child_is_copied_when_handed_over():
    label = text("before")
    box = div().child(label)
    label.text_size(40).key("late")
    tree = json.loads(Widget("w").bar_s(box).tree_json())["trees"]["bar.s"]
    assert tree["children"] == [{"type": "text", "text": "before"}]


def test_the_wire_message_carries_the_id_the_trees_and_the_pictures():
    wire = kitchen_sink().to_proto()
    assert wire.id == "timer"
    assert json.loads(wire.tree_json)["v"] == 1
    assert wire.images["art"] == b"\x89PNG"


# ── the stream ──


def test_the_stream_serves_the_latest_now_and_on_every_publish():
    async def scenario():
        publisher = NativeWidgetPublisher()
        stream = publisher.stream()
        assert len((await stream.__anext__()).widgets) == 0
        publisher.publish([Widget("a").bar_s(text("1"))])
        assert (await asyncio.wait_for(stream.__anext__(), 1)).widgets[0].id == "a"
        assert len(publisher.latest.widgets) == 1
        await stream.aclose()

    asyncio.run(scenario())


# ── through the servicer ──


class Timer(Plugin):
    def __init__(self):
        super().__init__()
        self.running = False
        self.actions: list[WidgetAction] = []

    async def on_start(self):
        self.native_widgets.publish([self.timer()])

    async def native_widget_action(self, action):
        self.actions.append(action)
        if action.action == "boom":
            raise RuntimeError("the widget broke")
        if action.widget_id == "timer" and action.action == "toggle":
            self.running = not self.running
            self.native_widgets.publish([self.timer()])

    def timer(self) -> Widget:
        bar = div().on_click("toggle").on_wheel("volume").child(icon("pause" if self.running else "play"))
        return Widget("timer").bar_m(bar)


class Clockface(Plugin):
    """Draws and takes no actions: what decides is the capability it registered with."""

    async def on_start(self):
        self.native_widgets.publish([Widget("clock").bar_s(clock("%H:%M"))])


def icon_of(widgets) -> str:
    return json.loads(widgets.widgets[0].tree_json)["trees"]["bar.m"]["children"][0]["name"]


def test_the_stream_serves_what_on_start_published_and_a_click_redraws():
    with Harness(Timer()) as h:
        assert icon_of(h.native_widgets()) == "play"
        h.native_widget_action("timer", "toggle")
        assert h.plugin.actions == [WidgetAction("timer", "toggle", None)]
        assert icon_of(h.native_widgets()) == "pause"


def test_a_wheel_turn_carries_its_notches():
    with Harness(Timer()) as h:
        h.native_widget_action("timer", "volume", -2.0)
        assert h.plugin.actions == [WidgetAction("timer", "volume", -2.0)]


def test_a_raise_is_a_status_and_the_plugin_keeps_answering():
    with Harness(Timer()) as h:
        with pytest.raises(HarnessError, match="native_widget_action"):
            h.native_widget_action("timer", "boom")
        h.native_widget_action("timer", "toggle")
        assert icon_of(h.native_widgets()) == "pause"


def test_a_plugin_that_draws_no_widgets_says_so():
    with Harness(Plugin()) as h:
        with pytest.raises(HarnessError, match="UNIMPLEMENTED"):
            h.native_widgets()
        with pytest.raises(HarnessError, match="UNIMPLEMENTED"):
            h.native_widget_action("timer", "toggle")


def test_the_registered_capabilities_decide_who_serves_the_stream():
    declared = Clockface()
    declared._capabilities = ["native_widgets"]
    with Harness(declared) as h:
        assert h.native_widgets().widgets[0].id == "clock"

    undeclared = Timer()
    undeclared._capabilities = ["tools"]
    with Harness(undeclared) as h:
        with pytest.raises(HarnessError, match="UNIMPLEMENTED"):
            h.native_widgets()


def test_discovery_names_the_capability_for_a_plugin_that_takes_actions():
    assert "native_widgets" in asyncio.run(Timer()._discover_capabilities())
    assert "native_widgets" not in asyncio.run(Plugin()._discover_capabilities())
