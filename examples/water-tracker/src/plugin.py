# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Copyright (C) 2026 Minice — https://minice.ai

"""Water Tracker — a glass-of-water counter on Astra's taskbar.

The Python example of `native_widgets`. The plugin draws nothing itself: it
sends a TREE — GPUI's building blocks (boxes, texts, an icon) as data — and
Astra draws it on the bar. Every change is the whole set again through
``self.native_widgets.publish``; a click on "+" (``on_click("add")``) or a
wheel turn over the widget (``on_wheel("adjust")``) comes back to
:meth:`WaterTracker.native_widget_action`.

The count lives in memory: the SDK gives a plugin no data directory of its own,
so a restart starts the day again from nought. It goes back to nought by itself
when the local date changes.

Standard library only, beyond the SDK.
"""

import asyncio
import contextlib
import datetime as dt
import math

from astra_plugin_sdk import Plugin, Widget, div, icon, linear_gradient, text

#: Glasses in a day: the eight pills on the bar.
GLASSES = 8
#: The widget's id, as ``[[native_widgets]]`` in plugin.toml lists it.
WIDGET = "water"
#: The widget's text colour.
INK = "#0b3a5b"
#: How often the plugin looks at the date, to start the new day at midnight.
DAY_CHECK_SECS = 60


class WaterTracker(Plugin):
    """Counts today's glasses and draws them on Astra's taskbar."""

    def __init__(self, today=dt.date.today):
        super().__init__()
        #: Today's date. A test hands in its own.
        self._today = today
        self.day = today()
        self.drunk = 0
        # Wheel turns short of a whole notch: a touchpad sends fractions of one.
        self._wheel = 0.0
        self._day_watch: asyncio.Task | None = None

    async def on_start(self):
        self.draw()
        self._day_watch = asyncio.create_task(self._watch_the_date())

    async def on_shutdown(self):
        if self._day_watch is not None:
            self._day_watch.cancel()
            with contextlib.suppress(asyncio.CancelledError):
                await self._day_watch
            self._day_watch = None

    async def native_widget_action(self, action):
        """``add`` (a click on "+") counts a glass; ``adjust`` (the wheel) moves
        the count by the notches turned, up adds. Then the widget is sent again."""
        if action.widget_id != WIDGET:
            return
        self._new_day()
        if action.action == "add":
            self.drunk = min(GLASSES, self.drunk + 1)
        elif action.action == "adjust" and action.value is not None and math.isfinite(action.value):
            self._wheel += action.value
            whole = int(self._wheel)  # towards nought, so -0.5 is not a notch yet
            self._wheel -= whole
            self.drunk = max(0, min(GLASSES, self.drunk + whole))
        self.draw()

    # ── helpers ──

    def draw(self) -> None:
        """Publish the WHOLE set — this plugin's one widget."""
        self.native_widgets.publish([self.widget()])

    def _new_day(self) -> bool:
        """Start the count again when the local date has changed. Whether it did."""
        today = self._today()
        if today == self.day:
            return False
        self.day = today
        self.drunk = 0
        self._wheel = 0.0
        return True

    async def _watch_the_date(self) -> None:
        # Looking once a minute rather than sleeping until midnight: a computer
        # that slept through midnight wakes to a sleep that has not ended.
        while True:
            await asyncio.sleep(DAY_CHECK_SECS)
            if self._new_day():
                self.draw()

    def widget(self) -> Widget:
        """The approved design, with today's count in it."""
        glasses = [
            div()
            .w(7)
            .h(20)
            .rounded(3.5)
            .bg(linear_gradient(180, "#4cc3ff", "#1d8fe1") if i < self.drunk else "#0b3a5b1f")
            for i in range(GLASSES)
        ]
        bar = (
            div()
            .flex()
            .items_center()
            .gap(8)
            .pl(16)
            .pr(6)
            .w_full()
            .h_full()
            .bg(linear_gradient(160, "#e6f7ff", "#bfe4fb"))
            .text_color(INK)
            .on_wheel("adjust")
            .child(
                div()
                .flex_col()
                .w(52)
                .flex_none()
                .child(text(f"{self.drunk} of {GLASSES}").text_size(15).line_height(18).font_weight(600))
                .child(text("glasses").text_size(11).line_height(13).text_color("#2f6f96"))
            )
            .child(div().flex().items_center().gap(4).flex_1().children(glasses))
            .child(
                div()
                .flex()
                .items_center()
                .justify_center()
                .w(36)
                .h(36)
                .flex_none()
                .rounded(18)
                .bg("#ffffffb3")
                .hover(lambda s: s.bg("#ffffff"))
                .active(lambda s: s.opacity(0.8))
                .on_click("add")
                .child(icon("plus").w(16).h(16).text_color(INK))
            )
        )
        return Widget(WIDGET).bar_l(bar)


if __name__ == "__main__":
    WaterTracker().run()
