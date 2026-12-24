# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""The widget, its clicks and its wheel turns — through the SDK's Harness.

Every test drives the real servicer: `h.native_widgets()` is the first set
Astra would read on `NativeWidgetSubscribe`, and `h.native_widget_action(...)`
is the call Astra makes on a click or a wheel turn. The date is the test's own,
so the day can change on demand.

Run: `python -m pytest tests -q` from this directory.
"""

import datetime as dt
import json
import re
import time

import pytest

from astra_plugin_sdk.testing import Harness

import src.plugin as water
from src.plugin import GLASSES, INK, WaterTracker

DAY = dt.date(2026, 12, 8)
FULL = {"angle": 180, "from": "#4cc3ff", "to": "#1d8fe1"}
EMPTY = "#0b3a5b1f"


class Today:
    """A date the test moves by hand."""

    def __init__(self, day: dt.date):
        self.day = day

    def __call__(self) -> dt.date:
        return self.day


def trees(h: Harness) -> dict:
    widgets = h.native_widgets().widgets
    assert [w.id for w in widgets] == ["water"], "the one widget plugin.toml lists"
    assert dict(widgets[0].images) == {}
    tree = json.loads(widgets[0].tree_json)
    assert tree["v"] == 1
    return tree["trees"]


def bar(h: Harness) -> dict:
    return trees(h)["bar.l"]


def count(h: Harness) -> str:
    return bar(h)["children"][0]["children"][0]["text"]


def pills(h: Harness) -> list:
    return [p["style"]["bg"] for p in bar(h)["children"][1]["children"]]


# ── the design ───────────────────────────────────────────────────────────────


def test_the_widget_is_the_approved_design():
    with Harness(WaterTracker(today=Today(DAY))) as h:
        assert list(trees(h)) == ["bar.l"], "the one format plugin.toml lists"
        root = bar(h)
        assert root["style"]["bg"] == {"angle": 160, "from": "#e6f7ff", "to": "#bfe4fb"}
        assert root["style"]["text_color"] == INK
        assert root["style"]["w"] == root["style"]["h"] == "full"
        assert root["on_wheel"] == "adjust"
        words, glasses, button = root["children"]
        assert [t["text"] for t in words["children"]] == ["0 of 8", "glasses"]
        assert len(glasses["children"]) == GLASSES
        assert pills(h) == [EMPTY] * GLASSES
        assert button["on_click"] == "add"
        assert button["children"][0] == {
            "type": "icon",
            "name": "plus",
            "style": {"w": 16, "h": 16, "text_color": INK},
        }


# ── clicks and the wheel ─────────────────────────────────────────────────────


def test_plus_counts_a_glass_and_stops_at_eight():
    with Harness(WaterTracker(today=Today(DAY))) as h:
        h.native_widget_action("water", "add")
        h.native_widget_action("water", "add")
        assert count(h) == "2 of 8"
        assert pills(h) == [FULL] * 2 + [EMPTY] * 6
        for _ in range(10):
            h.native_widget_action("water", "add")
        assert count(h) == "8 of 8"
        assert pills(h) == [FULL] * GLASSES


def test_the_wheel_moves_the_count_by_its_notches_within_nought_and_eight():
    with Harness(WaterTracker(today=Today(DAY))) as h:
        h.native_widget_action("water", "adjust", 3)
        assert count(h) == "3 of 8"
        h.native_widget_action("water", "adjust", -1)
        assert count(h) == "2 of 8"
        h.native_widget_action("water", "adjust", -10)
        assert count(h) == "0 of 8"
        h.native_widget_action("water", "adjust", 20)
        assert count(h) == "8 of 8"


def test_a_touchpads_fractions_add_up_to_notches():
    with Harness(WaterTracker(today=Today(DAY))) as h:
        h.native_widget_action("water", "adjust", 0.4)
        h.native_widget_action("water", "adjust", 0.4)
        assert count(h) == "0 of 8"
        h.native_widget_action("water", "adjust", 0.4)
        assert count(h) == "1 of 8"
        h.native_widget_action("water", "adjust", float("nan"))
        assert count(h) == "1 of 8"


def test_an_action_this_widget_does_not_offer_changes_nothing():
    with Harness(WaterTracker(today=Today(DAY))) as h:
        h.native_widget_action("water", "add")
        h.native_widget_action("water", "drink-everything")
        h.native_widget_action("another-widget", "add")
        assert count(h) == "1 of 8"


# ── the day ──────────────────────────────────────────────────────────────────


def test_the_first_action_of_a_new_day_counts_from_nought():
    today = Today(DAY)
    with Harness(WaterTracker(today=today)) as h:
        for _ in range(5):
            h.native_widget_action("water", "add")
        today.day = DAY + dt.timedelta(days=1)
        h.native_widget_action("water", "add")
        assert count(h) == "1 of 8"


def test_the_widget_goes_back_to_nought_by_itself_when_the_date_changes(monkeypatch):
    monkeypatch.setattr(water, "DAY_CHECK_SECS", 0.01)
    today = Today(DAY)
    with Harness(WaterTracker(today=today)) as h:
        h.native_widget_action("water", "add")
        assert count(h) == "1 of 8"
        today.day = DAY + dt.timedelta(days=1)
        deadline = time.monotonic() + 5
        while count(h) != "0 of 8":
            assert time.monotonic() < deadline, "the new day never reached the widget"
            time.sleep(0.02)


# ── Astra's limits ───────────────────────────────────────────────────────────

TOKENS = {"ink", "ink_muted", "bg", "hairline", "track", "success", "warning", "danger", "info"}
HEX = re.compile(r"#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})")
#: The icons this widget names, all in Astra's set (`astra-gpui-common/assets/icons`).
ICONS = {"plus"}


def walk(node: dict, depth: int = 1):
    yield node, depth
    for child in node.get("children", []):
        yield from walk(child, depth + 1)


def colours(node: dict):
    for look in (node.get("style", {}), node.get("hover", {}), node.get("active", {})):
        for key in ("bg", "text_color", "border_color"):
            paint = look.get(key)
            if isinstance(paint, dict):
                yield paint["from"]
                yield paint["to"]
            elif paint is not None:
                yield paint


@pytest.mark.parametrize("glasses", [0, 4, GLASSES])
def test_every_count_stays_inside_astras_limits(glasses):
    with Harness(WaterTracker(today=Today(DAY))) as h:
        h.native_widget_action("water", "adjust", glasses)
        raw = h.native_widgets().widgets[0].tree_json
        assert len(raw.encode("utf-8")) <= 64 * 1024
        nodes = list(walk(bar(h)))
        assert len(nodes) <= 300
        assert max(depth for _, depth in nodes) <= 24
        for node, _ in nodes:
            assert node["type"] in {"div", "text", "icon"}
            assert len(node.get("text", "")) <= 200
            if node["type"] == "icon":
                assert node["name"] in ICONS
            for colour in colours(node):
                assert colour in TOKENS or HEX.fullmatch(colour), colour
